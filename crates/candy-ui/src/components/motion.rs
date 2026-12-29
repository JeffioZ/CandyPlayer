//! Unified GPU-composited micro-motion & elevation helpers aligned 1:1 with `proto/styles.css`.
//!
//! Motion tokens:
//! - `--ease-out-expo` / `ease_out_quint`: `160ms` (fast menus/panes), `200ms` (bottom popovers), `240ms` (side drawers).
//! - Critically-damped springs (`SpringConfig::new(480.0, 38.0, 1.0)`): switches, chrome auto-hide, timeline hover expand.
//! - Zero idle CPU/GPU cost: all GPUI `Animation` and settled `SpringAnimation` elements drop to `0fps` at rest.

use gpui::{
    Animation, AnimationExt as _, AnyElement, BoxShadow, Div, ElementId, InteractiveElement,
    IntoElement, ParentElement, ScrollEvent, SpringAnimation, SpringConfig, Stateful, Styled, div,
    ease_out_quint, hsla, point, px,
};
use std::time::Duration;

pub fn is_reduced_motion() -> bool {
    candy_platform::prefers_reduced_motion()
}

pub fn motion_duration(ms: u64) -> Duration {
    if is_reduced_motion() {
        Duration::from_millis(ms.min(80))
    } else {
        Duration::from_millis(ms)
    }
}

pub fn snappy_spring(target: f32) -> SpringAnimation<f32> {
    if is_reduced_motion() {
        SpringAnimation::new(SpringConfig::new(2600.0, 102.0, 1.0))
            .to(target)
            .with_epsilon(0.02)
    } else {
        SpringAnimation::new(SpringConfig::new(480.0, 38.0, 1.0))
            .to(target)
            .with_epsilon(0.004)
    }
}

pub fn soft_chrome_spring(target: f32) -> SpringAnimation<f32> {
    if is_reduced_motion() {
        SpringAnimation::new(SpringConfig::new(2600.0, 102.0, 1.0))
            .to(target)
            .with_epsilon(0.02)
    } else {
        SpringAnimation::new(SpringConfig::new(340.0, 34.0, 1.0))
            .to(target)
            .with_epsilon(0.004)
    }
}

pub fn pressed_inset_shadow() -> Vec<BoxShadow> {
    vec![BoxShadow {
        color: hsla(0.0, 0.0, 0.0, 0.42),
        offset: point(px(0.0), px(1.5)),
        blur_radius: px(4.0),
        spread_radius: px(0.0),
        inset: true,
    }]
}

pub fn elevated_popover_shadow() -> Vec<BoxShadow> {
    vec![
        BoxShadow {
            color: hsla(0.0, 0.0, 0.0, 0.58),
            offset: point(px(0.0), px(18.0)),
            blur_radius: px(46.0),
            spread_radius: px(0.0),
            inset: false,
        },
        BoxShadow {
            color: hsla(0.6, 0.25, 0.92, 0.08),
            offset: point(px(0.0), px(1.0)),
            blur_radius: px(0.0),
            spread_radius: px(0.0),
            inset: true,
        },
    ]
}

pub fn elevated_modal_shadow() -> Vec<BoxShadow> {
    vec![
        BoxShadow {
            color: hsla(0.0, 0.0, 0.0, 0.72),
            offset: point(px(0.0), px(28.0)),
            blur_radius: px(76.0),
            spread_radius: px(0.0),
            inset: false,
        },
        BoxShadow {
            color: hsla(0.6, 0.25, 0.92, 0.09),
            offset: point(px(0.0), px(1.0)),
            blur_radius: px(0.0),
            spread_radius: px(0.0),
            inset: true,
        },
    ]
}

/// Compute exact horizontal `left_px` centered above a trigger slot on `#bottom-control-capsule` (`proto/app.js` `anchorPopoverTo`).
/// `offset_from_capsule_right`: pixel distance from the centered `800px` control capsule's right edge to the trigger button center.
pub fn compute_control_popover_left(
    win_w: f32,
    popover_w: f32,
    offset_from_capsule_right: f32,
) -> f32 {
    let capsule_w = (win_w - 36.0).clamp(280.0, 800.0);
    let capsule_right = (win_w + capsule_w) * 0.5;
    let trigger_center_x = capsule_right - offset_from_capsule_right;
    let desired_left = (trigger_center_x - popover_w * 0.5).min(capsule_right - popover_w);
    desired_left.clamp(12.0, (win_w - popover_w - 12.0).max(12.0))
}

/// Smart bottom control-bar popover entrance & sibling cross-switch (`user_global` Iron Law #7):
/// - First open from closed state (`sibling_switch == false`): `180ms ease_out_quint` `popRiseIn` (`8px` rise + `0 -> 1` opacity).
/// - Switching from an already-open bottom popover (`sibling_switch == true`): outer glass card stays solid at `bottom: 102px`
///   without dropping to 0 opacity or bouncing vertically, gliding horizontally via critically-damped `snappy_spring(left_px)`
///   while inner content settles via a subtle `110ms` `0.82 -> 1.0` cross-fade!
pub fn present_anchored_bottom_popover(
    anim_id: impl Into<ElementId>,
    left_px: f32,
    target_bottom_px: f32,
    sibling_switch: bool,
    is_closing: bool,
    el: Stateful<Div>,
) -> AnyElement {
    let reduced = is_reduced_motion();
    let card = el
        .shadow(elevated_popover_shadow())
        .on_scroll(|_: &ScrollEvent, _, cx| cx.stop_propagation());

    // Closing popovers pin directly to `left_px` so they never collide with a newly opening
    // bottom popover on the shared `"bottom-control-popover-glide-x"` spring ID.
    if is_closing {
        let travel = if reduced { 0.0 } else { 6.0 };
        return div()
            .absolute()
            .left(px(left_px))
            .child(card)
            .with_animation(
                anim_id,
                Animation::new(motion_duration(135)).with_easing(ease_out_quint()),
                move |d, t| {
                    d.opacity((1.0 - t).max(0.0))
                        .bottom(px(target_bottom_px - travel * t))
                },
            )
            .into_any_element();
    }

    if sibling_switch {
        let outer = div()
            .absolute()
            .bottom(px(target_bottom_px))
            .child(card.with_animation(
                anim_id,
                Animation::new(motion_duration(110)).with_easing(ease_out_quint()),
                |d, t| d.opacity(0.84 + 0.16 * t),
            ));
        return if reduced {
            outer.left(px(left_px)).into_any_element()
        } else {
            outer
                .with_spring(
                    "bottom-control-popover-glide-x",
                    snappy_spring(left_px),
                    |wrap, x| wrap.left(px(x)),
                )
                .into_any_element()
        };
    }

    let travel = if reduced { 0.0 } else { 8.0 };
    let animated = div()
        .relative()
        .child(card)
        .with_animation(
            anim_id,
            Animation::new(motion_duration(180)).with_easing(ease_out_quint()),
            move |d, t| d.opacity(t).top(px(travel * (1.0 - t))),
        );
    let outer = div()
        .absolute()
        .bottom(px(target_bottom_px))
        .child(animated);
    if reduced {
        outer.left(px(left_px)).into_any_element()
    } else {
        outer
            .with_spring(
                "bottom-control-popover-glide-x",
                snappy_spring(left_px),
                |wrap, x| wrap.left(px(x)),
            )
            .into_any_element()
    }
}

/// Bottom-anchored popover `popRiseIn` (`200ms ease_out_quint`: rises `10px` + fades `0 -> 1`).
pub fn animate_popover_rise(
    anim_id: impl Into<ElementId>,
    target_bottom_px: f32,
    el: Stateful<Div>,
) -> AnyElement {
    animate_popover_rise_state(anim_id, target_bottom_px, false, el)
}

pub fn animate_popover_rise_state(
    anim_id: impl Into<ElementId>,
    target_bottom_px: f32,
    is_closing: bool,
    el: Stateful<Div>,
) -> AnyElement {
    let reduced = is_reduced_motion();
    let ms = if is_closing { 130 } else { 185 };
    let travel = if reduced { 0.0 } else if is_closing { 6.0 } else { 8.0 };
    el.shadow(elevated_popover_shadow())
        .with_animation(
            anim_id,
            Animation::new(motion_duration(ms)).with_easing(ease_out_quint()),
            move |d, t| {
                if is_closing {
                    d.opacity((1.0 - t).max(0.0))
                        .bottom(px(target_bottom_px - travel * t))
                } else {
                    d.opacity(t)
                        .bottom(px(target_bottom_px - travel * (1.0 - t)))
                }
            },
        )
        .into_any_element()
}

/// Right-anchored drawer `drawerSlideIn` (`220ms ease_out_quint`: slides from right `18px` + fades `0 -> 1`).
pub fn animate_drawer_slide(
    anim_id: impl Into<ElementId>,
    target_right_px: f32,
    el: Stateful<Div>,
) -> AnyElement {
    animate_drawer_slide_state(anim_id, target_right_px, false, el)
}

pub fn animate_drawer_slide_state(
    anim_id: impl Into<ElementId>,
    target_right_px: f32,
    is_closing: bool,
    el: Stateful<Div>,
) -> AnyElement {
    let reduced = is_reduced_motion();
    let ms = if is_closing { 145 } else { 220 };
    let travel = if reduced { 0.0 } else { 18.0 };
    el.shadow(elevated_popover_shadow())
        .on_scroll(|_: &ScrollEvent, _, cx| cx.stop_propagation())
        .with_animation(
            anim_id,
            Animation::new(motion_duration(ms)).with_easing(ease_out_quint()),
            move |d, t| {
                if is_closing {
                    d.opacity((1.0 - t).max(0.0))
                        .right(px(target_right_px - travel * t))
                } else {
                    d.opacity(t)
                        .right(px(target_right_px - travel * (1.0 - t)))
                }
            },
        )
        .into_any_element()
}

/// Top-anchored card / context menu `panelFadeIn` (`180ms ease_out_quint`: settles `6px` down + fades `0 -> 1`).
pub fn animate_card_drop(
    anim_id: impl Into<ElementId>,
    target_top_px: f32,
    el: Stateful<Div>,
) -> AnyElement {
    animate_card_drop_state(anim_id, target_top_px, false, el)
}

pub fn animate_card_drop_state(
    anim_id: impl Into<ElementId>,
    target_top_px: f32,
    is_closing: bool,
    el: Stateful<Div>,
) -> AnyElement {
    let reduced = is_reduced_motion();
    let ms = if is_closing { 135 } else { 180 };
    let travel = if reduced { 0.0 } else if is_closing { 5.0 } else { 6.0 };
    el.shadow(elevated_popover_shadow())
        .on_scroll(|_: &ScrollEvent, _, cx| cx.stop_propagation())
        .with_animation(
            anim_id,
            Animation::new(motion_duration(ms)).with_easing(ease_out_quint()),
            move |d, t| {
                if is_closing {
                    d.opacity((1.0 - t).max(0.0))
                        .top(px(target_top_px - travel * t))
                } else {
                    d.opacity(t)
                        .top(px(target_top_px - travel * (1.0 - t)))
                }
            },
        )
        .into_any_element()
}

/// Sub-tab content `paneReveal` (`150ms ease_out_quint` pure opacity cross-fade — zero `mt` layout shift).
pub fn animate_pane_reveal(anim_id: impl Into<ElementId>, el: Div) -> AnyElement {
    el.with_animation(
        anim_id,
        Animation::new(motion_duration(150)).with_easing(ease_out_quint()),
        |d, t| d.opacity(t),
    )
    .into_any_element()
}
