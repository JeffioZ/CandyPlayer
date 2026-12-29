//! MPC-style multi-grid Contact Sheet preview & export modal (`3x3 / 4x4 / 5x5` + metadata header switch).

use crate::app_shell::PlayerShell;
use crate::child_window::ChildWindowKind;
use crate::components::button::{icon_button, primary_button_busy, secondary_button};
use crate::components::pill_group::pill_group_disabled;
use crate::components::popover_row::{modal_footer_bar, modal_header_bar};
use crate::components::svg_icon::IconKind;
use crate::components::switch::toggle_switch;
use crate::controller::format_timecode;
use candy_engine::thumbnail::plan_contact_sheet_timestamps;
use gpui::{AnyElement, Context, InteractiveElement, IntoElement, ParentElement, Styled, div, px};

pub fn render_contact_sheet_window_content(
    shell: &PlayerShell,
    cx: &mut Context<PlayerShell>,
) -> AnyElement {
    let ctrl = &shell.ctrl;
    let tokens = ctrl.tokens();
    let grid = ctrl.contact_sheet_grid;
    let busy = ctrl.contact_sheet_exporting;
    let stamps = plan_contact_sheet_timestamps(ctrl.snapshot.duration_sec.max(120.0), grid as usize);

    // 578px inner width (`620 - 2px border - 40px padding`): symmetric fill with 6px gaps + DPI slack.
    let tile_w = match grid {
        3 => 188.0,
        5 => 110.0,
        _ => 139.0,
    };
    let mut preview_grid = div().w_full().flex().flex_wrap().justify_center().gap(px(6.0));
    for ts in &stamps {
        preview_grid = preview_grid.child(
            div()
                .w(px(tile_w))
                .h(px((tile_w * 9.0 / 16.0).round()))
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
                        .font_family(crate::theme::tokens::mono_font_family())
                        .text_size(px(11.0))
                        .text_color(tokens.fg_secondary)
                        .child(format_timecode(*ts, false)),
                ),
        );
    }

    let header = modal_header_bar(
        ctrl.i18n.tr("modal_contact_sheet"),
        div()
            .flex()
            .items_center()
            .gap(px(10.0))
            .child(pill_group_disabled(
                "cs-grid-seg",
                &[(3u8, "3×3"), (4, "4×4"), (5, "5×5")],
                grid,
                busy,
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
                    .gap(px(6.0))
                    .child(
                        div()
                            .text_size(px(12.0))
                            .text_color(tokens.fg_secondary)
                            .child(ctrl.i18n.tr("cs_header_info").to_string()),
                    )
                    .child(toggle_switch(
                        "cs-header-sw",
                        ctrl.contact_sheet_header,
                        busy,
                        tokens,
                        cx.listener(|this, _, _, cx| {
                            this.ctrl.contact_sheet_header = !this.ctrl.contact_sheet_header;
                            cx.notify();
                        }),
                    )),
            )
            .child(icon_button(
                "cs-close-btn",
                IconKind::Close,
                28.0,
                13.0,
                tokens,
                false,
                busy,
                cx.listener(|this, _, _, cx| {
                    if !this.ctrl.contact_sheet_exporting {
                        this.ctrl.close_child_window(ChildWindowKind::ContactSheet);
                        cx.notify();
                    }
                }),
            ))
            .into_any_element(),
        tokens,
    );

    let body = div()
        .flex_1()
        .min_h(px(0.0))
        .px(px(20.0))
        .py(px(14.0))
        .flex()
        .flex_col()
        .gap(px(10.0))
        .children(ctrl.contact_sheet_header.then(|| {
            div()
                .px(px(12.0))
                .py(px(8.0))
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
                        .font_family(crate::theme::tokens::mono_font_family())
                        .text_size(px(11.0))
                        .text_color(tokens.fg_muted)
                        .child(format_timecode(ctrl.snapshot.duration_sec.max(0.0), false)),
                )
        }))
        .child(div().flex_1().min_h(px(0.0)).overflow_hidden().child(preview_grid));

    let footer = modal_footer_bar(
        div()
            .text_size(px(11.0))
            .text_color(tokens.fg_muted)
            .child(if busy {
                ctrl.i18n.tr("cs_generating").to_string()
            } else {
                let n = stamps.len().to_string();
                ctrl.i18n.tr_fmt("cs_footer_fmt", &[("n", &n)])
            })
            .into_any_element(),
        div()
            .flex_shrink_0()
            .flex()
            .gap(px(8.0))
            .child(secondary_button(
                "cs-cancel-btn",
                ctrl.i18n.tr("action_cancel"),
                tokens,
                false,
                busy,
                cx.listener(|this, _, _, cx| {
                    if !this.ctrl.contact_sheet_exporting {
                        this.ctrl.close_child_window(ChildWindowKind::ContactSheet);
                        cx.notify();
                    }
                }),
            ))
            .child(primary_button_busy(
                "cs-save-btn",
                if busy {
                    ctrl.i18n.tr("action_exporting")
                } else {
                    ctrl.i18n.tr("action_save_image")
                },
                busy,
                tokens,
                false,
                cx.listener(|this, _, _, cx| {
                    this.save_contact_sheet_async(cx);
                }),
            ))
            .into_any_element(),
        tokens,
    );

    div()
        .id("contact-sheet-modal")
        .size_full()
        .flex()
        .flex_col()
        .child(header)
        .child(body)
        .child(footer)
        .into_any_element()
}
