//! Horizontal continuous slider with 1px real-bounds GPUI dragging (`gpui::canvas`),
//! per-slider drag isolation (no cross-talk between stacked sliders), NaN safety, and glowing `12px` thumb.

use crate::theme::tokens::{FONT_SM, FONT_XS, ThemeTokens};
use gpui::{
    AnyElement, Bounds, ElementId, InteractiveElement, IntoElement, MouseButton, MouseDownEvent,
    MouseMoveEvent, MouseUpEvent, ParentElement, Pixels, SharedString, StatefulInteractiveElement,
    Styled, Window, canvas, div, px,
};
use std::cell::{Cell, RefCell};
use std::rc::Rc;

thread_local! {
    /// Tracks which slider initiated the current left-button drag on the UI thread so global
    /// `on_mouse_move` events never cross-talk across stacked sliders, volume bars, or scrollbars.
    static ACTIVE_SLIDER_ID: RefCell<Option<&'static str>> = const { RefCell::new(None) };
}

#[inline]
pub fn begin_slider_drag(id: &'static str) {
    ACTIVE_SLIDER_ID.with(|cell| *cell.borrow_mut() = Some(id));
}

#[inline]
pub fn is_slider_dragging(id: &'static str) -> bool {
    ACTIVE_SLIDER_ID.with(|cell| *cell.borrow() == Some(id))
}

#[inline]
pub fn end_slider_drag(id: &'static str) {
    ACTIVE_SLIDER_ID.with(|cell| {
        let mut slot = cell.borrow_mut();
        if *slot == Some(id) {
            *slot = None;
        }
    });
}

#[inline]
pub fn clamp_unit_f32(v: f32) -> f32 {
    if v.is_finite() {
        v.clamp(0.0, 1.0)
    } else {
        0.0
    }
}

/// Interactive continuous horizontal slider with real painted bounds (`1px` drag precision, single element).
pub fn clickable_slider_bar(
    id_prefix: &'static str,
    ratio: f32,
    width_px: Option<f32>,
    amber_highlight: bool,
    tokens: ThemeTokens,
    on_change_ratio: impl Fn(&f32, &mut Window, &mut gpui::App) + 'static,
) -> AnyElement {
    clickable_slider_bar_disabled(
        id_prefix,
        ratio,
        width_px,
        amber_highlight,
        false,
        tokens,
        on_change_ratio,
    )
}

pub fn clickable_slider_bar_disabled(
    id_prefix: &'static str,
    ratio: f32,
    width_px: Option<f32>,
    amber_highlight: bool,
    disabled: bool,
    tokens: ThemeTokens,
    on_change_ratio: impl Fn(&f32, &mut Window, &mut gpui::App) + 'static,
) -> AnyElement {
    let clamped = clamp_unit_f32(ratio);
    let fill_color = if amber_highlight {
        tokens.accent_hdr
    } else {
        tokens.accent_primary
    };
    let cb = Rc::new(on_change_ratio);
    let bounds_cell: Rc<Cell<Option<Bounds<Pixels>>>> = Rc::new(Cell::new(None));
    let capture_cell = Rc::clone(&bounds_cell);
    let down_cell = Rc::clone(&bounds_cell);
    let move_cell = Rc::clone(&bounds_cell);
    let down_cb = Rc::clone(&cb);
    let move_cb = Rc::clone(&cb);

    let compute_ratio = |x: Pixels, cell: &Rc<Cell<Option<Bounds<Pixels>>>>| -> Option<f32> {
        let b = cell.get()?;
        let w = f32::from(b.size.width).max(1.0);
        Some(clamp_unit_f32((f32::from(x) - f32::from(b.origin.x)) / w))
    };

    let track_id: ElementId = SharedString::from(format!("{id_prefix}-track")).into();
    let mut outer = div()
        .id(track_id)
        .h(px(20.0))
        .relative()
        .flex()
        .items_center();

    if disabled {
        outer = outer.opacity(0.35);
    } else {
        outer = outer
            .cursor_pointer()
            .on_mouse_down(MouseButton::Left, move |ev: &MouseDownEvent, win, cx| {
                cx.stop_propagation();
                begin_slider_drag(id_prefix);
                if let Some(r) = compute_ratio(ev.position.x, &down_cell) {
                    down_cb(&r, win, cx);
                }
            })
            .on_mouse_up(MouseButton::Left, move |_: &MouseUpEvent, _, _| {
                end_slider_drag(id_prefix);
            })
            .on_mouse_move(move |ev: &MouseMoveEvent, win, cx| {
                if ev.pressed_button == Some(MouseButton::Left) {
                    if is_slider_dragging(id_prefix)
                        && let Some(r) = compute_ratio(ev.position.x, &move_cell)
                    {
                        move_cb(&r, win, cx);
                    }
                } else {
                    end_slider_drag(id_prefix);
                }
            });
    }

    outer = match width_px {
        Some(w) => outer.w(px(w)),
        None => outer.flex_1(),
    };

    outer
        .child(
            canvas(
                move |bounds, _, _| {
                    capture_cell.set(Some(bounds));
                },
                |_, _, _, _| {},
            )
            .absolute()
            .inset_0(),
        )
        .child(
            div()
                .w_full()
                .h(px(4.0))
                .rounded(px(999.0))
                .bg(tokens.slider_track)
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
                .border_color(tokens.border_osd),
        )
        .into_any_element()
}

/// `.tune-slider-row` with optional click-readout-to-reset when value is non-default (`amber_highlight`).
#[allow(clippy::too_many_arguments)]
pub fn tune_slider_row_with_reset(
    id_prefix: &'static str,
    label: impl Into<String>,
    ratio: f32,
    value_label: String,
    amber_highlight: bool,
    tokens: ThemeTokens,
    on_change_ratio: impl Fn(&f32, &mut Window, &mut gpui::App) + 'static,
    on_reset: Option<impl Fn(&MouseDownEvent, &mut Window, &mut gpui::App) + 'static>,
) -> AnyElement {
    let readout_id: ElementId = SharedString::from(format!("{id_prefix}-reset")).into();
    let mut readout = div()
        .id(readout_id)
        .w(px(44.0))
        .h(px(20.0))
        .px(px(4.0))
        .rounded(px(5.0))
        .flex()
        .items_center()
        .justify_end()
        .text_size(px(FONT_XS))
        .text_color(if amber_highlight {
            tokens.accent_hdr
        } else {
            tokens.fg_secondary
        })
        .child(value_label);

    if amber_highlight && let Some(reset_cb) = on_reset {
        readout = readout
            .bg(tokens.accent_hdr_bg)
            .cursor_pointer()
            .hover(|s| s.bg(tokens.accent_hdr_bg_hover))
            .active(|s| s.bg(tokens.control_pressed).pt(px(1.0)))
            .on_mouse_down(MouseButton::Left, move |ev, win, cx| {
                cx.stop_propagation();
                reset_cb(ev, win, cx);
            });
    }

    div()
        .w_full()
        .h(px(24.0))
        .flex()
        .items_center()
        .gap(px(10.0))
        .child(
            div()
                .w(px(68.0))
                .flex_shrink_0()
                .overflow_hidden()
                .whitespace_nowrap()
                .text_ellipsis()
                .text_size(px(FONT_SM))
                .text_color(tokens.fg_secondary)
                .child(label.into()),
        )
        .child(clickable_slider_bar(
            id_prefix,
            ratio,
            None,
            amber_highlight,
            tokens,
            on_change_ratio,
        ))
        .child(readout)
        .into_any_element()
}
