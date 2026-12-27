//! Mac-style unified cinema tooltip (`Label` + `<kbd>` shortcut pill) & subtle `?` help badge.

use crate::theme::tokens::{FONT_MICRO, FONT_SM, RADIUS_SM, ThemeTokens};
use gpui::{AnyElement, IntoElement, ParentElement, SharedString, Styled, div, px, rgba};

pub fn tooltip_pill(
    label: impl Into<SharedString>,
    shortcut: Option<SharedString>,
    tokens: ThemeTokens,
) -> AnyElement {
    let mut row = div()
        .px(px(10.0))
        .py(px(5.0))
        .rounded(px(RADIUS_SM))
        .border_1()
        .border_color(tokens.border_modal)
        .bg(tokens.l3_modal)
        .flex()
        .items_center()
        .gap(px(7.0))
        .text_size(px(FONT_SM))
        .text_color(tokens.fg_primary)
        .child(label.into());

    if let Some(kbd) = shortcut {
        row = row.child(kbd_badge(kbd, tokens));
    }
    row.into_any_element()
}

pub fn kbd_badge(text: impl Into<SharedString>, tokens: ThemeTokens) -> AnyElement {
    div()
        .h(px(18.0))
        .min_w(px(18.0))
        .px(px(5.0))
        .rounded(px(4.0))
        .border_1()
        .border_color(tokens.border_subtle)
        .bg(rgba(0xffffff0a))
        .flex()
        .items_center()
        .justify_center()
        .text_size(px(FONT_MICRO))
        .line_height(px(11.0))
        .text_color(tokens.fg_muted)
        .child(text.into())
        .into_any_element()
}

pub fn help_question_badge(tokens: ThemeTokens) -> AnyElement {
    div()
        .w(px(15.0))
        .h(px(15.0))
        .rounded(px(999.0))
        .border_1()
        .border_color(tokens.border_control)
        .bg(tokens.control_fill)
        .flex()
        .items_center()
        .justify_center()
        .text_size(px(10.0))
        .text_color(tokens.fg_muted)
        .child("?")
        .into_any_element()
}
