//! High-quality 2-pass `ffmpeg` (`palettegen`/`paletteuse`) GIF Clip Capture modal.

use crate::app_shell::PlayerShell;
use crate::components::button::{icon_button, primary_button, secondary_button};
use crate::components::motion::elevated_modal_shadow;
use crate::components::pill_group::pill_group;
use crate::components::popover_row::popover_labeled_row;
use crate::components::svg_icon::IconKind;
use crate::controller::{ActivePopover, format_timecode};
use gpui::{
    Animation, AnimationExt as _, AnyElement, Context, InteractiveElement, IntoElement,
    MouseButton, ParentElement, Styled, div, ease_out_quint, px,
};
use std::time::Duration;

pub fn render_gif_snap_modal(
    shell: &PlayerShell,
    cx: &mut Context<PlayerShell>,
) -> Option<AnyElement> {
    let is_closing = shell.ctrl.is_popover_closing(ActivePopover::GifSnap);
    if shell.ctrl.active_popover != Some(ActivePopover::GifSnap) && !is_closing {
        return None;
    }
    let ctrl = &shell.ctrl;
    let tokens = ctrl.tokens();
    let dur_total = ctrl.snapshot.duration_sec.max(0.0);
    let start = ctrl.gif_start_sec.clamp(0.0, dur_total.max(0.0));
    let span = ctrl.gif_duration_sec.clamp(1.0, 15.0);
    let end = if dur_total > 0.5 {
        (start + span).min(dur_total)
    } else {
        start + span
    };
    let busy = ctrl.gif_exporting;
    let can_export = !busy
        && ctrl
            .snapshot
            .media_path
            .as_ref()
            .is_some_and(|p| p.is_file());

    Some(
        div()
            .id("gif-snap-scrim")
            .absolute()
            .inset_0()
            .bg(tokens.l4_scrim)
            .flex()
            .items_center()
            .justify_center()
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|this, _, _, cx| {
                    if !this.ctrl.gif_exporting {
                        this.ctrl.close_active_popover();
                        cx.notify();
                    }
                }),
            )
            .child(
                div()
                    .id("gif-snap-modal")
                    .w(px(460.0))
                    .p(px(18.0))
                    .rounded(px(16.0))
                    .border_1()
                    .border_color(tokens.border_modal)
                    .bg(tokens.l3_modal)
                    .shadow(elevated_modal_shadow())
                    .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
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
                                    .text_size(px(14.0))
                                    .font_weight(gpui::FontWeight::SEMIBOLD)
                                    .text_color(tokens.fg_primary)
                                    .child("截取 GIF 动图"),
                            )
                            .child(icon_button(
                                "gif-close-btn",
                                IconKind::Close,
                                26.0,
                                12.5,
                                tokens,
                                false,
                                busy,
                                cx.listener(|this, _, _, cx| {
                                    this.ctrl.close_active_popover();
                                    cx.notify();
                                }),
                            )),
                    )
                    .child(popover_labeled_row(
                        "起始位置",
                        tokens,
                        div()
                            .flex()
                            .items_center()
                            .gap(px(6.0))
                            .child(secondary_button(
                                "gif-start-dec",
                                "-1s",
                                tokens,
                                false,
                                busy,
                                cx.listener(|this, _, _, cx| {
                                    this.ctrl.gif_start_sec =
                                        (this.ctrl.gif_start_sec - 1.0).max(0.0);
                                    cx.notify();
                                }),
                            ))
                            .child(
                                div()
                                    .min_w(px(62.0))
                                    .text_center()
                                    .font_family(crate::theme::tokens::mono_font_family())
                                    .text_size(px(12.0))
                                    .text_color(tokens.fg_primary)
                                    .child(format_timecode(start, false)),
                            )
                            .child(secondary_button(
                                "gif-start-inc",
                                "+1s",
                                tokens,
                                false,
                                busy,
                                cx.listener(|this, _, _, cx| {
                                    let max_s = this.ctrl.snapshot.duration_sec.max(0.0);
                                    this.ctrl.gif_start_sec =
                                        (this.ctrl.gif_start_sec + 1.0).min(max_s);
                                    cx.notify();
                                }),
                            ))
                            .child(secondary_button(
                                "gif-start-now",
                                "当前点",
                                tokens,
                                false,
                                busy,
                                cx.listener(|this, _, _, cx| {
                                    this.ctrl.gif_start_sec =
                                        this.ctrl.snapshot.position_sec.max(0.0);
                                    cx.notify();
                                }),
                            ))
                            .into_any_element(),
                    ))
                    .child(popover_labeled_row(
                        "截取时长",
                        tokens,
                        pill_group(
                            "gif-dur-seg",
                            &[(2u8, "2s"), (3, "3s"), (5, "5s"), (8, "8s"), (10, "10s")],
                            ctrl.gif_duration_sec.round() as u8,
                            tokens,
                            cx.listener(|this, &sec, _, cx| {
                                this.ctrl.gif_duration_sec = f64::from(sec);
                                cx.notify();
                            }),
                        ),
                    ))
                    .child(popover_labeled_row(
                        "输出宽度",
                        tokens,
                        pill_group(
                            "gif-width-seg",
                            &[(480u16, "480p"), (640, "640p"), (720, "720p")],
                            ctrl.gif_width,
                            tokens,
                            cx.listener(|this, &w, _, cx| {
                                this.ctrl.gif_width = w;
                                cx.notify();
                            }),
                        ),
                    ))
                    .child(popover_labeled_row(
                        "帧率",
                        tokens,
                        pill_group(
                            "gif-fps-seg",
                            &[(10u8, "10 fps"), (15, "15 fps"), (24, "24 fps")],
                            ctrl.gif_fps,
                            tokens,
                            cx.listener(|this, &fps, _, cx| {
                                this.ctrl.gif_fps = fps;
                                cx.notify();
                            }),
                        ),
                    ))
                    .child(
                        div()
                            .pt(px(6.0))
                            .flex()
                            .items_center()
                            .justify_between()
                            .gap(px(8.0))
                            .child(
                                div()
                                    .text_size(px(11.0))
                                    .text_color(tokens.fg_muted)
                                    .child(format!(
                                        "片段 {} → {} · 保存至截图目录",
                                        format_timecode(start, false),
                                        format_timecode(end, false)
                                    )),
                            )
                            .child(
                                div()
                                    .flex()
                                    .gap(px(8.0))
                                    .child(secondary_button(
                                        "gif-cancel-btn",
                                        "取消",
                                        tokens,
                                        false,
                                        busy,
                                        cx.listener(|this, _, _, cx| {
                                            this.ctrl.close_active_popover();
                                            cx.notify();
                                        }),
                                    ))
                                    .child(primary_button(
                                        "gif-export-btn",
                                        if busy { "生成中…" } else { "导出 GIF" },
                                        tokens,
                                        !can_export,
                                        cx.listener(|this, _, _, cx| {
                                            this.export_gif_clip_async(cx);
                                        }),
                                    )),
                            ),
                    )
                    .with_animation(
                        if is_closing { "gif-snap-exit" } else { "gif-snap-pop" },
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
