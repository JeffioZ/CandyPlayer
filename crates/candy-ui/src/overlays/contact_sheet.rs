//! MPC-style multi-grid Contact Sheet preview & export modal (`3x3 / 4x4 / 5x5` + metadata header switch).

use crate::app_shell::PlayerShell;
use crate::components::button::{icon_button, primary_button, secondary_button};
use crate::components::motion::elevated_modal_shadow;
use crate::components::pill_group::pill_group;
use crate::components::svg_icon::IconKind;
use crate::components::switch::toggle_switch;
use crate::controller::{ActivePopover, format_timecode};
use candy_engine::thumbnail::plan_contact_sheet_timestamps;
use gpui::{
    Animation, AnimationExt as _, AnyElement, Context, InteractiveElement, IntoElement,
    MouseButton, ParentElement, Styled, div, ease_out_quint, px,
};
use std::time::Duration;

pub fn render_contact_sheet_modal(
    shell: &PlayerShell,
    cx: &mut Context<PlayerShell>,
) -> Option<AnyElement> {
    let is_closing = shell.ctrl.is_popover_closing(ActivePopover::ContactSheet);
    if shell.ctrl.active_popover != Some(ActivePopover::ContactSheet) && !is_closing {
        return None;
    }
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

    Some(
        div()
            .id("contact-sheet-scrim")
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
                    .id("contact-sheet-modal")
                    .w(px(620.0))
                    .p(px(16.0))
                    .rounded(px(16.0))
                    .border_1()
                    .border_color(tokens.border_modal)
                    .bg(tokens.l3_modal)
                    .shadow(elevated_modal_shadow())
                    .flex()
                    .flex_col()
                    .gap(px(12.0))
                    .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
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
                                    .child("保存缩略图（自动跳过黑屏帧）"),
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
                                        28.0,
                                        13.0,
                                        tokens,
                                        false,
                                        false,
                                        cx.listener(|this, _, _, cx| {
                                            this.ctrl.close_active_popover();
                                            cx.notify();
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
                            .child(
                                div()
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
                    .child(preview_grid)
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .justify_between()
                            .child(
                                div()
                                    .text_size(px(11.0))
                                    .text_color(tokens.fg_muted)
                                    .child(format!("{} 帧关键帧等距采样 · PNG 无损输出", stamps.len())),
                            )
                            .child(
                                div()
                                    .flex()
                                    .gap(px(8.0))
                                    .child(secondary_button(
                                        "cs-cancel-btn",
                                        "取消",
                                        tokens,
                                        false,
                                        false,
                                        cx.listener(|this, _, _, cx| {
                                            this.ctrl.close_active_popover();
                                            cx.notify();
                                        }),
                                    ))
                                    .child(primary_button(
                                        "cs-save-btn",
                                        "保存",
                                        tokens,
                                        false,
                                        cx.listener(|this, _, _, cx| {
                                            this.save_contact_sheet_async(cx);
                                        }),
                                    )),
                            ),
                    )
                    .with_animation(
                        if is_closing { "contact-sheet-exit" } else { "contact-sheet-pop" },
                        Animation::new(Duration::from_millis(if is_closing { 140 } else { 200 })).with_easing(ease_out_quint()),
                        move |el, t| {
                            if is_closing {
                                el.opacity((1.0 - t).max(0.0)).mt(px(8.0 * t))
                            } else {
                                el.opacity(t).mt(px(-8.0 * (1.0 - t)))
                            }
                        },
                    ),
            )
            .with_animation(
                if is_closing { "contact-sheet-scrim-exit" } else { "contact-sheet-scrim-fade" },
                Animation::new(Duration::from_millis(if is_closing { 140 } else { 160 })).with_easing(ease_out_quint()),
                move |el, t| el.opacity(if is_closing { (1.0 - t).max(0.0) } else { t }),
            )
            .into_any_element(),
    )
}
