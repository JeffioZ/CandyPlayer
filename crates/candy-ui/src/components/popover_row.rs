//! Shared L2 popover row container & dashed external-media action button.
//! Unifies the identical row layouts previously duplicated across Video, Audio, Subtitle, and Tools popovers.

use crate::theme::tokens::ThemeTokens;
use gpui::{
    AnyElement, InteractiveElement, IntoElement, MouseButton, MouseDownEvent, ParentElement,
    StatefulInteractiveElement, Styled, div, px,
};

pub fn popover_labeled_row(
    label: impl Into<String>,
    tokens: ThemeTokens,
    right: AnyElement,
) -> AnyElement {
    div()
        .w_full()
        .px(px(10.0))
        .py(px(7.0))
        .rounded(px(9.0))
        .border_1()
        .border_color(tokens.border_subtle)
        .bg(tokens.control_fill)
        .flex()
        .items_center()
        .justify_between()
        .gap(px(10.0))
        .child(
            div()
                .text_size(px(12.0))
                .text_color(tokens.fg_secondary)
                .flex_shrink_0()
                .child(label.into()),
        )
        .child(right)
        .into_any_element()
}

/// Lightweight border-bottom row shared by Video, Audio, and Subtitle tuning tabs.
pub fn popover_divider_row(
    label: impl Into<String>,
    disabled: bool,
    right: AnyElement,
    tokens: ThemeTokens,
) -> AnyElement {
    div()
        .w_full()
        .py(px(3.5))
        .border_b_1()
        .border_color(tokens.row_divider)
        .flex()
        .items_center()
        .justify_between()
        .gap(px(10.0))
        .child(
            div()
                .text_size(px(12.0))
                .text_color(tokens.fg_secondary)
                .opacity(if disabled { 0.45 } else { 1.0 })
                .flex_shrink_0()
                .child(label.into()),
        )
        .child(right)
        .into_any_element()
}

pub fn popover_dashed_add_btn(
    id: &'static str,
    label: impl Into<String>,
    tokens: ThemeTokens,
    on_click: impl Fn(&MouseDownEvent, &mut gpui::Window, &mut gpui::App) + 'static,
) -> AnyElement {
    div()
        .id(id)
        .w_full()
        .h(px(30.0))
        .mt(px(4.0))
        .rounded(px(8.0))
        .border_1()
        .border_dashed()
        .border_color(tokens.border_glass)
        .bg(tokens.pill_track)
        .flex()
        .items_center()
        .justify_center()
        .text_size(px(12.0))
        .text_color(tokens.fg_secondary)
        .cursor_pointer()
        .hover(|s| {
            s.bg(tokens.control_hover)
                .border_color(tokens.border_control_hover)
                .text_color(tokens.fg_primary)
        })
        .active(|s| {
            s.bg(tokens.control_pressed)
                .border_color(tokens.border_control_pressed)
                .shadow(crate::components::motion::pressed_inset_shadow())
                .pt(px(2.5))
        })
        .on_mouse_down(MouseButton::Left, on_click)
        .child(label.into())
        .into_any_element()
}
