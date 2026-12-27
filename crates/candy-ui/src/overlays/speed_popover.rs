//! Fine playback speed popover (`304px`, `22px` readout + continuous `0.25x..4.0x` slider + `0.5x..3.0x` presets).

use crate::app_shell::PlayerShell;
use crate::components::button::secondary_button;
use crate::components::motion::{compute_control_popover_left, present_anchored_bottom_popover};
use crate::components::slider::clickable_slider_bar;
use crate::controller::ActivePopover;
use gpui::{
    AnyElement, Context, InteractiveElement, MouseButton, ParentElement, SharedString,
    StatefulInteractiveElement, Styled, div, prelude::FluentBuilder as _, px,
};

const SPEED_PRESETS: &[f64] = &[0.5, 0.75, 1.0, 1.25, 1.5, 2.0, 2.5, 3.0];

pub fn render_speed_popover(
    shell: &PlayerShell,
    win_w: f32,
    cx: &mut Context<PlayerShell>,
) -> Option<AnyElement> {
    let is_closing = shell.ctrl.is_popover_closing(ActivePopover::Speed);
    if shell.ctrl.active_popover != Some(ActivePopover::Speed) && !is_closing {
        return None;
    }
    let tokens = shell.ctrl.tokens();
    let cur = shell.ctrl.snapshot.speed;
    let left_px = compute_control_popover_left(win_w, 304.0, 271.0);
    let anim_id = SharedString::from(if is_closing {
        format!("speed-pop-exit-{}", shell.ctrl.popover_seq)
    } else {
        format!("speed-pop-{}", shell.ctrl.popover_seq)
    });

    let slider_ratio = ((cur - 0.25) / (4.0 - 0.25)).clamp(0.0, 1.0) as f32;

    let mut chips = div().flex().flex_wrap().gap(px(6.0));
    for (i, &rate) in SPEED_PRESETS.iter().enumerate() {
        let active = (cur - rate).abs() < 0.02;
        let id = SharedString::from(format!("speed-chip-{i}"));
        chips = chips.child(
            div()
                .id(id)
                .w(px(63.5))
                .h(px(28.0))
                .rounded(px(7.0))
                .border_1()
                .border_color(if active {
                    tokens.selected_row_border
                } else {
                    tokens.border_control
                })
                .bg(if active {
                    tokens.accent_primary
                } else {
                    tokens.control_fill
                })
                .text_size(px(12.0))
                .font_weight(gpui::FontWeight::SEMIBOLD)
                .text_color(if active {
                    tokens.fg_inverse
                } else {
                    tokens.fg_secondary
                })
                .flex()
                .items_center()
                .justify_center()
                .cursor_pointer()
                .hover(|s| {
                    if active {
                        s
                    } else {
                        s.bg(tokens.control_hover).text_color(tokens.fg_primary)
                    }
                })
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(move |this, _, _, cx| {
                        this.ctrl.snapshot.speed = rate;
                        let _ = this.ctrl.engine.set_speed(rate);
                        this.ctrl.show_hud(format!("倍速 {rate:.2}x"), None, false);
                        cx.notify();
                    }),
                )
                .child(format!("{rate}x")),
        );
    }

    Some(present_anchored_bottom_popover(
        anim_id,
        left_px,
        88.0,
        shell.ctrl.popover_sibling_switch,
        is_closing,
        div()
            .id("speed-popover")
            .w(px(304.0))
            .px(px(14.0))
            .pt(px(10.0))
            .pb(px(14.0))
            .rounded(px(14.0))
            .border_1()
            .border_color(tokens.border_glass)
            .bg(tokens.l2_popover)
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .on_mouse_up(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .flex()
            .flex_col()
            .gap(px(10.0))
            .child(
                div()
                    .pb(px(8.0))
                    .border_b_1()
                    .border_color(tokens.border_subtle)
                    .flex()
                    .items_center()
                    .justify_between()
                    .child(
                        div()
                            .text_size(px(13.0))
                            .line_height(px(18.0))
                            .font_weight(gpui::FontWeight::SEMIBOLD)
                            .text_color(tokens.fg_primary)
                            .child("倍速"),
                    )
                    .child(
                        div()
                            .id("speed-readout-reset")
                            .px(px(6.0))
                            .py(px(1.0))
                            .rounded(px(6.0))
                            .text_size(px(20.0))
                            .line_height(px(22.0))
                            .font_weight(gpui::FontWeight::BOLD)
                            .text_color(if (cur - 1.0).abs() > 0.02 {
                                tokens.accent_hdr
                            } else {
                                tokens.fg_primary
                            })
                            .when((cur - 1.0).abs() > 0.02, |d| {
                                d.cursor_pointer()
                                    .hover(|s| s.bg(tokens.control_fill))
                                    .active(|s| s.bg(tokens.row_pressed))
                                    .on_mouse_down(
                                        MouseButton::Left,
                                        cx.listener(|this, _, _, cx| {
                                            this.ctrl.snapshot.speed = 1.0;
                                            let _ = this.ctrl.engine.set_speed(1.0);
                                            this.ctrl.show_hud("倍速已恢复 1.00x", None, false);
                                            cx.notify();
                                        }),
                                    )
                            })
                            .child(format!("{cur:.2}x")),
                    ),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(8.0))
                    .child(secondary_button(
                        "speed-dec-btn",
                        "−0.1",
                        tokens,
                        false,
                        false,
                        cx.listener(|this, _, _, cx| {
                            let next = ((this.ctrl.snapshot.speed - 0.1) * 20.0).round() / 20.0;
                            let next = next.clamp(0.25, 4.0);
                            this.ctrl.snapshot.speed = next;
                            let _ = this.ctrl.engine.set_speed(next);
                            this.ctrl.show_hud(format!("倍速 {next:.2}x"), None, false);
                            cx.notify();
                        }),
                    ))
                    .child(clickable_slider_bar(
                        "speed-range",
                        slider_ratio,
                        None,
                        (cur - 1.0).abs() > 0.02,
                        tokens,
                        cx.listener(|this, &r, _, cx| {
                            let raw = 0.25 + f64::from(r) * (4.0 - 0.25);
                            let snapped = (raw * 20.0).round() / 20.0;
                            let next = snapped.clamp(0.25, 4.0);
                            this.ctrl.snapshot.speed = next;
                            let _ = this.ctrl.engine.set_speed(next);
                            cx.notify();
                        }),
                    ))
                    .child(secondary_button(
                        "speed-inc-btn",
                        "+0.1",
                        tokens,
                        false,
                        false,
                        cx.listener(|this, _, _, cx| {
                            let next = ((this.ctrl.snapshot.speed + 0.1) * 20.0).round() / 20.0;
                            let next = next.clamp(0.25, 4.0);
                            this.ctrl.snapshot.speed = next;
                            let _ = this.ctrl.engine.set_speed(next);
                            this.ctrl.show_hud(format!("倍速 {next:.2}x"), None, false);
                            cx.notify();
                        }),
                    )),
            )
            .child(chips),
    ))
}
