//! Pointer & cursor utilities: `>= 4px` micro-jitter deadzone filter and touch vs mouse hover discriminator.

use std::sync::atomic::{AtomicBool, Ordering};
use windows::Win32::UI::WindowsAndMessaging::ShowCursor;

static CURSOR_HIDDEN: AtomicBool = AtomicBool::new(false);

/// Minimum effective cursor displacement (`4.0 px`) required to wake hidden chrome & cursor (filters high-DPI sensor jitter).
pub const CURSOR_WAKE_DEADZONE_PX: f32 = 4.0;

pub fn exceeds_wake_deadzone(last_x: f32, last_y: f32, new_x: f32, new_y: f32) -> bool {
    let dx = new_x - last_x;
    let dy = new_y - last_y;
    (dx * dx + dy * dy) >= (CURSOR_WAKE_DEADZONE_PX * CURSOR_WAKE_DEADZONE_PX)
}

/// Synchronously hide/show OS mouse cursor over active video canvas (Win32 `ShowCursor` uses an internal display counter).
/// Guarded by `CURSOR_HIDDEN` so redundant `set_win32_cursor_visible(true)` calls in hot paths cost 1 atomic load.
pub fn set_win32_cursor_visible(visible: bool) {
    if visible {
        if CURSOR_HIDDEN.swap(false, Ordering::AcqRel) {
            unsafe {
                while ShowCursor(true) < 0 {}
            }
        }
    } else if !CURSOR_HIDDEN.swap(true, Ordering::AcqRel) {
        unsafe {
            while ShowCursor(false) >= 0 {}
        }
    }
}
