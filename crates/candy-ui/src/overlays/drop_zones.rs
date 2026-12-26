//! Split `70%` (Play Immediately) / `30%` (Add to Playlist Queue) smart drag-and-drop overlay.

use crate::app_shell::PlayerShell;
use gpui::{AnyElement, IntoElement, ParentElement, Styled, div, px};

pub fn render_drop_zones(shell: &PlayerShell) -> Option<AnyElement> {
    if !shell.ctrl.drag_hover_active {
        return None;
    }
    let tokens = shell.ctrl.tokens();

    Some(
        div()
            .absolute()
            .inset(px(16.0))
            .flex()
            .gap(px(12.0))
            .child(
                div()
                    .w(gpui::relative(0.70))
                    .h_full()
                    .rounded(px(14.0))
                    .border_2()
                    .border_color(tokens.accent_primary)
                    .bg(tokens.l4_scrim)
                    .flex()
                    .items_center()
                    .justify_center()
                    .text_size(px(14.0))
                    .font_weight(gpui::FontWeight::SEMIBOLD)
                    .text_color(tokens.fg_primary)
                    .child("▶ 松开立即播放"),
            )
            .child(
                div()
                    .w(gpui::relative(0.30))
                    .h_full()
                    .rounded(px(14.0))
                    .border_1()
                    .border_color(tokens.border_glass)
                    .bg(tokens.l4_scrim)
                    .flex()
                    .items_center()
                    .justify_center()
                    .text_size(px(13.0))
                    .font_weight(gpui::FontWeight::MEDIUM)
                    .text_color(tokens.fg_secondary)
                    .child("+ 加入播放列表"),
            )
            .into_any_element(),
    )
}
