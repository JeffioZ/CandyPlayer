//! Mac-style unified cinema tooltip (`Label` + `<kbd>` shortcut pill) & subtle `?` help badge.

use crate::theme::tokens::ThemeTokens;
use gpui::{AnyElement, IntoElement, ParentElement, SharedString, Styled, div, px, rgba};

pub fn tooltip_pill(
    label: impl Into<SharedString>,
    shortcut: Option<SharedString>,
    tokens: ThemeTokens,
) -> AnyElement {
    let mut row = div()
        .px(px(10.0))
        .py(px(5.0))
        .rounded(px(8.0))
        .border_1()
        .border_color(tokens.border_modal)
        .bg(tokens.l3_modal)
        .flex()
        .items_center()
        .gap(px(7.0))
        .text_size(px(11.5))
        .text_color(tokens.fg_primary)
        .child(label.into());

    if let Some(kbd) = shortcut {
        row = row.child(kbd_badge(kbd, tokens));
    }
    row.into_any_element()
}

pub fn kbd_badge(text: impl Into<SharedString>, tokens: ThemeTokens) -> AnyElement {
    div()
        .px(px(5.5))
        .py(px(1.5))
        .rounded(px(4.5))
        .border_1()
        .border_color(tokens.border_subtle)
        .bg(rgba(0xffffff10))
        .text_size(px(10.5))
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
