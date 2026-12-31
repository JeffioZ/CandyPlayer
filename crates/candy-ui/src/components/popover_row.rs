//! Shared L2 popover card, row containers, selectable track rows, modal headers/footers, and dashed action buttons.

use crate::theme::tokens::ThemeTokens;
use gpui::{
    AnyElement, Div, InteractiveElement, IntoElement, MouseButton, MouseDownEvent, ParentElement,
    SharedString, Stateful, StatefulInteractiveElement, Styled, div, px, rgba,
};

/// Shared L2 bottom popover card container (`rounded: 14px`, `border_glass`, `l2_popover`, stops left clicks).
pub fn popover_card(id: &'static str, width_px: f32, tokens: ThemeTokens) -> Stateful<Div> {
    div()
        .id(id)
        .w(px(width_px))
        .px(px(14.0))
        .pt(px(12.0))
        .pb(px(14.0))
        .rounded(px(14.0))
        .border_1()
        .border_color(tokens.border_glass)
        .bg(tokens.l2_popover)
        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
        .on_mouse_up(MouseButton::Left, |_, _, cx| cx.stop_propagation())
        .flex()
        .flex_col()
        .gap(px(10.0))
}

/// Shared selectable track row (Audio & Subtitle track pickers) with optional subtitle line and source badge.
#[allow(clippy::too_many_arguments)]
pub fn selectable_track_row(
    id: impl Into<SharedString>,
    title: String,
    subtitle: Option<String>,
    badge: Option<(String, bool)>,
    selected: bool,
    tokens: ThemeTokens,
    on_click: impl Fn(&MouseDownEvent, &mut gpui::Window, &mut gpui::App) + 'static,
) -> AnyElement {
    let mut left = div()
        .flex_1()
        .min_w(px(0.0))
        .overflow_hidden()
        .flex()
        .flex_col()
        .gap(px(2.0))
        .child(
            div()
                .overflow_hidden()
                .whitespace_nowrap()
                .text_ellipsis()
                .text_size(px(13.0))
                .font_weight(if subtitle.is_some() {
                    gpui::FontWeight::MEDIUM
                } else {
                    gpui::FontWeight::NORMAL
                })
                .text_color(tokens.fg_primary)
                .child(title),
        );

    if let Some(sub) = subtitle {
        left = left.child(
            div()
                .overflow_hidden()
                .whitespace_nowrap()
                .text_ellipsis()
                .text_size(px(11.0))
                .text_color(tokens.fg_secondary)
                .child(sub),
        );
    }

    let mut row = div()
        .id(id.into())
        .w_full()
        .px(px(10.0))
        .py(px(7.0))
        .rounded(px(9.0))
        .border_1()
        .border_color(if selected {
            tokens.selected_row_border
        } else {
            rgba(0x00000000)
        })
        .bg(if selected {
            tokens.selected_row_bg
        } else {
            rgba(0x00000000)
        })
        .flex()
        .items_center()
        .justify_between()
        .gap(px(10.0))
        .cursor_pointer()
        .hover(move |s| if selected { s } else { s.bg(tokens.control_fill) })
        .active(|s| s.bg(tokens.row_pressed))
        .on_mouse_down(MouseButton::Left, on_click)
        .child(left);

    if let Some((badge_text, is_amber)) = badge {
        row = row.child(
            div()
                .flex_shrink_0()
                .whitespace_nowrap()
                .px(px(7.0))
                .py(px(2.0))
                .rounded(px(5.0))
                .border_1()
                .border_color(if is_amber {
                    tokens.accent_hdr_border
                } else {
                    tokens.border_subtle
                })
                .bg(if is_amber {
                    tokens.accent_hdr_bg
                } else {
                    tokens.control_fill
                })
                .text_size(px(11.0))
                .text_color(if is_amber {
                    tokens.accent_hdr
                } else {
                    tokens.fg_secondary
                })
                .child(badge_text),
        );
    }

    row.into_any_element()
}

/// Lightweight border-bottom row shared by Video, Audio, Subtitle, Lyrics, Tools, and Modals.
pub fn popover_divider_row(
    label: impl Into<String>,
    disabled: bool,
    right: AnyElement,
    tokens: ThemeTokens,
) -> AnyElement {
    popover_divider_row_ex(label, disabled, true, right, tokens)
}

/// Final divider row in a list/popover without a dangling bottom border.
pub fn popover_divider_row_last(
    label: impl Into<String>,
    disabled: bool,
    right: AnyElement,
    tokens: ThemeTokens,
) -> AnyElement {
    popover_divider_row_ex(label, disabled, false, right, tokens)
}

fn popover_divider_row_ex(
    label: impl Into<String>,
    disabled: bool,
    show_divider: bool,
    right: AnyElement,
    tokens: ThemeTokens,
) -> AnyElement {
    let mut row = div()
        .w_full()
        .min_h(px(34.0))
        .py(px(5.0))
        .flex()
        .items_center()
        .justify_between()
        .gap(px(10.0))
        .child(
            div()
                .text_size(px(12.0))
                .text_color(tokens.fg_secondary)
                .opacity(if disabled { 0.42 } else { 1.0 })
                .flex_shrink_0()
                .child(label.into()),
        )
        .child(right);
    if show_divider {
        row = row.border_b_1().border_color(tokens.row_divider);
    }
    row.into_any_element()
}

/// Unified compact L2 popover footer (`border_top` + left status summary + right action).
pub fn popover_footer_bar(
    summary: impl Into<String>,
    right_action: Option<AnyElement>,
    tokens: ThemeTokens,
) -> AnyElement {
    div()
        .w_full()
        .pt(px(10.0))
        .border_t_1()
        .border_color(tokens.border_subtle)
        .flex()
        .items_center()
        .justify_between()
        .gap(px(8.0))
        .child(
            div()
                .flex_1()
                .min_w(px(0.0))
                .overflow_hidden()
                .whitespace_nowrap()
                .text_ellipsis()
                .text_size(px(11.0))
                .text_color(tokens.fg_muted)
                .child(summary.into()),
        )
        .children(right_action)
        .into_any_element()
}

/// Unified T1 modal header (`48px` height, `20px` horizontal padding, `border_subtle`, draggable title + right actions).
pub fn modal_header_bar(
    title: impl Into<String>,
    right: AnyElement,
    tokens: ThemeTokens,
) -> AnyElement {
    div()
        .w_full()
        .h(px(48.0))
        .px(px(20.0))
        .flex_shrink_0()
        .border_b_1()
        .border_color(tokens.border_subtle)
        .flex()
        .items_center()
        .justify_between()
        .gap(px(12.0))
        .child(
            div()
                .flex_1()
                .min_w(px(0.0))
                .h_full()
                .flex()
                .items_center()
                .window_control_area(gpui::WindowControlArea::Drag)
                .child(
                    div()
                        .w_full()
                        .overflow_hidden()
                        .whitespace_nowrap()
                        .text_ellipsis()
                        .text_size(px(14.0))
                        .font_weight(gpui::FontWeight::SEMIBOLD)
                        .text_color(tokens.fg_primary)
                        .child(title.into()),
                ),
        )
        .child(right)
        .into_any_element()
}

/// Unified T1 modal footer (`20px` horizontal padding, `12px` vertical padding, `border_subtle`).
pub fn modal_footer_bar(
    left: AnyElement,
    right: AnyElement,
    tokens: ThemeTokens,
) -> AnyElement {
    div()
        .w_full()
        .px(px(20.0))
        .py(px(12.0))
        .flex_shrink_0()
        .border_t_1()
        .border_color(tokens.border_subtle)
        .flex()
        .items_center()
        .justify_between()
        .gap(px(12.0))
        .child(left)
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
        .h(px(32.0))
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
        .font_weight(gpui::FontWeight::MEDIUM)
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
                .pt(px(1.0))
        })
        .on_mouse_down(MouseButton::Left, on_click)
        .child(label.into())
        .into_any_element()
}
