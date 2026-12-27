//! Segmented `PillGroup` (all `>= 3` option choices show explicit visible pills, never blind-cycling buttons).

use crate::theme::tokens::ThemeTokens;
use gpui::{
    AnyElement, ElementId, InteractiveElement, IntoElement, MouseButton, ParentElement,
    SharedString, Styled, Window, div, px, rgba,
};
use std::rc::Rc;

pub fn pill_group<T: Copy + PartialEq + 'static>(
    group_id: &'static str,
    options: &[(T, &'static str)],
    selected: T,
    tokens: ThemeTokens,
    on_select: impl Fn(&T, &mut Window, &mut gpui::App) + 'static,
) -> AnyElement {
    pill_group_inner(group_id, options, Some(selected), false, tokens, on_select)
}

/// Full-width equal-split segmented tab bar (`flex_1` items filling 100% of popover header width).
pub fn pill_tabs_full<T: Copy + PartialEq + 'static>(
    group_id: &'static str,
    options: &[(T, &'static str)],
    selected: T,
    tokens: ThemeTokens,
    on_select: impl Fn(&T, &mut Window, &mut gpui::App) + 'static,
) -> AnyElement {
    pill_group_inner(group_id, options, Some(selected), true, tokens, on_select)
}

pub fn pill_group_optional<T: Copy + PartialEq + 'static>(
    group_id: &'static str,
    options: &[(T, &'static str)],
    selected: Option<T>,
    tokens: ThemeTokens,
    on_select: impl Fn(&T, &mut Window, &mut gpui::App) + 'static,
) -> AnyElement {
    pill_group_inner(group_id, options, selected, false, tokens, on_select)
}

fn pill_group_inner<T: Copy + PartialEq + 'static>(
    group_id: &'static str,
    options: &[(T, &'static str)],
    selected: Option<T>,
    full_width: bool,
    tokens: ThemeTokens,
    on_select: impl Fn(&T, &mut Window, &mut gpui::App) + 'static,
) -> AnyElement {
    let cb = Rc::new(on_select);
    let mut track = div()
        .p(px(2.5))
        .rounded(px(9.0))
        .border_1()
        .border_color(tokens.border_subtle)
        .bg(tokens.pill_track)
        .flex()
        .items_center()
        .gap(px(2.0));
    if full_width {
        track = track.w_full();
    }

    for (idx, (val, label)) in options.iter().copied().enumerate() {
        let is_sel = selected == Some(val);
        let bg = if is_sel {
            tokens.accent_primary
        } else {
            rgba(0x00000000)
        };
        let fg = if is_sel {
            tokens.fg_inverse
        } else {
            tokens.fg_secondary
        };
        let weight = if is_sel {
            gpui::FontWeight::SEMIBOLD
        } else {
            gpui::FontWeight::MEDIUM
        };
        let handler = Rc::clone(&cb);
        let item_id: ElementId = SharedString::from(format!("{group_id}-{idx}")).into();

        let mut item = div()
            .id(item_id)
            .h(px(if full_width { 26.0 } else { 24.0 }))
            .px(px(10.0))
            .rounded(px(6.5))
            .bg(bg)
            .text_color(fg)
            .text_size(px(12.0))
            .font_weight(weight)
            .flex()
            .items_center()
            .justify_center()
            .cursor_pointer()
            .hover(|s| {
                if is_sel {
                    s
                } else {
                    s.text_color(tokens.fg_primary).bg(tokens.control_fill)
                }
            })
            .on_mouse_down(MouseButton::Left, move |_ev, win, cx| {
                handler(&val, win, cx);
            })
            .child(label);
        if full_width {
            item = item.flex_1();
        }

        track = track.child(item);
    }

    track.into_any_element()
}
