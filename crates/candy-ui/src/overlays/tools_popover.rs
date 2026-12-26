//! `···` Utility Tools popover (`308px`) aligned 1:1 with `proto/template.html` (`#toolsPopover`).

use crate::app_shell::PlayerShell;
use crate::components::button::secondary_button;
use crate::components::motion::{compute_control_popover_left, present_anchored_bottom_popover};
use crate::components::pill_group::pill_group_optional;
use crate::components::scrollbar::with_vertical_scrollbar;
use crate::controller::{ActivePopover, format_timecode};
use candy_core::state::MediaKind;
use gpui::{
    AnyElement, Context, InteractiveElement, IntoElement, MouseButton, ParentElement, SharedString,
    Styled, div, px, rgba,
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
    let is_audio = ctrl.snapshot.media_kind == MediaKind::Audio || ctrl.snapshot.audio_only_mode;
    let left_px = compute_control_popover_left(win_w, 308.0, 138.0);
    let max_body_h = (win_h - 172.0).clamp(160.0, 380.0);
    let anim_id = SharedString::from(if is_closing {
        format!("tools-pop-exit-{}", ctrl.popover_seq)
    } else {
        format!("tools-pop-{}", ctrl.popover_seq)
    });

    let ab_label = match ctrl.snapshot.ab_loop {
        None => "设区间",
        Some((_, None)) => "设 B 点",
        Some(_) => "已锁 A-B",
    };
    let intro_lbl = match ctrl.intro_skip_sec {
        Some(s) => format!("片头 {}", format_timecode(s, false)),
        None => "设片头".into(),
    };
    let outro_lbl = match ctrl.outro_skip_sec {
        Some(s) => format!("片尾 {}", format_timecode(s, false)),
        None => "设片尾".into(),
    };

    let list = div()
        .id("tools-scroll")
        .max_h(px(max_body_h))
        .pr(px(6.0))
        .flex()
        .flex_col()
        .gap(px(8.0))
        .child(tool_row(
            "视频截图",
            div()
                .flex()
                .gap(px(6.0))
                .child(secondary_button(
                    "tool-shot-btn",
                    "截图",
                    tokens,
                    false,
                    is_audio,
                    cx.listener(|this, _, _, cx| {
                        let dest = std::env::temp_dir().join("CandyPlayer_Capture.png");
                        let inc = this.ctrl.settings.playback.screenshot_include_subtitles;
                        let _ = this.ctrl.engine.take_screenshot(&dest, inc);
                        this.ctrl
                            .show_hud(format!("已保存截图 · {}", dest.display()), None, false);
                        cx.notify();
                    }),
                ))
                .child(secondary_button(
                    "tool-cs-btn",
                    "缩略图",
                    tokens,
                    false,
                    is_audio,
                    cx.listener(|this, _, _, cx| {
                        this.ctrl.active_popover = Some(ActivePopover::ContactSheet);
                        cx.notify();
                    }),
                ))
                .into_any_element(),
            tokens,
        ))
        .child(tool_row(
            "A-B 区间循环",
            div()
                .flex()
                .gap(px(6.0))
                .child(secondary_button(
                    "tool-ab-set",
                    ab_label,
                    tokens,
                    ctrl.snapshot.ab_loop.is_some(),
                    false,
                    cx.listener(|this, _, _, cx| {
                        let pos = this.ctrl.snapshot.position_sec;
                        this.ctrl.snapshot.ab_loop = match this.ctrl.snapshot.ab_loop {
                            None => {
                                this.ctrl.show_hud(
                                    format!("已设 A 点 {}", format_timecode(pos, false)),
                                    None,
                                    false,
                                );
                                Some((pos, None))
                            }
                            Some((a, None)) if pos > a + 0.2 => {
                                this.ctrl.show_hud(
                                    format!(
                                        "A-B 循环 {} → {}",
                                        format_timecode(a, false),
                                        format_timecode(pos, false)
                                    ),
                                    None,
                                    false,
                                );
                                Some((a, Some(pos)))
                            }
                            _ => Some((pos, None)),
                        };
                        cx.notify();
                    }),
                ))
                .child(secondary_button(
                    "tool-ab-clear",
                    "清除",
                    tokens,
                    false,
                    ctrl.snapshot.ab_loop.is_none(),
                    cx.listener(|this, _, _, cx| {
                        this.ctrl.snapshot.ab_loop = None;
                        this.ctrl.show_hud("已清除 A-B 循环", None, false);
                        cx.notify();
                    }),
                ))
                .into_any_element(),
            tokens,
        ))
        .child(tool_row(
            "片头 / 片尾跳过",
            div()
                .flex()
                .gap(px(6.0))
                .child(secondary_button(
                    "tool-skip-intro",
                    intro_lbl,
                    tokens,
                    ctrl.intro_skip_sec.is_some(),
                    false,
                    cx.listener(|this, _, _, cx| {
                        if this.ctrl.intro_skip_sec.take().is_some() {
                            this.ctrl.show_hud("已清除跳过片头标记", None, false);
                        } else {
                            let pos = this.ctrl.snapshot.position_sec;
                            this.ctrl.intro_skip_sec = Some(pos);
                            this.ctrl.show_hud(
                                format!("已设片头跳过 → {}", format_timecode(pos, false)),
                                None,
                                false,
                            );
                        }
                        cx.notify();
                    }),
                ))
                .child(secondary_button(
                    "tool-skip-outro",
                    outro_lbl,
                    tokens,
                    ctrl.outro_skip_sec.is_some(),
                    false,
                    cx.listener(|this, _, _, cx| {
                        if this.ctrl.outro_skip_sec.take().is_some() {
                            this.ctrl.show_hud("已清除跳过片尾标记", None, false);
                        } else {
                            let pos = this.ctrl.snapshot.position_sec;
                            this.ctrl.outro_skip_sec = Some(pos);
                            this.ctrl.show_hud(
                                format!("已设片尾跳过 → {}", format_timecode(pos, false)),
                                None,
                                false,
                            );
                        }
                        cx.notify();
                    }),
                ))
                .into_any_element(),
            tokens,
        ))
        .child(tool_row(
            "窗口尺寸",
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

    let scroll_area = with_vertical_scrollbar("tools-scrollbar", list, &ctrl.scrolls.tools, cx);

    Some(present_anchored_bottom_popover(
        anim_id,
        left_px,
        102.0,
        ctrl.popover_sibling_switch,
        is_closing,
        div()
            .id("tools-popover")
            .w(px(308.0))
            .p(px(14.0))
            .rounded(px(14.0))
            .border_1()
            .border_color(tokens.border_glass)
            .bg(tokens.l2_popover)
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .flex()
            .flex_col()
            .gap(px(8.0))
            .child(
                div()
                    .pb(px(8.0))
                    .border_b_1()
                    .border_color(tokens.border_subtle)
                    .text_size(px(13.0))
                    .font_weight(gpui::FontWeight::SEMIBOLD)
                    .text_color(tokens.fg_primary)
                    .child("实用工具"),
            )
            .child(scroll_area),
    ))
}

fn tool_row(
    label: &'static str,
    right: AnyElement,
    tokens: crate::theme::tokens::ThemeTokens,
) -> AnyElement {
    div()
        .w_full()
        .py(px(4.0))
        .border_b_1()
        .border_color(rgba(0xffffff0e))
        .flex()
        .items_center()
        .justify_between()
        .child(
            div()
                .text_size(px(12.0))
                .text_color(tokens.fg_secondary)
                .child(label),
        )
        .child(right)
        .into_any_element()
}
