//! MPC-style multi-grid Contact Sheet preview & export modal (`3x3 / 4x4 / 5x5` + metadata header switch).

use crate::app_shell::PlayerShell;
use crate::child_window::ChildWindowKind;
use crate::components::button::{icon_button, primary_button, secondary_button};
use crate::components::pill_group::pill_group;
use crate::components::svg_icon::IconKind;
use crate::components::switch::toggle_switch;
use crate::controller::format_timecode;
use candy_engine::thumbnail::plan_contact_sheet_timestamps;
use gpui::{
    AnyElement, Context, InteractiveElement, IntoElement, ParentElement, Styled,
    WindowControlArea, div, px,
};

pub fn render_contact_sheet_window_content(
    shell: &PlayerShell,
    cx: &mut Context<PlayerShell>,
) -> AnyElement {
    let ctrl = &shell.ctrl;
    let tokens = ctrl.tokens();
    let grid = ctrl.contact_sheet_grid;
    let stamps = plan_contact_sheet_timestamps(ctrl.snapshot.duration_sec.max(120.0), grid as usize);

    let mut preview_grid = div().w_full().flex().flex_wrap().gap(px(6.0));
    let tile_w = match grid {
        3 => 176.0,
        5 => 102.0,
        _ => 130.0,
    };
    for ts in &stamps {
        preview_grid = preview_grid.child(
            div()
                .w(px(tile_w))
                .h(px(tile_w * 9.0 / 16.0))
                .p(px(5.0))
                .rounded(px(6.0))
                .border_1()
                .border_color(tokens.border_subtle)
                .bg(tokens.l0_stage)
                .flex()
                .items_end()
                .justify_end()
                .child(
                    div()
                        .text_size(px(10.0))
                        .text_color(tokens.fg_secondary)
                        .child(format_timecode(*ts, false)),
                ),
        );
    }

    div()
        .id("contact-sheet-modal")
        .size_full()
        .px(px(16.0))
        .pt(px(12.0))
        .pb(px(16.0))
        .flex()
        .flex_col()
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
                        .child("导出缩略图预览墙（自动跳过黑屏帧）"),
                )
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap(px(8.0))
                                    .child(pill_group(
                                        "cs-grid-seg",
                                        &[(3u8, "3×3"), (4u8, "4×4"), (5u8, "5×5")],
                                        grid,
                                        tokens,
                                        cx.listener(|this, &g, _, cx| {
                                            this.ctrl.contact_sheet_grid = g;
                                            cx.notify();
                                        }),
                                    ))
                                    .child(
                                        div()
                                            .flex()
                                            .items_center()
                                            .gap(px(5.0))
                                            .child(
                                                div()
                                                    .text_size(px(11.0))
                                                    .text_color(tokens.fg_secondary)
                                                    .child("信息头"),
                                            )
                                            .child(toggle_switch(
                                                "cs-header-sw",
                                                ctrl.contact_sheet_header,
                                                false,
                                                tokens,
                                                cx.listener(|this, _, _, cx| {
                                                    this.ctrl.contact_sheet_header =
                                                        !this.ctrl.contact_sheet_header;
                                                    cx.notify();
                                                }),
                                            )),
                                    )
                                    .child(icon_button(
                                        "cs-close-btn",
                                        IconKind::Close,
                                        26.0,
                                        13.0,
                                        tokens,
                                        false,
                                        ctrl.contact_sheet_exporting,
                                        cx.listener(|this, _, _, cx| {
                                            if !this.ctrl.contact_sheet_exporting {
                                                this.ctrl.close_child_window(
                                                    ChildWindowKind::ContactSheet,
                                                );
                                                cx.notify();
                                            }
                                        }),
                                    )),
                            ),
                    )
                    .children(ctrl.contact_sheet_header.then(|| {
                        div()
                            .p(px(10.0))
                            .rounded(px(8.0))
                            .border_1()
                            .border_color(tokens.border_subtle)
                            .bg(tokens.pill_track)
                            .flex()
                            .items_center()
                            .justify_between()
                            .gap(px(10.0))
                            .child(
                                div()
                                    .flex_1()
                                    .min_w(px(0.0))
                                    .overflow_hidden()
                                    .whitespace_nowrap()
                                    .text_ellipsis()
                                    .text_size(px(12.0))
                                    .text_color(tokens.fg_primary)
                                    .child(ctrl.snapshot.filename.clone()),
                            )
                            .child(
                                div()
                                    .text_size(px(11.0))
                                    .text_color(tokens.accent_primary_hover)
                                    .child("CandyPlayer"),
                            )
                    }))
                    .child(div().flex_1().min_h(px(0.0)).overflow_hidden().child(preview_grid))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .justify_between()
                            .child(
                                div()
                                    .text_size(px(11.0))
                                    .text_color(tokens.fg_muted)
                                    .child(if ctrl.contact_sheet_exporting {
                                        "正在采样并合成预览墙…".to_string()
                                    } else {
                                        format!("{} 个关键帧等距采样 · PNG 无损输出", stamps.len())
                                    }),
                            )
                            .child(
                                div()
                                    .flex()
                                    .gap(px(8.0))
                                    .child(secondary_button(
                                        "cs-cancel-btn",
                                        ctrl.i18n.tr("action_cancel"),
                                        tokens,
                                        false,
                                        ctrl.contact_sheet_exporting,
                                        cx.listener(|this, _, _, cx| {
                                            if !this.ctrl.contact_sheet_exporting {
                                                this.ctrl.close_child_window(
                                                    ChildWindowKind::ContactSheet,
                                                );
                                                cx.notify();
                                            }
                                        }),
                                    ))
                                    .child(primary_button(
                                        "cs-save-btn",
                                        if ctrl.contact_sheet_exporting {
                                            "导出中…"
                                        } else {
                                            ctrl.i18n.tr("action_save_image")
                                        },
                                        tokens,
                                        ctrl.contact_sheet_exporting,
                                        cx.listener(|this, _, _, cx| {
                                            this.save_contact_sheet_async(cx);
                                        }),
                                    )),
                            ),
                    )
                    .into_any_element()
}
