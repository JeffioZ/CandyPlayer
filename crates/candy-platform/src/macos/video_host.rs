//! macOS native single-window host (`MacVideoHost`) and AppKit geometry/cursor/stealth helpers.
//!
//! Under the unified single-window Metal EDR (`CAMetalLayer` + zero-copy `IOSurface`) architecture,
//! there is no secondary underlay `NSWindow` — video and UI composite in a single native Metal pass
//! on the main `NSWindow`'s content view.

use crate::video_host::VideoHost;
use anyhow::{Result, bail};
use objc2::encode::{Encode, Encoding, RefEncode};
use objc2::runtime::{AnyObject, Bool};
use objc2::{class, msg_send};
use std::ffi::c_void;
use std::ptr;
use std::sync::atomic::{AtomicBool, Ordering};

#[link(name = "AppKit", kind = "framework")]
unsafe extern "C" {}

#[link(name = "Foundation", kind = "framework")]
unsafe extern "C" {}

#[repr(C)]
struct DispatchQueue {
    _private: [u8; 0],
}

unsafe extern "C" {
    static _dispatch_main_q: DispatchQueue;
    fn dispatch_async_f(
        queue: *const c_void,
        context: *mut c_void,
        work: extern "C" fn(*mut c_void),
    );
}

const NS_NORMAL_WINDOW_LEVEL: isize = 0;
const NS_FLOATING_WINDOW_LEVEL: isize = 3;

static EDGE_SNAP_ENABLED: AtomicBool = AtomicBool::new(true);
static AUDIO_MIN_SIZE_MODE: AtomicBool = AtomicBool::new(false);
static CURSOR_HIDDEN: AtomicBool = AtomicBool::new(false);

#[repr(C)]
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct CGPoint {
    pub x: f64,
    pub y: f64,
}

#[repr(C)]
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct CGSize {
    pub width: f64,
    pub height: f64,
}

#[repr(C)]
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct CGRect {
    pub origin: CGPoint,
    pub size: CGSize,
}

unsafe impl Encode for CGPoint {
    const ENCODING: Encoding = Encoding::Struct("CGPoint", &[f64::ENCODING, f64::ENCODING]);
}
unsafe impl RefEncode for CGPoint {
    const ENCODING_REF: Encoding = Encoding::Pointer(&Self::ENCODING);
}

unsafe impl Encode for CGSize {
    const ENCODING: Encoding = Encoding::Struct("CGSize", &[f64::ENCODING, f64::ENCODING]);
}
unsafe impl RefEncode for CGSize {
    const ENCODING_REF: Encoding = Encoding::Pointer(&Self::ENCODING);
}

unsafe impl Encode for CGRect {
    const ENCODING: Encoding = Encoding::Struct("CGRect", &[CGPoint::ENCODING, CGSize::ENCODING]);
}
unsafe impl RefEncode for CGRect {
    const ENCODING_REF: Encoding = Encoding::Pointer(&Self::ENCODING);
}

#[inline]
unsafe fn as_obj<'a>(ptr: *mut AnyObject) -> Option<&'a AnyObject> {
    unsafe { ptr.as_ref() }
}

#[inline]
unsafe fn window_from_ns_view<'a>(ns_view_raw: isize) -> Option<&'a AnyObject> {
    let view = unsafe { as_obj(ns_view_raw as *mut AnyObject) }?;
    let win_ptr: *mut AnyObject = unsafe { msg_send![view, window] };
    unsafe { as_obj(win_ptr) }
}

unsafe fn primary_screen_height_pt() -> f64 {
    let screens_ptr: *mut AnyObject = unsafe { msg_send![class!(NSScreen), screens] };
    if let Some(screens) = unsafe { as_obj(screens_ptr) } {
        let count: usize = unsafe { msg_send![screens, count] };
        if count > 0 {
            let first_ptr: *mut AnyObject = unsafe { msg_send![screens, objectAtIndex: 0usize] };
            if let Some(first) = unsafe { as_obj(first_ptr) } {
                let frame: CGRect = unsafe { msg_send![first, frame] };
                if frame.size.height > 0.0 {
                    return frame.size.height;
                }
            }
        }
    }
    let main_ptr: *mut AnyObject = unsafe { msg_send![class!(NSScreen), mainScreen] };
    if let Some(main) = unsafe { as_obj(main_ptr) } {
        let frame: CGRect = unsafe { msg_send![main, frame] };
        if frame.size.height > 0.0 {
            return frame.size.height;
        }
    }
    900.0
}

/// Pure coordinate conversion: AppKit bottom-left origin -> top-left logical origin `(x, y)`.
pub fn appkit_rect_to_top_left_origin(rect: CGRect, primary_screen_h: f64) -> (i32, i32) {
    let x = rect.origin.x.round() as i32;
    let y = (primary_screen_h - (rect.origin.y + rect.size.height)).round() as i32;
    (x, y)
}

/// Pure coordinate conversion: AppKit bottom-left rect -> top-left physical center `(cx, cy)`.
pub fn appkit_rect_to_center_px(rect: CGRect, primary_screen_h: f64, scale: f64) -> (i32, i32) {
    let s = scale.clamp(1.0, 4.0);
    let cx_pt = rect.origin.x + rect.size.width * 0.5;
    let cy_top_pt = primary_screen_h - (rect.origin.y + rect.size.height * 0.5);
    ((cx_pt * s).round() as i32, (cy_top_pt * s).round() as i32)
}

/// Pure geometry helper: compute a centered AppKit frame clamped inside `visible_frame`.
pub fn compute_centered_appkit_frame(
    cur_frame: CGRect,
    visible_frame: CGRect,
    target_w_pt: f64,
    target_h_pt: f64,
) -> CGRect {
    let w = target_w_pt.clamp(240.0, visible_frame.size.width.max(240.0));
    let h = target_h_pt.clamp(120.0, visible_frame.size.height.max(120.0));
    let cx = cur_frame.origin.x + cur_frame.size.width * 0.5;
    let cy = cur_frame.origin.y + cur_frame.size.height * 0.5;
    let min_x = visible_frame.origin.x;
    let max_x = (visible_frame.origin.x + visible_frame.size.width - w).max(min_x);
    let min_y = visible_frame.origin.y;
    let max_y = (visible_frame.origin.y + visible_frame.size.height - h).max(min_y);
    CGRect {
        origin: CGPoint {
            x: (cx - w * 0.5).clamp(min_x, max_x).round(),
            y: (cy - h * 0.5).clamp(min_y, max_y).round(),
        },
        size: CGSize {
            width: w.round(),
            height: h.round(),
        },
    }
}

pub fn point_in_rect(pt: CGPoint, rect: CGRect) -> bool {
    pt.x >= rect.origin.x
        && pt.x <= rect.origin.x + rect.size.width
        && pt.y >= rect.origin.y
        && pt.y <= rect.origin.y + rect.size.height
}

pub fn set_edge_snap(enabled: bool) {
    EDGE_SNAP_ENABLED.store(enabled, Ordering::Relaxed);
}

pub fn set_audio_min_size_mode(is_audio_mode: bool) {
    AUDIO_MIN_SIZE_MODE.store(is_audio_mode, Ordering::Relaxed);
}

unsafe fn apply_topmost_on_main(ui_ns_view_raw: isize, topmost: bool) {
    if let Some(win) = unsafe { window_from_ns_view(ui_ns_view_raw) } {
        let level = if topmost {
            NS_FLOATING_WINDOW_LEVEL
        } else {
            NS_NORMAL_WINDOW_LEVEL
        };
        let _: () = unsafe { msg_send![win, setLevel: level] };
    }
}

extern "C" fn apply_topmost_trampoline(ctx: *mut c_void) {
    if ctx.is_null() {
        return;
    }
    let (raw, topmost) = *unsafe { Box::from_raw(ctx.cast::<(isize, bool)>()) };
    unsafe { apply_topmost_on_main(raw, topmost) };
}

pub fn set_topmost_raw(ui_ns_view_raw: isize, topmost: bool) {
    if ui_ns_view_raw == 0 {
        return;
    }
    let is_main: Bool = unsafe { msg_send![class!(NSThread), isMainThread] };
    if is_main.as_bool() {
        unsafe { apply_topmost_on_main(ui_ns_view_raw, topmost) };
    } else {
        let ctx = Box::into_raw(Box::new((ui_ns_view_raw, topmost))).cast::<c_void>();
        unsafe {
            dispatch_async_f(
                ptr::addr_of!(_dispatch_main_q).cast::<c_void>(),
                ctx,
                apply_topmost_trampoline,
            );
        }
    }
}

/// Cloak/uncloak the hosting `NSWindow` via `alphaValue` + `hasShadow` (matches `MacVideoHost::set_stealth_cloaked`).
pub fn set_stealth_cloaked_raw(ui_ns_view_raw: isize, cloaked: bool) {
    if ui_ns_view_raw == 0 {
        return;
    }
    unsafe {
        let Some(ui_win) = window_from_ns_view(ui_ns_view_raw) else {
            return;
        };
        let _: () = msg_send![ui_win, setAlphaValue: if cloaked { 0.0f64 } else { 1.0f64 }];
        let _: () = msg_send![ui_win, setHasShadow: Bool::new(!cloaked)];
    }
}

/// Query live OS pointer position in logical top-left client coordinates (used during external file drags
/// when winit does not emit `CursorMoved` events).
pub fn query_client_cursor_pos_raw(ui_ns_view_raw: isize) -> Option<(f32, f32)> {
    if ui_ns_view_raw == 0 {
        return None;
    }
    unsafe {
        let ui_win = window_from_ns_view(ui_ns_view_raw)?;
        let frame: CGRect = msg_send![ui_win, frame];
        let content: CGRect = msg_send![ui_win, contentRectForFrameRect: frame];
        let pt: CGPoint = msg_send![class!(NSEvent), mouseLocation];
        let lx = (pt.x - content.origin.x) as f32;
        let ly = ((content.origin.y + content.size.height) - pt.y) as f32;
        Some((lx, ly))
    }
}

/// Check whether the OS cursor currently resides inside the hosting `NSWindow` frame.
pub fn is_cursor_inside_window_raw(ui_ns_view_raw: isize) -> bool {
    if ui_ns_view_raw == 0 {
        return true;
    }
    unsafe {
        let Some(ui_win) = window_from_ns_view(ui_ns_view_raw) else {
            return true;
        };
        let frame: CGRect = msg_send![ui_win, frame];
        let pt: CGPoint = msg_send![class!(NSEvent), mouseLocation];
        point_in_rect(pt, frame)
    }
}

/// Balanced `NSCursor::hide()` / `NSCursor::unhide()` so cursor hide counts never drift negative.
pub fn set_cursor_visible(visible: bool) {
    let want_hidden = !visible;
    let prev = CURSOR_HIDDEN.swap(want_hidden, Ordering::AcqRel);
    if prev == want_hidden {
        return;
    }
    unsafe {
        if want_hidden {
            let _: () = msg_send![class!(NSCursor), hide];
        } else {
            let _: () = msg_send![class!(NSCursor), unhide];
        }
    }
}

/// Query live macOS EDR headroom (`NSScreen.maximumPotentialExtendedDynamicRangeColorComponentValue`)
/// for the display currently hosting `ns_view_raw`. Returns `> 1.0` on XDR / HDR displays.
pub fn query_edr_headroom(ns_view_raw: isize) -> f32 {
    if ns_view_raw == 0 {
        return 1.0;
    }
    unsafe {
        let Some(win) = window_from_ns_view(ns_view_raw) else {
            return 1.0;
        };
        let screen_ptr: *mut AnyObject = msg_send![win, screen];
        let Some(screen) = as_obj(screen_ptr) else {
            return 1.0;
        };
        let potential: f64 = msg_send![screen, maximumPotentialExtendedDynamicRangeColorComponentValue];
        if potential.is_finite() && potential > 1.0 {
            potential as f32
        } else {
            1.0
        }
    }
}

pub struct MacVideoHost {
    ui_view_raw: isize,
    stealth_cloaked: AtomicBool,
}

impl MacVideoHost {
    pub fn bind_ns_view(ns_view_raw: isize) -> Result<Self> {
        if ns_view_raw == 0 {
            bail!("Cannot bind MacVideoHost with null NSView pointer");
        }
        Ok(Self {
            ui_view_raw: ns_view_raw,
            stealth_cloaked: AtomicBool::new(false),
        })
    }
}

impl VideoHost for MacVideoHost {
    fn ui_window_raw(&self) -> Option<isize> {
        Some(self.ui_view_raw)
    }

    fn set_stealth_cloaked(&self, cloaked: bool) {
        let prev = self.stealth_cloaked.swap(cloaked, Ordering::AcqRel);
        if prev == cloaked {
            return;
        }
        unsafe {
            let Some(ui_win) = window_from_ns_view(self.ui_view_raw) else {
                return;
            };
            let _: () = msg_send![ui_win, setAlphaValue: if cloaked { 0.0f64 } else { 1.0f64 }];
            let _: () = msg_send![ui_win, setHasShadow: Bool::new(!cloaked)];
        }
    }

    fn set_always_on_top(&self, topmost: bool) {
        set_topmost_raw(self.ui_view_raw, topmost);
    }

    fn is_cursor_inside_window(&self) -> bool {
        unsafe {
            let Some(ui_win) = window_from_ns_view(self.ui_view_raw) else {
                return true;
            };
            let frame: CGRect = msg_send![ui_win, frame];
            let pt: CGPoint = msg_send![class!(NSEvent), mouseLocation];
            point_in_rect(pt, frame)
        }
    }

    fn query_client_and_work_metrics(&self) -> Option<(i32, i32, i32, i32, f32)> {
        unsafe {
            let ui_win = window_from_ns_view(self.ui_view_raw)?;
            let scale: f64 = msg_send![ui_win, backingScaleFactor];
            let s = scale.clamp(1.0, 4.0);
            let ui_frame: CGRect = msg_send![ui_win, frame];
            let content_rect: CGRect = msg_send![ui_win, contentRectForFrameRect: ui_frame];
            let screen_ptr: *mut AnyObject = msg_send![ui_win, screen];
            let vis_frame: CGRect = if let Some(screen) = as_obj(screen_ptr) {
                msg_send![screen, visibleFrame]
            } else {
                CGRect {
                    origin: CGPoint { x: 0.0, y: 0.0 },
                    size: CGSize {
                        width: 1728.0,
                        height: 1050.0,
                    },
                }
            };
            Some((
                (content_rect.size.width * s).round() as i32,
                (content_rect.size.height * s).round() as i32,
                (vis_frame.size.width * s).round() as i32,
                (vis_frame.size.height * s).round() as i32,
                s as f32,
            ))
        }
    }

    fn is_zoomed_or_iconic(&self) -> bool {
        self.is_iconic() || self.is_maximized()
    }

    fn is_iconic(&self) -> bool {
        unsafe {
            let Some(ui_win) = window_from_ns_view(self.ui_view_raw) else {
                return false;
            };
            let mini: Bool = msg_send![ui_win, isMiniaturized];
            mini.as_bool()
        }
    }

    fn is_maximized(&self) -> bool {
        unsafe {
            let Some(ui_win) = window_from_ns_view(self.ui_view_raw) else {
                return false;
            };
            let zoomed: Bool = msg_send![ui_win, isZoomed];
            zoomed.as_bool()
        }
    }

    fn toggle_maximize(&self) {
        unsafe {
            let Some(ui_win) = window_from_ns_view(self.ui_view_raw) else {
                return;
            };
            let _: () = msg_send![ui_win, zoom: ptr::null::<AnyObject>()];
        }
    }

    fn query_window_origin(&self) -> Option<(i32, i32)> {
        if self.is_zoomed_or_iconic() {
            return None;
        }
        let (x, y, _, _) = self.query_window_geometry()?;
        Some((x, y))
    }

    fn query_window_geometry(&self) -> Option<(i32, i32, u32, u32)> {
        if self.is_zoomed_or_iconic() {
            return None;
        }
        unsafe {
            let ui_win = window_from_ns_view(self.ui_view_raw)?;
            let frame: CGRect = msg_send![ui_win, frame];
            let primary_h = primary_screen_height_pt();
            let (x, y) = appkit_rect_to_top_left_origin(frame, primary_h);
            let w = frame.size.width.round().max(480.0) as u32;
            let h = frame.size.height.round().max(270.0) as u32;
            Some((x, y, w, h))
        }
    }

    fn query_window_center_px(&self) -> Option<(i32, i32)> {
        unsafe {
            let ui_win = window_from_ns_view(self.ui_view_raw)?;
            let frame: CGRect = msg_send![ui_win, frame];
            let scale: f64 = msg_send![ui_win, backingScaleFactor];
            let primary_h = primary_screen_height_pt();
            Some(appkit_rect_to_center_px(frame, primary_h, scale))
        }
    }

    fn resize_client_centered(&self, target_cw: i32, target_ch: i32, restore_if_zoomed: bool) {
        unsafe {
            let Some(ui_win) = window_from_ns_view(self.ui_view_raw) else {
                return;
            };
            if restore_if_zoomed && self.is_maximized() {
                let _: () = msg_send![ui_win, zoom: ptr::null::<AnyObject>()];
            }
            let scale: f64 = msg_send![ui_win, backingScaleFactor];
            let s = scale.clamp(1.0, 4.0);
            let target_w_pt = (target_cw as f64) / s;
            let target_h_pt = (target_ch as f64) / s;

            let cur_frame: CGRect = msg_send![ui_win, frame];
            let screen_ptr: *mut AnyObject = msg_send![ui_win, screen];
            let vis_frame: CGRect = if let Some(screen) = as_obj(screen_ptr) {
                msg_send![screen, visibleFrame]
            } else {
                cur_frame
            };
            let new_frame =
                compute_centered_appkit_frame(cur_frame, vis_frame, target_w_pt, target_h_pt);
            let _: () = msg_send![
                ui_win,
                setFrame: new_frame,
                display: Bool::YES,
                animate: Bool::NO
            ];
        }
    }

    fn request_graceful_close(&self) {
        set_cursor_visible(true);
    }
}
