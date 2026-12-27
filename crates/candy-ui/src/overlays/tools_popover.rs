//! `···` Utility Tools popover (`308px`) aligned 1:1 with `proto/template.html` (`#toolsPopover`).

use crate::app_shell::PlayerShell;
use crate::components::button::secondary_button;
use crate::components::motion::{compute_control_popover_left, present_anchored_bottom_popover};
use crate::components::pill_group::pill_group_optional;
use crate::components::popover_row::popover_labeled_row;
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
    let left_px = compute_control_popover_left(win_w, 308.0, 66.0);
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
        .children((win_w < 640.0).then(|| {
            popover_labeled_row(
                "快捷控制",
                tokens,
                div()
                    .flex_1()
                    .min_w(px(0.0))
                    .flex()
                    .flex_wrap()
                    .justify_end()
                    .gap(px(5.0))
                    .child(secondary_button(
                        "tool-narrow-video",
                        "画面",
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
                        "音轨",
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
                        "字幕",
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
                        "停止",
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
            )
        }))
        .child(popover_labeled_row(
            "视频截图",
            tokens,
            div()
                .flex()
                .gap(px(6.0))
                .child(secondary_button(
                    "tool-shot-btn",
                    "截图",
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
                    "预览墙",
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
        ))
        .child(popover_labeled_row(
            "时间跳转",
            tokens,
            secondary_button(
                "tool-goto-btn",
                "跳转到指定时间…",
                tokens,
                false,
                is_empty,
                cx.listener(|this, _, _, cx| {
                    this.ctrl.toggle_popover(ActivePopover::GoToTime);
                    cx.notify();
                }),
            ),
        ))
        .child(popover_labeled_row(
            "A-B 区间循环",
            tokens,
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
                            _ => {
                                this.ctrl.show_hud(
                                    format!("已重置 A 点 {}", format_timecode(pos, false)),
                                    None,
                                    false,
                                );
                                Some((pos, None))
                            }
                        };
                        cx.notify();
                    }),
                ))
                .child(secondary_button(
                    "tool-ab-clear",
                    "清除",
                    tokens,
                    false,
                    is_empty || ctrl.snapshot.ab_loop.is_none(),
                    cx.listener(|this, _, _, cx| {
                        this.ctrl.snapshot.ab_loop = None;
                        this.ctrl.show_hud("已清除 A-B 循环", None, false);
                        cx.notify();
                    }),
                ))
                .into_any_element(),
        ))
        .child(popover_labeled_row(
            "片头 / 片尾跳过",
            tokens,
            div()
                .flex()
                .gap(px(6.0))
                .child(secondary_button(
                    "tool-skip-intro",
                    intro_lbl,
                    tokens,
                    ctrl.intro_skip_sec.is_some(),
                    is_empty,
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
                    is_empty,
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
        ))
        .child(popover_labeled_row(
            "定时关闭",
            tokens,
            {
                let rem_min = ctrl
                    .sleep_timer_deadline
                    .map(|d| {
                        let secs = d.saturating_duration_since(std::time::Instant::now()).as_secs();
                        secs.div_ceil(60).max(1)
                    });
                let active_preset = if ctrl.sleep_timer_deadline.is_none() {
                    Some(0u16)
                } else {
                    None
                };
                div()
                    .flex()
                    .items_center()
                    .gap(px(6.0))
                    .children(rem_min.map(|m| {
                        div()
                            .text_size(px(11.0))
                            .text_color(tokens.accent_hdr)
                            .child(format!("剩 {m} 分钟"))
                    }))
                    .child(pill_group_optional(
                        "tools-sleep-timer",
                        &[(0u16, "关"), (15, "15分"), (30, "30分"), (60, "60分")],
                        active_preset,
                        tokens,
                        cx.listener(|this, &mins, _, cx| {
                            if mins == 0 {
                                this.ctrl.sleep_timer_deadline = None;
                                this.ctrl.show_hud("已取消定时关闭", None, false);
                            } else {
                                this.ctrl.sleep_timer_deadline = Some(
                                    std::time::Instant::now()
                                        + std::time::Duration::from_secs(u64::from(mins) * 60),
                                );
                                this.ctrl.show_hud(
                                    format!("已设定 {mins} 分钟后退出播放器"),
                                    None,
                                    false,
                                );
                            }
                            cx.notify();
                        }),
                    ))
                    .into_any_element()
            },
        ))
        .child(popover_labeled_row(
            "窗口尺寸",
            tokens,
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
            .w(px(308.0))
            .px(px(14.0))
            .pt(px(11.0))
            .pb(px(14.0))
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
                    .pb(px(9.0))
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
