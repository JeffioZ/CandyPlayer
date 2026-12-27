//! Unified smooth overlay-style vertical scrollbar (`3px` sleek idle line -> `6px` spring-expanded
//! pill on hover/drag) with `12px` hit lane, full mouse-wheel passthrough, and SDR/HDR palette sync.

use crate::app_shell::PlayerShell;
use crate::components::motion::snappy_spring;
use crate::controller::AppController;
use gpui::{
    AnimationExt as _, AnyElement, Context, Div, ElementId, InteractiveElement, IntoElement,
    MouseButton, MouseDownEvent, MouseMoveEvent, MouseUpEvent, ParentElement, Rgba, ScrollEvent,
    ScrollHandle, SharedString, Stateful, StatefulInteractiveElement, Styled, div, point, px, rgba,
};

pub fn scroll_handle_to_pointer_y(handle: &ScrollHandle, pointer_y: f32) {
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

fn lerp_rgba(a: Rgba, b: Rgba, t: f32) -> Rgba {
    let t = t.clamp(0.0, 1.0);
    Rgba {
        r: a.r + (b.r - a.r) * t,
        g: a.g + (b.g - a.g) * t,
        b: a.b + (b.b - a.b) * t,
        a: a.a + (b.a - a.a) * t,
    }
}

/// Wrap any scrollable `Stateful<Div>` with `.track_scroll(handle)`, wheel-repaint notification,
/// and a unified sleek right-edge scrollbar lane that appears ONLY when content overflows.
pub fn with_vertical_scrollbar(
    gutter_id: impl Into<ElementId>,
    scroll_div: Stateful<Div>,
    handle: &ScrollHandle,
    ctrl: &AppController,
    cx: &mut Context<PlayerShell>,
) -> Stateful<Div> {
    let id: ElementId = gutter_id.into();
    let wrap_id = ElementId::from((id.clone(), "wrap"));
    let tracked = scroll_div
        .overflow_y_scroll()
        .track_scroll(handle)
        .on_scroll(cx.listener(|_, _: &ScrollEvent, _, cx| {
            cx.stop_propagation();
            cx.notify();
        }));

    let Some(gutter) = render_scrollbar_gutter(id, handle, ctrl, cx) else {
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
/// Supports smooth spring expand/color shift on hover & drag, click-to-jump, drag-to-scroll,
/// and native mouse-wheel scrolling directly over the scrollbar lane.
pub fn render_scrollbar_gutter(
    gutter_id: impl Into<ElementId>,
    handle: &ScrollHandle,
    ctrl: &AppController,
    cx: &mut Context<PlayerShell>,
) -> Option<AnyElement> {
    let max_y = f32::from(handle.max_offset().y);
    if max_y <= 1.5 {
        return None;
    }
    let bounds = handle.bounds();
    let raw_viewport_h = f32::from(bounds.size.height);
    if raw_viewport_h <= 1.0 {
        return None;
    }
    let viewport_h = raw_viewport_h.max(40.0);
    let total_h = (viewport_h + max_y).max(viewport_h + 1.0);
    let thumb_ratio = (viewport_h / total_h).clamp(0.12, 0.92);
    let scrolled_y = (-f32::from(handle.offset().y)).clamp(0.0, max_y);
    let scroll_ratio = (scrolled_y / max_y).clamp(0.0, 1.0);
    // Compute explicit pixel heights so max_h-only scroll containers never collapse relative % to min_h(24px).
    let track_h = (viewport_h - 8.0).max(24.0);
    let thumb_h = (track_h * thumb_ratio).clamp(24.0, track_h);
    let top_spacer_px = ((track_h - thumb_h) * scroll_ratio).clamp(0.0, (track_h - thumb_h).max(0.0));

    let id: ElementId = gutter_id.into();
    let key = SharedString::from(format!("sb-{id:?}"));
    let anim_id = SharedString::from(format!("sb-spring-{id:?}"));

    let is_hovered = ctrl.hovered_scrollbar.as_ref() == Some(&key);
    let is_active = ctrl.active_scrollbar.as_ref() == Some(&key);
    let tokens = ctrl.tokens();

    let target = if is_active || is_hovered { 1.0f32 } else { 0.0f32 };
    let (idle_color, hover_color, active_color) = (
        tokens.scrollbar_idle,
        tokens.scrollbar_hover,
        tokens.scrollbar_active,
    );
    let target_color = if is_active { active_color } else { hover_color };

    let handle_for_down = handle.clone();
    let handle_for_move = handle.clone();
    let handle_for_wheel = handle.clone();
    let key_for_hover = key.clone();
    let key_for_down = key.clone();
    let key_for_up = key.clone();

    Some(
        div()
            .id(id)
            .flex_shrink_0()
            .w(px(12.0))
            .h(px(viewport_h))
            .py(px(4.0))
            .pr(px(3.0))
            .flex()
            .flex_col()
            .items_end()
            .cursor_pointer()
            .on_hover(cx.listener(move |this, hovered: &bool, _, cx| {
                if *hovered {
                    if this.ctrl.hovered_scrollbar.as_ref() != Some(&key_for_hover) {
                        this.ctrl.hovered_scrollbar = Some(key_for_hover.clone());
                        cx.notify();
                    }
                } else if this.ctrl.hovered_scrollbar.as_ref() == Some(&key_for_hover) {
                    this.ctrl.hovered_scrollbar = None;
                    cx.notify();
                }
            }))
            .on_scroll(cx.listener(move |_, ev: &ScrollEvent, _, cx| {
                cx.stop_propagation();
                let cur_max = f32::from(handle_for_wheel.max_offset().y).max(0.0);
                if cur_max > 0.5 {
                    let dy = f32::from(ev.delta.pixel_delta(px(36.0)).y);
                    let cur_y = f32::from(handle_for_wheel.offset().y);
                    let next_y = (cur_y + dy).clamp(-cur_max, 0.0);
                    handle_for_wheel.set_offset(point(px(0.0), px(next_y)));
                    cx.notify();
                }
            }))
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(move |this, ev: &MouseDownEvent, _, cx| {
                    cx.stop_propagation();
                    this.ctrl.active_scrollbar = Some(key_for_down.clone());
                    this.ctrl.active_scrollbar_handle = Some(handle_for_down.clone());
                    scroll_handle_to_pointer_y(&handle_for_down, f32::from(ev.position.y));
                    cx.notify();
                }),
            )
            .on_mouse_up(
                MouseButton::Left,
                cx.listener(move |this, _: &MouseUpEvent, _, cx| {
                    if this.ctrl.active_scrollbar.as_ref() == Some(&key_for_up) {
                        this.ctrl.active_scrollbar = None;
                        this.ctrl.active_scrollbar_handle = None;
                        cx.notify();
                    }
                }),
            )
            .on_mouse_move(cx.listener(move |this, ev: &MouseMoveEvent, _, cx| {
                if ev.pressed_button == Some(MouseButton::Left) {
                    scroll_handle_to_pointer_y(&handle_for_move, f32::from(ev.position.y));
                    cx.notify();
                } else if this.ctrl.active_scrollbar.is_some() {
                    this.ctrl.active_scrollbar = None;
                    this.ctrl.active_scrollbar_handle = None;
                    cx.notify();
                }
            }))
            .child(div().w_full().h(px(top_spacer_px)))
            .child(
                div()
                    .h(px(thumb_h))
                    .rounded(px(999.0))
                    .with_spring(anim_id, snappy_spring(target), move |el, v| {
                        let t = v.clamp(0.0, 1.0);
                        el.w(px(3.0 + 3.0 * t))
                            .bg(lerp_rgba(idle_color, target_color, t))
                    }),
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
        .w(px(3.0))
        .h_full()
        .py(px(4.0))
        .flex()
        .flex_col()
        .child(div().w_full().h(gpui::relative(top_offset)))
        .child(
            div()
                .w(px(3.0))
                .h(gpui::relative(thumb_h))
                .rounded(px(999.0))
                .bg(rgba(0xc7daff42)),
        )
        .into_any_element()
}
