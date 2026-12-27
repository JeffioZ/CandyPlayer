//! `Ctrl+G` Go-to-Time modal: parse `HH:MM:SS` / `MM:SS` / raw seconds and jump accurately.

use crate::app_shell::PlayerShell;
use crate::child_window::ChildWindowKind;
use crate::components::button::{icon_button, primary_button, secondary_button};
use crate::components::svg_icon::IconKind;
use crate::controller::format_timecode;
use crate::controller_ops::parse_timecode_input;
use gpui::{
    AnyElement, Context, InteractiveElement, IntoElement, ParentElement, Styled,
    WindowControlArea, div, px,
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

    div()
        .id("goto-time-modal")
        .size_full()
        .px(px(18.0))
        .pt(px(13.0))
        .pb(px(18.0))
        .flex()
        .flex_col()
        .justify_between()
        .gap(px(12.0))
        .child(
            div()
                .flex()
                .items_center()
                .justify_between()
                .gap(px(10.0))
                .child(
                    div()
                        .flex_1()
                        .window_control_area(WindowControlArea::Drag)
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
                        this.ctrl.close_child_window(ChildWindowKind::GoToTime);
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
                                        this.ctrl.close_child_window(ChildWindowKind::GoToTime);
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
                    .into_any_element()
}
