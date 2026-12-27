//! Top Titlebar (`48px`): pure filename (blank on empty stage!), dedicated drag region, fullscreen battery, specs anchor, pin, and window controls.

use crate::app_shell::PlayerShell;
use crate::components::button::{icon_button, pin_toggle_icon_btn};
use crate::components::svg_icon::IconKind;
use candy_core::state::{MediaKind, PinMode};
use gpui::{
    AnyElement, Context, InteractiveElement, IntoElement, MouseButton, ParentElement, Styled, div,
    px, rgba,
};

pub fn render_titlebar(
    shell: &PlayerShell,
    win_width: f32,
    cx: &mut Context<PlayerShell>,
) -> AnyElement {
    let ctrl = &shell.ctrl;
    let tokens = ctrl.tokens();
    let is_empty = ctrl.snapshot.media_kind == MediaKind::Empty;
    let is_mini_width = win_width < 640.0;
    let battery = &ctrl.cached_battery;
    let loading_centered = ctrl.snapshot.is_loading;

    let title_text = if is_empty {
        String::new()
    } else {
        ctrl.snapshot.filename.clone()
    };

    let mut right = div()
        .flex()
        .items_center()
        .gap(px(6.0))
        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation());

    if ctrl.is_fullscreen && !ctrl.cached_clock_hhmm.is_empty() {
        right = right.child(
            div()
                .h(px(24.0))
                .px(px(8.0))
                .rounded(px(999.0))
                .border_1()
                .border_color(tokens.border_subtle)
                .bg(tokens.control_fill)
                .flex()
                .items_center()
                .text_size(px(11.0))
                .font_weight(gpui::FontWeight::MEDIUM)
                .text_color(tokens.fg_secondary)
                .child(ctrl.cached_clock_hhmm.clone()),
        );
    }

    if ctrl.is_fullscreen && battery.has_battery {
        let bat_color = if battery.is_charging {
            tokens.accent_ok
        } else if battery.is_low_20_percent {
            tokens.accent_hdr
        } else {
            tokens.fg_secondary
        };
        let bat_label = if battery.is_charging {
            format!("⚡ {}%", battery.percent)
        } else {
            format!("{}%", battery.percent)
        };
        right = right.child(
            div()
                .h(px(24.0))
                .px(px(8.0))
                .rounded(px(999.0))
                .border_1()
                .border_color(tokens.border_subtle)
                .bg(tokens.control_fill)
                .flex()
                .items_center()
                .text_size(px(11.0))
                .text_color(bat_color)
                .child(bat_label),
        );
    }

    if !is_empty && !is_mini_width {
        let specs_active = ctrl.specs_card_open;
        let anchor_label = ctrl.snapshot.specs_anchor_label.clone();
        right = right.child(
            div()
                .id("titlebar-specs-anchor")
                .h(px(26.0))
                .px(px(10.0))
                .rounded(px(999.0))
                .border_1()
                .border_color(if specs_active {
                    tokens.selected_row_border
                } else {
                    tokens.border_glass
                })
                .bg(if specs_active {
                    tokens.selected_row_bg
                } else {
                    tokens.control_fill
                })
                .flex()
                .items_center()
                .gap(px(6.0))
                .cursor_pointer()
                .hover(|s| s.bg(tokens.control_hover))
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(|this, _, _, cx| {
                        cx.stop_propagation();
                        this.ctrl.specs_card_open = !this.ctrl.specs_card_open;
                        cx.notify();
                    }),
                )
                .children((!loading_centered).then(|| {
                    div()
                        .w(px(6.0))
                        .h(px(6.0))
                        .rounded(px(999.0))
                        .bg(if this_is_hdr(&ctrl.snapshot) {
                            tokens.accent_hdr
                        } else {
                            tokens.accent_ok
                        })
                }))
                .child(
                    div()
                        .text_size(px(12.0))
                        .font_weight(gpui::FontWeight::SEMIBOLD)
                        .text_color(tokens.fg_primary)
                        .child(anchor_label),
                ),
        );
    }

    let pinned = ctrl.is_pinned();
    right = right
        .child(pin_toggle_icon_btn(
            "titlebar-pin-btn",
            pinned,
            tokens,
            cx.listener(|this, _, _, cx| {
                cx.stop_propagation();
                this.ctrl.settings.general.pin_mode = if this.ctrl.is_pinned() {
                    PinMode::Off
                } else {
                    PinMode::Always
                };
                this.sync_host_pin_state();
                let msg = if this.ctrl.is_pinned() {
                    "窗口已置顶"
                } else {
                    "已取消窗口置顶"
                };
                this.ctrl.show_hud(msg, None, false);
                let _ = this.ctrl.settings.save_atomic(&this.ctrl.paths.config_toml);
                cx.notify();
            }),
        ))
        .child(icon_button(
            "titlebar-settings-btn",
            IconKind::Settings,
            30.0,
            14.5,
            tokens,
            ctrl.active_popover == Some(crate::controller::ActivePopover::Settings),
            false,
            cx.listener(|this, _, _, cx| {
                cx.stop_propagation();
                this.ctrl
                    .toggle_popover(crate::controller::ActivePopover::Settings);
                cx.notify();
            }),
        ));

    #[cfg(target_os = "windows")]
    {
        right = right
            .child(
                div()
                    .w(px(1.0))
                    .h(px(14.0))
                    .mx(px(2.0))
                    .bg(tokens.border_glass),
            )
            .child(icon_button(
                "win-min-btn",
                IconKind::Minimize,
                30.0,
                11.0,
                tokens,
                false,
                false,
                cx.listener(|this, _, win, cx| {
                    cx.stop_propagation();
                    this.minimize_host(win);
                }),
            ))
            .child(icon_button(
                "win-max-btn",
                IconKind::Maximize,
                30.0,
                11.0,
                tokens,
                false,
                false,
                cx.listener(|this, _, win, cx| {
                    cx.stop_propagation();
                    this.maximize_host(win);
                }),
            ))
            .child(
                div()
                    .id("win-close-btn")
                    .w(px(30.0))
                    .h(px(30.0))
                    .rounded(px(8.0))
                    .flex()
                    .items_center()
                    .justify_center()
                    .cursor_pointer()
                    .hover(|s| s.bg(tokens.accent_danger))
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(|this, _, _, cx| {
                            cx.stop_propagation();
                            this.begin_graceful_window_close(cx);
                        }),
                    )
                    .child(crate::components::svg_icon::render_icon(
                        IconKind::Close,
                        12.0,
                        tokens.fg_primary,
                    )),
            );
    }

    let drag_region = div()
        .id("titlebar-drag-region")
        .flex_1()
        .h_full()
        .flex()
        .items_center()
        .overflow_hidden()
        .on_mouse_down(
            MouseButton::Left,
            cx.listener(|this, ev: &gpui::MouseDownEvent, win, cx| {
                if ev.click_count == 2 {
                    this.ctrl.pending_window_drag = None;
                    this.maximize_host(win);
                    cx.notify();
                } else if !this.ctrl.is_fullscreen {
                    this.ctrl.pending_window_drag =
                        Some((f32::from(ev.position.x), f32::from(ev.position.y)));
                }
            }),
        )
        .child(
            div()
                .flex_1()
                .overflow_hidden()
                .whitespace_nowrap()
                .text_ellipsis()
                .pr(px(12.0))
                .text_size(px(13.0))
                .font_weight(gpui::FontWeight::MEDIUM)
                .text_color(tokens.fg_primary)
                .child(title_text),
        );

    div()
        .id("player-titlebar")
        .w_full()
        .h(px(48.0))
        .px(px(14.0))
        .bg(if is_empty {
            rgba(0x00000000)
        } else {
            tokens.l1_chrome
        })
        .flex()
        .items_center()
        .justify_between()
        .child(drag_region)
        .child(right)
        .into_any_element()
}

fn this_is_hdr(snap: &candy_core::state::PlaybackSnapshot) -> bool {
    snap.certification.is_hdr_active && snap.hdr_passthrough_active
}
