//! macOS native Dual-Window Video Host (`ui_window` Master + `NSWindowBelow` `video_window` Underlay)
//! and AppKit window/cursor/child-window helpers for `libmpv --wid` (MoltenVK / Metal EDR).
//!
//! Architecture parity with Windows `DualLayerHdrHost`:
//! - GPUI owns `ui_ns_view` (backed by GPUI's own `CAMetalLayer`) inside `ui_window`.
//! - Passing `ui_ns_view` directly to `libmpv --wid` would let MoltenVK replace GPUI's `CAMetalLayer`.
//! - Instead, `MacVideoHost` attaches a borderless, mouse-transparent (`ignoresMouseEvents = YES`)
//!   child `NSWindow` ordered strictly `NSWindowBelow` (`-1`) beneath `ui_window`, and hands that
//!   child window's `contentView` to `libmpv --wid`.

use crate::video_host::VideoHost;
use anyhow::{Result, bail};
use objc2::encode::{Encode, Encoding, RefEncode};
use objc2::runtime::{AnyObject, Bool};
use objc2::{class, msg_send};
use parking_lot::Mutex;
use std::ffi::c_void;
use std::ptr;
use std::sync::atomic::{AtomicBool, AtomicIsize, Ordering};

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

const NS_WINDOW_STYLE_BORDERLESS: usize = 0;
const NS_BACKING_STORE_BUFFERED: usize = 2;
const NS_WINDOW_BELOW: isize = -1;
const NS_NORMAL_WINDOW_LEVEL: isize = 0;
const NS_FLOATING_WINDOW_LEVEL: isize = 3;
const NS_WINDOW_COLLECTION_BEHAVIOR_MOVE_TO_ACTIVE_SPACE: usize = 1 << 4;
const NS_WINDOW_COLLECTION_BEHAVIOR_FULL_SCREEN_AUXILIARY: usize = 1 << 8;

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

/// Configure a borderless, transparent GPUI child modal window on macOS.
pub fn configure_child_window_chrome(
    child_ns_view_raw: isize,
    _owner_ns_view_raw: Option<isize>,
    topmost: bool,
) {
    if child_ns_view_raw == 0 {
        return;
    }
    unsafe {
        let Some(win) = window_from_ns_view(child_ns_view_raw) else {
            return;
        };
        let _: () = msg_send![win, setOpaque: Bool::NO];
        let _: () = msg_send![win, setHasShadow: Bool::NO];
        let clear_color: *mut AnyObject = msg_send![class!(NSColor), clearColor];
        if !clear_color.is_null() {
            let _: () = msg_send![win, setBackgroundColor: clear_color];
        }
        // Hide standard traffic-light buttons (Close=0, Miniaturize=1, Zoom=2) on modal cards.
        for btn_kind in 0usize..3usize {
            let btn_ptr: *mut AnyObject = msg_send![win, standardWindowButton: btn_kind];
            if let Some(btn) = as_obj(btn_ptr) {
                let _: () = msg_send![btn, setHidden: Bool::YES];
            }
        }
        let level = if topmost {
            NS_FLOATING_WINDOW_LEVEL
        } else {
            NS_NORMAL_WINDOW_LEVEL
        };
        let _: () = msg_send![win, setLevel: level];
    }
}

/// Sync a child modal window's AppKit window level with the main player's pin state.
pub fn sync_child_window_topmost(child_ns_view_raw: isize, topmost: bool) {
    set_topmost_raw(child_ns_view_raw, topmost);
}

/// Restore key focus to the main owner window before closing a child modal window.
pub fn restore_owner_focus_before_close(owner_ns_view_raw: Option<isize>) {
    let Some(raw) = owner_ns_view_raw.filter(|&v| v != 0) else {
        return;
    };
    unsafe {
        if let Some(win) = window_from_ns_view(raw) {
            let _: () = msg_send![win, makeKeyAndOrderFront: ptr::null::<AnyObject>()];
        }
    }
}

pub struct MacVideoHost {
    ui_view_raw: isize,
    video_window_raw: AtomicIsize,
    video_view_raw: AtomicIsize,
    video_active: AtomicBool,
    fullscreen: AtomicBool,
    stealth_cloaked: AtomicBool,
    saved_main_frame: Mutex<Option<CGRect>>,
}

impl MacVideoHost {
    pub fn bind_ns_view(ns_view_raw: isize) -> Result<Self> {
        if ns_view_raw == 0 {
            bail!("Cannot bind MacVideoHost with null NSView pointer");
        }

        let (video_win_raw, video_view_raw) = unsafe { create_underlay_video_window(ns_view_raw) };
        Ok(Self {
            ui_view_raw: ns_view_raw,
            video_window_raw: AtomicIsize::new(video_win_raw),
            video_view_raw: AtomicIsize::new(if video_view_raw != 0 {
                video_view_raw
            } else {
                ns_view_raw
            }),
            video_active: AtomicBool::new(false),
            fullscreen: AtomicBool::new(false),
            stealth_cloaked: AtomicBool::new(false),
            saved_main_frame: Mutex::new(None),
        })
    }

    fn sync_underlay_geometry(&self) {
        let vid_win_raw = self.video_window_raw.load(Ordering::Acquire);
        if vid_win_raw == 0 {
            return;
        }
        unsafe {
            let Some(ui_win) = window_from_ns_view(self.ui_view_raw) else {
                return;
            };
            let Some(vid_win) = as_obj(vid_win_raw as *mut AnyObject) else {
                return;
            };
            let ui_frame: CGRect = msg_send![ui_win, frame];
            let content_rect: CGRect = msg_send![ui_win, contentRectForFrameRect: ui_frame];
            let _: () = msg_send![vid_win, setFrame: content_rect, display: Bool::YES];
            let content_view_ptr: *mut AnyObject = msg_send![vid_win, contentView];
            if let Some(content_view) = as_obj(content_view_ptr) {
                let layer_ptr: *mut AnyObject = msg_send![content_view, layer];
                if let Some(layer) = as_obj(layer_ptr) {
                    let scale: f64 = msg_send![ui_win, backingScaleFactor];
                    if scale > 0.0 {
                        let _: () = msg_send![layer, setContentsScale: scale];
                    }
                    let _: () = msg_send![layer, setNeedsDisplay];
                }
            }
        }
    }
}

unsafe fn create_underlay_video_window(ui_ns_view_raw: isize) -> (isize, isize) {
    let Some(ui_win) = (unsafe { window_from_ns_view(ui_ns_view_raw) }) else {
        return (0, 0);
    };
    let ui_frame: CGRect = unsafe { msg_send![ui_win, frame] };
    let content_rect: CGRect = unsafe { msg_send![ui_win, contentRectForFrameRect: ui_frame] };

    let alloc_ptr: *mut AnyObject = unsafe { msg_send![class!(NSWindow), alloc] };
    let Some(alloc_obj) = (unsafe { as_obj(alloc_ptr) }) else {
        return (0, 0);
    };
    let vid_win_ptr: *mut AnyObject = unsafe {
        msg_send![
            alloc_obj,
            initWithContentRect: content_rect,
            styleMask: NS_WINDOW_STYLE_BORDERLESS,
            backing: NS_BACKING_STORE_BUFFERED,
            defer: Bool::NO
        ]
    };
    let Some(vid_win) = (unsafe { as_obj(vid_win_ptr) }) else {
        return (0, 0);
    };

    unsafe {
        let _: () = msg_send![vid_win, setReleasedWhenClosed: Bool::NO];
        let _: () = msg_send![vid_win, setIgnoresMouseEvents: Bool::YES];
        let _: () = msg_send![vid_win, setHasShadow: Bool::NO];
        let _: () = msg_send![vid_win, setOpaque: Bool::YES];
        let _: () = msg_send![
            vid_win,
            setCollectionBehavior: NS_WINDOW_COLLECTION_BEHAVIOR_MOVE_TO_ACTIVE_SPACE
                | NS_WINDOW_COLLECTION_BEHAVIOR_FULL_SCREEN_AUXILIARY
        ];
        let black: *mut AnyObject = msg_send![class!(NSColor), blackColor];
        if !black.is_null() {
            let _: () = msg_send![vid_win, setBackgroundColor: black];
        }
        // Keep hidden until `set_video_layer_active(true)` enters video playback.
        let _: () = msg_send![vid_win, setAlphaValue: 0.0f64];
        let _: () = msg_send![vid_win, orderOut: ptr::null::<AnyObject>()];
    }

    let content_view: *mut AnyObject = unsafe { msg_send![vid_win, contentView] };
    (vid_win_ptr as isize, content_view as isize)
}

impl VideoHost for MacVideoHost {
    fn video_wid(&self) -> Option<i64> {
        let raw = self.video_view_raw.load(Ordering::Acquire);
        (raw != 0).then_some(raw as i64)
    }

    fn ui_window_raw(&self) -> Option<isize> {
        Some(self.ui_view_raw)
    }

    fn set_video_layer_active(&self, active: bool) {
        self.video_active.store(active, Ordering::Release);
        let vid_win_raw = self.video_window_raw.load(Ordering::Acquire);
        if vid_win_raw == 0 {
            return;
        }
        unsafe {
            let Some(ui_win) = window_from_ns_view(self.ui_view_raw) else {
                return;
            };
            let Some(vid_win) = as_obj(vid_win_raw as *mut AnyObject) else {
                return;
            };
            if active {
                self.sync_underlay_geometry();
                let ui_level: isize = msg_send![ui_win, level];
                let _: () = msg_send![vid_win, setLevel: ui_level];
                let _: () = msg_send![vid_win, setAlphaValue: 1.0f64];
                let _: () = msg_send![
                    ui_win,
                    addChildWindow: vid_win,
                    ordered: NS_WINDOW_BELOW
                ];
                let ui_win_num: isize = msg_send![ui_win, windowNumber];
                if ui_win_num > 0 {
                    let _: () = msg_send![vid_win, orderWindow: NS_WINDOW_BELOW, relativeTo: ui_win_num];
                }
                let content_view_ptr: *mut AnyObject = msg_send![vid_win, contentView];
                if let Some(content_view) = as_obj(content_view_ptr) {
                    let layer_ptr: *mut AnyObject = msg_send![content_view, layer];
                    if let Some(layer) = as_obj(layer_ptr) {
                        let _: () = msg_send![layer, setNeedsDisplay];
                    }
                }
            } else {
                let _: () = msg_send![ui_win, removeChildWindow: vid_win];
                let _: () = msg_send![vid_win, setAlphaValue: 0.0f64];
                let _: () = msg_send![vid_win, orderOut: ptr::null::<AnyObject>()];
            }
        }
    }

    fn set_stealth_cloaked(&self, cloaked: bool) {
        let prev = self.stealth_cloaked.swap(cloaked, Ordering::AcqRel);
        if prev == cloaked {
            return;
        }
        let alpha = if cloaked { 0.0f64 } else { 1.0f64 };
        let shadow = if cloaked { Bool::NO } else { Bool::YES };
        unsafe {
            if let Some(ui_win) = window_from_ns_view(self.ui_view_raw) {
                let _: () = msg_send![ui_win, setAlphaValue: alpha];
                let _: () = msg_send![ui_win, setHasShadow: shadow];
            }
            let vid_win_raw = self.video_window_raw.load(Ordering::Acquire);
            if let Some(vid_win) = as_obj(vid_win_raw as *mut AnyObject) {
                let vid_alpha = if cloaked || !self.video_active.load(Ordering::Acquire) {
                    0.0f64
                } else {
                    1.0f64
                };
                let _: () = msg_send![vid_win, setAlphaValue: vid_alpha];
            }
        }
    }

    fn sync_video_bounds(&self) {
        if self.video_active.load(Ordering::Acquire) {
            self.sync_underlay_geometry();
        }
    }

    fn set_fullscreen_chrome(&self, fullscreen: bool) {
        self.fullscreen.store(fullscreen, Ordering::Release);
        if self.video_active.load(Ordering::Acquire) {
            self.sync_underlay_geometry();
        }
    }

    fn sync_mini_audio_window(
        &self,
        mini_active: bool,
        _lyrics_open: bool,
        _playlist_open: bool,
    ) {
        unsafe {
            let Some(ui_win) = window_from_ns_view(self.ui_view_raw) else {
                return;
            };
            if mini_active {
                self.set_video_layer_active(false);
                let cur_frame: CGRect = msg_send![ui_win, frame];
                let entering = {
                    let mut saved = self.saved_main_frame.lock();
                    if saved.is_none() {
                        *saved = Some(cur_frame);
                        true
                    } else {
                        false
                    }
                };
                if entering {
                    let screen_ptr: *mut AnyObject = msg_send![ui_win, screen];
                    let vis = if let Some(screen) = as_obj(screen_ptr) {
                        msg_send![screen, visibleFrame]
                    } else {
                        cur_frame
                    };
                    let target = compute_centered_appkit_frame(cur_frame, vis, 364.0, 286.0);
                    let _: () =
                        msg_send![ui_win, setFrame: target, display: Bool::YES, animate: Bool::NO];
                }
            } else if let Some(prev) = self.saved_main_frame.lock().take() {
                let screen_ptr: *mut AnyObject = msg_send![ui_win, screen];
                let target = if let Some(screen) = as_obj(screen_ptr) {
                    let vis: CGRect = msg_send![screen, visibleFrame];
                    compute_centered_appkit_frame(
                        prev,
                        vis,
                        prev.size.width.min(vis.size.width),
                        prev.size.height.min(vis.size.height),
                    )
                } else {
                    prev
                };
                let _: () =
                    msg_send![ui_win, setFrame: target, display: Bool::YES, animate: Bool::NO];
                if self.video_active.load(Ordering::Acquire) {
                    self.sync_underlay_geometry();
                }
            }
        }
    }

    fn begin_synchronized_drag(&self) {
        unsafe {
            let Some(ui_win) = window_from_ns_view(self.ui_view_raw) else {
                return;
            };
            let app_ptr: *mut AnyObject = msg_send![class!(NSApplication), sharedApplication];
            let Some(app) = as_obj(app_ptr) else {
                return;
            };
            let event_ptr: *mut AnyObject = msg_send![app, currentEvent];
            if !event_ptr.is_null() {
                let _: () = msg_send![ui_win, performWindowDragWithEvent: event_ptr];
            }
        }
    }

    fn set_always_on_top(&self, topmost: bool) {
        set_topmost_raw(self.ui_view_raw, topmost);
        if self.video_active.load(Ordering::Acquire) {
            let vid_win_raw = self.video_window_raw.load(Ordering::Acquire);
            if vid_win_raw != 0 {
                unsafe {
                    if let Some(ui_win) = window_from_ns_view(self.ui_view_raw)
                        && let Some(vid_win) = as_obj(vid_win_raw as *mut AnyObject)
                    {
                        let level = if topmost {
                            NS_FLOATING_WINDOW_LEVEL
                        } else {
                            NS_NORMAL_WINDOW_LEVEL
                        };
                        let _: () = msg_send![vid_win, setLevel: level];
                        let _: () = msg_send![
                            ui_win,
                            addChildWindow: vid_win,
                            ordered: NS_WINDOW_BELOW
                        ];
                    }
                }
            }
        }
    }

    fn is_cursor_inside_window(&self) -> bool {
        unsafe {
            let Some(ui_win) = window_from_ns_view(self.ui_view_raw) else {
                return true;
            };
            let mouse: CGPoint = msg_send![class!(NSEvent), mouseLocation];
            let frame: CGRect = msg_send![ui_win, frame];
            point_in_rect(mouse, frame)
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
            if self.video_active.load(Ordering::Acquire) {
                self.sync_underlay_geometry();
            }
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
            if self.video_active.load(Ordering::Acquire) {
                self.sync_underlay_geometry();
            }
        }
    }

    fn request_graceful_close(&self) {
        set_cursor_visible(true);
        // Detach and hide the underlay window without releasing it while libmpv's MoltenVK thread
        // may still be draining its final frame; `cx.quit()` owns process teardown.
        let vid_win_raw = self.video_window_raw.load(Ordering::Acquire);
        if vid_win_raw != 0 {
            unsafe {
                if let Some(vid_win) = as_obj(vid_win_raw as *mut AnyObject) {
                    if let Some(ui_win) = window_from_ns_view(self.ui_view_raw) {
                        let _: () = msg_send![ui_win, removeChildWindow: vid_win];
                    }
                    let _: () = msg_send![vid_win, setAlphaValue: 0.0f64];
                    let _: () = msg_send![vid_win, orderOut: ptr::null::<AnyObject>()];
                }
            }
        }
    }
}

impl Drop for MacVideoHost {
    fn drop(&mut self) {
        let vid_win_raw = self.video_window_raw.swap(0, Ordering::AcqRel);
        if vid_win_raw != 0 {
            unsafe {
                if let Some(vid_win) = as_obj(vid_win_raw as *mut AnyObject) {
                    if let Some(ui_win) = window_from_ns_view(self.ui_view_raw) {
                        let _: () = msg_send![ui_win, removeChildWindow: vid_win];
                    }
                    let _: () = msg_send![vid_win, orderOut: ptr::null::<AnyObject>()];
                }
            }
        }
    }
}
