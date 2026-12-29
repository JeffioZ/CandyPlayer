//! Top Titlebar (`48px`): pure filename (blank on empty stage!), dedicated drag region, fullscreen battery, specs anchor, pin, and window controls.

use crate::app_shell::PlayerShell;
use crate::chrome::control_bar::with_tip;
use crate::components::button::{icon_button, pin_toggle_icon_btn};
use crate::components::svg_icon::IconKind;
use candy_core::state::{MediaKind, PinMode};
use gpui::{
    AnyElement, Context, InteractiveElement, IntoElement, MouseButton, ParentElement,
    StatefulInteractiveElement, Styled, div, linear_color_stop, linear_gradient, px, rgba,
};

pub fn render_titlebar(
    shell: &PlayerShell,
    win_width: f32,
    cx: &mut Context<PlayerShell>,
) -> AnyElement {
    let ctrl = &shell.ctrl;
    let tokens = ctrl.tokens();
    let is_empty = ctrl.snapshot.media_kind == MediaKind::Empty;
    let is_audio_stage =
        !is_empty && (ctrl.snapshot.media_kind == MediaKind::Audio || ctrl.snapshot.audio_only_mode);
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
                .font_family(crate::theme::tokens::mono_font_family())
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
                .font_family(crate::theme::tokens::mono_font_family())
                .text_size(px(11.0))
                .text_color(bat_color)
                .child(bat_label),
        );
    }

    if !is_empty && !is_mini_width {
        let specs_active = ctrl.specs_card_open;
        let anchor_label = ctrl.snapshot.specs_anchor_label.clone();
        // Feather-light ghost pill at rest so cinema chrome stays calm; brightens cleanly on hover or active.
        let specs_el = div()
            .id("titlebar-specs-anchor")
            .h(px(24.0))
            .px(px(7.0))
            .rounded(px(6.0))
            .border_1()
            .border_color(if specs_active {
                tokens.selected_row_border
            } else {
                rgba(0x00000000)
            })
            .bg(if specs_active {
                tokens.selected_row_bg
            } else {
                rgba(0x00000000)
            })
            .flex()
            .items_center()
            .gap(px(5.0))
            .cursor_pointer()
            .hover(|s| s.bg(tokens.control_fill))
            .active(|s| {
                s.bg(tokens.icon_pressed)
                    .border_color(tokens.border_control_pressed)
                    .pt(px(1.5))
            })
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|this, _, _, cx| {
                    cx.stop_propagation();
                    this.ctrl.specs_card_open = !this.ctrl.specs_card_open;
                    cx.notify();
                }),
            )
            .children((!loading_centered).then(|| {
                let sw_fallback = !is_audio_stage
                    && !crate::controller_ops::is_hwdec_effectively_active(
                        &ctrl.snapshot.hwdec_current,
                        ctrl.snapshot.hwdec_active,
                    );
                div()
                    .w(px(5.0))
                    .h(px(5.0))
                    .rounded(px(999.0))
                    .bg(if this_is_hdr(ctrl) || sw_fallback {
                        tokens.accent_hdr
                    } else {
                        tokens.accent_ok
                    })
            }))
            .child(
                div()
                    .max_w(px(168.0))
                    .overflow_hidden()
                    .whitespace_nowrap()
                    .text_ellipsis()
                    .text_size(px(11.0))
                    .font_weight(gpui::FontWeight::MEDIUM)
                    .text_color(if specs_active {
                        tokens.fg_primary
                    } else {
                        tokens.fg_secondary
                    })
                    .child(anchor_label),
            )
            .into_any_element();

        right = right.child(with_tip(
            "titlebar-specs-anchor",
            ctrl.i18n.tr("specs_title").to_string(),
            Some("Tab"),
            true,
            specs_el,
            cx,
        ));
    }

    let pinned = ctrl.is_pinned();
    if is_audio_stage {
        right = right.child(with_tip(
            "titlebar-mini-btn",
            ctrl.i18n.tr("mini_mode").to_string(),
            Some(if cfg!(target_os = "macos") { "Cmd+Shift+M" } else { "Ctrl+M" }),
            true,
            icon_button(
                "titlebar-mini-btn",
                IconKind::MiniPlayer,
                30.0,
                15.0,
                tokens,
                false,
                false,
                cx.listener(|this, _, _, cx| {
                    cx.stop_propagation();
                    this.ctrl.snapshot.mini_audio_mode = true;
                    cx.notify();
                }),
            ),
            cx,
        ));
    }
    right = right
        .child(with_tip(
            "titlebar-pin-btn",
            if pinned {
                ctrl.i18n.tr("unpin_window").to_string()
            } else {
                ctrl.i18n.tr("pin_window").to_string()
            },
            Some("T"),
            true,
            pin_toggle_icon_btn(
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
            ),
            cx,
        ))
        .child(with_tip(
            "titlebar-settings-btn",
            "偏好设置".into(),
            Some(if cfg!(target_os = "macos") { "Cmd+," } else { "Ctrl+," }),
            true,
            icon_button(
                "titlebar-settings-btn",
                IconKind::Settings,
                30.0,
                14.5,
                tokens,
                ctrl.is_child_window_open(crate::child_window::ChildWindowKind::Settings),
                false,
                cx.listener(|this, _, _, cx| {
                    cx.stop_propagation();
                    this.ctrl
                        .toggle_popover(crate::controller::ActivePopover::Settings);
                    cx.notify();
                }),
            ),
            cx,
        ));

    #[cfg(target_os = "windows")]
    {
        let is_max = shell.video_host.as_ref().is_some_and(|h| h.is_maximized());
        right = right
            .child(
                div()
                    .w(px(1.0))
                    .h(px(14.0))
                    .mx(px(2.0))
                    .bg(tokens.border_glass),
            )
            .child(with_tip(
                "win-min-btn",
                "最小化".into(),
                None,
                true,
                div()
                    .id("win-min-btn")
                    .group("win-min-btn")
                    .w(px(30.0))
                    .h(px(30.0))
                    .rounded(px(8.0))
                    .border_1()
                    .border_color(rgba(0x00000000))
                    .flex()
                    .items_center()
                    .justify_center()
                    .cursor_pointer()
                    .hover(|s| s.bg(tokens.icon_hover))
                    .active(|s| {
                        s.bg(tokens.icon_pressed)
                            .border_color(tokens.border_control_pressed)
                            .shadow(crate::components::motion::pressed_inset_shadow())
                            .pt(px(2.5))
                    })
                    .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                    // Trigger on mouse-up (`on_click`) so GPUI clears `.active()` BEFORE Win32 minimizes the window!
                    .on_click(cx.listener(|this, _, win, cx| {
                        cx.stop_propagation();
                        this.minimize_host(win);
                    }))
                    .child(crate::components::svg_icon::render_icon_hoverable(
                        IconKind::Minimize,
                        11.0,
                        tokens.fg_icon,
                        Some(tokens.fg_icon_hover),
                        "win-min-btn",
                    ))
                    .into_any_element(),
                cx,
            ))
            .child(with_tip(
                "win-max-btn",
                if is_max {
                    "还原窗口".into()
                } else {
                    "最大化".into()
                },
                None,
                true,
                div()
                    .id("win-max-btn")
                    .group("win-max-btn")
                    .w(px(30.0))
                    .h(px(30.0))
                    .rounded(px(8.0))
                    .border_1()
                    .border_color(rgba(0x00000000))
                    .flex()
                    .items_center()
                    .justify_center()
                    .cursor_pointer()
                    .hover(|s| s.bg(tokens.icon_hover))
                    .active(|s| {
                        s.bg(tokens.icon_pressed)
                            .border_color(tokens.border_control_pressed)
                            .shadow(crate::components::motion::pressed_inset_shadow())
                            .pt(px(2.5))
                    })
                    .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                    .on_click(cx.listener(|this, _, win, cx| {
                        cx.stop_propagation();
                        this.maximize_host(win);
                    }))
                    .child(crate::components::svg_icon::render_icon_hoverable(
                        if is_max {
                            IconKind::Restore
                        } else {
                            IconKind::Maximize
                        },
                        11.0,
                        tokens.fg_icon,
                        Some(tokens.fg_icon_hover),
                        "win-max-btn",
                    ))
                    .into_any_element(),
                cx,
            ))
            .child(with_tip(
                "win-close-btn",
                "关闭".into(),
                Some("Alt+F4"),
                true,
                div()
                    .id("win-close-btn")
                    .group("win-close-btn")
                    .w(px(30.0))
                    .h(px(30.0))
                    .rounded(px(8.0))
                    .flex()
                    .items_center()
                    .justify_center()
                    .cursor_pointer()
                    .hover(|s| s.bg(tokens.danger_surface))
                    .active(|s| {
                        s.bg(tokens.danger_surface_active)
                            .shadow(crate::components::motion::pressed_inset_shadow())
                            .pt(px(2.5))
                    })
                    .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                    .on_click(cx.listener(|this, _, _, cx| {
                        cx.stop_propagation();
                        this.begin_graceful_window_close(cx);
                    }))
                    .child(crate::components::svg_icon::render_icon_hoverable(
                        IconKind::Close,
                        12.0,
                        tokens.fg_icon,
                        Some(tokens.fg_icon_hover),
                        "win-close-btn",
                    ))
                    .into_any_element(),
                cx,
            ));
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
                cx.stop_propagation();
                if this.ctrl.context_menu_pos.take().is_some()
                    || this.ctrl.close_active_popover()
                {
                    cx.notify();
                    return;
                }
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

    let mac_traffic_light_pad = if cfg!(target_os = "macos") && !ctrl.is_fullscreen {
        72.0
    } else {
        12.0
    };
    let bar = div()
        .id("player-titlebar")
        .w_full()
        .h(px(40.0))
        .pl(px(mac_traffic_light_pad))
        .pr(px(12.0))
        .flex()
        .items_center()
        .justify_between()
        // Stop clicks/scrolls from leaking into the stage without `.occlude()`, because
        // `HitboxBehavior::BlockMouse` cuts off ancestor `root`'s `on_mouse_move`/`on_mouse_up`
        // that drive `pending_window_drag`!
        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
        .on_mouse_down(MouseButton::Middle, |_, _, cx| cx.stop_propagation())
        .on_scroll(|_, _, cx| cx.stop_propagation())
        .on_hover(cx.listener(|this, hovered: &bool, _, cx| {
            this.ctrl.titlebar_hovered = *hovered;
            if *hovered {
                this.ctrl.last_pointer_activity = std::time::Instant::now();
            }
            cx.notify();
        }))
        .child(drag_region)
        .child(right);

    if is_empty {
        bar.bg(rgba(0x00000000)).into_any_element()
    } else {
        // Cinema-grade borderless top gradient scrim: melts smoothly into the video frame with zero hard seam.
        div()
            .w_full()
            .pb(px(14.0))
            .bg(linear_gradient(
                180.0,
                linear_color_stop(rgba(0x090b0fc2), 0.0),
                linear_color_stop(rgba(0x090b0f00), 1.0),
            ))
            .child(bar)
            .into_any_element()
    }
}

fn this_is_hdr(ctrl: &crate::controller::AppController) -> bool {
    ctrl.snapshot.certification.is_hdr_active && ctrl.effective_hdr_passthrough()
}
