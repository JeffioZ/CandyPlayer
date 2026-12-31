//! Windows Super Taskbar (`ITaskbarList3`):
//! - Taskbar progress bar (`TBPF_NORMAL` playing / `TBPF_PAUSED` amber / `TBPF_NOPROGRESS` idle)
//! - Taskbar overlay status badge (`SetOverlayIcon`: Mineral Cobalt Play / Semantic Amber Pause, 32x32 4x4 SSAA ARGB)
//! - Hover preview Thumbnail Toolbar (`ThumbBarAddButtons` / `ThumbBarUpdateButtons`: Prev, Play/Pause, Next)
//!   with theme-adaptive Windows 11 Fluent glyphs, localized tooltips, and Explorer restart recovery.

use crate::TaskbarPlaybackState;
use parking_lot::Mutex;
use std::cell::RefCell;
use std::collections::VecDeque;
use std::ffi::c_void;
use std::sync::OnceLock;
use std::sync::atomic::{AtomicBool, Ordering};
use windows::Win32::Foundation::HWND;
use windows::Win32::Graphics::Gdi::{
    BI_RGB, BITMAPINFO, BITMAPINFOHEADER, CreateBitmap, CreateDIBSection, DIB_RGB_COLORS,
    DeleteObject, HBITMAP,
};
use windows::Win32::System::Com::{
    CLSCTX_INPROC_SERVER, COINIT_APARTMENTTHREADED, CoCreateInstance, CoInitializeEx,
    CoUninitialize,
};
use windows::Win32::System::Registry::{HKEY_CURRENT_USER, RRF_RT_REG_DWORD, RegGetValueW};
use windows::Win32::UI::Shell::{
    ITaskbarList3, TBPF_NOPROGRESS, TBPF_NORMAL, TBPF_PAUSED, THB_FLAGS, THB_ICON, THB_TOOLTIP,
    THBF_DISABLED, THBF_ENABLED, THBN_CLICKED, THUMBBUTTON, TaskbarList,
};
use windows::Win32::UI::WindowsAndMessaging::{
    CreateIconIndirect, DestroyIcon, HICON, ICONINFO, RegisterWindowMessageW,
};
use windows::core::{PCWSTR, w};

pub const THUMB_BTN_PREV: u32 = 0x5101;
pub const THUMB_BTN_PLAY_PAUSE: u32 = 0x5102;
pub const THUMB_BTN_NEXT: u32 = 0x5103;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TaskbarCommand {
    Prev,
    TogglePlayPause,
    Next,
}

static PENDING_COMMANDS: Mutex<VecDeque<TaskbarCommand>> = Mutex::new(VecDeque::new());
static TASKBAR_REINIT_REQUESTED: AtomicBool = AtomicBool::new(false);
static TASKBAR_CREATED_MSG: OnceLock<u32> = OnceLock::new();

/// Registered Win32 `"TaskbarButtonCreated"` message ID (sent on startup and after Explorer restarts).
pub fn taskbar_created_msg_id() -> u32 {
    *TASKBAR_CREATED_MSG.get_or_init(|| unsafe {
        RegisterWindowMessageW(w!("TaskbarButtonCreated"))
    })
}

/// Mark thumbnail toolbar for re-registration when Windows Explorer recreates the taskbar button.
pub fn notify_taskbar_button_created() {
    TASKBAR_REINIT_REQUESTED.store(true, Ordering::Release);
}

/// Intercept `WM_COMMAND` with `HIWORD(wparam) == THBN_CLICKED` from `ui_master_subclass_proc`.
pub fn handle_taskbar_wm_command(wparam: usize) -> bool {
    let hi = ((wparam >> 16) & 0xFFFF) as u32;
    if hi != THBN_CLICKED {
        return false;
    }
    let id = (wparam & 0xFFFF) as u32;
    let cmd = match id {
        THUMB_BTN_PREV => TaskbarCommand::Prev,
        THUMB_BTN_PLAY_PAUSE => TaskbarCommand::TogglePlayPause,
        THUMB_BTN_NEXT => TaskbarCommand::Next,
        _ => return false,
    };
    PENDING_COMMANDS.lock().push_back(cmd);
    true
}

/// Drain pending taskbar thumbnail toolbar clicks on the UI loop (safe outside Win32 subclass proc).
pub fn drain_taskbar_commands() -> Vec<TaskbarCommand> {
    let mut q = PENDING_COMMANDS.lock();
    q.drain(..).collect()
}

struct TaskbarIcons {
    overlay_play: HICON,
    overlay_pause: HICON,
    thumb_prev: HICON,
    thumb_prev_disabled: HICON,
    thumb_play: HICON,
    thumb_play_disabled: HICON,
    thumb_pause: HICON,
    thumb_next: HICON,
    thumb_next_disabled: HICON,
}

impl TaskbarIcons {
    fn build() -> Self {
        let light_taskbar = is_windows_light_taskbar();
        let glyph_rgb = if light_taskbar {
            (26u8, 29u8, 36u8)
        } else {
            (243u8, 246u8, 252u8)
        };
        Self {
            overlay_play: create_overlay_badge_icon((59, 130, 246), (29, 78, 216), true),
            overlay_pause: create_overlay_badge_icon((245, 158, 11), (217, 119, 6), false),
            thumb_prev: create_thumb_glyph_icon(ThumbGlyph::Prev, glyph_rgb, 1.0),
            thumb_prev_disabled: create_thumb_glyph_icon(ThumbGlyph::Prev, glyph_rgb, 0.34),
            thumb_play: create_thumb_glyph_icon(ThumbGlyph::Play, glyph_rgb, 1.0),
            thumb_play_disabled: create_thumb_glyph_icon(ThumbGlyph::Play, glyph_rgb, 0.34),
            thumb_pause: create_thumb_glyph_icon(ThumbGlyph::Pause, glyph_rgb, 1.0),
            thumb_next: create_thumb_glyph_icon(ThumbGlyph::Next, glyph_rgb, 1.0),
            thumb_next_disabled: create_thumb_glyph_icon(ThumbGlyph::Next, glyph_rgb, 0.34),
        }
    }
}

impl Drop for TaskbarIcons {
    fn drop(&mut self) {
        unsafe {
            for icon in [
                self.overlay_play,
                self.overlay_pause,
                self.thumb_prev,
                self.thumb_prev_disabled,
                self.thumb_play,
                self.thumb_play_disabled,
                self.thumb_pause,
                self.thumb_next,
                self.thumb_next_disabled,
            ] {
                if !icon.0.is_null() {
                    let _ = DestroyIcon(icon);
                }
            }
        }
    }
}

struct CachedTaskbar {
    taskbar: Option<ITaskbarList3>,
    com_initialized: bool,
    icons: TaskbarIcons,
    thumbbar_added: bool,
    last_state: Option<TaskbarPlaybackState>,
    last_has_prev_next: Option<bool>,
    last_permille: Option<u64>,
}

impl CachedTaskbar {
    fn init() -> Self {
        unsafe {
            let com_initialized = CoInitializeEx(None, COINIT_APARTMENTTHREADED).is_ok();
            let taskbar = CoCreateInstance::<_, ITaskbarList3>(
                &TaskbarList,
                None,
                CLSCTX_INPROC_SERVER,
            )
            .ok()
            .inspect(|tb| {
                let _ = tb.HrInit();
            });
            Self {
                taskbar,
                com_initialized,
                icons: TaskbarIcons::build(),
                thumbbar_added: false,
                last_state: None,
                last_has_prev_next: None,
                last_permille: None,
            }
        }
    }

    fn build_thumb_buttons(&self, state: TaskbarPlaybackState, has_prev_next: bool) -> [THUMBBUTTON; 3] {
        let media_loaded = state != TaskbarPlaybackState::NoProgress;
        let is_playing = state == TaskbarPlaybackState::NormalPlaying;
        let nav_enabled = media_loaded && has_prev_next;
        let nav_flags = if nav_enabled {
            THBF_ENABLED
        } else {
            THBF_DISABLED
        };
        let play_flags = if media_loaded {
            THBF_ENABLED
        } else {
            THBF_DISABLED
        };
        [
            make_thumb_button(
                THUMB_BTN_PREV,
                if nav_enabled {
                    self.icons.thumb_prev
                } else {
                    self.icons.thumb_prev_disabled
                },
                "上一项",
                nav_flags,
            ),
            make_thumb_button(
                THUMB_BTN_PLAY_PAUSE,
                if !media_loaded {
                    self.icons.thumb_play_disabled
                } else if is_playing {
                    self.icons.thumb_pause
                } else {
                    self.icons.thumb_play
                },
                if is_playing { "暂停" } else { "播放" },
                play_flags,
            ),
            make_thumb_button(
                THUMB_BTN_NEXT,
                if nav_enabled {
                    self.icons.thumb_next
                } else {
                    self.icons.thumb_next_disabled
                },
                "下一项",
                nav_flags,
            ),
        ]
    }
}

impl Drop for CachedTaskbar {
    fn drop(&mut self) {
        self.taskbar = None;
        if self.com_initialized {
            unsafe {
                CoUninitialize();
            }
        }
    }
}

thread_local! {
    static TASKBAR_CACHE: RefCell<Option<CachedTaskbar>> = const { RefCell::new(None) };
}

pub fn update_taskbar_progress(
    hwnd_raw: isize,
    state: TaskbarPlaybackState,
    position_sec: f64,
    duration_sec: f64,
) {
    update_taskbar_state(hwnd_raw, state, position_sec, duration_sec, false);
}

/// Sync Windows Super Taskbar progress bar, status overlay badge, and hover thumbnail playback toolbar.
pub fn update_taskbar_state(
    hwnd_raw: isize,
    state: TaskbarPlaybackState,
    position_sec: f64,
    duration_sec: f64,
    has_prev_next: bool,
) {
    if hwnd_raw == 0 {
        return;
    }
    let hwnd = HWND(hwnd_raw as *mut c_void);
    let reinit = TASKBAR_REINIT_REQUESTED.swap(false, Ordering::AcqRel);

    TASKBAR_CACHE.with(|cell| {
        let mut slot = cell.borrow_mut();
        let cached = slot.get_or_insert_with(CachedTaskbar::init);
        if reinit {
            cached.icons = TaskbarIcons::build();
            cached.thumbbar_added = false;
            cached.last_state = None;
            cached.last_has_prev_next = None;
            cached.last_permille = None;
        }
        let Some(taskbar) = cached.taskbar.clone() else {
            return;
        };

        let state_changed = cached.last_state != Some(state);
        let nav_changed = cached.last_has_prev_next != Some(has_prev_next);

        unsafe {
            if !cached.thumbbar_added {
                let buttons = cached.build_thumb_buttons(state, has_prev_next);
                if taskbar.ThumbBarAddButtons(hwnd, &buttons).is_ok() {
                    cached.thumbbar_added = true;
                }
            } else if state_changed || nav_changed {
                let buttons = cached.build_thumb_buttons(state, has_prev_next);
                let _ = taskbar.ThumbBarUpdateButtons(hwnd, &buttons);
            }

            if state_changed {
                let flag = match state {
                    TaskbarPlaybackState::NoProgress => TBPF_NOPROGRESS,
                    TaskbarPlaybackState::NormalPlaying => TBPF_NORMAL,
                    TaskbarPlaybackState::PausedAmber => TBPF_PAUSED,
                };
                let _ = taskbar.SetProgressState(hwnd, flag);

                match state {
                    TaskbarPlaybackState::NormalPlaying => {
                        let _ = taskbar.SetOverlayIcon(hwnd, cached.icons.overlay_play, w!("正在播放"));
                    }
                    TaskbarPlaybackState::PausedAmber => {
                        let _ = taskbar.SetOverlayIcon(hwnd, cached.icons.overlay_pause, w!("已暂停"));
                    }
                    TaskbarPlaybackState::NoProgress => {
                        let _ = taskbar.SetOverlayIcon(hwnd, HICON::default(), PCWSTR::null());
                    }
                }
                cached.last_state = Some(state);
                cached.last_permille = None;
            }
            cached.last_has_prev_next = Some(has_prev_next);

            if state != TaskbarPlaybackState::NoProgress && duration_sec > 0.5 {
                let permille =
                    ((position_sec / duration_sec).clamp(0.0, 1.0) * 1000.0).round() as u64;
                if cached.last_permille != Some(permille) {
                    let _ = taskbar.SetProgressValue(hwnd, permille, 1000);
                    cached.last_permille = Some(permille);
                }
            }
        }
    });
}

fn make_thumb_button(
    id: u32,
    icon: HICON,
    tooltip: &str,
    flags: windows::Win32::UI::Shell::THUMBBUTTONFLAGS,
) -> THUMBBUTTON {
    let mut tip_buf = [0u16; 260];
    for (dst, src) in tip_buf[..259].iter_mut().zip(tooltip.encode_utf16()) {
        *dst = src;
    }
    THUMBBUTTON {
        dwMask: THB_ICON | THB_TOOLTIP | THB_FLAGS,
        iId: id,
        iBitmap: 0,
        hIcon: icon,
        szTip: tip_buf,
        dwFlags: flags,
    }
}

fn is_windows_light_taskbar() -> bool {
    let mut val: u32 = 0;
    let mut size = std::mem::size_of::<u32>() as u32;
    let status = unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            w!(r"Software\Microsoft\Windows\CurrentVersion\Themes\Personalize"),
            w!("SystemUsesLightTheme"),
            RRF_RT_REG_DWORD,
            None,
            Some((&mut val as *mut u32).cast()),
            Some(&mut size),
        )
    };
    status.is_ok() && val != 0
}

#[derive(Clone, Copy)]
enum ThumbGlyph {
    Prev,
    Play,
    Pause,
    Next,
}

/// Render a jewel-like 32x32 4x4-supersampled Windows 11 Fluent circular status badge
/// with subtle vertical depth sheen, crisp translucent outer hairline, and rounded-corner SDF glyph.
fn create_overlay_badge_icon(top_rgb: (u8, u8, u8), bot_rgb: (u8, u8, u8), is_play: bool) -> HICON {
    let mut bgra = vec![0u8; 32 * 32 * 4];
    for y in 0..32 {
        for x in 0..32 {
            let mut acc_r = 0.0f32;
            let mut acc_g = 0.0f32;
            let mut acc_b = 0.0f32;
            let mut acc_a = 0.0f32;
            for sy in 0..4 {
                for sx in 0..4 {
                    let px = x as f32 + (sx as f32 + 0.5) * 0.25;
                    let py = y as f32 + (sy as f32 + 0.5) * 0.25;
                    let d = (px - 16.0).hypot(py - 16.0);
                    if d <= 15.0 {
                        let in_glyph = if is_play {
                            point_in_rounded_triangle(
                                px,
                                py,
                                (12.6, 11.6),
                                (12.6, 20.4),
                                (20.2, 16.0),
                                1.3,
                            )
                        } else {
                            point_in_rounded_rect(px, py, 11.7, 11.1, 14.5, 20.9, 1.35)
                                || point_in_rounded_rect(px, py, 17.5, 11.1, 20.3, 20.9, 1.35)
                        };
                        let (r, g, b, a) = if in_glyph {
                            (255.0, 255.0, 255.0, 1.0)
                        } else if d <= 13.7 {
                            let t = ((py - 2.3) / 27.4).clamp(0.0, 1.0);
                            let fr = f32::from(top_rgb.0) + (f32::from(bot_rgb.0) - f32::from(top_rgb.0)) * t;
                            let fg = f32::from(top_rgb.1) + (f32::from(bot_rgb.1) - f32::from(top_rgb.1)) * t;
                            let fb = f32::from(top_rgb.2) + (f32::from(bot_rgb.2) - f32::from(top_rgb.2)) * t;
                            (fr, fg, fb, 1.0)
                        } else {
                            // Crisp subtle frosted hairline separates cleanly on both dark taskbars & bright icons.
                            (236.0, 242.0, 252.0, 0.52)
                        };
                        acc_r += r * a;
                        acc_g += g * a;
                        acc_b += b * a;
                        acc_a += a;
                    }
                }
            }
            let cov = acc_a / 16.0;
            if cov > 1e-4 {
                let off = (y * 32 + x) * 4;
                bgra[off] = (acc_b / acc_a).clamp(0.0, 255.0).round() as u8;
                bgra[off + 1] = (acc_g / acc_a).clamp(0.0, 255.0).round() as u8;
                bgra[off + 2] = (acc_r / acc_a).clamp(0.0, 255.0).round() as u8;
                bgra[off + 3] = (cov * 255.0).clamp(0.0, 255.0).round() as u8;
            }
        }
    }
    create_argb_hicon_32(&bgra)
}

/// Render a 32x32 4x4-supersampled ARGB Fluent transport glyph for Windows 11 Taskbar Thumbnail Toolbar.
/// `alpha_scale` enables crisp visual distinction between enabled (`1.0`) and disabled (`0.34`) button states.
fn create_thumb_glyph_icon(glyph: ThumbGlyph, rgb: (u8, u8, u8), alpha_scale: f32) -> HICON {
    let mut bgra = vec![0u8; 32 * 32 * 4];
    for y in 0..32 {
        for x in 0..32 {
            let mut hits = 0u32;
            for sy in 0..4 {
                for sx in 0..4 {
                    let px = x as f32 + (sx as f32 + 0.5) * 0.25;
                    let py = y as f32 + (sy as f32 + 0.5) * 0.25;
                    let inside = match glyph {
                        ThumbGlyph::Prev => {
                            point_in_rounded_rect(px, py, 9.2, 9.8, 11.4, 22.2, 1.05)
                                || point_in_rounded_triangle(
                                    px,
                                    py,
                                    (21.8, 10.6),
                                    (21.8, 21.4),
                                    (13.4, 16.0),
                                    1.2,
                                )
                        }
                        ThumbGlyph::Play => point_in_rounded_triangle(
                            px,
                            py,
                            (11.8, 9.8),
                            (11.8, 22.2),
                            (22.0, 16.0),
                            1.45,
                        ),
                        ThumbGlyph::Pause => {
                            point_in_rounded_rect(px, py, 10.6, 9.6, 13.8, 22.4, 1.55)
                                || point_in_rounded_rect(px, py, 18.2, 9.6, 21.4, 22.4, 1.55)
                        }
                        ThumbGlyph::Next => {
                            point_in_rounded_triangle(
                                px,
                                py,
                                (10.2, 10.6),
                                (10.2, 21.4),
                                (18.6, 16.0),
                                1.2,
                            ) || point_in_rounded_rect(px, py, 20.6, 9.8, 22.8, 22.2, 1.05)
                        }
                    };
                    if inside {
                        hits += 1;
                    }
                }
            }
            if hits > 0 {
                let off = (y * 32 + x) * 4;
                bgra[off] = rgb.2;
                bgra[off + 1] = rgb.1;
                bgra[off + 2] = rgb.0;
                bgra[off + 3] = ((hits as f32 / 16.0) * alpha_scale * 255.0).clamp(0.0, 255.0).round() as u8;
            }
        }
    }
    create_argb_hicon_32(&bgra)
}

fn create_argb_hicon_32(bgra: &[u8]) -> HICON {
    let bmi = BITMAPINFO {
        bmiHeader: BITMAPINFOHEADER {
            biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
            biWidth: 32,
            biHeight: -32, // top-down DIB
            biPlanes: 1,
            biBitCount: 32,
            biCompression: BI_RGB.0,
            ..Default::default()
        },
        ..Default::default()
    };
    unsafe {
        let mut bits: *mut c_void = std::ptr::null_mut();
        let Ok(hbm_color) = CreateDIBSection(None, &bmi, DIB_RGB_COLORS, &mut bits, None, 0) else {
            return HICON::default();
        };
        if !bits.is_null() {
            std::ptr::copy_nonoverlapping(bgra.as_ptr(), bits.cast::<u8>(), bgra.len());
        }
        let hbm_mask: HBITMAP = CreateBitmap(32, 32, 1, 1, None);
        let ii = ICONINFO {
            fIcon: true.into(),
            xHotspot: 0,
            yHotspot: 0,
            hbmMask: hbm_mask,
            hbmColor: hbm_color,
        };
        let hicon = CreateIconIndirect(&ii).unwrap_or_default();
        let _ = DeleteObject(hbm_color.into());
        let _ = DeleteObject(hbm_mask.into());
        hicon
    }
}

fn point_in_rounded_rect(px: f32, py: f32, l: f32, t: f32, r: f32, b: f32, rad: f32) -> bool {
    let cx = (l + r) * 0.5;
    let cy = (t + b) * 0.5;
    let hx = (r - l) * 0.5 - rad;
    let hy = (b - t) * 0.5 - rad;
    let qx = ((px - cx).abs() - hx).max(0.0);
    let qy = ((py - cy).abs() - hy).max(0.0);
    qx.hypot(qy) <= rad
}

fn point_in_rounded_triangle(
    px: f32,
    py: f32,
    a: (f32, f32),
    b: (f32, f32),
    c: (f32, f32),
    rad: f32,
) -> bool {
    if point_in_triangle(px, py, a, b, c) {
        return true;
    }
    let d = dist_to_segment((px, py), a, b)
        .min(dist_to_segment((px, py), b, c))
        .min(dist_to_segment((px, py), c, a));
    d <= rad
}

fn dist_to_segment(p: (f32, f32), a: (f32, f32), b: (f32, f32)) -> f32 {
    let vx = b.0 - a.0;
    let vy = b.1 - a.1;
    let wx = p.0 - a.0;
    let wy = p.1 - a.1;
    let len_sq = vx * vx + vy * vy;
    let t = if len_sq < 1e-6 {
        0.0
    } else {
        ((wx * vx + wy * vy) / len_sq).clamp(0.0, 1.0)
    };
    let proj_x = a.0 + t * vx;
    let proj_y = a.1 + t * vy;
    (p.0 - proj_x).hypot(p.1 - proj_y)
}

fn point_in_triangle(px: f32, py: f32, a: (f32, f32), b: (f32, f32), c: (f32, f32)) -> bool {
    let sign = |p1: (f32, f32), p2: (f32, f32), p3: (f32, f32)| {
        (p1.0 - p3.0) * (p2.1 - p3.1) - (p2.0 - p3.0) * (p1.1 - p3.1)
    };
    let d1 = sign((px, py), a, b);
    let d2 = sign((px, py), b, c);
    let d3 = sign((px, py), c, a);
    let has_neg = (d1 < 0.0) || (d2 < 0.0) || (d3 < 0.0);
    let has_pos = (d1 > 0.0) || (d2 > 0.0) || (d3 > 0.0);
    !(has_neg && has_pos)
}
