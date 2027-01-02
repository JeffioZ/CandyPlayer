//! Step 0 Dual-HWND Zero-Copy 10-bit HDR Composition Host (`ui_hwnd` Master + `WS_DISABLED` `video_hwnd` Underlay).
//!
//! Why `ui_hwnd` MUST be the master window and `video_hwnd` a `WS_POPUP | WS_DISABLED` underlay:
//! 1. The UI shell creates `ui_hwnd` first with `WS_EX_APPWINDOW`, DirectComposition, resize borders, and taskbar identity.
//! 2. Calling `SetWindowLongPtrW(GWLP_HWNDPARENT)` after creation does NOT enforce Win32 owner Z-order—showing an
//!    unowned `video_hwnd` places a pitch-black window ON TOP of `ui_hwnd`, causing startup black screens and eating mouse clicks!
//! 3. By making `video_hwnd` `WS_POPUP | WS_DISABLED` (`WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE`), keeping it `SW_HIDE`
//!    whenever no video is playing (`Empty` / `Audio` stages), and positioning it strictly at `hWndInsertAfter = Some(ui_hwnd)`
//!    inside a non-invasive `GWLP_WNDPROC` subclass hook on `ui_hwnd`, `video_hwnd` can NEVER jump above `ui_hwnd`,
//!    NEVER steal clicks or `WM_MOUSELEAVE`, and stays pixel-locked 1:1 to `ui_hwnd`'s client area during video playback.

use crate::windows::display_gpu::query_work_area_at;
use crate::windows::taskbar::{
    handle_taskbar_wm_command, notify_taskbar_button_created, taskbar_created_msg_id,
};
use crate::windows::window_anim::{
    self, WM_CANDY_START_CLOSE_TIMER, WM_CANDY_START_GEOM_TIMER,
};
use crate::windows::window_snap::{
    clamp_outer_origin_for_visible_insets, compute_magnetic_snap, mini_visible_insets_px,
};
use crate::RectPx;
use anyhow::Result;
use std::ffi::c_void;
use std::sync::Once;
use std::sync::atomic::{AtomicBool, AtomicI32, AtomicIsize, AtomicU32, Ordering};
use windows::Win32::Foundation::{COLORREF, HWND, LPARAM, LRESULT, POINT, RECT, WPARAM};
use windows::Win32::Graphics::Dwm::{
    DWM_SYSTEMBACKDROP_TYPE, DWM_WINDOW_CORNER_PREFERENCE, DWMNCRP_DISABLED,
    DWMNCRP_USEWINDOWSTYLE, DWMSBT_TRANSIENTWINDOW, DWMWCP_DONOTROUND, DWMWCP_ROUND,
    DWMWA_BORDER_COLOR, DWMWA_CAPTION_COLOR, DWMWA_CLOAK, DWMWA_COLOR_NONE,
    DWMWA_EXTENDED_FRAME_BOUNDS, DWMWA_NCRENDERING_POLICY, DWMWA_SYSTEMBACKDROP_TYPE,
    DWMWA_USE_IMMERSIVE_DARK_MODE, DWMWA_WINDOW_CORNER_PREFERENCE, DwmGetWindowAttribute,
    DwmSetWindowAttribute,
};
use windows::Win32::Graphics::Gdi::{
    ClientToScreen, CreateRectRgn, CreateRoundRectRgn, CreateSolidBrush, DeleteObject,
    GetMonitorInfoW, InvalidateRect, MONITOR_DEFAULTTONEAREST, MONITORINFO, MonitorFromWindow,
    ScreenToClient, SetWindowRgn,
};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use crate::windows::win_compat::{
    dpi_for_window, is_win10_or_later, is_win11_or_later, system_metrics_for_dpi,
};
use windows::Win32::UI::Input::KeyboardAndMouse::{GetAsyncKeyState, ReleaseCapture, VK_MENU};
use windows::Win32::UI::WindowsAndMessaging::{
    CallWindowProcW, CreateWindowExW, DefWindowProcW, DestroyWindow, GWLP_WNDPROC, GetClientRect,
    GetCursorPos, GetSystemMetrics, GetWindowLongW, GetWindowPlacement, GetWindowRect, GWL_EXSTYLE,
    GWL_STYLE, HICON, HTBOTTOM, HTBOTTOMLEFT, HTBOTTOMRIGHT, HTCAPTION, HTLEFT, HTRIGHT, HTTOP,
    HTTOPLEFT, HTTOPRIGHT, HWND_NOTOPMOST, ICON_BIG, ICON_SMALL, IMAGE_ICON, IsIconic,
    IsWindowVisible, IsZoomed, LR_DEFAULTSIZE, LR_SHARED, LoadImageW, MINMAXINFO,
    NCCALCSIZE_PARAMS, PostMessageW, RegisterClassW, SM_CMONITORS, SM_CXBORDER, SM_CXPADDEDBORDER,
    SM_CXSIZEFRAME, SM_CYBORDER, SW_HIDE, SW_RESTORE, SWP_FRAMECHANGED, SWP_HIDEWINDOW,
    SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE, SWP_NOZORDER, SWP_SHOWWINDOW, SendMessageW,
    SetWindowLongPtrW, SetWindowLongW, SetWindowPos, ShowWindow, WINDOWPLACEMENT, WM_ACTIVATE,
    WM_CLOSE, WM_COMMAND, WM_DESTROY, WM_DISPLAYCHANGE, WM_ENTERSIZEMOVE, WM_EXITSIZEMOVE,
    WM_GETMINMAXINFO, WM_MOVING, WM_NCCALCSIZE, WM_NCLBUTTONDOWN, WM_SETICON, WM_SIZING, WM_TIMER,
    WM_WINDOWPOSCHANGED, WNDCLASSW, WNDPROC, WS_BORDER, WS_CAPTION, WS_CLIPCHILDREN,
    WS_CLIPSIBLINGS, WS_DISABLED, WS_DLGFRAME, WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW, WS_EX_TOPMOST,
    WS_POPUP, WS_THICKFRAME, WS_VISIBLE,
};
use windows::core::PCWSTR;

static REGISTER_HOST_CLASS: Once = Once::new();
static MASTER_UI_HWND: AtomicIsize = AtomicIsize::new(0);
static SLAVE_VIDEO_HWND: AtomicIsize = AtomicIsize::new(0);
static ORIG_UI_WNDPROC: AtomicIsize = AtomicIsize::new(0);
static VIDEO_LAYER_VISIBLE: AtomicBool = AtomicBool::new(false);
static UI_HAS_NC_FRAME: AtomicBool = AtomicBool::new(true);
static EDGE_SNAP_ENABLED: AtomicBool = AtomicBool::new(true);
static AUDIO_MIN_SIZE_MODE: AtomicBool = AtomicBool::new(false);
static MINI_LYRICS_OPEN: AtomicBool = AtomicBool::new(true);
static MINI_PLAYLIST_OPEN: AtomicBool = AtomicBool::new(false);
static FULLSCREEN_CHROME_ACTIVE: AtomicBool = AtomicBool::new(false);
static MINI_TRANSPARENT_CHROME_ACTIVE: AtomicBool = AtomicBool::new(false);
static WORK_MAXIMIZED: AtomicBool = AtomicBool::new(false);
static WAS_WORK_MAX_BEFORE_FS: AtomicBool = AtomicBool::new(false);
static STEALTH_CLOAKED: AtomicBool = AtomicBool::new(false);
static VID_RGN_W: AtomicI32 = AtomicI32::new(-1);
static VID_RGN_H: AtomicI32 = AtomicI32::new(-1);
static VID_RGN_ROUNDED: AtomicI32 = AtomicI32::new(-1);
static SAVED_MAX_L: AtomicI32 = AtomicI32::new(0);
static SAVED_MAX_T: AtomicI32 = AtomicI32::new(0);
static SAVED_MAX_R: AtomicI32 = AtomicI32::new(0);
static SAVED_MAX_B: AtomicI32 = AtomicI32::new(0);
static SAVED_MAIN_L: AtomicI32 = AtomicI32::new(0);
static SAVED_MAIN_T: AtomicI32 = AtomicI32::new(0);
static SAVED_MAIN_R: AtomicI32 = AtomicI32::new(0);
static SAVED_MAIN_B: AtomicI32 = AtomicI32::new(0);
static SAVED_MAIN_STYLE: AtomicU32 = AtomicU32::new(0);
static SAVED_MAIN_MAXIMIZED: AtomicBool = AtomicBool::new(false);
static LAST_MOVING_X: AtomicI32 = AtomicI32::new(i32::MIN);
static LAST_MOVING_Y: AtomicI32 = AtomicI32::new(i32::MIN);

const WM_CANDY_TOGGLE_MAXIMIZE: u32 = 0x8000 + 0x43;

#[inline]
fn ui_frame_pad(dpi: u32) -> i32 {
    if UI_HAS_NC_FRAME.load(Ordering::Relaxed) {
        system_metrics_for_dpi(SM_CXSIZEFRAME, dpi) + system_metrics_for_dpi(SM_CXPADDEDBORDER, dpi)
    } else {
        0
    }
}

const CLASS_NAME_UTF16: &[u16] = &[
    b'C' as u16, b'a' as u16, b'n' as u16, b'd' as u16, b'y' as u16, b'V' as u16, b'i' as u16,
    b'd' as u16, b'e' as u16, b'o' as u16, b'H' as u16, b'o' as u16, b's' as u16, b't' as u16, 0,
];

#[derive(Debug, Clone, Copy)]
pub struct DualLayerHdrHost {
    pub video_hwnd: isize,
    pub ui_hwnd: isize,
}

impl DualLayerHdrHost {
    /// Create the hidden, input-disabled 10-bit HDR video underlay and subclass `ui_hwnd` (default with NC resize frame).
    pub fn bind_overlay(ui_hwnd_raw: isize, edge_snap: bool) -> Result<Self> {
        Self::bind_overlay_ex(ui_hwnd_raw, edge_snap, true)
    }

    /// Extended binder allowing borderless `winit` windows (`has_nc_resize_frame = false`) to avoid
    /// non-client `WM_NCCALCSIZE` / `frame_pad` compensations.
    pub fn bind_overlay_ex(
        ui_hwnd_raw: isize,
        edge_snap: bool,
        has_nc_resize_frame: bool,
    ) -> Result<Self> {
        UI_HAS_NC_FRAME.store(has_nc_resize_frame, Ordering::Relaxed);
        EDGE_SNAP_ENABLED.store(edge_snap, Ordering::Relaxed);
        VIDEO_LAYER_VISIBLE.store(false, Ordering::Relaxed);
        let ui_hwnd = HWND(ui_hwnd_raw as *mut c_void);

        REGISTER_HOST_CLASS.call_once(|| unsafe {
            let hinst = GetModuleHandleW(None).unwrap_or_default();
            let dark_brush = CreateSolidBrush(COLORREF(0x000F_0B09));
            let wc = WNDCLASSW {
                lpfnWndProc: Some(video_underlay_wndproc),
                hInstance: hinst.into(),
                hbrBackground: dark_brush,
                lpszClassName: PCWSTR(CLASS_NAME_UTF16.as_ptr()),
                ..Default::default()
            };
            let _ = RegisterClassW(&wc);
        });

        let video_hwnd = unsafe {
            let hinst = GetModuleHandleW(None).unwrap_or_default();
            CreateWindowExW(
                WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE,
                PCWSTR(CLASS_NAME_UTF16.as_ptr()),
                PCWSTR::null(),
                WS_POPUP | WS_DISABLED | WS_CLIPCHILDREN | WS_CLIPSIBLINGS,
                0, 0, 480, 270, None, None, Some(hinst.into()), None,
            )?
        };

        apply_dark_rounded_chrome(ui_hwnd_raw, false);
        apply_underlay_borderless_chrome(video_hwnd.0 as isize);
        apply_hwnd_app_icons(ui_hwnd);

        MASTER_UI_HWND.store(ui_hwnd_raw, Ordering::SeqCst);
        SLAVE_VIDEO_HWND.store(video_hwnd.0 as isize, Ordering::SeqCst);

        unsafe {
            let subclass_ptr = ui_master_subclass_proc as *const () as usize as isize;
            let prev = SetWindowLongPtrW(ui_hwnd, GWLP_WNDPROC, subclass_ptr);
            if prev != 0 && prev != subclass_ptr {
                ORIG_UI_WNDPROC.store(prev, Ordering::SeqCst);
            }
            // Force immediate WM_NCCALCSIZE recalculation so the 2px left/right non-client white strip is eliminated before Frame 1!
            let _ = SetWindowPos(
                ui_hwnd, None, 0, 0, 0, 0,
                SWP_FRAMECHANGED | SWP_NOMOVE | SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE,
            );
            // Pre-size hidden `video_hwnd` to `ui_hwnd`'s exact client bounds so mpv never initializes a tiny 480x270 swapchain.
            sync_video_underlay_to_ui(ui_hwnd);
        }

        Ok(Self { video_hwnd: video_hwnd.0 as isize, ui_hwnd: ui_hwnd_raw })
    }

    /// Show `video_hwnd` strictly underneath `ui_hwnd` ONLY during active video rendering; hide completely on Empty/Audio stage!
    pub fn set_video_layer_active(&self, active: bool) {
        let prev = VIDEO_LAYER_VISIBLE.swap(active, Ordering::AcqRel);
        if prev != active {
            sync_video_underlay_to_ui(HWND(self.ui_hwnd as *mut c_void));
        }
    }

    /// Cloak both `ui_hwnd` and `video_hwnd` via DWM (`DWMWA_CLOAK`) so Stealth Mode / Boss Key leaves
    /// zero visible background, 1px border, or drop shadow while keeping `GetWindowRect` intact for cursor re-entry.
    pub fn set_stealth_cloaked(&self, cloaked: bool) {
        let prev = STEALTH_CLOAKED.swap(cloaked, Ordering::AcqRel);
        if prev == cloaked {
            return;
        }
        let val: i32 = if cloaked { 1 } else { 0 };
        let ui = HWND(self.ui_hwnd as *mut c_void);
        let vid = HWND(self.video_hwnd as *mut c_void);
        unsafe {
            let _ = DwmSetWindowAttribute(
                ui,
                DWMWA_CLOAK,
                (&val as *const i32).cast(),
                size_of::<i32>() as u32,
            );
            let _ = DwmSetWindowAttribute(
                vid,
                DWMWA_CLOAK,
                (&val as *const i32).cast(),
                size_of::<i32>() as u32,
            );
        }
    }

    pub fn set_edge_snap(enabled: bool) {
        EDGE_SNAP_ENABLED.store(enabled, Ordering::Relaxed);
    }

    pub fn set_audio_min_size_mode(is_audio_mode: bool) {
        AUDIO_MIN_SIZE_MODE.store(is_audio_mode, Ordering::Relaxed);
    }

    /// Strip Win11 rounded corners and border stroke in fullscreen; restore subtle dark chrome when returning to windowed mode.
    pub fn set_fullscreen_chrome(&self, fullscreen: bool) {
        if FULLSCREEN_CHROME_ACTIVE.swap(fullscreen, Ordering::AcqRel) == fullscreen {
            return;
        }
        let ui = HWND(self.ui_hwnd as *mut c_void);
        if fullscreen {
            // Remember soft work-area maximize across fullscreen so exiting fullscreen restores cleanly.
            let was_max = WORK_MAXIMIZED.swap(false, Ordering::AcqRel);
            WAS_WORK_MAX_BEFORE_FS.store(was_max, Ordering::Release);
        } else {
            let restore_max = WAS_WORK_MAX_BEFORE_FS.swap(false, Ordering::AcqRel);
            if restore_max && !MINI_TRANSPARENT_CHROME_ACTIVE.load(Ordering::Acquire) {
                WORK_MAXIMIZED.store(true, Ordering::Release);
            }
        }
        unsafe {
            let mini_active = MINI_TRANSPARENT_CHROME_ACTIVE.load(Ordering::Acquire);
            let maximized = WORK_MAXIMIZED.load(Ordering::Acquire) || IsZoomed(ui).as_bool();
            let corner: DWM_WINDOW_CORNER_PREFERENCE = if fullscreen || maximized || mini_active {
                DWMWCP_DONOTROUND
            } else {
                DWMWCP_ROUND
            };
            if is_win11_or_later() {
                let _ = DwmSetWindowAttribute(
                    ui,
                    DWMWA_WINDOW_CORNER_PREFERENCE,
                    (&corner as *const DWM_WINDOW_CORNER_PREFERENCE).cast(),
                    size_of::<DWM_WINDOW_CORNER_PREFERENCE>() as u32,
                );
                let vid_raw = SLAVE_VIDEO_HWND.load(Ordering::SeqCst);
                if vid_raw != 0 {
                    let vh = HWND(vid_raw as *mut c_void);
                    let _ = DwmSetWindowAttribute(
                        vh,
                        DWMWA_WINDOW_CORNER_PREFERENCE,
                        (&corner as *const DWM_WINDOW_CORNER_PREFERENCE).cast(),
                        size_of::<DWM_WINDOW_CORNER_PREFERENCE>() as u32,
                    );
                }
                let border_col =
                    if fullscreen || mini_active || AUDIO_MIN_SIZE_MODE.load(Ordering::Relaxed) {
                        COLORREF(DWMWA_COLOR_NONE)
                    } else {
                        COLORREF(WINDOW_SUBTLE_BORDER_COLOR)
                    };
                let _ = DwmSetWindowAttribute(
                    ui,
                    DWMWA_BORDER_COLOR,
                    (&border_col as *const COLORREF).cast(),
                    size_of::<COLORREF>() as u32,
                );
            }
            let _ = SetWindowPos(
                ui,
                None,
                0,
                0,
                0,
                0,
                SWP_FRAMECHANGED | SWP_NOMOVE | SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE,
            );
        }
        sync_video_underlay_to_ui(ui);
    }

    /// Strip Win10/11 DWM non-client border, drop shadow, and rectangular corner clip while in
    /// Mini Music Mode so DirectComposition per-pixel alpha floats ONLY the rounded capsules & docks;
    /// restore standard dark rounded chrome when returning to the main player window.
    pub fn set_mini_transparent_chrome(&self, active: bool) {
        if MINI_TRANSPARENT_CHROME_ACTIVE.swap(active, Ordering::AcqRel) == active {
            return;
        }
        // Keep `AUDIO_MIN_SIZE_MODE` synchronized so `WM_DISPLAYCHANGE` / `WM_GETMINMAXINFO`
        // never blows the compact Mini Mode window back up to `480×270`!
        AUDIO_MIN_SIZE_MODE.store(active, Ordering::Relaxed);
        let ui = HWND(self.ui_hwnd as *mut c_void);
        unsafe {
            let nc_policy: u32 = if active {
                DWMNCRP_DISABLED.0 as u32
            } else {
                DWMNCRP_USEWINDOWSTYLE.0 as u32
            };
            let _ = DwmSetWindowAttribute(
                ui,
                DWMWA_NCRENDERING_POLICY,
                (&nc_policy as *const u32).cast(),
                size_of::<u32>() as u32,
            );
            if is_win11_or_later() {
                let fullscreen = FULLSCREEN_CHROME_ACTIVE.load(Ordering::Acquire);
                let maximized = WORK_MAXIMIZED.load(Ordering::Acquire) || IsZoomed(ui).as_bool();
                let corner: DWM_WINDOW_CORNER_PREFERENCE = if active || fullscreen || maximized {
                    DWMWCP_DONOTROUND
                } else {
                    DWMWCP_ROUND
                };
                let _ = DwmSetWindowAttribute(
                    ui,
                    DWMWA_WINDOW_CORNER_PREFERENCE,
                    (&corner as *const DWM_WINDOW_CORNER_PREFERENCE).cast(),
                    size_of::<DWM_WINDOW_CORNER_PREFERENCE>() as u32,
                );
                let border_col = if active || fullscreen || AUDIO_MIN_SIZE_MODE.load(Ordering::Relaxed)
                {
                    COLORREF(DWMWA_COLOR_NONE)
                } else {
                    COLORREF(WINDOW_SUBTLE_BORDER_COLOR)
                };
                let _ = DwmSetWindowAttribute(
                    ui,
                    DWMWA_BORDER_COLOR,
                    (&border_col as *const COLORREF).cast(),
                    size_of::<COLORREF>() as u32,
                );
            }
            let _ = SetWindowPos(
                ui,
                None,
                0,
                0,
                0,
                0,
                SWP_FRAMECHANGED | SWP_NOMOVE | SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE,
            );
        }
    }

    /// Synchronously clear soft work-area maximize (and OS zoom) before entering Mini Mode so
    /// no asynchronous `schedule_outer_rect_resize` races with `ViewportCommand::InnerSize`.
    pub fn clear_maximized_for_mini(&self) {
        let ui = HWND(self.ui_hwnd as *mut c_void);
        WORK_MAXIMIZED.store(false, Ordering::Release);
        unsafe {
            if IsZoomed(ui).as_bool() {
                let _ = ShowWindow(ui, SW_RESTORE);
            }
            if is_win11_or_later() {
                let corner: DWM_WINDOW_CORNER_PREFERENCE = DWMWCP_ROUND;
                let _ = DwmSetWindowAttribute(
                    ui,
                    DWMWA_WINDOW_CORNER_PREFERENCE,
                    (&corner as *const DWM_WINDOW_CORNER_PREFERENCE).cast(),
                    size_of::<DWM_WINDOW_CORNER_PREFERENCE>() as u32,
                );
            }
        }
        sync_video_underlay_to_ui(ui);
    }

    /// Transform `ui_hwnd` between the full player window and the frameless floating Mini Music Bar (`364x286` fixed canvas).
    /// Keeping the OS window at a constant `364x286` while in Mini Mode and updating ONLY the Win32 `SetWindowRgn` clip
    /// eliminates DXGI swapchain `ResizeBuffers` teardown completely -> ZERO flicker when toggling lyrics or playlist docks,
    /// while keeping closed dock slots 100% click-through to desktop windows behind them!
    pub fn sync_mini_audio_window(
        &self,
        mini_active: bool,
        lyrics_open: bool,
        playlist_open: bool,
    ) {
        let ui = HWND(self.ui_hwnd as *mut c_void);
        let was_mini = AUDIO_MIN_SIZE_MODE.swap(mini_active, Ordering::AcqRel);

        unsafe {
            if mini_active {
                MINI_LYRICS_OPEN.store(lyrics_open, Ordering::Relaxed);
                MINI_PLAYLIST_OPEN.store(playlist_open, Ordering::Relaxed);
                let dpi = dpi_for_window(ui).max(96) as f32;
                let scale = dpi / 96.0;
                let total_w = (364.0 * scale).round() as i32;
                let total_h = (286.0 * scale).round() as i32;
                let vis_insets = mini_visible_insets_px(scale, lyrics_open, playlist_open);

                if !was_mini {
                    let was_work_max = WORK_MAXIMIZED.swap(false, Ordering::AcqRel);
                    let was_os_zoom = IsZoomed(ui).as_bool();
                    SAVED_MAIN_MAXIMIZED.store(was_work_max || was_os_zoom, Ordering::Release);
                    if was_os_zoom {
                        let _ = ShowWindow(ui, SW_RESTORE);
                    }
                    let mut wr = RECT::default();
                    if was_work_max {
                        let sl = SAVED_MAX_L.load(Ordering::Relaxed);
                        let st = SAVED_MAX_T.load(Ordering::Relaxed);
                        let sr = SAVED_MAX_R.load(Ordering::Relaxed);
                        let sb = SAVED_MAX_B.load(Ordering::Relaxed);
                        if sr - sl >= 480 && sb - st >= 270 {
                            SAVED_MAIN_L.store(sl, Ordering::Relaxed);
                            SAVED_MAIN_T.store(st, Ordering::Relaxed);
                            SAVED_MAIN_R.store(sr, Ordering::Relaxed);
                            SAVED_MAIN_B.store(sb, Ordering::Relaxed);
                        } else if GetWindowRect(ui, &mut wr).is_ok() && (wr.right - wr.left) > 300 {
                            SAVED_MAIN_L.store(wr.left, Ordering::Relaxed);
                            SAVED_MAIN_T.store(wr.top, Ordering::Relaxed);
                            SAVED_MAIN_R.store(wr.right, Ordering::Relaxed);
                            SAVED_MAIN_B.store(wr.bottom, Ordering::Relaxed);
                        }
                    } else if GetWindowRect(ui, &mut wr).is_ok() && (wr.right - wr.left) > 300 {
                        SAVED_MAIN_L.store(wr.left, Ordering::Relaxed);
                        SAVED_MAIN_T.store(wr.top, Ordering::Relaxed);
                        SAVED_MAIN_R.store(wr.right, Ordering::Relaxed);
                        SAVED_MAIN_B.store(wr.bottom, Ordering::Relaxed);
                    }
                    // Strip Win32 caption/thickframe & DWM corner/border so ONLY the translucent floating capsules appear!
                    let orig_style = GetWindowLongW(ui, GWL_STYLE) as u32;
                    SAVED_MAIN_STYLE.store(orig_style, Ordering::Relaxed);
                    let popup_style = (orig_style
                        & !(WS_THICKFRAME.0 | WS_CAPTION.0 | WS_BORDER.0 | WS_DLGFRAME.0))
                        | WS_POPUP.0
                        | WS_VISIBLE.0;
                    let _ = SetWindowLongW(ui, GWL_STYLE, popup_style as i32);
                    if is_win11_or_later() {
                        let square: DWM_WINDOW_CORNER_PREFERENCE = DWMWCP_DONOTROUND;
                        let _ = DwmSetWindowAttribute(
                            ui,
                            DWMWA_WINDOW_CORNER_PREFERENCE,
                            (&square as *const DWM_WINDOW_CORNER_PREFERENCE).cast(),
                            size_of::<DWM_WINDOW_CORNER_PREFERENCE>() as u32,
                        );
                        let no_border = COLORREF(DWMWA_COLOR_NONE);
                        let _ = DwmSetWindowAttribute(
                            ui,
                            DWMWA_BORDER_COLOR,
                            (&no_border as *const COLORREF).cast(),
                            size_of::<COLORREF>() as u32,
                        );
                    }
                    let _ = SetWindowPos(
                        ui,
                        None,
                        0,
                        0,
                        0,
                        0,
                        SWP_FRAMECHANGED | SWP_NOMOVE | SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE,
                    );

                    if GetWindowRect(ui, &mut wr).is_ok() {
                        let cx = (wr.left + wr.right) / 2;
                        let cy = (wr.top + wr.bottom) / 2;
                        let work = query_work_area_at(cx, cy);
                        let raw_l = cx - total_w / 2;
                        let raw_t = cy - total_h / 2;
                        let (left, top) = clamp_outer_origin_for_visible_insets(
                            RectPx {
                                left: raw_l,
                                top: raw_t,
                                right: raw_l + total_w,
                                bottom: raw_t + total_h,
                            },
                            work,
                            vis_insets,
                            8,
                        );
                        window_anim::schedule_outer_rect_resize(
                            self.ui_hwnd,
                            left,
                            top,
                            total_w,
                            total_h,
                            0,
                        );
                    }
                } else {
                    let mut wr = RECT::default();
                    if GetWindowRect(ui, &mut wr).is_ok() {
                        // When expanding lyrics/playlist near a screen edge OR after dragging across
                        // different-DPI monitors, sync outer dimensions and keep active docks on-screen.
                        let (il, it, ir, ib) = vis_insets;
                        let vis_cx = ((wr.left + il) + (wr.right - ir)) / 2;
                        let vis_cy = ((wr.top + it) + (wr.bottom - ib)) / 2;
                        let work = query_work_area_at(vis_cx, vis_cy);
                        let (clamped_l, clamped_t) = clamp_outer_origin_for_visible_insets(
                            RectPx {
                                left: wr.left,
                                top: wr.top,
                                right: wr.left + total_w,
                                bottom: wr.top + total_h,
                            },
                            work,
                            vis_insets,
                            0,
                        );
                        let size_changed =
                            (wr.right - wr.left) != total_w || (wr.bottom - wr.top) != total_h;
                        if clamped_l != wr.left || clamped_t != wr.top || size_changed {
                            window_anim::schedule_outer_rect_resize(
                                self.ui_hwnd,
                                clamped_l,
                                clamped_t,
                                total_w,
                                total_h,
                                if size_changed { 0 } else { 140 },
                            );
                        }
                    }
                }

                // Clip Win32 hit/paint region to ONLY active capsules (no `WM_SIZE`, no DXGI swapchain resize, 0 flicker!).
                let top_y = if lyrics_open {
                    0
                } else {
                    (50.0 * scale).floor() as i32
                };
                let bot_y = if playlist_open {
                    total_h
                } else {
                    (108.0 * scale).ceil() as i32
                };
                let rgn = CreateRectRgn(0, top_y, total_w, bot_y);
                if !rgn.is_invalid() && SetWindowRgn(ui, Some(rgn), true) == 0 {
                    let _ = DeleteObject(rgn.into());
                }
            } else if was_mini {
                // Restore full window region before returning to main player window.
                let _ = SetWindowRgn(ui, None, true);
                let saved_style = SAVED_MAIN_STYLE.load(Ordering::Relaxed);
                if saved_style != 0 {
                    let _ = SetWindowLongW(ui, GWL_STYLE, saved_style as i32);
                }
                if is_win11_or_later() {
                    let round: DWM_WINDOW_CORNER_PREFERENCE =
                        if FULLSCREEN_CHROME_ACTIVE.load(Ordering::Relaxed) {
                            DWMWCP_DONOTROUND
                        } else {
                            DWMWCP_ROUND
                        };
                    let _ = DwmSetWindowAttribute(
                        ui,
                        DWMWA_WINDOW_CORNER_PREFERENCE,
                        (&round as *const DWM_WINDOW_CORNER_PREFERENCE).cast(),
                        size_of::<DWM_WINDOW_CORNER_PREFERENCE>() as u32,
                    );
                    let border_col = if FULLSCREEN_CHROME_ACTIVE.load(Ordering::Relaxed) {
                        COLORREF(DWMWA_COLOR_NONE)
                    } else {
                        COLORREF(WINDOW_SUBTLE_BORDER_COLOR)
                    };
                    let _ = DwmSetWindowAttribute(
                        ui,
                        DWMWA_BORDER_COLOR,
                        (&border_col as *const COLORREF).cast(),
                        size_of::<COLORREF>() as u32,
                    );
                }
                let _ = SetWindowPos(
                    ui,
                    None,
                    0,
                    0,
                    0,
                    0,
                    SWP_FRAMECHANGED | SWP_NOMOVE | SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE,
                );
                let l = SAVED_MAIN_L.load(Ordering::Relaxed);
                let t = SAVED_MAIN_T.load(Ordering::Relaxed);
                let r = SAVED_MAIN_R.load(Ordering::Relaxed);
                let b = SAVED_MAIN_B.load(Ordering::Relaxed);
                let restore_max = SAVED_MAIN_MAXIMIZED.swap(false, Ordering::AcqRel);
                if r - l >= 480 && b - t >= 270 {
                    // Always clamp against the live nearest monitor work area so unplugging a secondary
                    // monitor while in Mini Mode never restores the main window off-screen.
                    let work = query_work_area_at((l + r) / 2, (t + b) / 2);
                    let w = (r - l).min(work.width()).max(480);
                    let h = (b - t).min(work.height()).max(270);
                    let (cl, ct) = clamp_outer_origin_for_visible_insets(
                        RectPx {
                            left: l,
                            top: t,
                            right: l + w,
                            bottom: t + h,
                        },
                        work,
                        (0, 0, 0, 0),
                        0,
                    );
                    window_anim::schedule_outer_rect_resize(self.ui_hwnd, cl, ct, w, h, 0);
                } else {
                    self.resize_client_centered(1152, 648, false);
                }
                if restore_max {
                    self.toggle_maximize();
                }
            }
        }
    }

    /// Drag `ui_hwnd` natively via OS caption drag (`video_hwnd` tracks 1:1 underneath via `WM_WINDOWPOSCHANGED`).
    pub fn begin_synchronized_drag(&self) {
        let ui = HWND(self.ui_hwnd as *mut c_void);
        unsafe {
            let _ = ReleaseCapture();
            let _ = PostMessageW(Some(ui), WM_NCLBUTTONDOWN, WPARAM(HTCAPTION as usize), LPARAM(0));
        }
    }

    pub fn set_always_on_top(&self, topmost: bool) {
        let ui = HWND(self.ui_hwnd as *mut c_void);
        let insert_after = if topmost {
            windows::Win32::UI::WindowsAndMessaging::HWND_TOPMOST
        } else {
            windows::Win32::UI::WindowsAndMessaging::HWND_NOTOPMOST
        };
        unsafe {
            let _ = SetWindowPos(ui, Some(insert_after), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE);
        }
        sync_video_underlay_to_ui(ui);
    }

    pub fn is_cursor_inside_window(&self) -> bool {
        let ui = HWND(self.ui_hwnd as *mut c_void);
        let mut pt = POINT::default();
        let mut rc = RECT::default();
        unsafe {
            if GetCursorPos(&mut pt).is_ok() && GetWindowRect(ui, &mut rc).is_ok() {
                pt.x >= rc.left && pt.x < rc.right && pt.y >= rc.top && pt.y < rc.bottom
            } else {
                false
            }
        }
    }

    /// Read-only query returning `(cur_client_w, cur_client_h, work_max_client_w, work_max_client_h, dpi_scale)`.
    pub fn query_client_and_work_metrics(&self) -> Option<(i32, i32, i32, i32, f32)> {
        let ui = HWND(self.ui_hwnd as *mut c_void);
        unsafe {
            let mut wr = RECT::default();
            let mut cr = RECT::default();
            if GetWindowRect(ui, &mut wr).is_err() || GetClientRect(ui, &mut cr).is_err() {
                return None;
            }
            let dpi_scale = dpi_for_window(ui).max(96) as f32 / 96.0;
            let fw = (wr.right - wr.left) - (cr.right - cr.left);
            let fh = (wr.bottom - wr.top) - (cr.bottom - cr.top);
            let work = query_work_area_at((wr.left + wr.right) / 2, (wr.top + wr.bottom) / 2);
            let max_cw = (work.width() - fw).max(480);
            let max_ch = (work.height() - fh).max(270);
            Some((cr.right - cr.left, cr.bottom - cr.top, max_cw, max_ch, dpi_scale))
        }
    }

    pub fn is_zoomed_or_iconic(&self) -> bool {
        let ui = HWND(self.ui_hwnd as *mut c_void);
        WORK_MAXIMIZED.load(Ordering::Relaxed)
            || unsafe { IsZoomed(ui).as_bool() || IsIconic(ui).as_bool() }
    }

    pub fn is_iconic(&self) -> bool {
        let ui = HWND(self.ui_hwnd as *mut c_void);
        unsafe { IsIconic(ui).as_bool() }
    }

    pub fn is_maximized(&self) -> bool {
        let ui = HWND(self.ui_hwnd as *mut c_void);
        WORK_MAXIMIZED.load(Ordering::Relaxed) || unsafe { IsZoomed(ui).as_bool() }
    }

    /// Reliably toggle frameless Work-Area Maximize <-> Restore asynchronously outside the UI render borrow.
    pub fn toggle_maximize(&self) {
        let ui = HWND(self.ui_hwnd as *mut c_void);
        unsafe {
            let _ = PostMessageW(Some(ui), WM_CANDY_TOGGLE_MAXIMIZE, WPARAM(0), LPARAM(0));
        }
    }

    /// Return current outer window center `(x, y)` in physical screen pixels for multi-monitor matching.
    pub fn query_window_center_px(&self) -> Option<(i32, i32)> {
        let ui = HWND(self.ui_hwnd as *mut c_void);
        let mut wr = RECT::default();
        unsafe {
            GetWindowRect(ui, &mut wr).ok()?;
            Some(((wr.left + wr.right) / 2, (wr.top + wr.bottom) / 2))
        }
    }

    /// Return current client-area `(left, top)` in logical pixels (`dp`) when not maximized/minimized,
    /// matching logical top-left `(x, y, width, height)` coordinates across all DPI scales.
    pub fn query_window_origin(&self) -> Option<(i32, i32)> {
        if self.is_zoomed_or_iconic() {
            return None;
        }
        let (x, y, _, _) = self.query_window_geometry()?;
        Some((x, y))
    }

    /// Return logical client `(x, y, width, height)` in logical display coordinates.
    /// When maximized, returns the pre-maximize normal rect clamped to the current monitor's work area.
    pub fn query_window_geometry(&self) -> Option<(i32, i32, u32, u32)> {
        let ui = HWND(self.ui_hwnd as *mut c_void);
        unsafe {
            if IsIconic(ui).as_bool() {
                return None;
            }
            let dpi = dpi_for_window(ui).max(96);
            let scale = dpi as f32 / 96.0;

            if !WORK_MAXIMIZED.load(Ordering::Acquire) && !IsZoomed(ui).as_bool() {
                let mut cr = RECT::default();
                GetClientRect(ui, &mut cr).ok()?;
                let mut pt = POINT { x: 0, y: 0 };
                let (px_l, px_t) = if ClientToScreen(ui, &mut pt).as_bool() {
                    (pt.x, pt.y)
                } else {
                    let mut wr = RECT::default();
                    GetWindowRect(ui, &mut wr).ok()?;
                    (wr.left, wr.top)
                };
                let cw = (cr.right - cr.left).max(1);
                let ch = (cr.bottom - cr.top).max(1);
                let lw = (cw as f32 / scale).round().max(480.0) as u32;
                let lh = (ch as f32 / scale).round().max(270.0) as u32;
                return Some((
                    (px_l as f32 / scale).round() as i32,
                    (px_t as f32 / scale).round() as i32,
                    lw,
                    lh,
                ));
            }

            // Maximized: recover normal restore rect, strip invisible DWM frame, and clamp inside current rcWork.
            let hmon = MonitorFromWindow(ui, MONITOR_DEFAULTTONEAREST);
            let mut mi = MONITORINFO {
                cbSize: size_of::<MONITORINFO>() as u32,
                ..Default::default()
            };
            if !GetMonitorInfoW(hmon, &mut mi).as_bool() {
                return None;
            }
            let frame_pad = ui_frame_pad(dpi);

            let (raw_l, raw_t, raw_r, raw_b) = if WORK_MAXIMIZED.load(Ordering::Acquire) {
                let sl = SAVED_MAX_L.load(Ordering::Relaxed);
                let st = SAVED_MAX_T.load(Ordering::Relaxed);
                let sr = SAVED_MAX_R.load(Ordering::Relaxed);
                let sb = SAVED_MAX_B.load(Ordering::Relaxed);
                if sr - sl > frame_pad * 2 + 200 && sb - st > frame_pad + 150 {
                    (sl + frame_pad, st, sr - frame_pad, sb - frame_pad)
                } else {
                    return None;
                }
            } else {
                let mut wp = WINDOWPLACEMENT {
                    length: size_of::<WINDOWPLACEMENT>() as u32,
                    ..Default::default()
                };
                GetWindowPlacement(ui, &mut wp).ok()?;
                let nr = wp.rcNormalPosition;
                if nr.right - nr.left > frame_pad * 2 + 200 && nr.bottom - nr.top > frame_pad + 150
                {
                    (
                        nr.left + frame_pad,
                        nr.top,
                        nr.right - frame_pad,
                        nr.bottom - frame_pad,
                    )
                } else {
                    return None;
                }
            };

            let min_w = (480.0 * scale).round() as i32;
            let min_h = (270.0 * scale).round() as i32;
            let raw_rect = RECT {
                left: raw_l,
                top: raw_t,
                right: raw_r,
                bottom: raw_b,
            };
            let (cl, ct, cw, ch) = clamp_rect_to_work(raw_rect, mi.rcWork, min_w, min_h);
            Some((
                (cl as f32 / scale).round() as i32,
                (ct as f32 / scale).round() as i32,
                (cw as f32 / scale).round().max(480.0) as u32,
                (ch as f32 / scale).round().max(270.0) as u32,
            ))
        }
    }

    /// Return `(logical_x, logical_y, phys_x, phys_y, logical_w, logical_h)` so mixed-DPI
    /// multi-monitor setups match exact physical virtual-desktop work areas without primary-DPI drift.
    pub fn query_window_geometry_with_physical(&self) -> Option<(i32, i32, i32, i32, u32, u32)> {
        let ui = HWND(self.ui_hwnd as *mut c_void);
        unsafe {
            if IsIconic(ui).as_bool() {
                return None;
            }
            let dpi = dpi_for_window(ui).max(96);
            let scale = dpi as f32 / 96.0;

            if !WORK_MAXIMIZED.load(Ordering::Acquire) && !IsZoomed(ui).as_bool() {
                let mut cr = RECT::default();
                GetClientRect(ui, &mut cr).ok()?;
                let mut pt = POINT { x: 0, y: 0 };
                let (px_l, px_t) = if ClientToScreen(ui, &mut pt).as_bool() {
                    (pt.x, pt.y)
                } else {
                    let mut wr = RECT::default();
                    GetWindowRect(ui, &mut wr).ok()?;
                    (wr.left, wr.top)
                };
                let cw = (cr.right - cr.left).max(1);
                let ch = (cr.bottom - cr.top).max(1);
                let lw = (cw as f32 / scale).round().max(480.0) as u32;
                let lh = (ch as f32 / scale).round().max(270.0) as u32;
                return Some((
                    (px_l as f32 / scale).round() as i32,
                    (px_t as f32 / scale).round() as i32,
                    px_l,
                    px_t,
                    lw,
                    lh,
                ));
            }

            let hmon = MonitorFromWindow(ui, MONITOR_DEFAULTTONEAREST);
            let mut mi = MONITORINFO {
                cbSize: size_of::<MONITORINFO>() as u32,
                ..Default::default()
            };
            if !GetMonitorInfoW(hmon, &mut mi).as_bool() {
                return None;
            }
            let frame_pad = ui_frame_pad(dpi);
            let (raw_l, raw_t, raw_r, raw_b) = if WORK_MAXIMIZED.load(Ordering::Acquire) {
                let sl = SAVED_MAX_L.load(Ordering::Relaxed);
                let st = SAVED_MAX_T.load(Ordering::Relaxed);
                let sr = SAVED_MAX_R.load(Ordering::Relaxed);
                let sb = SAVED_MAX_B.load(Ordering::Relaxed);
                if sr - sl > frame_pad * 2 + 200 && sb - st > frame_pad + 150 {
                    (sl + frame_pad, st, sr - frame_pad, sb - frame_pad)
                } else {
                    return None;
                }
            } else {
                let mut wp = WINDOWPLACEMENT {
                    length: size_of::<WINDOWPLACEMENT>() as u32,
                    ..Default::default()
                };
                GetWindowPlacement(ui, &mut wp).ok()?;
                let nr = wp.rcNormalPosition;
                if nr.right - nr.left > frame_pad * 2 + 200 && nr.bottom - nr.top > frame_pad + 150
                {
                    (
                        nr.left + frame_pad,
                        nr.top,
                        nr.right - frame_pad,
                        nr.bottom - frame_pad,
                    )
                } else {
                    return None;
                }
            };

            let min_w = (480.0 * scale).round() as i32;
            let min_h = (270.0 * scale).round() as i32;
            let raw_rect = RECT {
                left: raw_l,
                top: raw_t,
                right: raw_r,
                bottom: raw_b,
            };
            let (cl, ct, cw, ch) = clamp_rect_to_work(raw_rect, mi.rcWork, min_w, min_h);
            Some((
                (cl as f32 / scale).round() as i32,
                (ct as f32 / scale).round() as i32,
                cl,
                ct,
                (cw as f32 / scale).round().max(480.0) as u32,
                (ch as f32 / scale).round().max(270.0) as u32,
            ))
        }
    }

    /// Raw HWND helper to temporarily suspend/restore `HWND_TOPMOST` (e.g. while an OS file dialog is open).
    pub fn set_topmost_raw(ui_hwnd_raw: isize, topmost: bool) {
        if ui_hwnd_raw == 0 {
            return;
        }
        let ui = HWND(ui_hwnd_raw as *mut c_void);
        let insert_after = if topmost {
            windows::Win32::UI::WindowsAndMessaging::HWND_TOPMOST
        } else {
            windows::Win32::UI::WindowsAndMessaging::HWND_NOTOPMOST
        };
        unsafe {
            let _ = SetWindowPos(
                ui,
                Some(insert_after),
                0,
                0,
                0,
                0,
                SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE,
            );
        }
        sync_video_underlay_to_ui(ui);
    }

    /// Raw HWND stealth cloak helper (works for both D3D11 DualLayerHdrHost and Win7/OpenGL single-layer mode).
    pub fn set_stealth_cloaked_raw(ui_hwnd_raw: isize, cloaked: bool) {
        if ui_hwnd_raw == 0 {
            return;
        }
        let prev = STEALTH_CLOAKED.swap(cloaked, Ordering::AcqRel);
        if prev == cloaked {
            return;
        }
        let val: i32 = if cloaked { 1 } else { 0 };
        let ui = HWND(ui_hwnd_raw as *mut c_void);
        let vid_raw = SLAVE_VIDEO_HWND.load(Ordering::SeqCst);
        unsafe {
            let _ = DwmSetWindowAttribute(
                ui,
                DWMWA_CLOAK,
                (&val as *const i32).cast(),
                size_of::<i32>() as u32,
            );
            if vid_raw != 0 {
                let vid = HWND(vid_raw as *mut c_void);
                let _ = DwmSetWindowAttribute(
                    vid,
                    DWMWA_CLOAK,
                    (&val as *const i32).cast(),
                    size_of::<i32>() as u32,
                );
            }
        }
    }

    /// Raw HWND fullscreen chrome helper (strips Win11 rounded corners & border in fullscreen on OpenGL fallback too).
    pub fn set_fullscreen_chrome_raw(ui_hwnd_raw: isize, fullscreen: bool) {
        if ui_hwnd_raw == 0 {
            return;
        }
        if FULLSCREEN_CHROME_ACTIVE.swap(fullscreen, Ordering::AcqRel) == fullscreen {
            return;
        }
        let ui = HWND(ui_hwnd_raw as *mut c_void);
        unsafe {
            let mini_active = MINI_TRANSPARENT_CHROME_ACTIVE.load(Ordering::Acquire);
            let maximized = WORK_MAXIMIZED.load(Ordering::Acquire) || IsZoomed(ui).as_bool();
            let corner: DWM_WINDOW_CORNER_PREFERENCE = if fullscreen || maximized || mini_active {
                DWMWCP_DONOTROUND
            } else {
                DWMWCP_ROUND
            };
            if is_win11_or_later() {
                let _ = DwmSetWindowAttribute(
                    ui,
                    DWMWA_WINDOW_CORNER_PREFERENCE,
                    (&corner as *const DWM_WINDOW_CORNER_PREFERENCE).cast(),
                    size_of::<DWM_WINDOW_CORNER_PREFERENCE>() as u32,
                );
                let border_col =
                    if fullscreen || mini_active || AUDIO_MIN_SIZE_MODE.load(Ordering::Relaxed) {
                        COLORREF(DWMWA_COLOR_NONE)
                    } else {
                        COLORREF(WINDOW_SUBTLE_BORDER_COLOR)
                    };
                let _ = DwmSetWindowAttribute(
                    ui,
                    DWMWA_BORDER_COLOR,
                    (&border_col as *const COLORREF).cast(),
                    size_of::<COLORREF>() as u32,
                );
            }
        }
    }

    /// Query live OS cursor position in logical client coordinates (used during OLE external file drags
    /// when `winit` does not emit `CursorMoved` events).
    pub fn query_client_cursor_pos_raw(ui_hwnd_raw: isize) -> Option<(f32, f32)> {
        if ui_hwnd_raw == 0 {
            return None;
        }
        let ui = HWND(ui_hwnd_raw as *mut c_void);
        let mut pt = POINT::default();
        unsafe {
            GetCursorPos(&mut pt).ok()?;
            if !ScreenToClient(ui, &mut pt).as_bool() {
                return None;
            }
            let scale = (dpi_for_window(ui).max(96) as f32) / 96.0;
            Some((pt.x as f32 / scale, pt.y as f32 / scale))
        }
    }

    /// Check whether the OS cursor currently resides inside the raw `HWND` bounds.
    pub fn is_cursor_inside_window_raw(ui_hwnd_raw: isize) -> bool {
        if ui_hwnd_raw == 0 {
            return true;
        }
        let ui = HWND(ui_hwnd_raw as *mut c_void);
        let mut pt = POINT::default();
        let mut rc = RECT::default();
        unsafe {
            if GetCursorPos(&mut pt).is_ok() && GetWindowRect(ui, &mut rc).is_ok() {
                pt.x >= rc.left && pt.x < rc.right && pt.y >= rc.top && pt.y < rc.bottom
            } else {
                false
            }
        }
    }

    /// Raw HWND query returning `(cur_client_w, cur_client_h, work_max_client_w, work_max_client_h, dpi_scale)`.
    pub fn query_client_and_work_metrics_raw(
        ui_hwnd_raw: isize,
    ) -> Option<(i32, i32, i32, i32, f32)> {
        if ui_hwnd_raw == 0 {
            return None;
        }
        let ui = HWND(ui_hwnd_raw as *mut c_void);
        unsafe {
            let mut wr = RECT::default();
            let mut cr = RECT::default();
            if GetWindowRect(ui, &mut wr).is_err() || GetClientRect(ui, &mut cr).is_err() {
                return None;
            }
            let dpi_scale = dpi_for_window(ui).max(96) as f32 / 96.0;
            let fw = (wr.right - wr.left) - (cr.right - cr.left);
            let fh = (wr.bottom - wr.top) - (cr.bottom - cr.top);
            let work = query_work_area_at((wr.left + wr.right) / 2, (wr.top + wr.bottom) / 2);
            let max_cw = (work.width() - fw).max(480);
            let max_ch = (work.height() - fh).max(270);
            Some((cr.right - cr.left, cr.bottom - cr.top, max_cw, max_ch, dpi_scale))
        }
    }

    /// Schedule a centered client resize on any subclassed `HWND` (D3D11 or OpenGL single-layer).
    pub fn resize_client_centered_raw(
        ui_hwnd_raw: isize,
        target_cw: i32,
        target_ch: i32,
        restore_if_zoomed: bool,
    ) {
        if ui_hwnd_raw != 0 {
            window_anim::schedule_client_centered_resize(
                ui_hwnd_raw,
                target_cw,
                target_ch,
                restore_if_zoomed,
                0,
            );
        }
    }

    /// Schedule a single-frame atomic centered client resize strictly outside the UI render borrow
    /// (avoids 1-frame DWM-vs-D3D11 phase-lag jitter on centered logos during multi-step `SetWindowPos` loops).
    pub fn resize_client_centered(&self, target_cw: i32, target_ch: i32, restore_if_zoomed: bool) {
        window_anim::schedule_client_centered_resize(self.ui_hwnd, target_cw, target_ch, restore_if_zoomed, 0);
    }

    pub fn request_graceful_close(&self) {
        window_anim::request_graceful_window_close(self.ui_hwnd);
    }
}

impl crate::video_host::VideoHost for DualLayerHdrHost {
    fn video_wid(&self) -> Option<i64> {
        Some(self.video_hwnd as i64)
    }

    fn ui_window_raw(&self) -> Option<isize> {
        Some(self.ui_hwnd)
    }

    fn set_video_layer_active(&self, active: bool) {
        DualLayerHdrHost::set_video_layer_active(self, active);
    }
    fn set_stealth_cloaked(&self, cloaked: bool) {
        DualLayerHdrHost::set_stealth_cloaked(self, cloaked);
    }

    fn set_fullscreen_chrome(&self, fullscreen: bool) {
        DualLayerHdrHost::set_fullscreen_chrome(self, fullscreen);
    }

    fn sync_mini_audio_window(&self, mini_active: bool, lyrics_open: bool, playlist_open: bool) {
        DualLayerHdrHost::sync_mini_audio_window(self, mini_active, lyrics_open, playlist_open);
    }

    fn begin_synchronized_drag(&self) {
        DualLayerHdrHost::begin_synchronized_drag(self);
    }

    fn set_always_on_top(&self, topmost: bool) {
        DualLayerHdrHost::set_always_on_top(self, topmost);
    }

    fn is_cursor_inside_window(&self) -> bool {
        DualLayerHdrHost::is_cursor_inside_window(self)
    }

    fn query_client_and_work_metrics(&self) -> Option<(i32, i32, i32, i32, f32)> {
        DualLayerHdrHost::query_client_and_work_metrics(self)
    }

    fn is_zoomed_or_iconic(&self) -> bool {
        DualLayerHdrHost::is_zoomed_or_iconic(self)
    }

    fn is_iconic(&self) -> bool {
        DualLayerHdrHost::is_iconic(self)
    }

    fn is_maximized(&self) -> bool {
        DualLayerHdrHost::is_maximized(self)
    }

    fn toggle_maximize(&self) {
        DualLayerHdrHost::toggle_maximize(self);
    }

    fn query_window_origin(&self) -> Option<(i32, i32)> {
        DualLayerHdrHost::query_window_origin(self)
    }

    fn query_window_geometry(&self) -> Option<(i32, i32, u32, u32)> {
        DualLayerHdrHost::query_window_geometry(self)
    }

    fn query_window_center_px(&self) -> Option<(i32, i32)> {
        DualLayerHdrHost::query_window_center_px(self)
    }

    fn resize_client_centered(&self, target_cw: i32, target_ch: i32, restore_if_zoomed: bool) {
        DualLayerHdrHost::resize_client_centered(self, target_cw, target_ch, restore_if_zoomed);
    }

    fn request_graceful_close(&self) {
        DualLayerHdrHost::request_graceful_close(self);
    }
}

fn sync_video_underlay_to_ui(ui_hwnd: HWND) {
    let vid_raw = SLAVE_VIDEO_HWND.load(Ordering::SeqCst);
    if vid_raw == 0 {
        return;
    }
    let video_hwnd = HWND(vid_raw as *mut c_void);
    let want_visible = VIDEO_LAYER_VISIBLE.load(Ordering::Relaxed);

    unsafe {
        if IsIconic(ui_hwnd).as_bool() || !IsWindowVisible(ui_hwnd).as_bool() {
            if IsWindowVisible(video_hwnd).as_bool() {
                let _ = ShowWindow(video_hwnd, SW_HIDE);
            }
            return;
        }

        let mut client = RECT::default();
        if GetClientRect(ui_hwnd, &mut client).is_err() {
            return;
        }
        let cw = (client.right - client.left).max(1);
        let ch = (client.bottom - client.top).max(1);
        let mut top_left = POINT { x: 0, y: 0 };
        let _ = ClientToScreen(ui_hwnd, &mut top_left);

        if !want_visible {
            // Keep hidden `video_hwnd` pre-sized to exact client dimensions so first video frame opens full-size with zero top-left flash.
            let _ = SetWindowPos(
                video_hwnd,
                None,
                top_left.x,
                top_left.y,
                cw,
                ch,
                SWP_NOACTIVATE | SWP_NOZORDER | SWP_HIDEWINDOW,
            );
            return;
        }

        // Clip `video_hwnd` to match `ui_hwnd`'s 8dp Win11 rounded corners without triggering a second DWM shadow
        // (cached on `(cw, ch, rounded_dpi)` so window dragging `WM_MOVE` on the same monitor never calls `SetWindowRgn`).
        let want_rounded = !FULLSCREEN_CHROME_ACTIVE.load(Ordering::Relaxed)
            && !WORK_MAXIMIZED.load(Ordering::Relaxed)
            && !IsZoomed(ui_hwnd).as_bool();
        let dpi = dpi_for_window(ui_hwnd).max(96);
        let rounded_key = if want_rounded { dpi as i32 } else { 0 };
        if VID_RGN_W.load(Ordering::Relaxed) != cw
            || VID_RGN_H.load(Ordering::Relaxed) != ch
            || VID_RGN_ROUNDED.load(Ordering::Relaxed) != rounded_key
        {
            VID_RGN_W.store(cw, Ordering::Relaxed);
            VID_RGN_H.store(ch, Ordering::Relaxed);
            VID_RGN_ROUNDED.store(rounded_key, Ordering::Relaxed);
            if want_rounded {
                let scale = (dpi as f32) / 96.0;
                let r = (8.0 * scale).round() as i32;
                let rgn = CreateRoundRectRgn(0, 0, cw + 1, ch + 1, r * 2, r * 2);
                if !rgn.is_invalid() && SetWindowRgn(video_hwnd, Some(rgn), true) == 0 {
                    let _ = DeleteObject(rgn.into());
                }
            } else {
                let _ = SetWindowRgn(video_hwnd, None, true);
            }
        }

        // If `ui_hwnd` was unpinned (`HWND_NOTOPMOST`) while `video_hwnd` still holds `WS_EX_TOPMOST`,
        // Win32 `SetWindowPos(video, Some(ui), ...)` will NOT demote `video_hwnd` out of the topmost band,
        // causing video to jump ABOVE the transparent UI! Explicitly demote `video_hwnd` first.
        let ui_topmost = (GetWindowLongW(ui_hwnd, GWL_EXSTYLE) as u32 & WS_EX_TOPMOST.0) != 0;
        let vid_topmost = (GetWindowLongW(video_hwnd, GWL_EXSTYLE) as u32 & WS_EX_TOPMOST.0) != 0;
        if !ui_topmost && vid_topmost {
            let _ = SetWindowPos(
                video_hwnd,
                Some(HWND_NOTOPMOST),
                0,
                0,
                0,
                0,
                SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE,
            );
        }

        // `Some(ui_hwnd)` places `video_hwnd` IMMEDIATELY BELOW `ui_hwnd` in Win32 Z-order!
        let _ = SetWindowPos(video_hwnd, Some(ui_hwnd), top_left.x, top_left.y, cw, ch, SWP_NOACTIVATE | SWP_SHOWWINDOW);
    }
}

/// Subtle 1px Mineral Cobalt slate hairline (`BGR: 0x0038_2D26` / RGB `#262D38`) paired with Win11 native DWM shadow
/// so dark video edges stay cleanly separated from dark desktop wallpapers without looking thick.
pub const WINDOW_SUBTLE_BORDER_COLOR: u32 = 0x0038_2D26;

/// Apply Win10/Win11 dark immersive border, rounded corners (`10px`), and optional DWM transient acrylic blur.
pub fn apply_dark_rounded_chrome(hwnd_raw: isize, enable_transient_backdrop_blur: bool) {
    let hwnd = HWND(hwnd_raw as *mut c_void);
    unsafe {
        if is_win10_or_later() {
            let dark: i32 = 1;
            let _ = DwmSetWindowAttribute(
                hwnd,
                DWMWA_USE_IMMERSIVE_DARK_MODE,
                (&dark as *const i32).cast(),
                size_of::<i32>() as u32,
            );
        }
        if is_win11_or_later() {
            let corner: DWM_WINDOW_CORNER_PREFERENCE = DWMWCP_ROUND;
            let _ = DwmSetWindowAttribute(
                hwnd,
                DWMWA_WINDOW_CORNER_PREFERENCE,
                (&corner as *const DWM_WINDOW_CORNER_PREFERENCE).cast(),
                size_of::<DWM_WINDOW_CORNER_PREFERENCE>() as u32,
            );
            let border_col = COLORREF(WINDOW_SUBTLE_BORDER_COLOR);
            let caption_col = COLORREF(0x000F_0B09);
            let _ = DwmSetWindowAttribute(
                hwnd,
                DWMWA_BORDER_COLOR,
                (&border_col as *const COLORREF).cast(),
                size_of::<COLORREF>() as u32,
            );
            let _ = DwmSetWindowAttribute(
                hwnd,
                DWMWA_CAPTION_COLOR,
                (&caption_col as *const COLORREF).cast(),
                size_of::<COLORREF>() as u32,
            );
            if enable_transient_backdrop_blur {
                let backdrop: DWM_SYSTEMBACKDROP_TYPE = DWMSBT_TRANSIENTWINDOW;
                let _ = DwmSetWindowAttribute(
                    hwnd,
                    DWMWA_SYSTEMBACKDROP_TYPE,
                    (&backdrop as *const DWM_SYSTEMBACKDROP_TYPE).cast(),
                    size_of::<DWM_SYSTEMBACKDROP_TYPE>() as u32,
                );
            }
        }
    }
}

/// Disable DWM non-client rendering on `video_hwnd` so Win11 never paints a second drop shadow
/// behind `ui_hwnd`; rounded corner clipping is handled cleanly via cached `CreateRoundRectRgn`.
fn apply_underlay_borderless_chrome(hwnd_raw: isize) {
    let hwnd = HWND(hwnd_raw as *mut c_void);
    unsafe {
        let policy = DWMNCRP_DISABLED.0 as u32;
        let _ = DwmSetWindowAttribute(
            hwnd,
            DWMWA_NCRENDERING_POLICY,
            (&policy as *const u32).cast(),
            size_of::<u32>() as u32,
        );
    }
}

fn load_embedded_app_icon() -> HICON {
    unsafe {
        let Ok(hinst) = GetModuleHandleW(None) else { return HICON::default(); };
        LoadImageW(Some(hinst.into()), PCWSTR(std::ptr::without_provenance::<u16>(1)), IMAGE_ICON, 0, 0, LR_DEFAULTSIZE | LR_SHARED)
            .map(|h| HICON(h.0))
            .unwrap_or_default()
    }
}

fn apply_hwnd_app_icons(hwnd: HWND) {
    let icon = load_embedded_app_icon();
    if !icon.0.is_null() {
        unsafe {
            let _ = SendMessageW(hwnd, WM_SETICON, Some(WPARAM(ICON_BIG as usize)), Some(LPARAM(icon.0 as isize)));
            let _ = SendMessageW(hwnd, WM_SETICON, Some(WPARAM(ICON_SMALL as usize)), Some(LPARAM(icon.0 as isize)));
        }
    }
}

unsafe extern "system" fn ui_master_subclass_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    if msg == taskbar_created_msg_id() && msg != 0 {
        notify_taskbar_button_created();
    }

    match msg {
        WM_COMMAND if handle_taskbar_wm_command(wparam.0) => {
            unsafe {
                let _ = InvalidateRect(Some(hwnd), None, false);
            }
            return LRESULT(0);
        }
        WM_CANDY_START_GEOM_TIMER => {
            window_anim::handle_start_geom_timer(hwnd);
            return LRESULT(0);
        }
        WM_CANDY_START_CLOSE_TIMER => {
            window_anim::begin_close_timer_if_needed(hwnd, SLAVE_VIDEO_HWND.load(Ordering::SeqCst));
            return LRESULT(0);
        }
        WM_CANDY_TOGGLE_MAXIMIZE => {
            handle_toggle_work_maximize(hwnd);
            return LRESULT(0);
        }
        WM_TIMER => {
            if window_anim::handle_anim_timer_tick(hwnd, wparam.0, SLAVE_VIDEO_HWND.load(Ordering::SeqCst)) {
                return LRESULT(0);
            }
        }
        WM_CLOSE if !window_anim::is_closing_complete() => {
            window_anim::begin_close_timer_if_needed(hwnd, SLAVE_VIDEO_HWND.load(Ordering::SeqCst));
            return LRESULT(0);
        }
        WM_NCLBUTTONDOWN
            if matches!(
                wparam.0 as u32,
                HTCAPTION
                    | HTLEFT
                    | HTRIGHT
                    | HTTOP
                    | HTTOPLEFT
                    | HTTOPRIGHT
                    | HTBOTTOM
                    | HTBOTTOMLEFT
                    | HTBOTTOMRIGHT
            ) =>
        {
            // Bypass synthetic MouseDown dispatch on native caption drag and resize borders
            // so titlebar/chrome `stop_propagation()` handlers cannot swallow move or resize loops.
            return unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) };
        }
        WM_ENTERSIZEMOVE | WM_SIZING => window_anim::cancel_geom_anim(hwnd),
        WM_EXITSIZEMOVE => window_anim::record_manual_size_move_exit(hwnd, AUDIO_MIN_SIZE_MODE.load(Ordering::Relaxed)),
        WM_DISPLAYCHANGE => handle_display_change_clamp(hwnd),
        _ => {}
    }

    if msg == WM_ENTERSIZEMOVE {
        LAST_MOVING_X.store(i32::MIN, Ordering::Relaxed);
        LAST_MOVING_Y.store(i32::MIN, Ordering::Relaxed);
        if WORK_MAXIMIZED.swap(false, Ordering::AcqRel) && is_win11_or_later() {
            unsafe {
                let corner: DWM_WINDOW_CORNER_PREFERENCE = DWMWCP_ROUND;
                let _ = DwmSetWindowAttribute(
                    hwnd,
                    DWMWA_WINDOW_CORNER_PREFERENCE,
                    (&corner as *const DWM_WINDOW_CORNER_PREFERENCE).cast(),
                    size_of::<DWM_WINDOW_CORNER_PREFERENCE>() as u32,
                );
            }
        }
    }

    if msg == WM_MOVING && lparam.0 != 0 && EDGE_SNAP_ENABLED.load(Ordering::Relaxed) {
        apply_magnetic_snap_wm_moving(hwnd, lparam);
    }

    let orig_raw = ORIG_UI_WNDPROC.load(Ordering::SeqCst);
    let res = if orig_raw != 0 {
        let orig_fn: WNDPROC = unsafe { std::mem::transmute(orig_raw) };
        unsafe { CallWindowProcW(orig_fn, hwnd, msg, wparam, lparam) }
    } else {
        unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) }
    };

    // Allow Mini Audio Bar to shrink vertically down to `56px` (overriding the `270px` main window min-height!)
    if msg == WM_GETMINMAXINFO && lparam.0 != 0 && AUDIO_MIN_SIZE_MODE.load(Ordering::Relaxed) {
        unsafe {
            let mmi = &mut *(lparam.0 as *mut MINMAXINFO);
            mmi.ptMinTrackSize.x = 320;
            mmi.ptMinTrackSize.y = 56;
        }
    }

    // Eliminate the 1dp (2px @ 150% DPI) left/right/bottom non-client gap inside `DWMWA_EXTENDED_FRAME_BOUNDS`
    // that leaked desktop white pixels on `WS_EX_NOREDIRECTIONBITMAP` windows (legacy NC-frame mode only; skipped for `winit` borderless).
    if msg == WM_NCCALCSIZE && wparam.0 != 0 && lparam.0 != 0 && UI_HAS_NC_FRAME.load(Ordering::Relaxed) {
        unsafe {
            let style = GetWindowLongW(hwnd, GWL_STYLE) as u32;
            let has_thickframe = (style & WS_THICKFRAME.0) != 0;
            if has_thickframe
                && !WORK_MAXIMIZED.load(Ordering::Relaxed)
                && !IsZoomed(hwnd).as_bool()
                && !FULLSCREEN_CHROME_ACTIVE.load(Ordering::Relaxed)
            {
                let dpi = dpi_for_window(hwnd).max(96);
                let bx = system_metrics_for_dpi(SM_CXBORDER, dpi).max(1);
                let by = system_metrics_for_dpi(SM_CYBORDER, dpi).max(1);
                let params = &mut *(lparam.0 as *mut NCCALCSIZE_PARAMS);
                params.rgrc[0].left -= bx;
                params.rgrc[0].right += bx;
                params.rgrc[0].bottom += by;
            }
        }
    }

    match msg {
        WM_WINDOWPOSCHANGED | WM_ACTIVATE => {
            sync_video_underlay_to_ui(hwnd);
        }
        WM_DESTROY => {
            let vid = SLAVE_VIDEO_HWND.swap(0, Ordering::SeqCst);
            MASTER_UI_HWND.store(0, Ordering::SeqCst);
            let orig = ORIG_UI_WNDPROC.swap(0, Ordering::SeqCst);
            if orig != 0 {
                unsafe {
                    let _ = SetWindowLongPtrW(hwnd, GWLP_WNDPROC, orig);
                }
            }
            if vid != 0 {
                unsafe {
                    let vh = HWND(vid as *mut c_void);
                    let _ = ShowWindow(vh, SW_HIDE);
                    let _ = DestroyWindow(vh);
                }
            }
        }
        _ => {}
    }
    res
}

/// Install a lightweight single-window Win32 subclass hook (for Windows 7 SP1 / OpenGL single-layer
/// mode without `DualLayerHdrHost`) so Super Taskbar buttons (`WM_COMMAND` / `TaskbarButtonCreated`),
/// magnetic edge snap (`WM_MOVING`), and embedded app icons work identically to D3D11 dual-layer mode.
pub fn install_single_layer_hook(ui_hwnd_raw: isize, edge_snap: bool) {
    if ui_hwnd_raw == 0 {
        return;
    }
    EDGE_SNAP_ENABLED.store(edge_snap, Ordering::Relaxed);
    let ui_hwnd = HWND(ui_hwnd_raw as *mut c_void);
    apply_hwnd_app_icons(ui_hwnd);
    unsafe {
        let hook_ptr = single_layer_subclass_proc as *const () as usize as isize;
        let prev = SetWindowLongPtrW(ui_hwnd, GWLP_WNDPROC, hook_ptr);
        if prev != 0 && prev != hook_ptr {
            ORIG_UI_WNDPROC.store(prev, Ordering::SeqCst);
        }
    }
}

unsafe extern "system" fn single_layer_subclass_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    if msg == taskbar_created_msg_id() && msg != 0 {
        notify_taskbar_button_created();
    }
    match msg {
        WM_COMMAND if handle_taskbar_wm_command(wparam.0) => {
            unsafe {
                let _ = InvalidateRect(Some(hwnd), None, false);
            }
            return LRESULT(0);
        }
        WM_CANDY_START_GEOM_TIMER => {
            window_anim::handle_start_geom_timer(hwnd);
            return LRESULT(0);
        }
        WM_TIMER => {
            if window_anim::handle_anim_timer_tick(hwnd, wparam.0, 0) {
                return LRESULT(0);
            }
        }
        WM_ENTERSIZEMOVE | WM_SIZING => window_anim::cancel_geom_anim(hwnd),
        WM_EXITSIZEMOVE => {
            window_anim::record_manual_size_move_exit(hwnd, AUDIO_MIN_SIZE_MODE.load(Ordering::Relaxed))
        }
        WM_DISPLAYCHANGE => handle_display_change_clamp(hwnd),
        _ => {}
    }
    if msg == WM_ENTERSIZEMOVE {
        LAST_MOVING_X.store(i32::MIN, Ordering::Relaxed);
        LAST_MOVING_Y.store(i32::MIN, Ordering::Relaxed);
    }
    if msg == WM_MOVING && lparam.0 != 0 && EDGE_SNAP_ENABLED.load(Ordering::Relaxed) {
        apply_magnetic_snap_wm_moving(hwnd, lparam);
    }

    let orig_raw = ORIG_UI_WNDPROC.load(Ordering::SeqCst);
    let res = if orig_raw != 0 {
        let orig_fn: WNDPROC = unsafe { std::mem::transmute(orig_raw) };
        unsafe { CallWindowProcW(orig_fn, hwnd, msg, wparam, lparam) }
    } else {
        unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) }
    };

    if msg == WM_GETMINMAXINFO && lparam.0 != 0 && AUDIO_MIN_SIZE_MODE.load(Ordering::Relaxed) {
        unsafe {
            let mmi = &mut *(lparam.0 as *mut MINMAXINFO);
            mmi.ptMinTrackSize.x = 320;
            mmi.ptMinTrackSize.y = 56;
        }
    }

    if msg == WM_DESTROY {
        let orig = ORIG_UI_WNDPROC.swap(0, Ordering::SeqCst);
        if orig != 0 {
            unsafe {
                let _ = SetWindowLongPtrW(hwnd, GWLP_WNDPROC, orig);
            }
        }
    }
    res
}

fn apply_magnetic_snap_wm_moving(hwnd: HWND, lparam: LPARAM) {
    let rc = unsafe { &mut *(lparam.0 as *mut RECT) };
    let alt_down = unsafe { (GetAsyncKeyState(i32::from(VK_MENU.0)) as u16 & 0x8000) != 0 };
    let scale = (dpi_for_window(hwnd).max(96) as f32) / 96.0;
    // The unified shell dynamically sizes the Mini Bar window to its exact visible capsule bounds
    // (`58dp`/`108dp`/`238dp`/`286dp`) rather than using a fixed 286dp region-clipped HWND, so
    // visible insets are zero while Mini transparent chrome is active.
    let (inset_l, inset_t, inset_r, inset_b) =
        if MINI_TRANSPARENT_CHROME_ACTIVE.load(Ordering::Acquire) {
            (0, 0, 0, 0)
        } else {
            unsafe {
                let mut wr = RECT::default();
                let mut ext = RECT::default();
                if GetWindowRect(hwnd, &mut wr).is_ok()
                    && DwmGetWindowAttribute(
                        hwnd,
                        DWMWA_EXTENDED_FRAME_BOUNDS,
                        (&mut ext as *mut RECT).cast(),
                        size_of::<RECT>() as u32,
                    )
                    .is_ok()
                {
                    (
                        (ext.left - wr.left).max(0),
                        (ext.top - wr.top).max(0),
                        (wr.right - ext.right).max(0),
                        (wr.bottom - ext.bottom).max(0),
                    )
                } else {
                    (0, 0, 0, 0)
                }
            }
        };
    let vis_l = rc.left + inset_l;
    let vis_t = rc.top + inset_t;
    let vis_r = rc.right - inset_r;
    let vis_b = rc.bottom - inset_b;
    let cx = (vis_l + vis_r) / 2;
    let cy = (vis_t + vis_b) / 2;
    let work = query_work_area_at(cx, cy);
    let prev_x = LAST_MOVING_X.swap(vis_l, Ordering::Relaxed);
    let prev_y = LAST_MOVING_Y.swap(vis_t, Ordering::Relaxed);
    let dx = if prev_x == i32::MIN { 0 } else { vis_l - prev_x };
    let dy = if prev_y == i32::MIN { 0 } else { vis_t - prev_y };
    let has_adjacent_monitor = unsafe { GetSystemMetrics(SM_CMONITORS) > 1 };
    let snapped = compute_magnetic_snap(
        RectPx {
            left: vis_l,
            top: vis_t,
            right: vis_r,
            bottom: vis_b,
        },
        work,
        scale,
        dx,
        dy,
        has_adjacent_monitor,
        alt_down,
    );
    rc.left = snapped.left - inset_l;
    rc.top = snapped.top - inset_t;
    rc.right = snapped.right + inset_r;
    rc.bottom = snapped.bottom + inset_b;
}

unsafe extern "system" fn video_underlay_wndproc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) }
}

fn clamp_rect_to_work(
    rect: RECT,
    work: RECT,
    min_w: i32,
    min_h: i32,
) -> (i32, i32, i32, i32) {
    let work_w = (work.right - work.left).max(1);
    let work_h = (work.bottom - work.top).max(1);
    let eff_min_w = min_w.min(work_w);
    let eff_min_h = min_h.min(work_h);
    let mut w = (rect.right - rect.left).max(eff_min_w);
    let mut h = (rect.bottom - rect.top).max(eff_min_h);
    if w > work_w || h > work_h {
        let scale = (work_w as f32 / w as f32).min(work_h as f32 / h as f32);
        w = ((w as f32 * scale).round() as i32).clamp(eff_min_w, work_w);
        h = ((h as f32 * scale).round() as i32).clamp(eff_min_h, work_h);
    }
    let nl = rect.left.clamp(work.left, (work.right - w).max(work.left));
    let nt = rect.top.clamp(work.top, (work.bottom - h).max(work.top));
    (nl, nt, w, h)
}

fn handle_display_change_clamp(hwnd: HWND) {
    unsafe {
        if IsIconic(hwnd).as_bool()
            || !IsWindowVisible(hwnd).as_bool()
            || FULLSCREEN_CHROME_ACTIVE.load(Ordering::Relaxed)
            || AUDIO_MIN_SIZE_MODE.load(Ordering::Relaxed)
        {
            return;
        }
        let hmon = MonitorFromWindow(hwnd, MONITOR_DEFAULTTONEAREST);
        let mut mi = MONITORINFO {
            cbSize: size_of::<MONITORINFO>() as u32,
            ..Default::default()
        };
        if !GetMonitorInfoW(hmon, &mut mi).as_bool() {
            return;
        }
        let dpi = dpi_for_window(hwnd).max(96);
        let frame_pad = ui_frame_pad(dpi);

        if WORK_MAXIMIZED.load(Ordering::Acquire) {
            let l = mi.rcWork.left - frame_pad;
            let t = mi.rcWork.top;
            let w = (mi.rcWork.right - mi.rcWork.left) + frame_pad * 2;
            let h = (mi.rcWork.bottom - mi.rcWork.top) + frame_pad;
            window_anim::schedule_outer_rect_resize(hwnd.0 as isize, l, t, w, h, 0);
            return;
        }
        if IsZoomed(hwnd).as_bool() {
            return;
        }
        let mut cur = RECT::default();
        if GetWindowRect(hwnd, &mut cur).is_err() {
            return;
        }
        let vis = RECT {
            left: cur.left + frame_pad,
            top: cur.top,
            right: cur.right - frame_pad,
            bottom: cur.bottom - frame_pad,
        };
        let out_of_bounds = vis.left < mi.rcWork.left
            || vis.top < mi.rcWork.top
            || vis.right > mi.rcWork.right
            || vis.bottom > mi.rcWork.bottom;
        if out_of_bounds {
            let scale = dpi as f32 / 96.0;
            let min_w = (480.0 * scale).round() as i32;
            let min_h = (270.0 * scale).round() as i32;
            let (cl, ct, cw, ch) = clamp_rect_to_work(vis, mi.rcWork, min_w, min_h);
            window_anim::schedule_outer_rect_resize(
                hwnd.0 as isize,
                cl - frame_pad,
                ct,
                cw + frame_pad * 2,
                ch + frame_pad,
                0,
            );
        }
    }
}

fn handle_toggle_work_maximize(hwnd: HWND) {
    unsafe {
        if IsZoomed(hwnd).as_bool() {
            let _ = ShowWindow(hwnd, SW_RESTORE);
            WORK_MAXIMIZED.store(false, Ordering::Release);
            sync_video_underlay_to_ui(hwnd);
            return;
        }
        let hmon = MonitorFromWindow(hwnd, MONITOR_DEFAULTTONEAREST);
        let mut mi = MONITORINFO {
            cbSize: size_of::<MONITORINFO>() as u32,
            ..Default::default()
        };
        let has_mi = GetMonitorInfoW(hmon, &mut mi).as_bool();
        let dpi = dpi_for_window(hwnd).max(96);
        let frame_pad = ui_frame_pad(dpi);

        if WORK_MAXIMIZED.load(Ordering::Acquire) {
            WORK_MAXIMIZED.store(false, Ordering::Release);
            if is_win11_or_later() {
                let corner: DWM_WINDOW_CORNER_PREFERENCE = DWMWCP_ROUND;
                let _ = DwmSetWindowAttribute(
                    hwnd,
                    DWMWA_WINDOW_CORNER_PREFERENCE,
                    (&corner as *const DWM_WINDOW_CORNER_PREFERENCE).cast(),
                    size_of::<DWM_WINDOW_CORNER_PREFERENCE>() as u32,
                );
            }
            let sl = SAVED_MAX_L.load(Ordering::Relaxed);
            let st = SAVED_MAX_T.load(Ordering::Relaxed);
            let sr = SAVED_MAX_R.load(Ordering::Relaxed);
            let sb = SAVED_MAX_B.load(Ordering::Relaxed);
            let (nl, nt, nw, nh) = if has_mi {
                let scale = dpi as f32 / 96.0;
                let min_w = (480.0 * scale).round() as i32;
                let min_h = (270.0 * scale).round() as i32;
                if sr - sl > frame_pad * 2 + 200 && sb - st > frame_pad + 150 {
                    let vis = RECT {
                        left: sl + frame_pad,
                        top: st,
                        right: sr - frame_pad,
                        bottom: sb - frame_pad,
                    };
                    let (cl, ct, cw, ch) = clamp_rect_to_work(vis, mi.rcWork, min_w, min_h);
                    (cl - frame_pad, ct, cw + frame_pad * 2, ch + frame_pad)
                } else {
                    let work_w = (mi.rcWork.right - mi.rcWork.left).max(min_w);
                    let work_h = (mi.rcWork.bottom - mi.rcWork.top).max(min_h);
                    let cw = ((work_w as f32 * 0.72).round() as i32).clamp(min_w, work_w);
                    let ch = ((cw as f32 * 9.0 / 16.0).round() as i32).clamp(min_h, work_h);
                    let cl = mi.rcWork.left + (work_w - cw) / 2;
                    let ct = mi.rcWork.top + (work_h - ch) / 2;
                    (cl - frame_pad, ct, cw + frame_pad * 2, ch + frame_pad)
                }
            } else {
                (sl, st, (sr - sl).max(480), (sb - st).max(270))
            };
            // Single-frame atomic SetWindowPos avoids multi-step D3D11 swapchain recreate edge flash!
            window_anim::schedule_outer_rect_resize(hwnd.0 as isize, nl, nt, nw, nh, 0);
        } else {
            let mut cur = RECT::default();
            if GetWindowRect(hwnd, &mut cur).is_ok() {
                if has_mi {
                    let scale = dpi as f32 / 96.0;
                    let min_w = (480.0 * scale).round() as i32;
                    let min_h = (270.0 * scale).round() as i32;
                    let vis = RECT {
                        left: cur.left + frame_pad,
                        top: cur.top,
                        right: cur.right - frame_pad,
                        bottom: cur.bottom - frame_pad,
                    };
                    let (cl, ct, cw, ch) = clamp_rect_to_work(vis, mi.rcWork, min_w, min_h);
                    SAVED_MAX_L.store(cl - frame_pad, Ordering::Relaxed);
                    SAVED_MAX_T.store(ct, Ordering::Relaxed);
                    SAVED_MAX_R.store(cl + cw + frame_pad, Ordering::Relaxed);
                    SAVED_MAX_B.store(ct + ch + frame_pad, Ordering::Relaxed);
                } else {
                    SAVED_MAX_L.store(cur.left, Ordering::Relaxed);
                    SAVED_MAX_T.store(cur.top, Ordering::Relaxed);
                    SAVED_MAX_R.store(cur.right, Ordering::Relaxed);
                    SAVED_MAX_B.store(cur.bottom, Ordering::Relaxed);
                }
            }
            if has_mi {
                WORK_MAXIMIZED.store(true, Ordering::Release);
                if is_win11_or_later() {
                    let corner: DWM_WINDOW_CORNER_PREFERENCE = DWMWCP_DONOTROUND;
                    let _ = DwmSetWindowAttribute(
                        hwnd,
                        DWMWA_WINDOW_CORNER_PREFERENCE,
                        (&corner as *const DWM_WINDOW_CORNER_PREFERENCE).cast(),
                        size_of::<DWM_WINDOW_CORNER_PREFERENCE>() as u32,
                    );
                }
                // Compensate Win11 invisible DWM resize frame so visible edges sit 0px flush with rcWork.
                let l = mi.rcWork.left - frame_pad;
                let t = mi.rcWork.top;
                let w = (mi.rcWork.right - mi.rcWork.left) + frame_pad * 2;
                let h = (mi.rcWork.bottom - mi.rcWork.top) + frame_pad;
                // Single-frame atomic SetWindowPos avoids multi-step D3D11 swapchain recreate edge flash!
                window_anim::schedule_outer_rect_resize(hwnd.0 as isize, l, t, w, h, 0);
            }
        }
        sync_video_underlay_to_ui(hwnd);
    }
}
