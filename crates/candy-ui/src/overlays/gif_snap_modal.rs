//! High-quality 2-pass `ffmpeg` (`palettegen`/`paletteuse`) GIF Clip Capture modal.

use crate::app_shell::PlayerShell;
use crate::child_window::ChildWindowKind;
use crate::components::button::{icon_button, primary_button_busy, secondary_button};
use crate::components::pill_group::pill_group_disabled;
use crate::components::popover_row::{
    modal_footer_bar, modal_header_bar, popover_divider_row, popover_divider_row_last,
};
use crate::components::svg_icon::IconKind;
use crate::controller::format_timecode;
use gpui::{AnyElement, Context, InteractiveElement, IntoElement, ParentElement, Styled, div, px};

pub fn render_gif_snap_window_content(
    shell: &PlayerShell,
    cx: &mut Context<PlayerShell>,
) -> AnyElement {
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
    let has_local_file = ctrl
        .snapshot
        .media_path
        .as_ref()
        .is_some_and(|p| p.is_file());

    let header = modal_header_bar(
        ctrl.i18n.tr("modal_gif_snap"),
        icon_button(
            "gif-close-btn",
            IconKind::Close,
            28.0,
            13.0,
            tokens,
            false,
            busy,
            cx.listener(|this, _, _, cx| {
                this.ctrl.close_child_window(ChildWindowKind::GifSnap);
                cx.notify();
            }),
        ),
        tokens,
    );

    let body = div()
        .flex_1()
        .px(px(20.0))
        .py(px(12.0))
        .flex()
        .flex_col()
        .justify_center()
        .gap(px(4.0))
        .child(popover_divider_row(
            ctrl.i18n.tr("gif_start_time"),
            busy,
            div()
                .flex()
                .items_center()
                .gap(px(6.0))
                .child(secondary_button(
                    "gif-start-dec",
                    "−1s",
                    tokens,
                    false,
                    busy,
                    cx.listener(|this, _, _, cx| {
                        this.ctrl.gif_start_sec = (this.ctrl.gif_start_sec - 1.0).max(0.0);
                        cx.notify();
                    }),
                ))
                .child(
                    div()
                        .min_w(px(64.0))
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
                        this.ctrl.gif_start_sec = (this.ctrl.gif_start_sec + 1.0).min(max_s);
                        cx.notify();
                    }),
                ))
                .child(secondary_button(
                    "gif-start-now",
                    ctrl.i18n.tr("gif_current_pos"),
                    tokens,
                    false,
                    busy,
                    cx.listener(|this, _, _, cx| {
                        this.ctrl.gif_start_sec = this.ctrl.snapshot.position_sec.max(0.0);
                        cx.notify();
                    }),
                ))
                .into_any_element(),
            tokens,
        ))
        .child(popover_divider_row(
            ctrl.i18n.tr("gif_duration"),
            busy,
            pill_group_disabled(
                "gif-dur-seg",
                &[(2u8, "2s"), (3, "3s"), (5, "5s"), (8, "8s"), (10, "10s")],
                ctrl.gif_duration_sec.round() as u8,
                busy,
                tokens,
                cx.listener(|this, &sec, _, cx| {
                    this.ctrl.gif_duration_sec = f64::from(sec);
                    cx.notify();
                }),
            ),
            tokens,
        ))
        .child(popover_divider_row(
            ctrl.i18n.tr("gif_width"),
            busy,
            pill_group_disabled(
                "gif-width-seg",
                &[(480u16, "480px"), (640, "640px"), (720, "720px")],
                ctrl.gif_width,
                busy,
                tokens,
                cx.listener(|this, &w, _, cx| {
                    this.ctrl.gif_width = w;
                    cx.notify();
                }),
            ),
            tokens,
        ))
        .child(popover_divider_row_last(
            ctrl.i18n.tr("gif_fps"),
            busy,
            pill_group_disabled(
                "gif-fps-seg",
                &[(10u8, "10 fps"), (15, "15 fps"), (24, "24 fps")],
                ctrl.gif_fps,
                busy,
                tokens,
                cx.listener(|this, &fps, _, cx| {
                    this.ctrl.gif_fps = fps;
                    cx.notify();
                }),
            ),
            tokens,
        ));

    let footer = modal_footer_bar(
        div()
            .flex_1()
            .min_w(px(0.0))
            .overflow_hidden()
            .whitespace_nowrap()
            .text_ellipsis()
            .text_size(px(11.0))
            .text_color(tokens.fg_muted)
            .child(if !has_local_file {
                ctrl.i18n.tr("gif_local_only").to_string()
            } else {
                let s_tc = format_timecode(start, false);
                let e_tc = format_timecode(end, false);
                ctrl.i18n
                    .tr_fmt("gif_save_folder_fmt", &[("start", &s_tc), ("end", &e_tc)])
            })
            .into_any_element(),
        div()
            .flex_shrink_0()
            .flex()
            .items_center()
            .gap(px(8.0))
            .child(secondary_button(
                "gif-cancel-btn",
                ctrl.i18n.tr("action_cancel"),
                tokens,
                false,
                busy,
                cx.listener(|this, _, _, cx| {
                    this.ctrl.close_child_window(ChildWindowKind::GifSnap);
                    cx.notify();
                }),
            ))
            .child(primary_button_busy(
                "gif-export-btn",
                if busy {
                    ctrl.i18n.tr("action_generating")
                } else {
                    ctrl.i18n.tr("action_export_gif")
                },
                busy,
                tokens,
                !has_local_file,
                cx.listener(|this, _, _, cx| {
                    this.export_gif_clip_async(cx);
                }),
            ))
            .into_any_element(),
        tokens,
    );

    div()
        .id("gif-snap-modal")
        .size_full()
        .flex()
        .flex_col()
        .child(header)
        .child(body)
        .child(footer)
        .into_any_element()
}
