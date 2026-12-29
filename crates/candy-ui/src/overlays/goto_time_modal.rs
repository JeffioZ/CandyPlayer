//! `Ctrl+G` Go-to-Time modal: parse `HH:MM:SS` / `MM:SS` / raw seconds and jump accurately.

use crate::app_shell::PlayerShell;
use crate::child_window::ChildWindowKind;
use crate::components::button::{icon_button, primary_button, secondary_button};
use crate::components::popover_row::{modal_footer_bar, modal_header_bar};
use crate::components::svg_icon::IconKind;
use crate::controller::format_timecode;
use crate::controller_ops::parse_timecode_input;
use gpui::{
    AnyElement, Context, InteractiveElement, IntoElement, ParentElement, Styled, div, px,
};

pub fn render_goto_time_window_content(
    shell: &PlayerShell,
    cx: &mut Context<PlayerShell>,
) -> AnyElement {
    let ctrl = &shell.ctrl;
    let tokens = ctrl.tokens();
    let dur = ctrl.snapshot.duration_sec.max(0.0);
    let parsed = parse_timecode_input(&ctrl.goto_time_input);
    let valid_sec = parsed.filter(|&s| dur <= 0.1 || s <= dur + 0.5);
    let has_text = !ctrl.goto_time_input.is_empty();

    let display_text = if has_text {
        ctrl.goto_time_input.clone()
    } else {
        ctrl.i18n.tr("goto_placeholder").to_string()
    };

    let hint_text = match (parsed, valid_sec) {
        (_, Some(_)) => ctrl.i18n.tr("goto_enter_hint").to_string(),
        (Some(_), None) => {
            let d = format_timecode(dur, false);
            ctrl.i18n.tr_fmt("goto_exceeds_fmt", &[("dur", &d)])
        }
        (None, None) if has_text => ctrl.i18n.tr("goto_invalid_hint").to_string(),
        _ => ctrl.i18n.tr("goto_enter_hint").to_string(),
    };

    let header = modal_header_bar(
        ctrl.i18n.tr("modal_goto_time"),
        icon_button(
            "goto-time-close-btn",
            IconKind::Close,
            28.0,
            13.0,
            tokens,
            false,
            false,
            cx.listener(|this, _, _, cx| {
                this.ctrl.close_child_window(ChildWindowKind::GoToTime);
                cx.notify();
            }),
        ),
        tokens,
    );

    let mut input_text = div()
        .flex_1()
        .min_w(px(0.0))
        .overflow_hidden()
        .whitespace_nowrap()
        .text_ellipsis()
        .text_size(px(13.0))
        .text_color(if has_text {
            tokens.fg_primary
        } else {
            tokens.fg_muted
        })
        .child(display_text);
    if has_text {
        input_text = input_text.font_family(crate::theme::tokens::mono_font_family());
    }

    let body = div()
        .flex_1()
        .px(px(20.0))
        .py(px(16.0))
        .flex()
        .flex_col()
        .justify_center()
        .gap(px(10.0))
        .child(
            div()
                .w_full()
                .h(px(38.0))
                .px(px(12.0))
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
                .flex()
                .items_center()
                .gap(px(8.0))
                .overflow_hidden()
                .child(input_text)
                .child(
                    div()
                        .flex_shrink_0()
                        .font_family(crate::theme::tokens::mono_font_family())
                        .text_size(px(11.0))
                        .text_color(tokens.fg_muted)
                        .child(format!("/ {}", format_timecode(dur, false))),
                ),
        )
        .child(
            div()
                .flex()
                .items_center()
                .justify_between()
                .gap(px(8.0))
                .child(
                    div()
                        .flex_shrink_0()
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
                        )),
                )
                .child(
                    div()
                        .min_w(px(0.0))
                        .text_right()
                        .text_size(px(11.0))
                        .text_color(if valid_sec.is_none() && has_text {
                            tokens.accent_hdr
                        } else if valid_sec.is_some() {
                            tokens.accent_ok
                        } else {
                            tokens.fg_muted
                        })
                        .child(hint_text),
                ),
        );

    let footer = modal_footer_bar(
        div()
            .text_size(px(11.0))
            .text_color(tokens.fg_muted)
            .child({
                let tc = format_timecode(ctrl.snapshot.position_sec.max(0.0), false);
                ctrl.i18n.tr_fmt("goto_current_fmt", &[("tc", &tc)])
            })
            .into_any_element(),
        div()
            .flex_shrink_0()
            .flex()
            .items_center()
            .gap(px(8.0))
            .child(secondary_button(
                "goto-time-cancel-btn",
                ctrl.i18n.tr("action_cancel"),
                tokens,
                false,
                false,
                cx.listener(|this, _, _, cx| {
                    this.ctrl.close_child_window(ChildWindowKind::GoToTime);
                    cx.notify();
                }),
            ))
            .child(primary_button(
                "goto-time-go-btn",
                ctrl.i18n.tr("action_jump"),
                tokens,
                valid_sec.is_none(),
                cx.listener(|this, _, _, cx| {
                    let dur = this.ctrl.snapshot.duration_sec.max(0.0);
                    if let Some(target) = parse_timecode_input(&this.ctrl.goto_time_input)
                        .filter(|&s| dur <= 0.1 || s <= dur + 0.5)
                    {
                        let clamped = if dur > 0.1 {
                            target.clamp(0.0, dur)
                        } else {
                            target.max(0.0)
                        };
                        let _ = this.ctrl.engine.seek_absolute(clamped);
                        this.ctrl.snapshot.position_sec = clamped;
                        this.ctrl.close_child_window(ChildWindowKind::GoToTime);
                        let tc = format_timecode(clamped, false);
                        let msg = this.ctrl.i18n.tr_fmt("hud_jumped_fmt", &[("tc", &tc)]);
                        this.ctrl.show_hud_typed(
                            crate::controller::HudKind::Seek,
                            msg,
                            None,
                            false,
                        );
                        cx.notify();
                    }
                }),
            ))
            .into_any_element(),
        tokens,
    );

    div()
        .id("goto-time-modal")
        .size_full()
        .flex()
        .flex_col()
        .child(header)
        .child(body)
        .child(footer)
        .into_any_element()
}
