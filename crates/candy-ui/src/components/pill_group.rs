//! Segmented `PillGroup` (all `>= 3` option choices show explicit visible pills, never blind-cycling buttons).

use crate::components::motion::snappy_spring;
use crate::theme::tokens::ThemeTokens;
use gpui::{
    AnimationExt as _, AnyElement, ElementId, InteractiveElement, IntoElement, MouseButton,
    ParentElement, SharedString, StatefulInteractiveElement, Styled, Window, div, px, rgba,
};
use std::rc::Rc;

pub fn pill_group<T: Copy + PartialEq + 'static>(
    group_id: &'static str,
    options: &[(T, &str)],
    selected: T,
    tokens: ThemeTokens,
    on_select: impl Fn(&T, &mut Window, &mut gpui::App) + 'static,
) -> AnyElement {
    pill_group_inner(group_id, options, Some(selected), false, false, tokens, on_select)
}

pub fn pill_group_disabled<T: Copy + PartialEq + 'static>(
    group_id: &'static str,
    options: &[(T, &str)],
    selected: T,
    disabled: bool,
    tokens: ThemeTokens,
    on_select: impl Fn(&T, &mut Window, &mut gpui::App) + 'static,
) -> AnyElement {
    pill_group_inner(group_id, options, Some(selected), false, disabled, tokens, on_select)
}

/// Full-width equal-split segmented tab bar (`flex_1` items filling 100% of popover header width).
pub fn pill_tabs_full<T: Copy + PartialEq + 'static>(
    group_id: &'static str,
    options: &[(T, &str)],
    selected: T,
    tokens: ThemeTokens,
    on_select: impl Fn(&T, &mut Window, &mut gpui::App) + 'static,
) -> AnyElement {
    pill_group_inner(group_id, options, Some(selected), true, false, tokens, on_select)
}

pub fn pill_group_optional<T: Copy + PartialEq + 'static>(
    group_id: &'static str,
    options: &[(T, &str)],
    selected: Option<T>,
    tokens: ThemeTokens,
    on_select: impl Fn(&T, &mut Window, &mut gpui::App) + 'static,
) -> AnyElement {
    pill_group_inner(group_id, options, selected, false, false, tokens, on_select)
}

pub fn pill_group_optional_full<T: Copy + PartialEq + 'static>(
    group_id: &'static str,
    options: &[(T, &str)],
    selected: Option<T>,
    tokens: ThemeTokens,
    on_select: impl Fn(&T, &mut Window, &mut gpui::App) + 'static,
) -> AnyElement {
    pill_group_inner(group_id, options, selected, true, false, tokens, on_select)
}

fn pill_group_inner<T: Copy + PartialEq + 'static>(
    group_id: &'static str,
    options: &[(T, &str)],
    selected: Option<T>,
    full_width: bool,
    disabled: bool,
    tokens: ThemeTokens,
    on_select: impl Fn(&T, &mut Window, &mut gpui::App) + 'static,
) -> AnyElement {
    let cb = Rc::new(on_select);
    let count = options.len().max(1);
    let selected_idx = selected.and_then(|s| options.iter().position(|(v, _)| *v == s));
    let use_sliding_thumb = full_width && selected_idx.is_some() && count >= 2;

    let mut row = div()
        .relative()
        .flex()
        .items_center()
        .gap(px(if use_sliding_thumb { 0.0 } else { 2.0 }));
    if full_width {
        row = row.w_full();
    }

    if let (true, Some(sel_idx)) = (use_sliding_thumb, selected_idx) {
        let frac_w = 1.0 / (count as f32);
        let target_left = (sel_idx as f32) * frac_w;
        row = row.child(
            div()
                .absolute()
                .top_0()
                .bottom_0()
                .w(gpui::relative(frac_w))
                .rounded(px(6.5))
                .bg(tokens.accent_primary)
                .with_spring(
                    SharedString::from(format!("{group_id}-pill-slide")),
                    snappy_spring(target_left),
                    |el, left_frac| el.left(gpui::relative(left_frac.clamp(0.0, 1.0))),
                ),
        );
    }

    for (idx, (val, label)) in options.iter().copied().enumerate() {
        let is_sel = selected == Some(val);
        let bg = if is_sel && !use_sliding_thumb {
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
            .relative()
            .h(px(if full_width { 26.0 } else { 24.0 }))
            .px(px(10.0))
            .rounded(px(6.0))
            .bg(bg)
            .text_color(fg)
            .text_size(px(12.0))
            .font_weight(weight)
            .flex()
            .items_center()
            .justify_center()
            .child(label.to_string());
        if !disabled {
            item = item
                .cursor_pointer()
                .hover(|s| {
                    if is_sel {
                        s
                    } else {
                        s.text_color(tokens.fg_primary).bg(tokens.control_fill)
                    }
                })
                .active(|s| {
                    if is_sel {
                        s
                    } else {
                        s.bg(tokens.row_pressed).pt(px(1.0))
                    }
                })
                .on_mouse_down(MouseButton::Left, move |_ev, win, cx| {
                    handler(&val, win, cx);
                });
        }
        if full_width {
            item = item.flex_1();
        }

        row = row.child(item);
    }

    let mut track = div()
        .p(px(2.0))
        .rounded(px(8.0))
        .border_1()
        .border_color(tokens.border_subtle)
        .bg(tokens.pill_track)
        .flex()
        .items_center()
        .child(row);
    if disabled {
        track = track.opacity(0.36);
    }
    if full_width {
        track = track.w_full();
    }

    track.into_any_element()
}
