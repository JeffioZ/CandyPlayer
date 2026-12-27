//! macOS NSView video host wrapper for `libmpv --wid` (MoltenVK / Metal EDR).

use crate::video_host::VideoHost;
use anyhow::{Result, bail};
use std::sync::atomic::{AtomicBool, Ordering};

pub struct MacVideoHost {
    ns_view_raw: isize,
    video_active: AtomicBool,
    fullscreen: AtomicBool,
}

impl MacVideoHost {
    pub fn bind_ns_view(ns_view_raw: isize) -> Result<Self> {
        if ns_view_raw == 0 {
            bail!("Cannot bind MacVideoHost with null NSView pointer");
        }
        Ok(Self {
            ns_view_raw,
            video_active: AtomicBool::new(false),
            fullscreen: AtomicBool::new(false),
        })
    }
}

impl VideoHost for MacVideoHost {
    fn video_wid(&self) -> Option<i64> {
        Some(self.ns_view_raw as i64)
    }

    fn ui_window_raw(&self) -> Option<isize> {
        Some(self.ns_view_raw)
    }

    fn set_video_layer_active(&self, active: bool) {
        self.video_active.store(active, Ordering::Relaxed);
    }

    fn set_fullscreen_chrome(&self, fullscreen: bool) {
        self.fullscreen.store(fullscreen, Ordering::Relaxed);
    }

    fn sync_mini_audio_window(
        &self,
        _mini_active: bool,
        _lyrics_open: bool,
        _playlist_open: bool,
    ) {
    }

    fn begin_synchronized_drag(&self) {}

    fn set_always_on_top(&self, _topmost: bool) {}

    fn is_cursor_inside_window(&self) -> bool {
        true
    }

    fn query_client_and_work_metrics(&self) -> Option<(i32, i32, i32, i32, f32)> {
        None
    }

    fn is_zoomed_or_iconic(&self) -> bool {
        false
    }

    fn is_iconic(&self) -> bool {
        false
    }

    fn is_maximized(&self) -> bool {
        false
    }

    fn toggle_maximize(&self) {}

    fn query_window_origin(&self) -> Option<(i32, i32)> {
        None
    }

    fn resize_client_centered(
        &self,
        _target_cw: i32,
        _target_ch: i32,
        _restore_if_zoomed: bool,
    ) {
    }

    fn request_graceful_close(&self) {}
}
