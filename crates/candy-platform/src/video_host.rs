//! Cross-platform video rendering host abstraction (Win32 Dual-Layer HDR / macOS NSView / Fallback).

use anyhow::Result;
use std::sync::Arc;

/// Unified OS window/surface host interface for embedding `libmpv` underneath or inside the UI window.
pub trait VideoHost: Send + Sync {
    /// Native window handle (`HWND` on Windows, `NSView*` on macOS) passed to `libmpv --wid`.
    fn video_wid(&self) -> Option<i64> {
        None
    }
    /// Native top-level UI window handle (`HWND` on Windows, `NSView*` on macOS).
    fn ui_window_raw(&self) -> Option<isize> {
        None
    }
    /// Show or hide the underlying video rendering layer (hidden on Empty/Audio stages).
    fn set_video_layer_active(&self, _active: bool) {}
    /// Cloak or uncloak the OS window completely (zero border/shadow) for Stealth Mode / Boss Key while preserving geometry for cursor re-entry.
    fn set_stealth_cloaked(&self, _cloaked: bool) {}
    /// Synchronize the underlying video surface bounds after UI window resize (needed on macOS child NSWindow).
    fn sync_video_bounds(&self) {}
    /// Toggle OS fullscreen window chrome (e.g., Win11 rounded corners/borders).
    fn set_fullscreen_chrome(&self, _fullscreen: bool) {}
    /// Synchronize floating Mini Music Bar window geometry/clipping.
    fn sync_mini_audio_window(&self, _mini_active: bool, _lyrics_open: bool, _playlist_open: bool) {}
    /// Start an OS-synchronized window drag operation.
    fn begin_synchronized_drag(&self) {}
    /// Pin or unpin the window above normal desktop windows.
    fn set_always_on_top(&self, _topmost: bool) {}
    /// Check whether the OS cursor currently resides inside the player window.
    fn is_cursor_inside_window(&self) -> bool {
        true
    }
    /// Query `(client_w, client_h, work_max_w, work_max_h, dpi_scale)` for smart aspect-fit sizing.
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
    /// Return logical client `(x, y, width, height)` in display coordinates for geometry persistence.
    /// When the window is maximized, implementations return the normal (restored) geometry clamped to the
    /// current monitor's work area when available, and `None` when minimized.
    fn query_window_geometry(&self) -> Option<(i32, i32, u32, u32)> {
        None
    }
    /// Return current outer window center `(x, y)` in physical screen pixels for multi-monitor HDR matching.
    fn query_window_center_px(&self) -> Option<(i32, i32)> {
        None
    }
    fn resize_client_centered(&self, _target_cw: i32, _target_ch: i32, _restore_if_zoomed: bool) {}
    fn request_graceful_close(&self) {}
}

/// Bind a platform-native video host to the given raw UI window handle (`HWND` / `NSView*`).
pub fn bind_video_host(ui_window_raw: isize, edge_snap: bool) -> Result<Arc<dyn VideoHost>> {
    #[cfg(target_os = "windows")]
    {
        let host = crate::windows::video_host::DualLayerHdrHost::bind_overlay(
            ui_window_raw,
            edge_snap,
        )?;
        return Ok(Arc::new(host));
    }
    #[cfg(target_os = "macos")]
    {
        let _ = edge_snap;
        let host = crate::macos::video_host::MacVideoHost::bind_ns_view(ui_window_raw)?;
        return Ok(Arc::new(host));
    }
    #[allow(unreachable_code)]
    {
        let _ = (ui_window_raw, edge_snap);
        Ok(Arc::new(FallbackVideoHost))
    }
}

/// Update global edge-snapping preference for the active platform host.
pub fn set_global_edge_snap(enabled: bool) {
    #[cfg(target_os = "windows")]
    crate::windows::video_host::DualLayerHdrHost::set_edge_snap(enabled);
    #[cfg(target_os = "macos")]
    crate::macos::video_host::set_edge_snap(enabled);
    #[cfg(not(any(target_os = "windows", target_os = "macos")))]
    let _ = enabled;
}

/// Update global minimum-window-size mode for audio-only playback.
pub fn set_global_audio_min_size_mode(is_audio_mode: bool) {
    #[cfg(target_os = "windows")]
    crate::windows::video_host::DualLayerHdrHost::set_audio_min_size_mode(is_audio_mode);
    #[cfg(target_os = "macos")]
    crate::macos::video_host::set_audio_min_size_mode(is_audio_mode);
    #[cfg(not(any(target_os = "windows", target_os = "macos")))]
    let _ = is_audio_mode;
}

/// Temporarily suspend or restore always-on-top on a raw window handle (e.g. around native dialogs).
pub fn set_topmost_raw(ui_window_raw: isize, topmost: bool) {
    #[cfg(target_os = "windows")]
    crate::windows::video_host::DualLayerHdrHost::set_topmost_raw(ui_window_raw, topmost);
    #[cfg(target_os = "macos")]
    crate::macos::video_host::set_topmost_raw(ui_window_raw, topmost);
    #[cfg(not(any(target_os = "windows", target_os = "macos")))]
    let _ = (ui_window_raw, topmost);
}

/// Cloak or uncloak a raw window handle for Stealth Mode / Boss Key (works across Win D3D11, Win GL, macOS).
pub fn set_stealth_cloaked_raw(ui_window_raw: isize, cloaked: bool) {
    #[cfg(target_os = "windows")]
    crate::windows::video_host::DualLayerHdrHost::set_stealth_cloaked_raw(ui_window_raw, cloaked);
    #[cfg(target_os = "macos")]
    crate::macos::video_host::set_stealth_cloaked_raw(ui_window_raw, cloaked);
    #[cfg(not(any(target_os = "windows", target_os = "macos")))]
    let _ = (ui_window_raw, cloaked);
}

/// Update fullscreen window chrome (strip rounded corners & border on Win11) on a raw window handle.
pub fn set_fullscreen_chrome_raw(ui_window_raw: isize, fullscreen: bool) {
    #[cfg(target_os = "windows")]
    crate::windows::video_host::DualLayerHdrHost::set_fullscreen_chrome_raw(
        ui_window_raw,
        fullscreen,
    );
    #[cfg(not(target_os = "windows"))]
    let _ = (ui_window_raw, fullscreen);
}

/// Query live OS cursor position in logical client coordinates (for OS external file drag hover/drop zones).
pub fn query_client_cursor_pos_raw(ui_window_raw: isize) -> Option<(f32, f32)> {
    #[cfg(target_os = "windows")]
    return crate::windows::video_host::DualLayerHdrHost::query_client_cursor_pos_raw(
        ui_window_raw,
    );
    #[cfg(target_os = "macos")]
    return crate::macos::video_host::query_client_cursor_pos_raw(ui_window_raw);
    #[cfg(not(any(target_os = "windows", target_os = "macos")))]
    {
        let _ = ui_window_raw;
        None
    }
}

/// Check whether the OS cursor is currently inside the window bounds (for cold-start chrome / stealth checks).
pub fn is_cursor_inside_window_raw(ui_window_raw: isize) -> bool {
    #[cfg(target_os = "windows")]
    return crate::windows::video_host::DualLayerHdrHost::is_cursor_inside_window_raw(
        ui_window_raw,
    );
    #[cfg(target_os = "macos")]
    return crate::macos::video_host::is_cursor_inside_window_raw(ui_window_raw);
    #[cfg(not(any(target_os = "windows", target_os = "macos")))]
    {
        let _ = ui_window_raw;
        true
    }
}

/// Headless/fallback no-op host for unsupported platforms and tests.
pub struct FallbackVideoHost;

impl VideoHost for FallbackVideoHost {}
