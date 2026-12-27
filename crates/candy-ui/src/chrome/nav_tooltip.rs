//! Multi-line previous/next episode preview card with middle-elided filename preserving file extension.

use crate::controller::middle_elide_path;
use crate::theme::tokens::ThemeTokens;
use gpui::{AnyElement, IntoElement, ParentElement, Styled, div, px};

pub fn render_nav_preview_card(
    heading: &'static str,
    filename: &str,
    tokens: ThemeTokens,
) -> AnyElement {
    div()
        .max_w(px(280.0))
        .px(px(11.0))
        .py(px(8.0))
        .rounded(px(10.0))
        .border_1()
        .border_color(tokens.border_glass)
        .bg(tokens.l2_popover)
        .flex()
        .flex_col()
        .gap(px(3.0))
        .child(
            div()
                .text_size(px(11.0))
                .text_color(tokens.fg_muted)
                .child(heading),
        )
        .child(
            div()
                .text_size(px(12.0))
                .font_weight(gpui::FontWeight::MEDIUM)
                .text_color(tokens.fg_primary)
                .child(middle_elide_path(filename, 36)),
        )
        .into_any_element()
}
