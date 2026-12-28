//! Non-reentrant 120Hz Win32 window geometry animator (`WM_TIMER`) & `145ms` graceful close fader.
//!
//! CRITICAL INVARIANT:
//! GPUI's `platform_window.on_resize` calls `handle.update(&mut cx, |_, win, cx| win.bounds_changed(cx))`.
//! Calling Win32 `SetWindowPos` synchronously inside any GPUI `cx.listener`, `weak.update`, or `render`
//! synchronously triggers `WM_SIZE` while GPUI's `App` cell is already borrowed, causing `bounds_changed`
//! to fail silently and leaving `window.viewport_size()` frozen at the old dimensions!
//!
//! By posting `WM_CANDY_START_GEOM_TIMER` / `WM_CANDY_START_CLOSE_TIMER` via `PostMessageW` and stepping
//! `SetWindowPos` strictly inside `WM_TIMER` in the top-level Win32 message pump (100% outside any GPUI
//! `App` borrow), `window.bounds_changed(cx)` succeeds on every single frame and the window glides smoothly!

use crate::windows::display_gpu::query_work_area_at;
use parking_lot::Mutex;
use std::ffi::c_void;
use std::sync::atomic::{AtomicBool, AtomicI32, Ordering};
use std::time::Instant;
use windows::Win32::Foundation::{HWND, LPARAM, RECT, WPARAM};
use windows::Win32::Graphics::Dwm::{DWMWA_TRANSITIONS_FORCEDISABLED, DwmSetWindowAttribute};
use windows::Win32::UI::HiDpi::GetDpiForWindow;
use windows::core::BOOL;
use windows::Win32::UI::WindowsAndMessaging::{
    GetClientRect, GetWindowRect, IsIconic, IsWindowVisible, IsZoomed, KillTimer, PostMessageW,
    SPI_GETCLIENTAREAANIMATION, SW_HIDE, SW_RESTORE, SWP_NOACTIVATE, SWP_NOZORDER,
    SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS, SetTimer, SetWindowPos, ShowWindow,
    SystemParametersInfoW, WM_APP, WM_CLOSE,
};

pub const WIN_GEOM_TIMER_ID: usize = 0xCA4D;
pub const WM_CANDY_START_GEOM_TIMER: u32 = WM_APP + 0x41;
pub const WM_CANDY_START_CLOSE_TIMER: u32 = WM_APP + 0x42;

static USER_MANUAL_RESIZED_W: AtomicI32 = AtomicI32::new(0);
static USER_MANUAL_RESIZED_H: AtomicI32 = AtomicI32::new(0);
static USER_MANUAL_MOVED: AtomicBool = AtomicBool::new(false);
static USER_MANUAL_POS_X: AtomicI32 = AtomicI32::new(0);
static USER_MANUAL_POS_Y: AtomicI32 = AtomicI32::new(0);
static CLOSE_REQUESTED: AtomicBool = AtomicBool::new(false);
static CLOSING_ACTIVE: AtomicBool = AtomicBool::new(false);
static CLOSING_COMPLETE: AtomicBool = AtomicBool::new(false);

#[derive(Clone, Copy)]
enum PendingGeomGoal {
    /// Center around current window center, clamped inside monitor work area (`target_cw`, `target_ch` in physical px).
    ClientCentered {
        target_cw: i32,
        target_ch: i32,
        restore_if_zoomed: bool,
        duration_ms: u32,
    },
    /// Exact outer window `RECT` (used when restoring main window from Mini Audio Mode or resizing Mini capsules).
    OuterRect {
        left: i32,
        top: i32,
        width: i32,
        height: i32,
        duration_ms: u32,
    },
}

#[derive(Clone, Copy)]
struct ActiveGeomAnim {
    start_l: i32,
    start_t: i32,
    start_w: i32,
    start_h: i32,
    target_l: i32,
    target_t: i32,
    target_w: i32,
    target_h: i32,
    started_at: Instant,
    duration_sec: f32,
}

static PENDING_GOAL: Mutex<Option<PendingGeomGoal>> = Mutex::new(None);
static ACTIVE_GEOM: Mutex<Option<ActiveGeomAnim>> = Mutex::new(None);
static REDUCED_MOTION_CACHE: Mutex<Option<(Instant, bool)>> = Mutex::new(None);

/// Query Windows `SPI_GETCLIENTAREAANIMATION` (Accessibility -> Animation effects) with a 3s cache.
pub fn query_os_reduced_motion() -> bool {
    let mut guard = REDUCED_MOTION_CACHE.lock();
    if let Some((checked_at, cached)) = *guard
        && checked_at.elapsed().as_secs() < 3
    {
        return cached;
    }
    let mut animations_enabled: i32 = 1;
    let ok = unsafe {
        SystemParametersInfoW(
            SPI_GETCLIENTAREAANIMATION,
            0,
            Some(&mut animations_enabled as *mut i32 as *mut c_void),
            SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0),
        )
        .is_ok()
    };
    let reduced = ok && animations_enabled == 0;
    *guard = Some((Instant::now(), reduced));
    reduced
}

/// Schedule a non-reentrant smooth centered client resize (safe to call from inside any GPUI listener/tick/render).
pub fn schedule_client_centered_resize(
    ui_hwnd_raw: isize,
    target_cw: i32,
    target_ch: i32,
    restore_if_zoomed: bool,
    duration_ms: u32,
) {
    if CLOSING_ACTIVE.load(Ordering::Relaxed) {
        return;
    }
    *PENDING_GOAL.lock() = Some(PendingGeomGoal::ClientCentered {
        target_cw,
        target_ch,
        restore_if_zoomed,
        duration_ms,
    });
    let ui = HWND(ui_hwnd_raw as *mut c_void);
    unsafe {
        let _ = PostMessageW(Some(ui), WM_CANDY_START_GEOM_TIMER, WPARAM(0), LPARAM(0));
    }
}

/// Schedule a non-reentrant smooth outer `RECT` transition (safe to call from inside any GPUI listener/tick/render).
pub fn schedule_outer_rect_resize(
    ui_hwnd_raw: isize,
    left: i32,
    top: i32,
    width: i32,
    height: i32,
    duration_ms: u32,
) {
    if CLOSING_ACTIVE.load(Ordering::Relaxed) {
        return;
    }
    *PENDING_GOAL.lock() = Some(PendingGeomGoal::OuterRect {
        left,
        top,
        width,
        height,
        duration_ms,
    });
    let ui = HWND(ui_hwnd_raw as *mut c_void);
    unsafe {
        let _ = PostMessageW(Some(ui), WM_CANDY_START_GEOM_TIMER, WPARAM(0), LPARAM(0));
    }
}

/// Request an immediate, native DWM-composited window close (zero hollow-border residue, zero swapchain resize flash).
pub fn request_graceful_window_close(ui_hwnd_raw: isize) {
    if CLOSING_COMPLETE.load(Ordering::Relaxed) {
        return;
    }
    CLOSE_REQUESTED.store(true, Ordering::Release);
    let ui = HWND(ui_hwnd_raw as *mut c_void);
    unsafe {
        let _ = PostMessageW(Some(ui), WM_CANDY_START_CLOSE_TIMER, WPARAM(0), LPARAM(0));
    }
}

pub fn is_close_requested() -> bool {
    CLOSE_REQUESTED.load(Ordering::Acquire)
}

pub fn is_closing_complete() -> bool {
    CLOSING_COMPLETE.load(Ordering::Acquire)
}

/// Keep GPUI content solid (`None` -> opacity `1.0`) so Windows 11 DWM animates the entire window + border atomically.
pub fn close_fade_progress() -> Option<f32> {
    None
}

/// Poll and consume the latest logical `(width, height)` after the user finishes a manual border drag resize.
pub fn take_user_manual_resized() -> Option<(u32, u32)> {
    let w = USER_MANUAL_RESIZED_W.swap(0, Ordering::AcqRel);
    let h = USER_MANUAL_RESIZED_H.swap(0, Ordering::AcqRel);
    if w >= 320 && h >= 180 {
        Some((w as u32, h as u32))
    } else {
        None
    }
}

/// Poll and consume the latest logical `(x, y)` after the user finishes moving/resizing the window.
pub fn take_user_manual_moved() -> Option<(i32, i32)> {
    if USER_MANUAL_MOVED.swap(false, Ordering::AcqRel) {
        Some((
            USER_MANUAL_POS_X.load(Ordering::Relaxed),
            USER_MANUAL_POS_Y.load(Ordering::Relaxed),
        ))
    } else {
        None
    }
}

pub fn cancel_geom_anim(ui: HWND) {
    *PENDING_GOAL.lock() = None;
    if ACTIVE_GEOM.lock().take().is_some() {
        unsafe {
            let _ = KillTimer(Some(ui), WIN_GEOM_TIMER_ID);
        }
    }
}

pub fn record_manual_size_move_exit(ui: HWND, is_mini_mode: bool) {
    if is_mini_mode {
        return;
    }
    unsafe {
        if IsZoomed(ui).as_bool() || IsIconic(ui).as_bool() {
            return;
        }
        let mut cr = RECT::default();
        let mut wr = RECT::default();
        let dpi = GetDpiForWindow(ui).max(96) as f32;
        let scale = dpi / 96.0;
        if GetClientRect(ui, &mut cr).is_ok() {
            let lw = ((cr.right - cr.left) as f32 / scale).round() as i32;
            let lh = ((cr.bottom - cr.top) as f32 / scale).round() as i32;
            USER_MANUAL_RESIZED_W.store(lw, Ordering::Release);
            USER_MANUAL_RESIZED_H.store(lh, Ordering::Release);
        }
        if GetWindowRect(ui, &mut wr).is_ok() {
            USER_MANUAL_POS_X.store((wr.left as f32 / scale).round() as i32, Ordering::Release);
            USER_MANUAL_POS_Y.store((wr.top as f32 / scale).round() as i32, Ordering::Release);
            USER_MANUAL_MOVED.store(true, Ordering::Release);
        }
    }
}

/// Executed inside `ui_master_subclass_proc` on `WM_CANDY_START_GEOM_TIMER` (100% outside GPUI `App` borrow).
pub(crate) fn handle_start_geom_timer(ui: HWND) {
    let Some(goal) = PENDING_GOAL.lock().take() else {
        return;
    };
    unsafe {
        if IsIconic(ui).as_bool() {
            return;
        }
        let (target_l, target_t, target_w, target_h, duration_ms) = match goal {
            PendingGeomGoal::ClientCentered {
                target_cw,
                target_ch,
                restore_if_zoomed,
                duration_ms,
            } => {
                if IsZoomed(ui).as_bool() {
                    if restore_if_zoomed {
                        let _ = ShowWindow(ui, SW_RESTORE);
                    } else {
                        return;
                    }
                }
                let mut wr = RECT::default();
                let mut cr = RECT::default();
                if GetWindowRect(ui, &mut wr).is_err() || GetClientRect(ui, &mut cr).is_err() {
                    return;
                }
                let fw = (wr.right - wr.left) - (cr.right - cr.left);
                let fh = (wr.bottom - wr.top) - (cr.bottom - cr.top);
                let cx = (wr.left + wr.right) / 2;
                let cy = (wr.top + wr.bottom) / 2;
                let work = query_work_area_at(cx, cy);
                let tw = target_cw + fw;
                let th = target_ch + fh;
                let pad = 8;
                let l = (cx - tw / 2)
                    .clamp(work.left + pad, (work.right - tw - pad).max(work.left + pad));
                let t = (cy - th / 2)
                    .clamp(work.top + pad, (work.bottom - th - pad).max(work.top + pad));
                (l, t, tw, th, duration_ms)
            }
            PendingGeomGoal::OuterRect {
                left,
                top,
                width,
                height,
                duration_ms,
            } => (left, top, width, height, duration_ms),
        };

        let mut cur = RECT::default();
        if GetWindowRect(ui, &mut cur).is_err() {
            return;
        }
        let sw = cur.right - cur.left;
        let sh = cur.bottom - cur.top;
        if (cur.left - target_l).abs() <= 1
            && (cur.top - target_t).abs() <= 1
            && (sw - target_w).abs() <= 1
            && (sh - target_h).abs() <= 1
        {
            let _ = SetWindowPos(
                ui, None, target_l, target_t, target_w, target_h, SWP_NOZORDER | SWP_NOACTIVATE,
            );
            return;
        }

        if duration_ms <= 12 {
            let _ = KillTimer(Some(ui), WIN_GEOM_TIMER_ID);
            *ACTIVE_GEOM.lock() = None;
            let _ = SetWindowPos(
                ui, None, target_l, target_t, target_w, target_h, SWP_NOZORDER | SWP_NOACTIVATE,
            );
            return;
        }

        *ACTIVE_GEOM.lock() = Some(ActiveGeomAnim {
            start_l: cur.left,
            start_t: cur.top,
            start_w: sw,
            start_h: sh,
            target_l,
            target_t,
            target_w,
            target_h,
            started_at: Instant::now(),
            duration_sec: (duration_ms as f32 / 1000.0).max(0.05),
        });
        let _ = SetTimer(Some(ui), WIN_GEOM_TIMER_ID, 8, None);
    }
}

/// Executed inside `ui_master_subclass_proc` on `WM_CANDY_START_CLOSE_TIMER` or first `WM_CLOSE`.
/// Hides `video_hwnd` immediately and lets Windows 11 DWM close `ui_hwnd` atomically (zero border residue or flash).
pub(crate) fn begin_close_timer_if_needed(ui: HWND, video_hwnd_raw: isize) {
    if CLOSING_ACTIVE.swap(true, Ordering::AcqRel) {
        return;
    }
    CLOSE_REQUESTED.store(true, Ordering::Release);
    cancel_geom_anim(ui);

    unsafe {
        // Disable Windows 11 DWM hide/close transition animation on both layers before hiding so `ui`
        // never lingers as a hollow semi-transparent ghost frame after `video_hwnd` vanishes.
        let disable_transitions = BOOL(1);
        let _ = DwmSetWindowAttribute(
            ui,
            DWMWA_TRANSITIONS_FORCEDISABLED,
            (&disable_transitions as *const BOOL).cast(),
            size_of::<BOOL>() as u32,
        );
        if video_hwnd_raw != 0 {
            let vh = HWND(video_hwnd_raw as *mut c_void);
            let _ = DwmSetWindowAttribute(
                vh,
                DWMWA_TRANSITIONS_FORCEDISABLED,
                (&disable_transitions as *const BOOL).cast(),
                size_of::<BOOL>() as u32,
            );
            if IsWindowVisible(ui).as_bool() {
                let _ = ShowWindow(ui, SW_HIDE);
            }
            if IsWindowVisible(vh).as_bool() {
                let _ = ShowWindow(vh, SW_HIDE);
            }
        } else if IsWindowVisible(ui).as_bool() {
            let _ = ShowWindow(ui, SW_HIDE);
        }
        CLOSING_COMPLETE.store(true, Ordering::Release);
        let _ = PostMessageW(Some(ui), WM_CLOSE, WPARAM(0), LPARAM(0));
    }
}

/// Step active `WIN_GEOM_TIMER_ID` at 120Hz outside GPUI's `App` borrow.
pub(crate) fn handle_anim_timer_tick(ui: HWND, timer_id: usize, _video_hwnd_raw: isize) -> bool {
    if timer_id == WIN_GEOM_TIMER_ID {
        let state = *ACTIVE_GEOM.lock();
        let Some(anim) = state else {
            unsafe { let _ = KillTimer(Some(ui), WIN_GEOM_TIMER_ID); }
            return true;
        };
        let raw_t = (anim.started_at.elapsed().as_secs_f32() / anim.duration_sec).clamp(0.0, 1.0);
        // Smooth quartic ease-out (`1 - (1 - t)^4`), anchoring left/top to interpolated center to prevent ±1px logo jitter!
        let eased = 1.0 - (1.0 - raw_t).powi(4);
        let w = lerp_i32(anim.start_w, anim.target_w, eased);
        let h = lerp_i32(anim.start_h, anim.target_h, eased);
        let start_cx = anim.start_l as f32 + anim.start_w as f32 * 0.5;
        let start_cy = anim.start_t as f32 + anim.start_h as f32 * 0.5;
        let target_cx = anim.target_l as f32 + anim.target_w as f32 * 0.5;
        let target_cy = anim.target_t as f32 + anim.target_h as f32 * 0.5;
        let cx = start_cx + (target_cx - start_cx) * eased;
        let cy = start_cy + (target_cy - start_cy) * eased;
        let l = (cx - w as f32 * 0.5).round() as i32;
        let t = (cy - h as f32 * 0.5).round() as i32;
        unsafe {
            let _ = SetWindowPos(ui, None, l, t, w, h, SWP_NOZORDER | SWP_NOACTIVATE);
            if raw_t >= 1.0 {
                *ACTIVE_GEOM.lock() = None;
                let _ = KillTimer(Some(ui), WIN_GEOM_TIMER_ID);
            }
        }
        return true;
    }

    false
}

fn lerp_i32(a: i32, b: i32, t: f32) -> i32 {
    (a as f32 + (b - a) as f32 * t).round() as i32
}
