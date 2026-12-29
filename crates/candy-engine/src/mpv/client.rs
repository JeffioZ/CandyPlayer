//! Thread-safe `MpvPlaybackEngine` lifecycle, `--wid` attachment, and automatic `MockPlaybackEngine` fallback.

use crate::backend::{EngineTelemetry, MockPlaybackEngine, PlaybackEngine, RemoteStreamOptions};
use crate::bluray::resolve_media_open_target;
use crate::mpv::event_pump::drain_events_and_read_telemetry;
use crate::mpv::ffi::{MPV_FORMAT_DOUBLE, MPV_FORMAT_FLAG, MpvApi, mpv_handle, to_cstring};
#[cfg(not(target_os = "macos"))]
use crate::mpv::ffi::MPV_FORMAT_INT64;
#[cfg(target_os = "macos")]
use crate::mpv::macos_gl::MacosGlRenderHost;
use crate::mpv::render::{base_gpu_next_init_options, load_geek_engine_conf};
use crate::smart_policy::EnginePolicyPlan;
use anyhow::{Context, Result};
use candy_core::subtitle::font_stack::find_sandbox_fonts_dir;
use parking_lot::Mutex;
use std::ffi::{CString, c_char, c_double, c_int, c_void};
use std::path::Path;
use std::ptr;
use std::sync::Arc;

struct RawHandlePtr(*mut mpv_handle);
// SAFETY: `libmpv` documents `mpv_handle` as thread-safe; we additionally serialize mutations behind `Mutex`.
unsafe impl Send for RawHandlePtr {}
unsafe impl Sync for RawHandlePtr {}

pub struct MpvPlaybackEngine {
    api: MpvApi,
    #[cfg(target_os = "macos")]
    macos_gl: Mutex<Option<MacosGlRenderHost>>,
    #[cfg(target_os = "macos")]
    use_libmpv_vo: bool,
    handle: Mutex<RawHandlePtr>,
}

impl MpvPlaybackEngine {
    pub fn try_new(raw_wid: Option<i64>, engine_conf_path: Option<&Path>) -> Result<Self> {
        let api = MpvApi::load()?;
        let raw = unsafe { (api.create)() };
        if raw.is_null() {
            anyhow::bail!("mpv_create returned null");
        }
        // RAII guard ensures `raw` is destroyed on any early `?` error before `MpvPlaybackEngine` takes ownership.
        struct HandleGuard<'a> {
            api: &'a MpvApi,
            raw: *mut mpv_handle,
        }
        impl Drop for HandleGuard<'_> {
            fn drop(&mut self) {
                if !self.raw.is_null() {
                    unsafe { (self.api.terminate_destroy)(self.raw) };
                }
            }
        }
        let mut guard = HandleGuard { api: &api, raw };

        for (k, v) in base_gpu_next_init_options() {
            let ck = to_cstring(k)?;
            let cv = to_cstring(v)?;
            let rc = unsafe { (api.set_option_string)(guard.raw, ck.as_ptr(), cv.as_ptr()) };
            if rc < 0 {
                tracing::debug!("mpv base option {k}={v} skipped ({rc})");
            }
        }

        #[cfg(target_os = "macos")]
        let mut use_libmpv_vo = true;

        if let Some(conf_path) = engine_conf_path {
            for (k, v) in load_geek_engine_conf(conf_path) {
                #[cfg(target_os = "macos")]
                if k.eq_ignore_ascii_case("vo") {
                    use_libmpv_vo = v.eq_ignore_ascii_case("libmpv");
                }
                if let (Ok(ck), Ok(cv)) = (to_cstring(&k), to_cstring(&v)) {
                    unsafe {
                        let _ = (api.set_option_string)(guard.raw, ck.as_ptr(), cv.as_ptr());
                    }
                }
            }
        }

        #[cfg(not(target_os = "macos"))]
        if let Some(mut wid) = raw_wid {
            let ck = to_cstring("wid")?;
            let rc = unsafe {
                (api.set_option)(
                    guard.raw,
                    ck.as_ptr(),
                    MPV_FORMAT_INT64,
                    (&mut wid as *mut i64).cast::<c_void>(),
                )
            };
            api.check_err(rc, "set_option(wid)")?;
        }

        // Use "warn" level to avoid flooding the mpv event queue with hundreds of verbose log events per second.
        if let Ok(lvl) = to_cstring("warn") {
            unsafe {
                let _ = (api.request_log_messages)(guard.raw, lvl.as_ptr());
            }
        }

        let rc = unsafe { (api.initialize)(guard.raw) };
        api.check_err(rc, "mpv_initialize")?;

        #[cfg(target_os = "macos")]
        let macos_gl = if use_libmpv_vo && raw_wid.is_some() {
            Some(unsafe { MacosGlRenderHost::create(&api, guard.raw, raw_wid)? })
        } else {
            None
        };

        let owned_raw = guard.raw;
        guard.raw = ptr::null_mut();
        drop(guard);

        Ok(Self {
            api,
            #[cfg(target_os = "macos")]
            macos_gl: Mutex::new(macos_gl),
            #[cfg(target_os = "macos")]
            use_libmpv_vo,
            handle: Mutex::new(RawHandlePtr(owned_raw)),
        })
    }

    fn run_cmd(&self, args: &[&str]) -> Result<()> {
        let c_strings: Vec<CString> = args
            .iter()
            .map(|s| to_cstring(s))
            .collect::<Result<Vec<_>>>()?;
        let mut ptrs: Vec<*const c_char> = c_strings.iter().map(|c| c.as_ptr()).collect();
        ptrs.push(ptr::null());
        let guard = self.handle.lock();
        let rc = unsafe { (self.api.command)(guard.0, ptrs.as_mut_ptr()) };
        self.api
            .check_err(rc, args.first().copied().unwrap_or("cmd"))
    }
}

impl Drop for MpvPlaybackEngine {
    fn drop(&mut self) {
        // Per libmpv/render.h, mpv_render_context_free() MUST finish before mpv_terminate_destroy().
        #[cfg(target_os = "macos")]
        {
            self.macos_gl.lock().take();
        }
        let guard = self.handle.lock();
        if !guard.0.is_null() {
            unsafe { (self.api.terminate_destroy)(guard.0) };
        }
    }
}

impl PlaybackEngine for MpvPlaybackEngine {
    fn backend_name(&self) -> &'static str {
        #[cfg(target_os = "macos")]
        {
            "libmpv (OpenGL CAOpenGLLayer / VideoToolbox)"
        }
        #[cfg(not(target_os = "macos"))]
        {
            "libmpv (vo=gpu-next / libplacebo)"
        }
    }

    fn is_live_mpv(&self) -> bool {
        true
    }

    fn attach_window_handle(&self, raw_wid: i64) -> Result<()> {
        #[cfg(target_os = "macos")]
        {
            if !self.use_libmpv_vo {
                return Ok(());
            }
            let mut gl_slot = self.macos_gl.lock();
            if let Some(gl) = gl_slot.as_ref() {
                gl.attach_view(raw_wid);
                return Ok(());
            }
            let handle_guard = self.handle.lock();
            if !handle_guard.0.is_null() {
                let gl = unsafe {
                    MacosGlRenderHost::create(&self.api, handle_guard.0, Some(raw_wid))?
                };
                *gl_slot = Some(gl);
            }
            Ok(())
        }
        #[cfg(not(target_os = "macos"))]
        {
            let mut wid = raw_wid;
            let ck = to_cstring("wid")?;
            let guard = self.handle.lock();
            let rc = unsafe {
                (self.api.set_property)(
                    guard.0,
                    ck.as_ptr(),
                    MPV_FORMAT_INT64,
                    (&mut wid as *mut i64).cast::<c_void>(),
                )
            };
            self.api.check_err(rc, "set_property(wid)")
        }
    }

    fn load_media(&self, path: &Path, start_sec: f64) -> Result<()> {
        // Mount sibling `Fonts/` directory in-memory for this session without polluting OS fonts
        let fonts_dir = find_sandbox_fonts_dir(path)
            .map(|p| p.to_string_lossy().into_owned())
            .unwrap_or_default();
        let _ = self.set_property_str("sub-fonts-dir", &fonts_dir);

        let target = resolve_media_open_target(path);
        let _ = self.set_property_str("http-header-fields", "");
        if start_sec.is_finite() && start_sec > 0.5 {
            let _ = self.set_property_str("start", &format!("+{start_sec:.2}"));
        } else {
            let _ = self.set_property_str("start", "none");
        }
        self.run_cmd(&["loadfile", &target, "replace"])?;
        self.set_paused(false)
    }

    fn load_remote_uri(
        &self,
        uri: &str,
        start_sec: f64,
        options: &RemoteStreamOptions,
    ) -> Result<()> {
        let _ = self.set_property_str("sub-fonts-dir", "");
        let _ = self.set_property_str("cache", "yes");
        let _ = self.set_property_str(
            "demuxer-max-bytes",
            &options.demuxer_max_bytes.to_string(),
        );
        let _ = self.set_property_str(
            "demuxer-max-back-bytes",
            &options.demuxer_max_back_bytes.to_string(),
        );
        let _ = self.set_property_str("cache-secs", &options.cache_secs.to_string());

        let sanitized_headers: Vec<String> = options
            .headers
            .iter()
            .filter_map(|(k, v)| {
                if k.is_empty()
                    || k.bytes().any(|b| b <= 0x1F || b == 0x7F || b == b':')
                    || v.bytes().any(|b| b == b'\r' || b == b'\n' || b == 0)
                {
                    return None;
                }
                let entry = format!("{k}: {v}");
                // Use mpv `%len%` quoting so commas inside header values never split the list
                Some(format!("%{}%{entry}", entry.len()))
            })
            .collect();
        if sanitized_headers.is_empty() {
            let _ = self.set_property_str("http-header-fields", "");
        } else {
            let _ = self.set_property_str("http-header-fields", &sanitized_headers.join(","));
        }

        if start_sec.is_finite() && start_sec > 0.5 {
            let _ = self.set_property_str("start", &format!("+{start_sec:.2}"));
        } else {
            let _ = self.set_property_str("start", "none");
        }
        self.run_cmd(&["loadfile", uri, "replace"])?;
        self.set_paused(false)
    }

    fn set_paused(&self, paused: bool) -> Result<()> {
        let ck = to_cstring("pause")?;
        let mut flag: c_int = i32::from(paused);
        let guard = self.handle.lock();
        let rc = unsafe {
            (self.api.set_property)(
                guard.0,
                ck.as_ptr(),
                MPV_FORMAT_FLAG,
                (&mut flag as *mut c_int).cast::<c_void>(),
            )
        };
        self.api.check_err(rc, "set_property(pause)")
    }

    fn stop(&self) -> Result<()> {
        self.run_cmd(&["stop"])
    }

    fn seek_absolute(&self, sec: f64) -> Result<()> {
        if !sec.is_finite() {
            return Ok(());
        }
        let clamped = sec.max(0.0);
        self.run_cmd(&["seek", &format!("{clamped:.3}"), "absolute+exact"])
    }

    fn seek_relative(&self, delta_sec: f64) -> Result<()> {
        if !delta_sec.is_finite() {
            return Ok(());
        }
        self.run_cmd(&["seek", &format!("{delta_sec:.3}"), "relative"])
    }

    fn frame_step(&self, forward: bool) -> Result<()> {
        self.run_cmd(&[if forward {
            "frame-step"
        } else {
            "frame-back-step"
        }])
    }

    fn set_volume(&self, volume_percent: u16) -> Result<()> {
        let ck = to_cstring("volume")?;
        let mut val: c_double = f64::from(volume_percent.min(500));
        let guard = self.handle.lock();
        let rc = unsafe {
            (self.api.set_property)(
                guard.0,
                ck.as_ptr(),
                MPV_FORMAT_DOUBLE,
                (&mut val as *mut c_double).cast::<c_void>(),
            )
        };
        self.api.check_err(rc, "set_property(volume)")
    }

    fn set_muted(&self, muted: bool) -> Result<()> {
        let ck = to_cstring("mute")?;
        let mut flag: c_int = i32::from(muted);
        let guard = self.handle.lock();
        let rc = unsafe {
            (self.api.set_property)(
                guard.0,
                ck.as_ptr(),
                MPV_FORMAT_FLAG,
                (&mut flag as *mut c_int).cast::<c_void>(),
            )
        };
        self.api.check_err(rc, "set_property(mute)")
    }

    fn set_speed(&self, speed: f64) -> Result<()> {
        let ck = to_cstring("speed")?;
        let mut val: c_double = if speed.is_finite() {
            speed.clamp(0.25, 4.0)
        } else {
            1.0
        };
        let guard = self.handle.lock();
        let rc = unsafe {
            (self.api.set_property)(
                guard.0,
                ck.as_ptr(),
                MPV_FORMAT_DOUBLE,
                (&mut val as *mut c_double).cast::<c_void>(),
            )
        };
        self.api.check_err(rc, "set_property(speed)")
    }

    fn select_audio_track(&self, track_id: i64) -> Result<()> {
        self.set_property_str("aid", &track_id.to_string())
    }

    fn add_external_audio(&self, path: &Path) -> Result<()> {
        let p = path.to_string_lossy();
        self.run_cmd(&["audio-add", &p, "select"])
    }

    fn select_subtitles(&self, primary: Option<i64>, secondary: Option<i64>) -> Result<()> {
        let sid = primary
            .map(|id| id.to_string())
            .unwrap_or_else(|| "no".into());
        let sec = secondary
            .map(|id| id.to_string())
            .unwrap_or_else(|| "no".into());
        self.set_property_str("sid", &sid)?;
        self.set_property_str("secondary-sid", &sec)
    }

    fn add_external_subtitle(&self, path: &Path) -> Result<()> {
        let p = path.to_string_lossy();
        self.run_cmd(&["sub-add", &p, "select"])
    }

    fn apply_policy(&self, plan: &EnginePolicyPlan) -> Result<()> {
        for (k, v) in &plan.mpv_properties {
            if let Err(err) = self.set_property_str(k, v) {
                tracing::warn!("mpv apply_policy skipped {k}={v}: {err}");
            }
        }
        Ok(())
    }

    fn set_property_str(&self, name: &str, value: &str) -> Result<()> {
        let ck = to_cstring(name)?;
        let cv = to_cstring(value)?;
        let guard = self.handle.lock();
        let rc = unsafe { (self.api.set_property_string)(guard.0, ck.as_ptr(), cv.as_ptr()) };
        self.api
            .check_err(rc, name)
            .with_context(|| format!("failed setting {name}={value}"))
    }

    fn take_screenshot(&self, output_path: &Path, include_subtitles: bool) -> Result<()> {
        let mode = if include_subtitles {
            "subtitles"
        } else {
            "video"
        };
        let p = output_path.to_string_lossy();
        self.run_cmd(&["screenshot-to-file", &p, mode])
    }

    fn poll_telemetry(&self) -> EngineTelemetry {
        let guard = self.handle.lock();
        unsafe { drain_events_and_read_telemetry(&self.api, guard.0) }
    }
}

/// Construct live `MpvPlaybackEngine` if `libmpv-2` is present, otherwise smoothly return `MockPlaybackEngine`.
pub fn create_best_engine(
    raw_wid: Option<i64>,
    engine_conf_path: Option<&Path>,
) -> Arc<dyn PlaybackEngine> {
    match MpvPlaybackEngine::try_new(raw_wid, engine_conf_path) {
        Ok(engine) => {
            tracing::info!("Initialized live {} engine", engine.backend_name());
            Arc::new(engine)
        }
        Err(err) => {
            tracing::warn!("libmpv-2 not available ({err:#}); running with MockPlaybackEngine");
            #[cfg(target_os = "macos")]
            eprintln!("[CandyPlayer] libmpv initialization failed: {err:#}");
            let mock = MockPlaybackEngine::new();
            if let Some(wid) = raw_wid {
                let _ = mock.attach_window_handle(wid);
            }
            Arc::new(mock)
        }
    }
}
