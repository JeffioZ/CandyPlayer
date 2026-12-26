//! Non-blocking background `libmpv-2` warmup proxy for `<80ms` cold window startup.
//!
//! Loading a ~120 MB `libmpv-2.dll` and initializing `vo=gpu-next` D3D11 contexts synchronously on the UI thread
//! delays first-frame window presentation by 1–2 seconds. `DeferredPlaybackEngine` lets the UI paint Frame 1
//! immediately while initializing `libmpv` on a background thread and replaying any early CLI/drag-drop commands.

use crate::backend::{EngineTelemetry, PlaybackEngine};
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
    WarmingUp(PendingCommands),
    Ready(Arc<dyn PlaybackEngine>),
}

pub struct DeferredPlaybackEngine {
    slot: Mutex<EngineSlot>,
    eager_wake: Condvar,
}

impl DeferredPlaybackEngine {
    pub fn spawn(raw_wid: Option<i64>, engine_conf_path: Option<PathBuf>) -> Arc<Self> {
        let proxy = Arc::new(Self {
            slot: Mutex::new(EngineSlot::WarmingUp(PendingCommands::default())),
            eager_wake: Condvar::new(),
        });
        let weak_proxy = Arc::downgrade(&proxy);
        let _ = std::thread::Builder::new()
            .name("candy-mpv-warmup".into())
            .spawn(move || {
                // Yield 260ms so GPUI presents Frame 1 without contending on Windows's process-wide
                // PE Loader Lock (`LdrpLoaderLock`) during the 120 MB `libmpv-2.dll` load—unless
                // media was already requested via CLI / file association!
                if let Some(strong) = weak_proxy.upgrade() {
                    let mut guard = strong.slot.lock();
                    if matches!(&*guard, EngineSlot::WarmingUp(p) if p.media.is_none()) {
                        let _ = strong
                            .eager_wake
                            .wait_for(&mut guard, Duration::from_millis(260));
                    }
                }
                let live = create_best_engine(raw_wid, engine_conf_path.as_deref());
                if let Some(strong) = weak_proxy.upgrade() {
                    let mut guard = strong.slot.lock();
                    if let EngineSlot::WarmingUp(pending) = &*guard {
                        pending.replay_into(live.as_ref());
                    }
                    *guard = EngineSlot::Ready(live);
                }
            });
        proxy
    }

    fn ready_engine(&self) -> Option<Arc<dyn PlaybackEngine>> {
        match &*self.slot.lock() {
            EngineSlot::Ready(e) => Some(Arc::clone(e)),
            EngineSlot::WarmingUp(_) => None,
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
        if let Some(e) = self.ready_engine() {
            return e.attach_window_handle(raw_wid);
        }
        if let EngineSlot::WarmingUp(p) = &mut *self.slot.lock() {
            p.wid = Some(raw_wid);
        }
        Ok(())
    }

    fn load_media(&self, path: &Path, start_sec: f64) -> Result<()> {
        if let Some(e) = self.ready_engine() {
            return e.load_media(path, start_sec);
        }
        if let EngineSlot::WarmingUp(p) = &mut *self.slot.lock() {
            p.media = Some((path.to_path_buf(), start_sec));
            p.paused = Some(false);
            self.eager_wake.notify_all();
        }
        Ok(())
    }

    fn set_paused(&self, paused: bool) -> Result<()> {
        if let Some(e) = self.ready_engine() {
            return e.set_paused(paused);
        }
        if let EngineSlot::WarmingUp(p) = &mut *self.slot.lock() {
            p.paused = Some(paused);
        }
        Ok(())
    }

    fn stop(&self) -> Result<()> {
        if let Some(e) = self.ready_engine() {
            return e.stop();
        }
        if let EngineSlot::WarmingUp(p) = &mut *self.slot.lock() {
            p.media = None;
            p.paused = Some(true);
        }
        Ok(())
    }

    fn seek_absolute(&self, sec: f64) -> Result<()> {
        if let Some(e) = self.ready_engine() {
            return e.seek_absolute(sec);
        }
        if let EngineSlot::WarmingUp(p) = &mut *self.slot.lock()
            && let Some((_, start)) = &mut p.media
        {
            *start = sec.max(0.0);
        }
        Ok(())
    }

    fn seek_relative(&self, delta_sec: f64) -> Result<()> {
        if let Some(e) = self.ready_engine() {
            return e.seek_relative(delta_sec);
        }
        Ok(())
    }

    fn frame_step(&self, forward: bool) -> Result<()> {
        if let Some(e) = self.ready_engine() {
            return e.frame_step(forward);
        }
        Ok(())
    }

    fn set_volume(&self, volume_percent: u16) -> Result<()> {
        if let Some(e) = self.ready_engine() {
            return e.set_volume(volume_percent);
        }
        if let EngineSlot::WarmingUp(p) = &mut *self.slot.lock() {
            p.volume = Some(volume_percent);
        }
        Ok(())
    }

    fn set_muted(&self, muted: bool) -> Result<()> {
        if let Some(e) = self.ready_engine() {
            return e.set_muted(muted);
        }
        if let EngineSlot::WarmingUp(p) = &mut *self.slot.lock() {
            p.muted = Some(muted);
        }
        Ok(())
    }

    fn set_speed(&self, speed: f64) -> Result<()> {
        if let Some(e) = self.ready_engine() {
            return e.set_speed(speed);
        }
        if let EngineSlot::WarmingUp(p) = &mut *self.slot.lock() {
            p.speed = Some(speed);
        }
        Ok(())
    }

    fn select_audio_track(&self, track_id: i64) -> Result<()> {
        if let Some(e) = self.ready_engine() {
            return e.select_audio_track(track_id);
        }
        Ok(())
    }

    fn add_external_audio(&self, path: &Path) -> Result<()> {
        if let Some(e) = self.ready_engine() {
            return e.add_external_audio(path);
        }
        if let EngineSlot::WarmingUp(p) = &mut *self.slot.lock() {
            p.ext_audios.push(path.to_path_buf());
        }
        Ok(())
    }

    fn select_subtitles(&self, primary: Option<i64>, secondary: Option<i64>) -> Result<()> {
        if let Some(e) = self.ready_engine() {
            return e.select_subtitles(primary, secondary);
        }
        Ok(())
    }

    fn add_external_subtitle(&self, path: &Path) -> Result<()> {
        if let Some(e) = self.ready_engine() {
            return e.add_external_subtitle(path);
        }
        if let EngineSlot::WarmingUp(p) = &mut *self.slot.lock() {
            p.ext_subs.push(path.to_path_buf());
        }
        Ok(())
    }

    fn apply_policy(&self, plan: &EnginePolicyPlan) -> Result<()> {
        if let Some(e) = self.ready_engine() {
            return e.apply_policy(plan);
        }
        if let EngineSlot::WarmingUp(p) = &mut *self.slot.lock() {
            p.policy = Some(plan.clone());
        }
        Ok(())
    }

    fn set_property_str(&self, name: &str, value: &str) -> Result<()> {
        if let Some(e) = self.ready_engine() {
            return e.set_property_str(name, value);
        }
        if let EngineSlot::WarmingUp(p) = &mut *self.slot.lock() {
            p.props.push((name.to_string(), value.to_string()));
        }
        Ok(())
    }

    fn take_screenshot(&self, output_path: &Path, include_subtitles: bool) -> Result<()> {
        if let Some(e) = self.ready_engine() {
            return e.take_screenshot(output_path, include_subtitles);
        }
        Ok(())
    }

    fn poll_telemetry(&self) -> EngineTelemetry {
        self.ready_engine()
            .map_or_else(EngineTelemetry::default, |e| e.poll_telemetry())
    }
}
