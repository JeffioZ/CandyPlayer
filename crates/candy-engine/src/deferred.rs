//! Non-blocking background `libmpv-2` warmup proxy for `<80ms` cold window startup.
//!
//! Loading a ~120 MB `libmpv-2.dll` and initializing `vo=gpu-next` D3D11 contexts synchronously on the UI thread
//! delays first-frame window presentation by 1–2 seconds. `DeferredPlaybackEngine` lets the UI paint Frame 1
//! immediately while initializing `libmpv` on a background thread and replaying any early CLI/drag-drop commands.

use crate::backend::{EngineTelemetry, PlaybackEngine, RemoteStreamOptions};
use crate::mpv::client::create_best_engine;
use crate::smart_policy::EnginePolicyPlan;
use anyhow::Result;
use parking_lot::{Condvar, Mutex};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

#[derive(Default)]
struct PendingCommands {
    wid: Option<i64>,
    policy: Option<EnginePolicyPlan>,
    volume: Option<u16>,
    muted: Option<bool>,
    speed: Option<f64>,
    media: Option<(PathBuf, f64)>,
    remote_media: Option<(String, f64, RemoteStreamOptions)>,
    paused: Option<bool>,
    ext_subs: Vec<PathBuf>,
    ext_audios: Vec<PathBuf>,
    props: Vec<(String, String)>,
}

impl PendingCommands {
    fn replay_into(&self, engine: &dyn PlaybackEngine) {
        if let Some(wid) = self.wid {
            let _ = engine.attach_window_handle(wid);
        }
        if let Some(plan) = &self.policy {
            let _ = engine.apply_policy(plan);
        }
        for (k, v) in &self.props {
            let _ = engine.set_property_str(k, v);
        }
        if let Some(vol) = self.volume {
            let _ = engine.set_volume(vol);
        }
        if let Some(m) = self.muted {
            let _ = engine.set_muted(m);
        }
        if let Some(spd) = self.speed {
            let _ = engine.set_speed(spd);
        }
        if let Some((path, start_sec)) = &self.media {
            let _ = engine.load_media(path, *start_sec);
        } else if let Some((uri, start_sec, opts)) = &self.remote_media {
            let _ = engine.load_remote_uri(uri, *start_sec, opts);
        }
        for sub in &self.ext_subs {
            let _ = engine.add_external_subtitle(sub);
        }
        for aud in &self.ext_audios {
            let _ = engine.add_external_audio(aud);
        }
        if let Some(paused) = self.paused {
            let _ = engine.set_paused(paused);
        }
    }
}

enum EngineSlot {
    WarmingUp(Box<PendingCommands>),
    Ready(Arc<dyn PlaybackEngine>),
}

pub struct DeferredPlaybackEngine {
    slot: Mutex<EngineSlot>,
    eager_wake: Condvar,
}

impl DeferredPlaybackEngine {
    pub fn spawn(raw_wid: Option<i64>, engine_conf_path: Option<PathBuf>) -> Arc<Self> {
        let proxy = Arc::new(Self {
            slot: Mutex::new(EngineSlot::WarmingUp(Box::default())),
            eager_wake: Condvar::new(),
        });
        let weak_proxy = Arc::downgrade(&proxy);
        let spawn_res = std::thread::Builder::new()
            .name("candy-mpv-warmup".into())
            .spawn(move || {
                // Yield 260ms so GPUI presents Frame 1 without contending on Windows's process-wide
                // PE Loader Lock (`LdrpLoaderLock`) during the 120 MB `libmpv-2.dll` load—unless
                // media was already requested via CLI / file association!
                if let Some(strong) = weak_proxy.upgrade() {
                    let mut guard = strong.slot.lock();
                    if matches!(&*guard, EngineSlot::WarmingUp(p) if p.media.is_none() && p.remote_media.is_none()) {
                        let _ = strong
                            .eager_wake
                            .wait_for(&mut guard, Duration::from_millis(260));
                    }
                }
                let live = create_best_engine(raw_wid, engine_conf_path.as_deref());
                if let Some(strong) = weak_proxy.upgrade() {
                    let pending = {
                        let mut guard = strong.slot.lock();
                        let prev = std::mem::replace(&mut *guard, EngineSlot::Ready(Arc::clone(&live)));
                        match prev {
                            EngineSlot::WarmingUp(p) => Some(p),
                            EngineSlot::Ready(_) => None,
                        }
                    };
                    if let Some(p) = pending {
                        p.replay_into(live.as_ref());
                    }
                }
            });
        if spawn_res.is_err() {
            let fallback: Arc<dyn PlaybackEngine> =
                Arc::new(crate::backend::MockPlaybackEngine::new());
            *proxy.slot.lock() = EngineSlot::Ready(fallback);
        }
        proxy
    }

    fn ready_engine(&self) -> Option<Arc<dyn PlaybackEngine>> {
        match &*self.slot.lock() {
            EngineSlot::Ready(e) => Some(Arc::clone(e)),
            EngineSlot::WarmingUp(_) => None,
        }
    }

    /// Atomically either return the ready engine (outside lock) or enqueue a mutation into `WarmingUp`.
    /// Eliminates TOCTOU command drops between `ready_engine()` and `slot.lock()`.
    fn dispatch_or_queue<F, Q>(&self, run_ready: F, queue: Q) -> Result<()>
    where
        F: FnOnce(&dyn PlaybackEngine) -> Result<()>,
        Q: FnOnce(&mut PendingCommands),
    {
        let ready = {
            let mut guard = self.slot.lock();
            match &mut *guard {
                EngineSlot::Ready(e) => Some(Arc::clone(e)),
                EngineSlot::WarmingUp(p) => {
                    queue(p);
                    None
                }
            }
        };
        if let Some(engine) = ready {
            run_ready(engine.as_ref())
        } else {
            Ok(())
        }
    }
}

impl PlaybackEngine for DeferredPlaybackEngine {
    fn backend_name(&self) -> &'static str {
        self.ready_engine()
            .map_or("libmpv (vo=gpu-next · 正在后台预热)", |e| e.backend_name())
    }

    fn is_live_mpv(&self) -> bool {
        self.ready_engine().is_some_and(|e| e.is_live_mpv())
    }

    fn attach_window_handle(&self, raw_wid: i64) -> Result<()> {
        self.dispatch_or_queue(
            |e| e.attach_window_handle(raw_wid),
            |p| p.wid = Some(raw_wid),
        )
    }

    fn load_media(&self, path: &Path, start_sec: f64) -> Result<()> {
        self.dispatch_or_queue(
            |e| e.load_media(path, start_sec),
            |p| {
                p.media = Some((path.to_path_buf(), start_sec));
                p.remote_media = None;
                p.ext_subs.clear();
                p.ext_audios.clear();
                p.paused = Some(false);
                self.eager_wake.notify_all();
            },
        )
    }

    fn load_remote_uri(
        &self,
        uri: &str,
        start_sec: f64,
        options: &RemoteStreamOptions,
    ) -> Result<()> {
        let uri_owned = uri.to_string();
        let opts_owned = options.clone();
        self.dispatch_or_queue(
            |e| e.load_remote_uri(uri, start_sec, options),
            |p| {
                p.media = None;
                p.remote_media = Some((uri_owned, start_sec, opts_owned));
                p.ext_subs.clear();
                p.ext_audios.clear();
                p.paused = Some(false);
                self.eager_wake.notify_all();
            },
        )
    }

    fn set_paused(&self, paused: bool) -> Result<()> {
        self.dispatch_or_queue(
            |e| e.set_paused(paused),
            |p| p.paused = Some(paused),
        )
    }

    fn stop(&self) -> Result<()> {
        self.dispatch_or_queue(
            |e| e.stop(),
            |p| {
                p.media = None;
                p.remote_media = None;
                p.ext_subs.clear();
                p.ext_audios.clear();
                p.paused = Some(true);
            },
        )
    }

    fn seek_absolute(&self, sec: f64) -> Result<()> {
        self.dispatch_or_queue(
            |e| e.seek_absolute(sec),
            |p| {
                if let Some((_, start)) = &mut p.media {
                    *start = sec.max(0.0);
                }
                if let Some((_, start, _)) = &mut p.remote_media {
                    *start = sec.max(0.0);
                }
            },
        )
    }

    fn seek_relative(&self, delta_sec: f64) -> Result<()> {
        self.dispatch_or_queue(|e| e.seek_relative(delta_sec), |_| {})
    }

    fn frame_step(&self, forward: bool) -> Result<()> {
        self.dispatch_or_queue(|e| e.frame_step(forward), |_| {})
    }

    fn set_volume(&self, volume_percent: u16) -> Result<()> {
        self.dispatch_or_queue(
            |e| e.set_volume(volume_percent),
            |p| p.volume = Some(volume_percent),
        )
    }

    fn set_muted(&self, muted: bool) -> Result<()> {
        self.dispatch_or_queue(
            |e| e.set_muted(muted),
            |p| p.muted = Some(muted),
        )
    }

    fn set_speed(&self, speed: f64) -> Result<()> {
        self.dispatch_or_queue(
            |e| e.set_speed(speed),
            |p| p.speed = Some(speed),
        )
    }

    fn select_audio_track(&self, track_id: i64) -> Result<()> {
        self.dispatch_or_queue(|e| e.select_audio_track(track_id), |_| {})
    }

    fn add_external_audio(&self, path: &Path) -> Result<()> {
        self.dispatch_or_queue(
            |e| e.add_external_audio(path),
            |p| p.ext_audios.push(path.to_path_buf()),
        )
    }

    fn select_subtitles(&self, primary: Option<i64>, secondary: Option<i64>) -> Result<()> {
        self.dispatch_or_queue(|e| e.select_subtitles(primary, secondary), |_| {})
    }

    fn add_external_subtitle(&self, path: &Path) -> Result<()> {
        self.dispatch_or_queue(
            |e| e.add_external_subtitle(path),
            |p| p.ext_subs.push(path.to_path_buf()),
        )
    }

    fn apply_policy(&self, plan: &EnginePolicyPlan) -> Result<()> {
        self.dispatch_or_queue(
            |e| e.apply_policy(plan),
            |p| p.policy = Some(plan.clone()),
        )
    }

    fn set_property_str(&self, name: &str, value: &str) -> Result<()> {
        self.dispatch_or_queue(
            |e| e.set_property_str(name, value),
            |p| p.props.push((name.to_string(), value.to_string())),
        )
    }

    fn take_screenshot(&self, output_path: &Path, include_subtitles: bool) -> Result<()> {
        if let Some(e) = self.ready_engine() {
            return e.take_screenshot(output_path, include_subtitles);
        }
        anyhow::bail!("playback engine is still warming up")
    }

    fn poll_telemetry(&self) -> EngineTelemetry {
        self.ready_engine()
            .map_or_else(EngineTelemetry::default, |e| e.poll_telemetry())
    }
}
