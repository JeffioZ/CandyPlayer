//! Sleek `5px` (`6px` hover) dark translucent scrollbar component (`proto/styles.css` `::-webkit-scrollbar-thumb`)
//! backed by GPUI `ScrollHandle` (`0` decoration when content fits; frame-accurate wheel & click-to-jump sync).

use crate::app_shell::PlayerShell;
use gpui::{
    AnyElement, Context, Div, ElementId, InteractiveElement, IntoElement, MouseButton,
    MouseDownEvent, ParentElement, ScrollEvent, ScrollHandle, Stateful,
    StatefulInteractiveElement, Styled, div, point, px, rgba,
};

/// Wrap a scrollable `Stateful<Div>` with `.track_scroll(handle)`, wheel-repaint notification,
/// and a floating right-edge dark pill scrollbar thumb that automatically hides when content does not overflow.
pub fn with_vertical_scrollbar(
    gutter_id: impl Into<ElementId>,
    scroll_div: Stateful<Div>,
    handle: &ScrollHandle,
    cx: &mut Context<PlayerShell>,
) -> Stateful<Div> {
    let tracked = scroll_div
        .overflow_y_scroll()
        .track_scroll(handle)
        .on_scroll(cx.listener(|_, _: &ScrollEvent, _, cx| {
            cx.notify();
        }));

    let Some(overlay) = render_scrollbar_gutter(gutter_id, handle, cx) else {
        return div().id("scroll-wrap-static").relative().size_full().child(tracked);
    };

    div()
        .id("scroll-wrap-active")
        .relative()
        .size_full()
        .child(tracked)
        .child(overlay)
}

/// Render only the floating right-edge scrollbar gutter (`None` when `max_offset.y <= 1.5px`).
pub fn render_scrollbar_gutter(
    gutter_id: impl Into<ElementId>,
    handle: &ScrollHandle,
    cx: &mut Context<PlayerShell>,
) -> Option<AnyElement> {
    let max_y = f32::from(handle.max_offset().y);
    if max_y <= 1.5 {
        return None;
    }
    let bounds = handle.bounds();
    let viewport_h = f32::from(bounds.size.height).max(120.0);
    let total_h = (viewport_h + max_y).max(viewport_h + 1.0);
    let thumb_ratio = (viewport_h / total_h).clamp(0.12, 0.92);
    let scrolled_y = (-f32::from(handle.offset().y)).clamp(0.0, max_y);
    let scroll_ratio = (scrolled_y / max_y).clamp(0.0, 1.0);
    let top_spacer_ratio = (scroll_ratio * (1.0 - thumb_ratio)).clamp(0.0, 0.88);
    let handle_for_click = handle.clone();

    Some(
        div()
            .id(gutter_id)
            .absolute()
            .top(px(3.0))
            .bottom(px(3.0))
            .right(px(1.5))
            .w(px(9.0))
            .px(px(2.0))
            .flex()
            .flex_col()
            .cursor_pointer()
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(move |_, ev: &MouseDownEvent, _, cx| {
                    cx.stop_propagation();
                    let b = handle_for_click.bounds();
                    let h = f32::from(b.size.height).max(40.0);
                    let rel_y = ((f32::from(ev.position.y) - f32::from(b.top())) / h).clamp(0.0, 1.0);
                    let cur_max = f32::from(handle_for_click.max_offset().y).max(0.0);
                    handle_for_click.set_offset(point(px(0.0), px(-rel_y * cur_max)));
                    cx.notify();
                }),
            )
            .child(div().w_full().h(gpui::relative(top_spacer_ratio)))
            .child(
                div()
                    .w(px(5.0))
                    .h(gpui::relative(thumb_ratio))
                    .rounded(px(999.0))
                    .bg(rgba(0xc7daff36))
                    .hover(|s| s.w(px(6.0)).bg(rgba(0xc7daff66))),
            )
            .into_any_element(),
    )
}

pub fn dark_scrollbar_indicator(scroll_ratio: f32, viewport_ratio: f32) -> AnyElement {
    let thumb_h = viewport_ratio.clamp(0.12, 1.0);
    if thumb_h >= 0.99 {
        return div().into_any_element();
    }
    let top_offset = (scroll_ratio.clamp(0.0, 1.0) * (1.0 - thumb_h)).clamp(0.0, 0.88);
    div()
        .w(px(5.5))
        .h_full()
        .py(px(2.0))
        .flex()
        .flex_col()
        .child(div().w_full().h(gpui::relative(top_offset)))
        .child(
            div()
                .w(px(5.5))
                .h(gpui::relative(thumb_h))
                .rounded(px(999.0))
                .bg(rgba(0xc7daff36)),
        )
        .into_any_element()
}
