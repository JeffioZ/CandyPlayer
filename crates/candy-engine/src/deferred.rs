//! Non-blocking background `libmpv-2` warmup proxy for `<80ms` cold window startup.
//!
//! Uses a strict ordered command queue drained completely BEFORE transitioning to `Ready`,
//! eliminating command-reordering races and ensuring no warmup commands are silently dropped.

use crate::backend::{EngineTelemetry, PlaybackEngine, RemoteStreamOptions};
use crate::mpv::client::create_best_engine;
use crate::smart_policy::EnginePolicyPlan;
use anyhow::Result;
use parking_lot::{Condvar, Mutex};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

enum QueuedCmd {
    AttachWid(i64),
    LoadMedia(PathBuf, f64),
    LoadRemote(String, f64, RemoteStreamOptions),
    SetPaused(bool),
    Stop,
    SeekAbs(f64),
    SeekRel(f64),
    FrameStep(bool),
    SetVolume(u16),
    SetMuted(bool),
    SetSpeed(f64),
    SelectAudio(i64),
    AddExternalAudio(PathBuf),
    SelectSubtitles(Option<i64>, Option<i64>),
    AddExternalSubtitle(PathBuf),
    ApplyPolicy(Box<EnginePolicyPlan>),
    SetPropertyStr(String, String),
}

impl QueuedCmd {
    fn replay(self, engine: &dyn PlaybackEngine) {
        let res = match self {
            Self::AttachWid(w) => engine.attach_window_handle(w),
            Self::LoadMedia(p, s) => engine.load_media(&p, s),
            Self::LoadRemote(u, s, o) => engine.load_remote_uri(&u, s, &o),
            Self::SetPaused(p) => engine.set_paused(p),
            Self::Stop => engine.stop(),
            Self::SeekAbs(s) => engine.seek_absolute(s),
            Self::SeekRel(d) => engine.seek_relative(d),
            Self::FrameStep(f) => engine.frame_step(f),
            Self::SetVolume(v) => engine.set_volume(v),
            Self::SetMuted(m) => engine.set_muted(m),
            Self::SetSpeed(s) => engine.set_speed(s),
            Self::SelectAudio(id) => engine.select_audio_track(id),
            Self::AddExternalAudio(p) => engine.add_external_audio(&p),
            Self::SelectSubtitles(p, s) => engine.select_subtitles(p, s),
            Self::AddExternalSubtitle(p) => engine.add_external_subtitle(&p),
            Self::ApplyPolicy(plan) => engine.apply_policy(&plan),
            Self::SetPropertyStr(k, v) => engine.set_property_str(&k, &v),
        };
        if let Err(err) = res {
            tracing::warn!("DeferredPlaybackEngine replay command failed: {err}");
        }
    }
}

enum EngineSlot {
    WarmingUp {
        queue: Vec<QueuedCmd>,
        has_media_request: bool,
    },
    Ready(Arc<dyn PlaybackEngine>),
}

pub struct DeferredPlaybackEngine {
    slot: Mutex<EngineSlot>,
    eager_wake: Condvar,
}

impl DeferredPlaybackEngine {
    pub fn spawn(raw_wid: Option<i64>, engine_conf_path: Option<PathBuf>) -> Arc<Self> {
        let proxy = Arc::new(Self {
            slot: Mutex::new(EngineSlot::WarmingUp {
                queue: Vec::new(),
                has_media_request: false,
            }),
            eager_wake: Condvar::new(),
        });
        let weak_proxy = Arc::downgrade(&proxy);
        let spawn_res = std::thread::Builder::new()
            .name("candy-mpv-warmup".into())
            .spawn(move || {
                // Yield 260ms so the UI shell presents Frame 1 without contending on Windows's PE loader lock
                // unless media was already requested via CLI / file association.
                if let Some(strong) = weak_proxy.upgrade() {
                    let mut guard = strong.slot.lock();
                    if matches!(
                        &*guard,
                        EngineSlot::WarmingUp {
                            has_media_request: false,
                            ..
                        }
                    ) {
                        let _ = strong
                            .eager_wake
                            .wait_for(&mut guard, Duration::from_millis(260));
                    }
                }
                let live = create_best_engine(raw_wid, engine_conf_path.as_deref());
                // Drain queued commands completely BEFORE atomically switching slot to `Ready`,
                // so newly arriving commands can NEVER execute out-of-order ahead of queued ones.
                if let Some(strong) = weak_proxy.upgrade() {
                    loop {
                        let batch = {
                            let mut guard = strong.slot.lock();
                            match &mut *guard {
                                EngineSlot::WarmingUp { queue, .. } if !queue.is_empty() => {
                                    std::mem::take(queue)
                                }
                                EngineSlot::WarmingUp { .. } => {
                                    *guard = EngineSlot::Ready(Arc::clone(&live));
                                    break;
                                }
                                EngineSlot::Ready(_) => break,
                            }
                        };
                        for cmd in batch {
                            cmd.replay(live.as_ref());
                        }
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
            EngineSlot::WarmingUp { .. } => None,
        }
    }

    fn dispatch<F, Q>(&self, run_ready: F, build_cmd: Q, wake: bool) -> Result<()>
    where
        F: FnOnce(&dyn PlaybackEngine) -> Result<()>,
        Q: FnOnce() -> QueuedCmd,
    {
        let ready = {
            let mut guard = self.slot.lock();
            match &mut *guard {
                EngineSlot::Ready(e) => Some(Arc::clone(e)),
                EngineSlot::WarmingUp {
                    queue,
                    has_media_request,
                } => {
                    queue.push(build_cmd());
                    if wake {
                        *has_media_request = true;
                        self.eager_wake.notify_all();
                    }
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
        self.dispatch(
            |e| e.attach_window_handle(raw_wid),
            || QueuedCmd::AttachWid(raw_wid),
            false,
        )
    }

    fn load_media(&self, path: &Path, start_sec: f64) -> Result<()> {
        self.dispatch(
            |e| e.load_media(path, start_sec),
            || QueuedCmd::LoadMedia(path.to_path_buf(), start_sec),
            true,
        )
    }

    fn load_remote_uri(
        &self,
        uri: &str,
        start_sec: f64,
        options: &RemoteStreamOptions,
    ) -> Result<()> {
        self.dispatch(
            |e| e.load_remote_uri(uri, start_sec, options),
            || QueuedCmd::LoadRemote(uri.to_string(), start_sec, options.clone()),
            true,
        )
    }

    fn set_paused(&self, paused: bool) -> Result<()> {
        self.dispatch(
            |e| e.set_paused(paused),
            || QueuedCmd::SetPaused(paused),
            false,
        )
    }

    fn stop(&self) -> Result<()> {
        self.dispatch(|e| e.stop(), || QueuedCmd::Stop, false)
    }

    fn seek_absolute(&self, sec: f64) -> Result<()> {
        self.dispatch(
            |e| e.seek_absolute(sec),
            || QueuedCmd::SeekAbs(sec),
            false,
        )
    }

    fn seek_relative(&self, delta_sec: f64) -> Result<()> {
        self.dispatch(
            |e| e.seek_relative(delta_sec),
            || QueuedCmd::SeekRel(delta_sec),
            false,
        )
    }

    fn frame_step(&self, forward: bool) -> Result<()> {
        self.dispatch(
            |e| e.frame_step(forward),
            || QueuedCmd::FrameStep(forward),
            false,
        )
    }

    fn set_volume(&self, volume_percent: u16) -> Result<()> {
        self.dispatch(
            |e| e.set_volume(volume_percent),
            || QueuedCmd::SetVolume(volume_percent),
            false,
        )
    }

    fn set_muted(&self, muted: bool) -> Result<()> {
        self.dispatch(
            |e| e.set_muted(muted),
            || QueuedCmd::SetMuted(muted),
            false,
        )
    }

    fn set_speed(&self, speed: f64) -> Result<()> {
        self.dispatch(
            |e| e.set_speed(speed),
            || QueuedCmd::SetSpeed(speed),
            false,
        )
    }

    fn select_audio_track(&self, track_id: i64) -> Result<()> {
        self.dispatch(
            |e| e.select_audio_track(track_id),
            || QueuedCmd::SelectAudio(track_id),
            false,
        )
    }

    fn add_external_audio(&self, path: &Path) -> Result<()> {
        self.dispatch(
            |e| e.add_external_audio(path),
            || QueuedCmd::AddExternalAudio(path.to_path_buf()),
            false,
        )
    }

    fn select_subtitles(&self, primary: Option<i64>, secondary: Option<i64>) -> Result<()> {
        self.dispatch(
            |e| e.select_subtitles(primary, secondary),
            || QueuedCmd::SelectSubtitles(primary, secondary),
            false,
        )
    }

    fn add_external_subtitle(&self, path: &Path) -> Result<()> {
        self.dispatch(
            |e| e.add_external_subtitle(path),
            || QueuedCmd::AddExternalSubtitle(path.to_path_buf()),
            false,
        )
    }

    fn apply_policy(&self, plan: &EnginePolicyPlan) -> Result<()> {
        self.dispatch(
            |e| e.apply_policy(plan),
            || QueuedCmd::ApplyPolicy(Box::new(plan.clone())),
            false,
        )
    }

    fn set_property_str(&self, name: &str, value: &str) -> Result<()> {
        self.dispatch(
            |e| e.set_property_str(name, value),
            || QueuedCmd::SetPropertyStr(name.to_string(), value.to_string()),
            false,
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
