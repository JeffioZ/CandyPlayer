//! Horizontal & vertical continuous sliders with clickable track, glowing `12px` thumb, and step buttons.

use crate::theme::tokens::ThemeTokens;
use gpui::{
    AnyElement, ElementId, InteractiveElement, IntoElement, MouseButton, MouseDownEvent,
    ParentElement, SharedString, Styled, Window, div, px, rgba,
};
use std::rc::Rc;

/// Interactive 11-tick clickable horizontal slider track with `12x12` glowing Mineral Cobalt thumb (`proto/styles.css` `.tune-slider-row`).
pub fn clickable_slider_bar(
    id_prefix: &'static str,
    ratio: f32,
    width_px: Option<f32>,
    amber_highlight: bool,
    tokens: ThemeTokens,
    on_change_ratio: impl Fn(&f32, &mut Window, &mut gpui::App) + 'static,
) -> AnyElement {
    let clamped = ratio.clamp(0.0, 1.0);
    let fill_color = if amber_highlight {
        tokens.accent_hdr
    } else {
        tokens.accent_primary
    };
    let cb = Rc::new(on_change_ratio);

    let mut hit_segments = div()
        .absolute()
        .inset_0()
        .flex()
        .items_center();

    // 21 fine hit slices across the slider give instant single-click & scrub precision without needing async layout bounds!
    for i in 0..=20 {
        let r = i as f32 / 20.0;
        let down_cb = Rc::clone(&cb);
        let move_cb = Rc::clone(&cb);
        let seg_id: ElementId = SharedString::from(format!("{id_prefix}-seg-{i}")).into();
        hit_segments = hit_segments.child(
            div()
                .id(seg_id)
                .flex_1()
                .h_full()
                .cursor_pointer()
                .on_mouse_down(MouseButton::Left, move |_, win, cx| {
                    cx.stop_propagation();
                    down_cb(&r, win, cx);
                })
                .on_mouse_move(move |ev, win, cx| {
                    if ev.pressed_button == Some(MouseButton::Left) {
                        move_cb(&r, win, cx);
                    }
                }),
        );
    }

    let mut outer = div()
        .h(px(20.0))
        .relative()
        .flex()
        .items_center();
    outer = match width_px {
        Some(w) => outer.w(px(w)),
        None => outer.flex_1(),
    };

    outer
        .child(
            div()
                .w_full()
                .h(px(4.0))
                .rounded(px(999.0))
                .bg(rgba(0xc7daff2e))
                .overflow_hidden()
                .child(
                    div()
                        .h_full()
                        .w(gpui::relative(clamped))
                        .rounded(px(999.0))
                        .bg(fill_color),
                ),
        )
        .child(
            div()
                .absolute()
                .left(gpui::relative(clamped))
                .ml(px(-6.0))
                .w(px(12.0))
                .h(px(12.0))
                .rounded(px(999.0))
                .bg(fill_color)
                .border_1()
                .border_color(rgba(0xffffff66)),
        )
        .child(hit_segments)
        .into_any_element()
}

/// Exact `.tune-slider-row` from `proto/styles.css` (`46px label | interactive range bar | 38px tabular value`).
pub fn tune_slider_row(
    id_prefix: &'static str,
    label: &'static str,
    ratio: f32,
    value_label: String,
    amber_highlight: bool,
    tokens: ThemeTokens,
    on_change_ratio: impl Fn(&f32, &mut Window, &mut gpui::App) + 'static,
) -> AnyElement {
    div()
        .w_full()
        .h(px(24.0))
        .flex()
        .items_center()
        .gap(px(10.0))
        .child(
            div()
                .w(px(46.0))
                .text_size(px(12.0))
                .text_color(tokens.fg_secondary)
                .child(label),
        )
        .child(clickable_slider_bar(
            id_prefix,
            ratio,
            None,
            amber_highlight,
            tokens,
            on_change_ratio,
        ))
        .child(
            div()
                .w(px(40.0))
                .text_right()
                .text_size(px(11.5))
                .text_color(if amber_highlight {
                    tokens.accent_hdr
                } else {
                    tokens.fg_secondary
                })
                .child(value_label),
        )
        .into_any_element()
}

#[allow(clippy::too_many_arguments)]
pub fn stepped_slider_row(
    id_prefix: &'static str,
    label: &'static str,
    ratio: f32,
    value_label: String,
    amber_highlight: bool,
    tokens: ThemeTokens,
    on_dec: impl Fn(&MouseDownEvent, &mut Window, &mut gpui::App) + 'static,
    on_inc: impl Fn(&MouseDownEvent, &mut Window, &mut gpui::App) + 'static,
) -> AnyElement {
    let clamped = ratio.clamp(0.0, 1.0);
    let fill_color = if amber_highlight {
        tokens.accent_hdr
    } else {
        tokens.accent_primary
    };
    let dec_id: ElementId = SharedString::from(format!("{id_prefix}-dec")).into();
    let inc_id: ElementId = SharedString::from(format!("{id_prefix}-inc")).into();

    div()
        .w_full()
        .h(px(28.0))
        .flex()
        .items_center()
        .justify_between()
        .gap(px(8.0))
        .child(
            div()
                .w(px(52.0))
                .text_size(px(12.0))
                .text_color(tokens.fg_secondary)
                .child(label),
        )
        .child(
            div()
                .id(dec_id)
                .w(px(22.0))
                .h(px(22.0))
                .rounded(px(6.0))
                .border_1()
                .border_color(tokens.border_control)
                .bg(tokens.control_fill)
                .flex()
                .items_center()
                .justify_center()
                .text_size(px(12.0))
                .text_color(tokens.fg_primary)
                .cursor_pointer()
                .hover(|s| s.bg(tokens.control_hover))
                .on_mouse_down(MouseButton::Left, on_dec)
                .child("−"),
        )
        .child(
            div()
                .flex_1()
                .h(px(4.0))
                .rounded(px(999.0))
                .bg(rgba(0xc7daff2e))
                .overflow_hidden()
                .child(
                    div()
                        .h_full()
                        .w(gpui::relative(clamped))
                        .rounded(px(999.0))
                        .bg(fill_color),
                ),
        )
        .child(
            div()
                .id(inc_id)
                .w(px(22.0))
                .h(px(22.0))
                .rounded(px(6.0))
                .border_1()
                .border_color(tokens.border_control)
                .bg(tokens.control_fill)
                .flex()
                .items_center()
                .justify_center()
                .text_size(px(12.0))
                .text_color(tokens.fg_primary)
                .cursor_pointer()
                .hover(|s| s.bg(tokens.control_hover))
                .on_mouse_down(MouseButton::Left, on_inc)
                .child("+"),
        )
        .child(
            div()
                .w(px(46.0))
                .text_right()
                .text_size(px(11.5))
                .text_color(if amber_highlight {
                    tokens.accent_hdr
                } else {
                    tokens.fg_secondary
                })
                .child(value_label),
        )
        .into_any_element()
}
