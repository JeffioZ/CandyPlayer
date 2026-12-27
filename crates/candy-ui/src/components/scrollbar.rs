//! Unified overlay `4.5px` (`7.5px` hover) translucent scrollbar with generous `14px` hit target
//! (`0` decoration when content fits; click-to-jump + drag-to-scroll).

use crate::app_shell::PlayerShell;
use gpui::{
    AnyElement, Context, Div, ElementId, InteractiveElement, IntoElement, MouseButton,
    MouseDownEvent, MouseMoveEvent, ParentElement, ScrollEvent, ScrollHandle, SharedString,
    Stateful, StatefulInteractiveElement, Styled, div, point, px, rgba,
};

fn scroll_handle_to_pointer_y(handle: &ScrollHandle, pointer_y: f32) {
    let b = handle.bounds();
    let h = f32::from(b.size.height).max(40.0);
    let cur_max = f32::from(handle.max_offset().y).max(0.0);
    let total_h = (h + cur_max).max(h + 1.0);
    let thumb_ratio = (h / total_h).clamp(0.12, 0.92);
    let usable = (1.0 - thumb_ratio).max(0.05);
    let raw_y = ((pointer_y - f32::from(b.top())) / h).clamp(0.0, 1.0);
    let rel_y = ((raw_y - thumb_ratio * 0.5) / usable).clamp(0.0, 1.0);
    handle.set_offset(point(px(0.0), px(-rel_y * cur_max)));
}

/// Wrap any scrollable `Stateful<Div>` with `.track_scroll(handle)`, wheel-repaint notification,
/// and a dedicated right-edge scrollbar lane that appears ONLY when content overflows (zero overlap with row hover states!).
pub fn with_vertical_scrollbar(
    gutter_id: impl Into<ElementId>,
    scroll_div: Stateful<Div>,
    handle: &ScrollHandle,
    cx: &mut Context<PlayerShell>,
) -> Stateful<Div> {
    let id: ElementId = gutter_id.into();
    let wrap_id = ElementId::from((id.clone(), "wrap"));
    let tracked = scroll_div
        .overflow_y_scroll()
        .track_scroll(handle)
        .on_scroll(cx.listener(|_, _: &ScrollEvent, _, cx| {
            cx.notify();
        }));

    let Some(gutter) = render_scrollbar_gutter(id, handle, cx) else {
        return div().id(wrap_id).size_full().min_w(px(0.0)).child(tracked);
    };

    div()
        .id(wrap_id)
        .size_full()
        .min_w(px(0.0))
        .flex()
        .flex_row()
        .child(div().flex_1().min_w(px(0.0)).h_full().child(tracked))
        .child(gutter)
}

/// Render only the dedicated right-edge scrollbar lane (`None` when `max_offset.y <= 1.5px`).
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
    let handle_for_down = handle.clone();
    let handle_for_move = handle.clone();
    let id: ElementId = gutter_id.into();
    let group_name = SharedString::from(format!("sb-grp-{id:?}"));

    Some(
        div()
            .id(id)
            .group(group_name.clone())
            .flex_shrink_0()
            .w(px(14.0))
            .h_full()
            .py(px(4.0))
            .px(px(3.0))
            .rounded(px(999.0))
            .flex()
            .flex_col()
            .items_center()
            .cursor_pointer()
            .hover(|s| s.bg(rgba(0xffffff0b)))
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(move |_, ev: &MouseDownEvent, _, cx| {
                    cx.stop_propagation();
                    scroll_handle_to_pointer_y(&handle_for_down, f32::from(ev.position.y));
                    cx.notify();
                }),
            )
            .on_mouse_move(cx.listener(move |_, ev: &MouseMoveEvent, _, cx| {
                if ev.pressed_button == Some(MouseButton::Left) {
                    scroll_handle_to_pointer_y(&handle_for_move, f32::from(ev.position.y));
                    cx.notify();
                }
            }))
            .child(div().w_full().h(gpui::relative(top_spacer_ratio)))
            .child(
                div()
                    .w(px(4.5))
                    .h(gpui::relative(thumb_ratio))
                    .min_h(px(24.0))
                    .rounded(px(999.0))
                    .bg(rgba(0xc7daff44))
                    .group_hover(group_name, |s| s.w(px(7.5)).bg(rgba(0xc7daffa8))),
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
