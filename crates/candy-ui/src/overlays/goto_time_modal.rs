//! `Ctrl+G` Go-to-Time modal: parse `HH:MM:SS` / `MM:SS` / raw seconds and jump accurately.

use crate::app_shell::PlayerShell;
use crate::components::button::{icon_button, primary_button, secondary_button};
use crate::components::motion::elevated_modal_shadow;
use crate::components::svg_icon::IconKind;
use crate::controller::{ActivePopover, format_timecode};
use crate::controller_ops::parse_timecode_input;
use gpui::{
    Animation, AnimationExt as _, AnyElement, Context, InteractiveElement, IntoElement,
    MouseButton, ParentElement, Styled, div, ease_out_quint, px,
};
use std::time::Duration;

pub fn render_goto_time_modal(
    shell: &PlayerShell,
    cx: &mut Context<PlayerShell>,
) -> Option<AnyElement> {
    let is_closing = shell.ctrl.is_popover_closing(ActivePopover::GoToTime);
    if shell.ctrl.active_popover != Some(ActivePopover::GoToTime) && !is_closing {
        return None;
    }
    let ctrl = &shell.ctrl;
    let tokens = ctrl.tokens();
    let dur = ctrl.snapshot.duration_sec.max(0.0);
    let parsed = parse_timecode_input(&ctrl.goto_time_input);
    let valid_sec = parsed.filter(|&s| dur <= 0.1 || s <= dur + 0.5);
    let has_text = !ctrl.goto_time_input.is_empty();

    let display_text = if has_text {
        ctrl.goto_time_input.clone()
    } else {
        "输入时间点（如 01:23:45、12:30 或 90）".to_string()
    };

    let hint_text = match valid_sec {
        Some(s) if dur > 0.1 => format!(
            "将跳转至 {} / {}",
            format_timecode(s.min(dur), false),
            format_timecode(dur, false)
        ),
        Some(s) => format!("将跳转至 {}", format_timecode(s, false)),
        None if has_text => format!("格式无效或超出片长（总长 {}）", format_timecode(dur, false)),
        None => format!("总时长 {} · 回车确认跳转", format_timecode(dur, false)),
    };

    Some(
        div()
            .id("goto-time-scrim")
            .absolute()
            .inset_0()
            .bg(tokens.l4_scrim)
            .flex()
            .items_center()
            .justify_center()
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|this, _, _, cx| {
                    this.ctrl.close_active_popover();
                    cx.notify();
                }),
            )
            .child(
                div()
                    .id("goto-time-modal")
                    .w(px(420.0))
                    .p(px(18.0))
                    .rounded(px(16.0))
                    .border_1()
                    .border_color(tokens.border_modal)
                    .bg(tokens.l3_modal)
                    .shadow(elevated_modal_shadow())
                    .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                    .on_mouse_up(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                    .flex()
                    .flex_col()
                    .gap(px(12.0))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .justify_between()
                            .child(
                                div()
                                    .text_size(px(14.0))
                                    .font_weight(gpui::FontWeight::SEMIBOLD)
                                    .text_color(tokens.fg_primary)
                                    .child("跳转到指定时间"),
                            )
                            .child(icon_button(
                                "goto-time-close-btn",
                                IconKind::Close,
                                26.0,
                                12.5,
                                tokens,
                                false,
                                false,
                                cx.listener(|this, _, _, cx| {
                                    this.ctrl.close_active_popover();
                                    cx.notify();
                                }),
                            )),
                    )
                    .child(
                        div()
                            .w_full()
                            .min_h(px(40.0))
                            .px(px(12.0))
                            .py(px(9.0))
                            .rounded(px(10.0))
                            .border_1()
                            .border_color(if valid_sec.is_some() {
                                tokens.selected_row_border
                            } else if has_text {
                                tokens.accent_hdr
                            } else {
                                tokens.border_control
                            })
                            .bg(tokens.control_fill)
                            .font_family(crate::theme::tokens::mono_font_family())
                            .text_size(px(14.0))
                            .text_color(if has_text {
                                tokens.fg_primary
                            } else {
                                tokens.fg_muted
                            })
                            .child(display_text),
                    )
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(6.0))
                            .child(secondary_button(
                                "goto-q-25",
                                "25%",
                                tokens,
                                false,
                                dur <= 1.0,
                                cx.listener(|this, _, _, cx| {
                                    let t = this.ctrl.snapshot.duration_sec * 0.25;
                                    this.ctrl.goto_time_input = format_timecode(t, false);
                                    cx.notify();
                                }),
                            ))
                            .child(secondary_button(
                                "goto-q-50",
                                "50%",
                                tokens,
                                false,
                                dur <= 1.0,
                                cx.listener(|this, _, _, cx| {
                                    let t = this.ctrl.snapshot.duration_sec * 0.50;
                                    this.ctrl.goto_time_input = format_timecode(t, false);
                                    cx.notify();
                                }),
                            ))
                            .child(secondary_button(
                                "goto-q-75",
                                "75%",
                                tokens,
                                false,
                                dur <= 1.0,
                                cx.listener(|this, _, _, cx| {
                                    let t = this.ctrl.snapshot.duration_sec * 0.75;
                                    this.ctrl.goto_time_input = format_timecode(t, false);
                                    cx.notify();
                                }),
                            ))
                            .child(secondary_button(
                                "goto-q-clear",
                                "清空",
                                tokens,
                                false,
                                !has_text,
                                cx.listener(|this, _, _, cx| {
                                    this.ctrl.goto_time_input.clear();
                                    cx.notify();
                                }),
                            )),
                    )
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .justify_between()
                            .gap(px(8.0))
                            .child(
                                div()
                                    .text_size(px(11.0))
                                    .text_color(if valid_sec.is_none() && has_text {
                                        tokens.accent_hdr
                                    } else {
                                        tokens.fg_muted
                                    })
                                    .child(hint_text),
                            )
                            .child(primary_button(
                                "goto-time-go-btn",
                                "跳转",
                                tokens,
                                valid_sec.is_none(),
                                cx.listener(|this, _, _, cx| {
                                    if let Some(target) =
                                        parse_timecode_input(&this.ctrl.goto_time_input)
                                    {
                                        let dur = this.ctrl.snapshot.duration_sec;
                                        let clamped = if dur > 0.1 {
                                            target.clamp(0.0, dur)
                                        } else {
                                            target.max(0.0)
                                        };
                                        let _ = this.ctrl.engine.seek_absolute(clamped);
                                        this.ctrl.snapshot.position_sec = clamped;
                                        this.ctrl.close_active_popover();
                                        this.ctrl.show_hud_typed(
                                            crate::controller::HudKind::Seek,
                                            format!("已跳转至 {}", format_timecode(clamped, false)),
                                            None,
                                            false,
                                        );
                                        cx.notify();
                                    }
                                }),
                            )),
                    )
                    .with_animation(
                        if is_closing { "goto-time-exit" } else { "goto-time-pop" },
                        Animation::new(Duration::from_millis(if is_closing { 130 } else { 190 }))
                            .with_easing(ease_out_quint()),
                        move |el, t| {
                            if is_closing {
                                el.opacity((1.0 - t).max(0.0)).mt(px(6.0 * t))
                            } else {
                                el.opacity(t).mt(px(-6.0 * (1.0 - t)))
                            }
                        },
                    ),
            )
            .into_any_element(),
    )
}
