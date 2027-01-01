//! Thread-safe `MpvPlaybackEngine` lifecycle, `--wid` attachment, diffed policy updates, and `MockPlaybackEngine` fallback.

use crate::backend::{EngineTelemetry, MockPlaybackEngine, PlaybackEngine, RemoteStreamOptions};
use crate::bluray::resolve_media_open_target;
use crate::mpv::event_pump::{TelemetryCache, drain_events_and_read_telemetry};
use crate::mpv::ffi::{
    MPV_FORMAT_DOUBLE, MPV_FORMAT_FLAG, MPV_FORMAT_INT64, MpvApi, mpv_handle, to_cstring,
};
#[cfg(target_os = "macos")]
use crate::mpv::macos_gl::MacosGlRenderHost;
use crate::mpv::opengl_render::{GlProcAddressLoader, MpvOpenGlContext, RenderWakeCallback};
use crate::mpv::render::{
    base_gpu_next_init_options, base_opengl_libmpv_init_options, load_geek_engine_conf,
};
use crate::smart_policy::EnginePolicyPlan;
use anyhow::{Context, Result};
use candy_core::subtitle::font_stack::find_sandbox_fonts_dir;
use parking_lot::Mutex;
use std::collections::HashMap;
use std::ffi::{CStr, CString, c_char, c_double, c_int, c_void};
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
    opengl_ctx: Mutex<Option<MpvOpenGlContext>>,
    use_external_opengl_vo: bool,
    handle: Mutex<RawHandlePtr>,
    telemetry_cache: Mutex<TelemetryCache>,
    applied_policy: Mutex<HashMap<String, String>>,
}

impl MpvPlaybackEngine {
    pub fn try_new(raw_wid: Option<i64>, engine_conf_path: Option<&Path>) -> Result<Self> {
        let api = MpvApi::load()?;
        let raw = unsafe { (api.create)() };
        if raw.is_null() {
            anyhow::bail!("mpv_create returned null");
        }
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

        #[cfg(target_os = "macos")]
        let need_wid_option = !use_libmpv_vo;
        #[cfg(not(target_os = "macos"))]
        let need_wid_option = true;

        if need_wid_option && let Some(mut wid) = raw_wid {
            let rc = unsafe {
                (api.set_option)(
                    guard.raw,
                    c"wid".as_ptr(),
                    MPV_FORMAT_INT64,
                    (&mut wid as *mut i64).cast::<c_void>(),
                )
            };
            api.check_err(rc, "set_option(wid)")?;
        }

        unsafe {
            let _ = (api.request_log_messages)(guard.raw, c"warn".as_ptr());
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
            opengl_ctx: Mutex::new(None),
            use_external_opengl_vo: false,
            handle: Mutex::new(RawHandlePtr(owned_raw)),
            telemetry_cache: Mutex::new(TelemetryCache::default()),
            applied_policy: Mutex::new(HashMap::new()),
        })
    }

    /// Initialize `libmpv` in cross-platform `vo=libmpv` mode for external OpenGL compositing
    /// (used by the single-window Win7-compatible `eframe`/`glow` shell).
    pub fn try_new_libmpv_opengl(engine_conf_path: Option<&Path>) -> Result<Self> {
        let api = MpvApi::load()?;
        let raw = unsafe { (api.create)() };
        if raw.is_null() {
            anyhow::bail!("mpv_create returned null");
        }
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

        for (k, v) in base_opengl_libmpv_init_options() {
            let ck = to_cstring(k)?;
            let cv = to_cstring(v)?;
            let rc = unsafe { (api.set_option_string)(guard.raw, ck.as_ptr(), cv.as_ptr()) };
            if rc < 0 {
                tracing::debug!("mpv opengl option {k}={v} skipped ({rc})");
            }
        }

        if let Some(conf_path) = engine_conf_path {
            for (k, v) in load_geek_engine_conf(conf_path) {
                if k.eq_ignore_ascii_case("vo") {
                    continue;
                }
                if let (Ok(ck), Ok(cv)) = (to_cstring(&k), to_cstring(&v)) {
                    unsafe {
                        let _ = (api.set_option_string)(guard.raw, ck.as_ptr(), cv.as_ptr());
                    }
                }
            }
        }

        unsafe {
            let _ = (api.request_log_messages)(guard.raw, c"warn".as_ptr());
        }

        let rc = unsafe { (api.initialize)(guard.raw) };
        api.check_err(rc, "mpv_initialize(vo=libmpv)")?;

        let owned_raw = guard.raw;
        guard.raw = ptr::null_mut();
        drop(guard);

        Ok(Self {
            api,
            #[cfg(target_os = "macos")]
            macos_gl: Mutex::new(None),
            #[cfg(target_os = "macos")]
            use_libmpv_vo: true,
            opengl_ctx: Mutex::new(None),
            use_external_opengl_vo: true,
            handle: Mutex::new(RawHandlePtr(owned_raw)),
            telemetry_cache: Mutex::new(TelemetryCache::default()),
            applied_policy: Mutex::new(HashMap::new()),
        })
    }

    /// Attach a `libmpv` OpenGL render context to the currently active OpenGL context.
    ///
    /// # Safety
    /// The caller's OpenGL context MUST be current on the calling thread.
    pub unsafe fn attach_opengl_render_context(
        &self,
        get_proc_address: GlProcAddressLoader,
        on_update: RenderWakeCallback,
    ) -> Result<()> {
        let mut slot = self.opengl_ctx.lock();
        // Drop any previous render context first while the GL context is current.
        slot.take();
        let handle_guard = self.handle.lock();
        if handle_guard.0.is_null() {
            anyhow::bail!("mpv handle already destroyed");
        }
        let gl_ctx = unsafe {
            MpvOpenGlContext::create(&self.api, handle_guard.0, get_proc_address, on_update)?
        };
        *slot = Some(gl_ctx);
        Ok(())
    }

    pub fn has_opengl_render_context(&self) -> bool {
        self.opengl_ctx.lock().is_some()
    }

    pub fn has_pending_opengl_frame(&self) -> bool {
        self.opengl_ctx
            .lock()
            .as_ref()
            .is_some_and(MpvOpenGlContext::has_pending_frame)
    }

    /// Render the latest video frame into the currently bound OpenGL framebuffer (`fbo`, `width x height`).
    pub fn render_opengl_frame(
        &self,
        fbo: i32,
        width: i32,
        height: i32,
        flip_y: bool,
    ) -> Result<bool> {
        let slot = self.opengl_ctx.lock();
        let Some(gl_ctx) = slot.as_ref() else {
            return Ok(false);
        };
        gl_ctx.render(fbo, width, height, flip_y)
    }

    /// Explicitly tear down `mpv_render_context` while the host OpenGL context is still current
    /// (e.g., inside `eframe::App::on_exit`).
    pub fn destroy_opengl_render_context(&self) {
        self.opengl_ctx.lock().take();
    }

    fn set_prop_typed<T>(&self, name: &CStr, fmt: c_int, mut val: T, op: &str) -> Result<()> {
        let guard = self.handle.lock();
        let rc = unsafe {
            (self.api.set_property)(
                guard.0,
                name.as_ptr(),
                fmt,
                (&mut val as *mut T).cast::<c_void>(),
            )
        };
        self.api.check_err(rc, op)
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
        self.opengl_ctx.lock().take();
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
        if self.use_external_opengl_vo {
            return "libmpv (vo=libmpv / OpenGL single-window)";
        }
        #[cfg(target_os = "macos")]
        {
            if self.use_libmpv_vo {
                "libmpv (OpenGL CAOpenGLLayer / VideoToolbox)"
            } else {
                "libmpv (custom vo override)"
            }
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
        if self.use_external_opengl_vo {
            return Ok(());
        }
        #[cfg(target_os = "macos")]
        if self.use_libmpv_vo {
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
            return Ok(());
        }
        self.set_prop_typed(c"wid", MPV_FORMAT_INT64, raw_wid, "set_property(wid)")
    }

    fn load_media(&self, path: &Path, start_sec: f64) -> Result<()> {
        let fonts_dir = find_sandbox_fonts_dir(path)
            .map(|p| p.to_string_lossy().into_owned())
            .unwrap_or_default();
        if let Err(e) = self.set_property_str("sub-fonts-dir", &fonts_dir) {
            tracing::debug!("sub-fonts-dir skipped: {e}");
        }

        let target = resolve_media_open_target(path);
        let _ = self.set_property_str("http-header-fields", "");
        let start_val = if start_sec.is_finite() && start_sec > 0.5 {
            format!("+{start_sec:.2}")
        } else {
            "none".into()
        };
        if let Err(e) = self.set_property_str("start", &start_val) {
            tracing::debug!("start property skipped: {e}");
        }
        self.telemetry_cache.lock().invalidate();
        self.run_cmd(&["loadfile", &target, "replace"])?;
        self.set_paused(false)
    }

    fn load_remote_uri(
        &self,
        uri: &str,
        start_sec: f64,
        options: &RemoteStreamOptions,
    ) -> Result<()> {
        for (k, v) in [
            ("sub-fonts-dir", String::new()),
            ("cache", "yes".into()),
            ("demuxer-max-bytes", options.demuxer_max_bytes.to_string()),
            (
                "demuxer-max-back-bytes",
                options.demuxer_max_back_bytes.to_string(),
            ),
            ("cache-secs", options.cache_secs.to_string()),
        ] {
            if let Err(e) = self.set_property_str(k, &v) {
                tracing::debug!("remote option {k} skipped: {e}");
            }
        }

        let sanitized_headers: Vec<String> = options
            .headers
            .iter()
            .filter_map(|(k, v)| {
                if k.is_empty()
                    || k.bytes().any(|b| b <= 0x20 || b == 0x7F || b == b':')
                    || v.bytes().any(|b| b == b'\r' || b == b'\n' || b == 0)
                {
                    return None;
                }
                let entry = format!("{k}: {v}");
                Some(format!("%{}%{entry}", entry.len()))
            })
            .collect();
        let hdr_val = sanitized_headers.join(",");
        if let Err(e) = self.set_property_str("http-header-fields", &hdr_val) {
            tracing::debug!("http-header-fields skipped: {e}");
        }

        let start_val = if start_sec.is_finite() && start_sec > 0.5 {
            format!("+{start_sec:.2}")
        } else {
            "none".into()
        };
        let _ = self.set_property_str("start", &start_val);
        self.telemetry_cache.lock().invalidate();
        self.run_cmd(&["loadfile", uri, "replace"])?;
        self.set_paused(false)
    }

    fn set_paused(&self, paused: bool) -> Result<()> {
        self.set_prop_typed(
            c"pause",
            MPV_FORMAT_FLAG,
            c_int::from(paused),
            "set_property(pause)",
        )
    }

    fn stop(&self) -> Result<()> {
        self.telemetry_cache.lock().invalidate();
        self.run_cmd(&["stop"])
    }

    fn seek_absolute(&self, sec: f64) -> Result<()> {
        if !sec.is_finite() {
            return Ok(());
        }
        self.run_cmd(&["seek", &format!("{:.3}", sec.max(0.0)), "absolute+exact"])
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
        let val: c_double = f64::from(volume_percent.min(500));
        self.set_prop_typed(c"volume", MPV_FORMAT_DOUBLE, val, "set_property(volume)")
    }

    fn set_muted(&self, muted: bool) -> Result<()> {
        self.set_prop_typed(
            c"mute",
            MPV_FORMAT_FLAG,
            c_int::from(muted),
            "set_property(mute)",
        )
    }

    fn set_speed(&self, speed: f64) -> Result<()> {
        let val: c_double = if speed.is_finite() {
            speed.clamp(0.25, 4.0)
        } else {
            1.0
        };
        self.set_prop_typed(c"speed", MPV_FORMAT_DOUBLE, val, "set_property(speed)")
    }

    fn select_audio_track(&self, track_id: i64) -> Result<()> {
        self.telemetry_cache.lock().invalidate();
        self.set_property_str("aid", &track_id.to_string())
    }

    fn add_external_audio(&self, path: &Path) -> Result<()> {
        self.telemetry_cache.lock().invalidate();
        let p = path.to_string_lossy();
        self.run_cmd(&["audio-add", &p, "select"])
    }

    fn select_subtitles(&self, primary: Option<i64>, secondary: Option<i64>) -> Result<()> {
        self.telemetry_cache.lock().invalidate();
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
        self.telemetry_cache.lock().invalidate();
        let p = path.to_string_lossy();
        self.run_cmd(&["sub-add", &p, "select"])
    }

    /// Diffed policy application: sends only changed properties to prevent redundant VO/AO reinit & glitches.
    fn apply_policy(&self, plan: &EnginePolicyPlan) -> Result<()> {
        let mut applied = self.applied_policy.lock();
        for (k, v) in &plan.mpv_properties {
            if applied.get(k).is_some_and(|prev| prev == v) {
                continue;
            }
            match self.set_property_str(k, v) {
                Ok(()) => {
                    applied.insert(k.clone(), v.clone());
                }
                Err(err) => {
                    tracing::warn!("mpv apply_policy skipped {k}={v}: {err}");
                }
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
        let mut cache = self.telemetry_cache.lock();
        unsafe { drain_events_and_read_telemetry(&self.api, guard.0, &mut cache) }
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
