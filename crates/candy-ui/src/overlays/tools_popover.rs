//! `···` Utility Tools popover (`312px`).

use crate::app_shell::PlayerShell;
use crate::components::button::secondary_button;
use crate::components::motion::{compute_control_popover_left, present_anchored_bottom_popover};
use crate::components::pill_group::{pill_group_optional, pill_group_optional_full};
use crate::components::popover_row::{popover_divider_row, popover_divider_row_last};
use crate::components::scrollbar::with_vertical_scrollbar;
use crate::controller::{ActivePopover, format_timecode};
use candy_core::state::MediaKind;
use gpui::{
    AnyElement, Context, InteractiveElement, IntoElement, MouseButton, ParentElement, SharedString,
    Styled, div, px,
};

pub fn render_tools_popover(
    shell: &PlayerShell,
    win_w: f32,
    win_h: f32,
    cx: &mut Context<PlayerShell>,
) -> Option<AnyElement> {
    let is_closing = shell.ctrl.is_popover_closing(ActivePopover::Tools);
    if shell.ctrl.active_popover != Some(ActivePopover::Tools) && !is_closing {
        return None;
    }
    let ctrl = &shell.ctrl;
    let tokens = ctrl.tokens();
    let is_empty = ctrl.snapshot.media_kind == MediaKind::Empty;
    let is_audio =
        !is_empty && (ctrl.snapshot.media_kind == MediaKind::Audio || ctrl.snapshot.audio_only_mode);
    let left_px = compute_control_popover_left(win_w, 312.0, 66.0);
    let max_body_h = (win_h - 172.0).clamp(160.0, 380.0);
    let anim_id = SharedString::from(if is_closing {
        format!("tools-pop-exit-{}", ctrl.popover_seq)
    } else {
        format!("tools-pop-{}", ctrl.popover_seq)
    });

    let ab_label = match ctrl.snapshot.ab_loop {
        None => ctrl.i18n.tr("ab_set_a"),
        Some((_, None)) => ctrl.i18n.tr("ab_set_b"),
        Some(_) => ctrl.i18n.tr("ab_active"),
    };
    let intro_lbl = match ctrl.intro_skip_sec {
        Some(s) => {
            let tc = format_timecode(s, false);
            ctrl.i18n.tr_fmt("skip_intro_fmt", &[("tc", &tc)])
        }
        None => ctrl.i18n.tr("skip_intro_set").into(),
    };
    let outro_lbl = match ctrl.outro_skip_sec {
        Some(s) => {
            let tc = format_timecode(s, false);
            ctrl.i18n.tr_fmt("skip_outro_fmt", &[("tc", &tc)])
        }
        None => ctrl.i18n.tr("skip_outro_set").into(),
    };

    let list = div()
        .id("tools-scroll")
        .max_h(px(max_body_h))
        .pr(px(8.0))
        .flex()
        .flex_col()
        .gap(px(4.0))
        .children((win_w < 640.0).then(|| {
            popover_divider_row(
                ctrl.i18n.tr("tools_quick_ctrl"),
                false,
                div()
                    .flex_1()
                    .min_w(px(0.0))
                    .flex()
                    .flex_wrap()
                    .justify_end()
                    .gap(px(5.0))
                    .child(secondary_button(
                        "tool-narrow-video",
                        ctrl.i18n.tr("video_tab_picture"),
                        tokens,
                        false,
                        is_empty || is_audio,
                        cx.listener(|this, _, _, cx| {
                            this.ctrl.toggle_popover(ActivePopover::Video);
                            cx.notify();
                        }),
                    ))
                    .child(secondary_button(
                        "tool-narrow-audio",
                        ctrl.i18n.tr("audio_tracks"),
                        tokens,
                        false,
                        is_empty,
                        cx.listener(|this, _, _, cx| {
                            this.ctrl.toggle_popover(ActivePopover::Audio);
                            cx.notify();
                        }),
                    ))
                    .child(secondary_button(
                        "tool-narrow-sub",
                        ctrl.i18n.tr("sub_tracks"),
                        tokens,
                        false,
                        is_empty,
                        cx.listener(|this, _, _, cx| {
                            this.ctrl.toggle_popover(ActivePopover::Subtitle);
                            cx.notify();
                        }),
                    ))
                    .child(secondary_button(
                        "tool-narrow-stop",
                        ctrl.i18n.tr("action_stop"),
                        tokens,
                        false,
                        is_empty,
                        cx.listener(|this, _, _, cx| {
                            this.ctrl.close_active_popover();
                            this.ctrl.stop_playback();
                            cx.notify();
                        }),
                    ))
                    .into_any_element(),
                tokens,
            )
        }))
        .child(popover_divider_row(
            ctrl.i18n.tr("tools_capture_export"),
            is_empty || is_audio,
            div()
                .flex_1()
                .min_w(px(0.0))
                .flex()
                .flex_wrap()
                .justify_end()
                .gap(px(6.0))
                .child(secondary_button(
                    "tool-shot-btn",
                    ctrl.i18n.tr("tools_screenshot"),
                    tokens,
                    false,
                    is_empty || is_audio,
                    cx.listener(|this, _, _, cx| {
                        this.ctrl.capture_screenshot(None);
                        cx.notify();
                    }),
                ))
                .child(secondary_button(
                    "tool-cs-btn",
                    ctrl.i18n.tr("tools_contact_sheet"),
                    tokens,
                    false,
                    is_empty || is_audio,
                    cx.listener(|this, _, _, cx| {
                        this.ctrl.toggle_popover(ActivePopover::ContactSheet);
                        cx.notify();
                    }),
                ))
                .child(secondary_button(
                    "tool-gif-btn",
                    "GIF",
                    tokens,
                    false,
                    is_empty || is_audio,
                    cx.listener(|this, _, _, cx| {
                        this.ctrl.toggle_popover(ActivePopover::GifSnap);
                        cx.notify();
                    }),
                ))
                .into_any_element(),
            tokens,
        ))
        .child(popover_divider_row(
            ctrl.i18n.tr("modal_goto_time"),
            is_empty,
            secondary_button(
                "tool-goto-btn",
                ctrl.i18n.tr("goto_input_trigger"),
                tokens,
                false,
                is_empty,
                cx.listener(|this, _, _, cx| {
                    this.ctrl.toggle_popover(ActivePopover::GoToTime);
                    cx.notify();
                }),
            ),
            tokens,
        ))
        .child(popover_divider_row(
            ctrl.i18n.tr("ab_loop_label"),
            is_empty,
            div()
                .flex()
                .gap(px(6.0))
                .child(secondary_button(
                    "tool-ab-set",
                    ab_label,
                    tokens,
                    ctrl.snapshot.ab_loop.is_some(),
                    is_empty,
                    cx.listener(|this, _, _, cx| {
                        let pos = this.ctrl.snapshot.position_sec;
                        this.ctrl.snapshot.ab_loop = match this.ctrl.snapshot.ab_loop {
                            None => {
                                let tc = format_timecode(pos, false);
                                let msg = this.ctrl.i18n.tr_fmt("hud_ab_a_set_fmt", &[("tc", &tc)]);
                                this.ctrl.show_hud(msg, None, false);
                                Some((pos, None))
                            }
                            Some((a, None)) if pos > a + 0.2 => {
                                let a_tc = format_timecode(a, false);
                                let b_tc = format_timecode(pos, false);
                                let msg = this
                                    .ctrl
                                    .i18n
                                    .tr_fmt("hud_ab_loop_fmt", &[("a", &a_tc), ("b", &b_tc)]);
                                this.ctrl.show_hud(msg, None, false);
                                Some((a, Some(pos)))
                            }
                            _ => {
                                let tc = format_timecode(pos, false);
                                let msg =
                                    this.ctrl.i18n.tr_fmt("hud_ab_a_reset_fmt", &[("tc", &tc)]);
                                this.ctrl.show_hud(msg, None, false);
                                Some((pos, None))
                            }
                        };
                        cx.notify();
                    }),
                ))
                .child(secondary_button(
                    "tool-ab-clear",
                    ctrl.i18n.tr("action_clear"),
                    tokens,
                    false,
                    is_empty || ctrl.snapshot.ab_loop.is_none(),
                    cx.listener(|this, _, _, cx| {
                        this.ctrl.snapshot.ab_loop = None;
                        let msg = this.ctrl.i18n.tr("hud_ab_cleared").to_string();
                        this.ctrl.show_hud(msg, None, false);
                        cx.notify();
                    }),
                ))
                .into_any_element(),
            tokens,
        ))
        .child(popover_divider_row(
            ctrl.i18n.tr("tools_skip_intro_outro"),
            is_empty,
            div()
                .flex_1()
                .min_w(px(0.0))
                .flex()
                .flex_wrap()
                .justify_end()
                .gap(px(6.0))
                .child(secondary_button(
                    "tool-skip-intro",
                    intro_lbl,
                    tokens,
                    ctrl.intro_skip_sec.is_some(),
                    is_empty,
                    cx.listener(|this, _, _, cx| {
                        if this.ctrl.intro_skip_sec.take().is_some() {
                            let msg = this.ctrl.i18n.tr("hud_intro_cleared").to_string();
                            this.ctrl.show_hud(msg, None, false);
                        } else {
                            let pos = this.ctrl.snapshot.position_sec;
                            this.ctrl.intro_skip_sec = Some(pos);
                            let tc = format_timecode(pos, false);
                            let msg = this.ctrl.i18n.tr_fmt("hud_intro_set_fmt", &[("tc", &tc)]);
                            this.ctrl.show_hud(msg, None, false);
                        }
                        cx.notify();
                    }),
                ))
                .child(secondary_button(
                    "tool-skip-outro",
                    outro_lbl,
                    tokens,
                    ctrl.outro_skip_sec.is_some(),
                    is_empty,
                    cx.listener(|this, _, _, cx| {
                        if this.ctrl.outro_skip_sec.take().is_some() {
                            let msg = this.ctrl.i18n.tr("hud_outro_cleared").to_string();
                            this.ctrl.show_hud(msg, None, false);
                        } else {
                            let pos = this.ctrl.snapshot.position_sec;
                            this.ctrl.outro_skip_sec = Some(pos);
                            let tc = format_timecode(pos, false);
                            let msg = this.ctrl.i18n.tr_fmt("hud_outro_set_fmt", &[("tc", &tc)]);
                            this.ctrl.show_hud(msg, None, false);
                        }
                        cx.notify();
                    }),
                ))
                .into_any_element(),
            tokens,
        ))
        .child({
            let rem_min = ctrl.sleep_timer_deadline.map(|d| {
                let secs = d.saturating_duration_since(std::time::Instant::now()).as_secs();
                secs.div_ceil(60).max(1)
            });
            let active_preset = match rem_min {
                None => Some(0u16),
                Some(m) if m <= 15 => Some(15),
                Some(m) if m <= 30 => Some(30),
                Some(_) => Some(60),
            };
            let m15 = ctrl.i18n.tr_fmt("mins_fmt", &[("mins", "15")]);
            let m30 = ctrl.i18n.tr_fmt("mins_fmt", &[("mins", "30")]);
            let m60 = ctrl.i18n.tr_fmt("mins_fmt", &[("mins", "60")]);
            div()
                .w_full()
                .py(px(6.0))
                .border_b_1()
                .border_color(tokens.row_divider)
                .flex()
                .flex_col()
                .gap(px(6.0))
                .child(
                    div()
                        .flex()
                        .items_center()
                        .justify_between()
                        .child(
                            div()
                                .text_size(px(12.0))
                                .text_color(tokens.fg_secondary)
                                .child(ctrl.i18n.tr("sleep_timer").to_string()),
                        )
                        .child(
                            div()
                                .text_size(px(11.0))
                                .text_color(if rem_min.is_some() {
                                    tokens.accent_hdr
                                } else {
                                    tokens.fg_muted
                                })
                                .child(match rem_min {
                                    Some(m) => {
                                        let ms = m.to_string();
                                        ctrl.i18n.tr_fmt("sleep_remaining_fmt", &[("mins", &ms)])
                                    }
                                    None => ctrl.i18n.tr("sleep_off_status").to_string(),
                                }),
                        ),
                )
                .child(pill_group_optional_full(
                    "tools-sleep-timer",
                    &[
                        (0u16, ctrl.i18n.tr("opt_off")),
                        (15, m15.as_str()),
                        (30, m30.as_str()),
                        (60, m60.as_str()),
                    ],
                    active_preset,
                    tokens,
                    cx.listener(|this, &mins: &u16, _, cx| {
                        if mins == 0 {
                            this.ctrl.sleep_timer_deadline = None;
                            let msg = this.ctrl.i18n.tr("hud_sleep_canceled").to_string();
                            this.ctrl.show_hud(msg, None, false);
                        } else {
                            this.ctrl.sleep_timer_deadline = Some(
                                std::time::Instant::now()
                                    + std::time::Duration::from_secs(u64::from(mins) * 60),
                            );
                            let ms = mins.to_string();
                            let msg = this.ctrl.i18n.tr_fmt("hud_sleep_set_fmt", &[("mins", &ms)]);
                            this.ctrl.show_hud(msg, None, false);
                        }
                        cx.notify();
                    }),
                ))
        })
        .child(popover_divider_row_last(
            ctrl.i18n.tr("window_size"),
            false,
            pill_group_optional(
                "tools-win-scale",
                &[(0u8, "0.5x"), (1u8, "1.0x"), (2u8, "1.5x"), (3u8, "2.0x")],
                ctrl.window_scale_preset,
                tokens,
                cx.listener(|this, &idx, win, cx| {
                    let scale = [0.5, 1.0, 1.5, 2.0][idx as usize];
                    this.apply_window_scale(scale, idx, win);
                    cx.notify();
                }),
            ),
            tokens,
        ));

    let scroll_area = with_vertical_scrollbar("tools-scrollbar", list, &ctrl.scrolls.tools, ctrl, cx);

    Some(present_anchored_bottom_popover(
        anim_id,
        left_px,
        88.0,
        ctrl.popover_sibling_switch,
        is_closing,
        div()
            .id("tools-popover")
            .w(px(312.0))
            .px(px(14.0))
            .pt(px(12.0))
            .pb(px(14.0))
            .rounded(px(14.0))
            .border_1()
            .border_color(tokens.border_glass)
            .bg(tokens.l2_popover)
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .on_mouse_up(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .flex()
            .flex_col()
            .gap(px(8.0))
            .child(
                div()
                    .pb(px(10.0))
                    .border_b_1()
                    .border_color(tokens.border_subtle)
                    .text_size(px(13.0))
                    .line_height(px(18.0))
                    .font_weight(gpui::FontWeight::SEMIBOLD)
                    .text_color(tokens.fg_primary)
                    .child(ctrl.i18n.tr("tools_more").to_string()),
            )
            .child(scroll_area),
    ))
}
