//! Split `70%` (Play Immediately) / `30%` (Add to Playlist Queue) smart drag-and-drop overlay.

use crate::app_shell::PlayerShell;
use crate::components::motion::motion_duration;
use crate::components::svg_icon::{IconKind, render_icon};
use gpui::{
    Animation, AnimationExt as _, AnyElement, IntoElement, ParentElement, Styled, div,
    ease_out_quint, px,
};

pub fn render_drop_zones(shell: &PlayerShell) -> Option<AnyElement> {
    if !shell.ctrl.drag_hover_active {
        return None;
    }
    let ctrl = &shell.ctrl;
    let tokens = ctrl.tokens();
    let win_w = shell.last_viewport_size.0.max(320.0);
    let play_side = ctrl.last_pointer_pos.0 <= win_w * 0.70;
    let play_fg = if play_side {
        tokens.fg_primary
    } else {
        tokens.fg_secondary
    };
    let queue_fg = if !play_side {
        tokens.fg_primary
    } else {
        tokens.fg_secondary
    };

    Some(
        div()
            .absolute()
            .inset(px(16.0))
            .flex()
            .gap(px(12.0))
            .child(
                div()
                    .flex_1()
                    .min_w(px(0.0))
                    .h_full()
                    .rounded(px(14.0))
                    .border(px(if play_side { 2.0 } else { 1.0 }))
                    .border_color(if play_side {
                        tokens.accent_primary
                    } else {
                        tokens.border_glass
                    })
                    .bg(if play_side {
                        tokens.selected_row_bg
                    } else {
                        tokens.l4_scrim
                    })
                    .flex()
                    .items_center()
                    .justify_center()
                    .gap(px(8.0))
                    .text_size(px(14.0))
                    .font_weight(if play_side {
                        gpui::FontWeight::SEMIBOLD
                    } else {
                        gpui::FontWeight::MEDIUM
                    })
                    .text_color(play_fg)
                    .child(render_icon(IconKind::Play, 15.0, play_fg))
                    .child(ctrl.i18n.tr("drop_play_now").to_string()),
            )
            .child(
                div()
                    .w(gpui::relative(0.30))
                    .min_w(px(164.0))
                    .px(px(12.0))
                    .h_full()
                    .rounded(px(14.0))
                    .border(px(if !play_side { 2.0 } else { 1.0 }))
                    .border_color(if !play_side {
                        tokens.accent_primary
                    } else {
                        tokens.border_glass
                    })
                    .bg(if !play_side {
                        tokens.selected_row_bg
                    } else {
                        tokens.l4_scrim
                    })
                    .flex()
                    .items_center()
                    .justify_center()
                    .gap(px(8.0))
                    .text_size(px(14.0))
                    .font_weight(if !play_side {
                        gpui::FontWeight::SEMIBOLD
                    } else {
                        gpui::FontWeight::MEDIUM
                    })
                    .text_color(queue_fg)
                    .child(render_icon(IconKind::Plus, 15.0, queue_fg))
                    .child(ctrl.i18n.tr("drop_add_queue").to_string()),
            )
            .with_animation(
                "drop-zones-fade",
                Animation::new(motion_duration(140)).with_easing(ease_out_quint()),
                |el, t| el.opacity(t),
            )
            .into_any_element(),
    )
}
