//! Reusable native GPUI child window host for standalone tool, preference, and dialog windows
//! (`Settings`, `ContactSheet`, `GifSnap`, `OpenUrl`, `GoToTime`, `FolderImport`).
//!
//! Uses a transparent DirectComposition canvas (`WindowBackgroundAppearance::Transparent`) with
//! DWM border/transitions disabled on Windows so GPUI renders the rounded card, border, soft
//! shadow, and synchronized open (`185ms`) / close (`140ms`) animations atomically at 120Hz with
//! zero hollow-border residue and zero taskbar clutter.

use crate::app_shell::PlayerShell;
use crate::components::motion::{is_reduced_motion, motion_duration};
use crate::controller::ActivePopover;
use crate::overlays::{
    contact_sheet::render_contact_sheet_window_content,
    folder_import_modal::render_folder_import_window_content,
    gif_snap_modal::render_gif_snap_window_content,
    goto_time_modal::render_goto_time_window_content,
    open_url_modal::render_open_url_window_content,
};
use crate::settings::modal::render_settings_window_content;
use gpui::{
    Animation, AnimationExt as _, App, Bounds, BoxShadow, Context, Entity, FocusHandle, Focusable,
    InteractiveElement, IntoElement, KeyDownEvent, MouseButton, MouseMoveEvent, MouseUpEvent,
    ParentElement, Pixels, Render, SharedString, Size, Styled, TitlebarOptions, Window,
    WindowBackgroundAppearance, WindowBounds, WindowKind, WindowOptions, div, ease_out_quint, hsla,
    point, px, rgba, size,
};

// Generous transparent canvas margins (>= 2.25 * blur_radius + |offset|) so the Gaussian drop shadow
// decays smoothly to 0% alpha before reaching the OS window boundary (zero clipped rectangular halo).
const SHADOW_PAD_X: f32 = 36.0;
const SHADOW_PAD_TOP: f32 = 28.0;
const SHADOW_PAD_BOTTOM: f32 = 44.0;

pub const CHILD_CLOSE_ANIM_MS: u64 = 140;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ChildWindowKind {
    Settings,
    ContactSheet,
    GifSnap,
    OpenUrl,
    GoToTime,
    FolderImport,
}

pub struct ChildWindowSpec {
    pub title: &'static str,
    pub card_size: Size<Pixels>,
}

impl ChildWindowKind {
    pub fn from_popover(popover: ActivePopover) -> Option<Self> {
        match popover {
            ActivePopover::Settings => Some(Self::Settings),
            ActivePopover::ContactSheet => Some(Self::ContactSheet),
            ActivePopover::GifSnap => Some(Self::GifSnap),
            ActivePopover::OpenUrl => Some(Self::OpenUrl),
            ActivePopover::GoToTime => Some(Self::GoToTime),
            ActivePopover::FolderImport => Some(Self::FolderImport),
            _ => None,
        }
    }

    pub fn spec(self) -> ChildWindowSpec {
        match self {
            Self::Settings => ChildWindowSpec {
                title: "偏好设置 · CandyPlayer",
                card_size: size(px(780.0), px(540.0)),
            },
            Self::ContactSheet => ChildWindowSpec {
                title: "导出预览墙 · CandyPlayer",
                card_size: size(px(620.0), px(524.0)),
            },
            Self::GifSnap => ChildWindowSpec {
                title: "截取 GIF · CandyPlayer",
                card_size: size(px(460.0), px(398.0)),
            },
            Self::OpenUrl => ChildWindowSpec {
                title: "打开网络地址 · CandyPlayer",
                card_size: size(px(520.0), px(236.0)),
            },
            Self::GoToTime => ChildWindowSpec {
                title: "跳转时间 · CandyPlayer",
                card_size: size(px(420.0), px(244.0)),
            },
            Self::FolderImport => ChildWindowSpec {
                title: "导入文件夹 · CandyPlayer",
                card_size: size(px(496.0), px(284.0)),
            },
        }
    }
}

fn child_window_shadow() -> Vec<BoxShadow> {
    vec![
        BoxShadow {
            color: hsla(0.0, 0.0, 0.0, 0.30),
            offset: point(px(0.0), px(2.0)),
            blur_radius: px(6.0),
            spread_radius: px(0.0),
            inset: false,
        },
        BoxShadow {
            color: hsla(0.0, 0.0, 0.0, 0.44),
            offset: point(px(0.0), px(8.0)),
            blur_radius: px(16.0),
            spread_radius: px(0.0),
            inset: false,
        },
        BoxShadow {
            color: hsla(0.6, 0.25, 0.92, 0.09),
            offset: point(px(0.0), px(1.0)),
            blur_radius: px(0.0),
            spread_radius: px(0.0),
            inset: true,
        },
    ]
}

pub fn build_child_window_options(
    kind: ChildWindowKind,
    main_bounds: Option<Bounds<Pixels>>,
    cx: &App,
) -> WindowOptions {
    let spec = kind.spec();
    let total_w = f32::from(spec.card_size.width) + SHADOW_PAD_X * 2.0;
    let total_h = f32::from(spec.card_size.height) + SHADOW_PAD_TOP + SHADOW_PAD_BOTTOM;
    let total_size = size(px(total_w), px(total_h));

    let bounds = if let Some(mb) = main_bounds {
        let card_x = f32::from(mb.origin.x)
            + (f32::from(mb.size.width) - f32::from(spec.card_size.width)) * 0.5;
        let card_y = f32::from(mb.origin.y)
            + (f32::from(mb.size.height) - f32::from(spec.card_size.height)) * 0.5;
        let x = card_x - SHADOW_PAD_X;
        let y = card_y - SHADOW_PAD_TOP;
        Bounds::new(point(px(x), px(y)), total_size)
    } else {
        Bounds::centered(None, total_size, cx)
    };

    WindowOptions {
        window_bounds: Some(WindowBounds::Windowed(bounds)),
        titlebar: Some(TitlebarOptions {
            title: Some(spec.title.into()),
            appears_transparent: true,
            traffic_light_position: None,
        }),
        focus: true,
        show: false,
        kind: WindowKind::Normal,
        is_movable: true,
        is_resizable: false,
        is_minimizable: false,
        window_background: WindowBackgroundAppearance::Transparent,
        ..Default::default()
    }
}

/// Configure a child window on Windows before it is first mapped onto DWM:
/// 1. Bind `GWLP_HWNDPARENT` to the main player window & strip `WS_EX_APPWINDOW` (no taskbar button).
/// 2. Convert to a pure borderless `WS_POPUP` canvas so DWM draws zero native frame/shadow residue.
/// 3. Disable DWM's own window transitions (`DWMWA_TRANSITIONS_FORCEDISABLED`) so GPUI's GPU
///    open/close animations run cleanly without double-animation interference.
/// 4. Sync `HWND_TOPMOST` with the main window's pin state.
#[cfg(target_os = "windows")]
pub fn configure_child_window_chrome(window: &Window, owner_hwnd: Option<isize>, topmost: bool) {
    use raw_window_handle::{HasWindowHandle, RawWindowHandle};
    use windows::Win32::Foundation::HWND;
    use windows::Win32::Graphics::Dwm::{
        DWM_WINDOW_CORNER_PREFERENCE, DWMWA_BORDER_COLOR, DWMWA_COLOR_NONE,
        DWMWA_TRANSITIONS_FORCEDISABLED, DWMWA_WINDOW_CORNER_PREFERENCE, DWMWCP_DONOTROUND,
        DwmSetWindowAttribute,
    };
    use windows::Win32::UI::WindowsAndMessaging::{
        GWL_EXSTYLE, GWL_STYLE, GWLP_HWNDPARENT, GetWindowLongPtrW, HWND_NOTOPMOST, HWND_TOPMOST,
        SWP_FRAMECHANGED, SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE, SetWindowLongPtrW, SetWindowPos,
        WS_BORDER, WS_CAPTION, WS_EX_APPWINDOW, WS_MAXIMIZEBOX, WS_MINIMIZEBOX, WS_POPUP,
        WS_SYSMENU, WS_THICKFRAME,
    };

    let Ok(handle) = HasWindowHandle::window_handle(window) else {
        return;
    };
    let RawWindowHandle::Win32(win32) = handle.as_raw() else {
        return;
    };
    let hwnd = HWND(win32.hwnd.get() as *mut std::ffi::c_void);
    let insert_after = if topmost { HWND_TOPMOST } else { HWND_NOTOPMOST };
    unsafe {
        if let Some(owner) = owner_hwnd
            && owner != 0
        {
            SetWindowLongPtrW(hwnd, GWLP_HWNDPARENT, owner);
        }

        let style = GetWindowLongPtrW(hwnd, GWL_STYLE);
        let strip_style = (WS_CAPTION.0
            | WS_THICKFRAME.0
            | WS_SYSMENU.0
            | WS_MINIMIZEBOX.0
            | WS_MAXIMIZEBOX.0
            | WS_BORDER.0) as isize;
        let new_style = (style & !strip_style) | (WS_POPUP.0 as isize);
        if new_style != style {
            SetWindowLongPtrW(hwnd, GWL_STYLE, new_style);
        }

        let ex_style = GetWindowLongPtrW(hwnd, GWL_EXSTYLE);
        let new_ex = ex_style & !(WS_EX_APPWINDOW.0 as isize);
        if new_ex != ex_style {
            SetWindowLongPtrW(hwnd, GWL_EXSTYLE, new_ex);
        }

        let border_none = DWMWA_COLOR_NONE;
        let _ = DwmSetWindowAttribute(
            hwnd,
            DWMWA_BORDER_COLOR,
            (&border_none as *const u32).cast(),
            std::mem::size_of::<u32>() as u32,
        );
        let no_round: DWM_WINDOW_CORNER_PREFERENCE = DWMWCP_DONOTROUND;
        let _ = DwmSetWindowAttribute(
            hwnd,
            DWMWA_WINDOW_CORNER_PREFERENCE,
            (&no_round as *const DWM_WINDOW_CORNER_PREFERENCE).cast(),
            std::mem::size_of::<DWM_WINDOW_CORNER_PREFERENCE>() as u32,
        );
        let disable_transitions: u32 = 1;
        let _ = DwmSetWindowAttribute(
            hwnd,
            DWMWA_TRANSITIONS_FORCEDISABLED,
            (&disable_transitions as *const u32).cast(),
            std::mem::size_of::<u32>() as u32,
        );

        let _ = SetWindowPos(
            hwnd,
            Some(insert_after),
            0,
            0,
            0,
            0,
            SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_FRAMECHANGED,
        );
    }
}

#[cfg(target_os = "macos")]
pub fn configure_child_window_chrome(window: &Window, owner_hwnd: Option<isize>, topmost: bool) {
    use raw_window_handle::{HasWindowHandle, RawWindowHandle};
    let Ok(handle) = HasWindowHandle::window_handle(window) else {
        return;
    };
    let RawWindowHandle::AppKit(appkit) = handle.as_raw() else {
        return;
    };
    candy_platform::macos::video_host::configure_child_window_chrome(
        appkit.ns_view.as_ptr() as isize,
        owner_hwnd,
        topmost,
    );
}

#[cfg(not(any(target_os = "windows", target_os = "macos")))]
pub fn configure_child_window_chrome(_window: &Window, _owner_hwnd: Option<isize>, _topmost: bool) {}

/// Sync a child window's OS Z-order (`HWND_TOPMOST` / `HWND_NOTOPMOST`) with the main window's
/// pin state so child dialogs are never trapped underneath an always-on-top player window.
#[cfg(target_os = "windows")]
pub fn sync_child_window_topmost(window: &Window, topmost: bool) {
    use raw_window_handle::{HasWindowHandle, RawWindowHandle};
    use windows::Win32::Foundation::HWND;
    use windows::Win32::UI::WindowsAndMessaging::{
        HWND_NOTOPMOST, HWND_TOPMOST, SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE, SetWindowPos,
    };

    let Ok(handle) = HasWindowHandle::window_handle(window) else {
        return;
    };
    let RawWindowHandle::Win32(win32) = handle.as_raw() else {
        return;
    };
    let hwnd = HWND(win32.hwnd.get() as *mut std::ffi::c_void);
    let insert_after = if topmost { HWND_TOPMOST } else { HWND_NOTOPMOST };
    unsafe {
        let _ = SetWindowPos(
            hwnd,
            Some(insert_after),
            0,
            0,
            0,
            0,
            SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE,
        );
    }
}

#[cfg(target_os = "macos")]
pub fn sync_child_window_topmost(window: &Window, topmost: bool) {
    use raw_window_handle::{HasWindowHandle, RawWindowHandle};
    let Ok(handle) = HasWindowHandle::window_handle(window) else {
        return;
    };
    let RawWindowHandle::AppKit(appkit) = handle.as_raw() else {
        return;
    };
    candy_platform::macos::video_host::sync_child_window_topmost(
        appkit.ns_view.as_ptr() as isize,
        topmost,
    );
}

#[cfg(not(any(target_os = "windows", target_os = "macos")))]
pub fn sync_child_window_topmost(_window: &Window, _topmost: bool) {}

/// Hand foreground focus back to the main owner window BEFORE tearing down an owned child window.
/// Prevents Windows' classic `DestroyWindow` focus-bounce bug (where destroying the active owned
/// popup briefly deactivates/reactivates the owner and flashes its DWM outer shadow).
/// Because `GWLP_HWNDPARENT` binds the child above the owner, the child stays visually on top
/// while its `140ms` fade-out completes, then destroys silently with zero shadow flash.
#[cfg(target_os = "windows")]
pub fn restore_owner_focus_before_close(owner_hwnd: Option<isize>) {
    use windows::Win32::Foundation::HWND;
    use windows::Win32::UI::WindowsAndMessaging::SetForegroundWindow;

    let Some(raw) = owner_hwnd.filter(|&h| h != 0) else {
        return;
    };
    let hwnd = HWND(raw as *mut std::ffi::c_void);
    unsafe {
        let _ = SetForegroundWindow(hwnd);
    }
}

#[cfg(target_os = "macos")]
pub fn restore_owner_focus_before_close(owner_hwnd: Option<isize>) {
    candy_platform::macos::video_host::restore_owner_focus_before_close(owner_hwnd);
}

#[cfg(not(any(target_os = "windows", target_os = "macos")))]
pub fn restore_owner_focus_before_close(_owner_hwnd: Option<isize>) {}

pub struct ChildModalWindow {
    kind: ChildWindowKind,
    shell: Entity<PlayerShell>,
    focus_handle: FocusHandle,
}

impl ChildModalWindow {
    pub fn new(
        kind: ChildWindowKind,
        shell: Entity<PlayerShell>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let focus_handle = cx.focus_handle();
        cx.observe(&shell, |_, shell, cx| {
            if !shell.read(cx).skip_child_window_observe {
                cx.notify();
            }
        })
        .detach();

        let shell_for_close = shell.clone();
        window.on_window_should_close(cx, move |_win, cx| {
            shell_for_close.update(cx, |s, cx| {
                // Prevent accidental dismissal while ffmpeg GIF or contact-sheet export is actively running.
                if (kind == ChildWindowKind::GifSnap && s.ctrl.gif_exporting)
                    || (kind == ChildWindowKind::ContactSheet && s.ctrl.contact_sheet_exporting)
                {
                    return false;
                }
                // Intercept OS close (e.g. Alt+F4) to play the smooth GPU close animation first.
                if s.ctrl.open_child_windows.contains(&kind) {
                    s.ctrl.close_child_window(kind);
                    cx.notify();
                    return false;
                }
                // Already closing or removed -> allow OS teardown.
                s.on_child_window_closed_by_os(kind);
                cx.notify();
                true
            })
        });

        let (pinned, owner_hwnd) = {
            let s = shell.read(cx);
            (s.ctrl.is_pinned(), s.main_hwnd)
        };
        let focus_for_defer = focus_handle.clone();
        window.defer(cx, move |win, cx| {
            configure_child_window_chrome(win, owner_hwnd, pinned);
            win.activate_window();
            win.focus(&focus_for_defer, cx);
        });

        Self {
            kind,
            shell,
            focus_handle,
        }
    }
}

impl Focusable for ChildModalWindow {
    fn focus_handle(&self, _cx: &App) -> FocusHandle {
        self.focus_handle.clone()
    }
}

impl Render for ChildModalWindow {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let kind = self.kind;
        let (tokens, is_closing) = {
            let s = self.shell.read(cx);
            (s.ctrl.tokens(), !s.ctrl.open_child_windows.contains(&kind))
        };
        let content = self.shell.update(cx, |shell, shell_cx| match kind {
            ChildWindowKind::Settings => render_settings_window_content(shell, shell_cx),
            ChildWindowKind::ContactSheet => render_contact_sheet_window_content(shell, shell_cx),
            ChildWindowKind::GifSnap => render_gif_snap_window_content(shell, shell_cx),
            ChildWindowKind::OpenUrl => render_open_url_window_content(shell, shell_cx),
            ChildWindowKind::GoToTime => render_goto_time_window_content(shell, shell_cx),
            ChildWindowKind::FolderImport => render_folder_import_window_content(shell, shell_cx),
        });

        let shell_for_keys = self.shell.clone();
        let shell_for_move = self.shell.clone();
        let shell_for_up = self.shell.clone();
        let anim_id = SharedString::from(if is_closing {
            format!("child-win-exit-{}", kind as usize)
        } else {
            format!("child-win-enter-{}", kind as usize)
        });
        let dur_ms = if is_closing { CHILD_CLOSE_ANIM_MS } else { 185 };
        let reduced = is_reduced_motion();

        div()
            .id(("child-modal-window", kind as usize))
            .size_full()
            .bg(rgba(0x00000000))
            .px(px(SHADOW_PAD_X))
            .pt(px(SHADOW_PAD_TOP))
            .pb(px(SHADOW_PAD_BOTTOM))
            .text_color(tokens.fg_primary)
            .track_focus(&self.focus_handle)
            .on_mouse_move(move |ev: &MouseMoveEvent, _: &mut Window, cx: &mut App| {
                shell_for_move.update(cx, |shell, shell_cx| {
                    if let Some(ref handle) = shell.ctrl.active_scrollbar_handle {
                        if ev.pressed_button == Some(MouseButton::Left) {
                            crate::components::scrollbar::scroll_handle_to_pointer_y(
                                handle,
                                f32::from(ev.position.y),
                            );
                            shell_cx.notify();
                        } else {
                            shell.ctrl.active_scrollbar = None;
                            shell.ctrl.active_scrollbar_handle = None;
                            shell_cx.notify();
                        }
                    }
                });
            })
            .on_mouse_up(
                MouseButton::Left,
                move |_: &MouseUpEvent, _: &mut Window, cx: &mut App| {
                    shell_for_up.update(cx, |shell, shell_cx| {
                        if shell.ctrl.active_scrollbar.take().is_some()
                            || shell.ctrl.active_scrollbar_handle.take().is_some()
                        {
                            shell_cx.notify();
                        }
                    });
                },
            )
            .on_key_down(move |ev: &KeyDownEvent, win: &mut Window, cx: &mut App| {
                if !is_closing {
                    shell_for_keys.update(cx, |shell, shell_cx| {
                        shell.handle_child_window_key_down(kind, ev, win, shell_cx);
                    });
                }
            })
            .child(
                div()
                    .size_full()
                    .rounded(px(16.0))
                    .border_1()
                    .border_color(tokens.border_modal)
                    .bg(tokens.l3_modal)
                    .shadow(child_window_shadow())
                    .overflow_hidden()
                    .child(content)
                    .with_animation(
                        anim_id,
                        Animation::new(motion_duration(dur_ms)).with_easing(ease_out_quint()),
                        move |el, t| {
                            if is_closing {
                                let dy = if reduced { 0.0 } else { 8.0 * t };
                                el.opacity((1.0 - t).max(0.0)).mt(px(dy))
                            } else {
                                let dy = if reduced { 0.0 } else { 10.0 * (1.0 - t) };
                                el.opacity(t).mt(px(dy))
                            }
                        },
                    ),
            )
    }
}
