//! Vertical `44x148px` hover volume micro-popover (`0-100%` continuous rail + seamless hover bridge + `>100%` boost dot).

use crate::app_shell::PlayerShell;
use crate::components::motion::{elevated_popover_shadow, is_reduced_motion, motion_duration};
use crate::components::slider::{
    begin_slider_drag, clamp_unit_f32, end_slider_drag, is_slider_dragging,
};
use crate::components::svg_icon::{IconKind, render_icon_hoverable};
use gpui::{
    AnimationExt as _, AnyElement, Bounds, Context, InteractiveElement, IntoElement, MouseButton,
    MouseDownEvent, MouseMoveEvent, MouseUpEvent, ParentElement, Pixels,
    StatefulInteractiveElement, Styled, Window, canvas, div, px,
};
use std::cell::Cell;
use std::rc::Rc;

const VOLUME_RAIL_DRAG_ID: &str = "vertical-volume-rail";

fn compute_vertical_vol_pct(
    mouse_y: f32,
    bounds: &Rc<Cell<Option<Bounds<Pixels>>>>,
    win: &Window,
) -> u16 {
    if let Some(b) = bounds.get() {
        let h = f32::from(b.size.height).max(1.0);
        let bottom = f32::from(b.origin.y) + h;
        let ratio = clamp_unit_f32((bottom - mouse_y) / h);
        return (ratio * 100.0).round() as u16;
    }
    let win_h = f32::from(win.viewport_size().height).max(200.0);
    let rail_bottom_y = win_h - 114.0;
    let rail_top_y = rail_bottom_y - 96.0;
    let ratio = clamp_unit_f32((rail_bottom_y - mouse_y) / (rail_bottom_y - rail_top_y));
    (ratio * 100.0).round() as u16
}

pub fn render_volume_slot(shell: &PlayerShell, cx: &mut Context<PlayerShell>) -> AnyElement {
    let ctrl = &shell.ctrl;
    let tokens = ctrl.tokens();
    let vol = ctrl.snapshot.volume_percent;
    let muted = ctrl.snapshot.muted || vol == 0;
    let is_boost = vol > 100;
    let icon = if muted {
        IconKind::VolumeMute
    } else {
        IconKind::VolumeOn
    };

    let mut wrap = div()
        .id("volume-slot-wrap")
        .w(px(32.0))
        .h(px(32.0))
        .relative()
        .flex()
        .items_center()
        .justify_center()
        .on_hover(cx.listener(|this, hovered: &bool, _, cx| {
            let now = std::time::Instant::now();
            this.ctrl.volume_btn_hovered = *hovered;
            if this.ctrl.volume_btn_hovered || this.ctrl.volume_card_hovered {
                this.ctrl.volume_leave_close_at = None;
                this.ctrl.volume_closing_until = None;
                if !this.ctrl.volume_hover_open {
                    this.ctrl.volume_seq = this.ctrl.volume_seq.wrapping_add(1);
                    this.ctrl.volume_hover_open = true;
                }
            } else if this.ctrl.volume_hover_open {
                // 140ms leave grace covers moving upward from the 32px button into the floating card.
                this.ctrl.volume_leave_close_at =
                    Some(now + std::time::Duration::from_millis(140));
            }
            cx.notify();
        }));

    let icon_color = if muted {
        tokens.fg_muted
    } else if is_boost {
        tokens.accent_hdr
    } else {
        tokens.fg_icon
    };
    let hover_color = (!muted && !is_boost).then_some(tokens.fg_icon_hover);
    let mut trigger = div()
        .id("volume-mute-btn")
        .group("volume-mute-btn")
        .w(px(32.0))
        .h(px(32.0))
        .rounded(px(8.0))
        .border_1()
        .border_color(gpui::rgba(0x00000000))
        .flex()
        .items_center()
        .justify_center()
        .cursor_pointer()
        .hover(|s| s.bg(tokens.icon_hover))
        .active(|s| {
            s.bg(tokens.icon_pressed)
                .border_color(tokens.border_control_pressed)
                .shadow(crate::components::motion::pressed_inset_shadow())
                .pt(px(2.5))
        })
        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
        .on_click(cx.listener(|this, _, _, cx| {
            cx.stop_propagation();
            this.ctrl.toggle_mute();
            cx.notify();
        }))
        .on_scroll(cx.listener(|this, ev: &gpui::ScrollEvent, _, cx| {
            let dy = ev.delta.pixel_delta(px(20.0)).y;
            let step = if f32::from(dy) > 0.0 { 5 } else { -5 };
            this.ctrl.adjust_volume(step, true);
            cx.notify();
        }))
        .child(render_icon_hoverable(
            icon,
            16.0,
            icon_color,
            hover_color,
            "volume-mute-btn",
        ));

    if is_boost {
        trigger = trigger.child(
            div()
                .absolute()
                .top(px(5.0))
                .right(px(5.0))
                .w(px(5.0))
                .h(px(5.0))
                .rounded(px(999.0))
                .bg(tokens.accent_hdr),
        );
    }

    wrap = wrap.child(trigger);

    let now = std::time::Instant::now();
    let vol_closing =
        !ctrl.volume_hover_open && ctrl.volume_closing_until.is_some_and(|u| now < u);
    if ctrl.volume_hover_open || vol_closing {
        let clamped_pct = if muted {
            0.0
        } else {
            vol.min(100) as f32 / 100.0
        };
        let fill_color = if muted {
            tokens.fg_muted
        } else if is_boost {
            tokens.accent_hdr
        } else {
            tokens.accent_primary
        };

        let card = div()
            .w(px(44.0))
            .h(px(148.0))
            .p(px(8.0))
            .rounded(px(12.0))
            .border_1()
            .border_color(tokens.border_glass)
            .bg(tokens.l2_popover)
            .shadow(elevated_popover_shadow())
            .flex()
            .flex_col()
            .items_center()
            .justify_between()
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .on_scroll(cx.listener(|this, ev: &gpui::ScrollEvent, _, cx| {
                let dy = ev.delta.pixel_delta(px(20.0)).y;
                let step = if f32::from(dy) > 0.0 { 5 } else { -5 };
                this.ctrl.adjust_volume(step, true);
                cx.notify();
            }))
            .child(
                div()
                    .font_family(crate::theme::tokens::mono_font_family())
                    .text_size(px(11.0))
                    .font_weight(gpui::FontWeight::SEMIBOLD)
                    .text_color(if muted {
                        tokens.fg_muted
                    } else if is_boost {
                        tokens.accent_hdr
                    } else {
                        tokens.fg_primary
                    })
                    .child(if muted {
                        "静音".into()
                    } else {
                        format!("{vol}%")
                    }),
            )
            .child({
                let capture_vol = Rc::clone(&ctrl.bounds_cache.volume_rail);
                div()
                    .id("vertical-volume-rail")
                    .w(px(20.0))
                    .h(px(96.0))
                    .relative()
                    .flex()
                    .items_center()
                    .justify_center()
                    .cursor_pointer()
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(|this, ev: &MouseDownEvent, win, cx| {
                            cx.stop_propagation();
                            begin_slider_drag(VOLUME_RAIL_DRAG_ID);
                            let target = compute_vertical_vol_pct(
                                f32::from(ev.position.y),
                                &this.ctrl.bounds_cache.volume_rail,
                                win,
                            );
                            let delta =
                                i32::from(target) - i32::from(this.ctrl.snapshot.volume_percent);
                            this.ctrl.adjust_volume(delta, false);
                            cx.notify();
                        }),
                    )
                    .on_mouse_up(MouseButton::Left, |_: &MouseUpEvent, _, _| {
                        end_slider_drag(VOLUME_RAIL_DRAG_ID);
                    })
                    .on_mouse_move(cx.listener(|this, ev: &MouseMoveEvent, win, cx| {
                        if ev.pressed_button == Some(MouseButton::Left) {
                            if is_slider_dragging(VOLUME_RAIL_DRAG_ID) {
                                let target = compute_vertical_vol_pct(
                                    f32::from(ev.position.y),
                                    &this.ctrl.bounds_cache.volume_rail,
                                    win,
                                );
                                let delta = i32::from(target)
                                    - i32::from(this.ctrl.snapshot.volume_percent);
                                if delta != 0 {
                                    this.ctrl.adjust_volume(delta, false);
                                    cx.notify();
                                }
                            }
                        } else {
                            end_slider_drag(VOLUME_RAIL_DRAG_ID);
                        }
                    }))
                    .child(
                        canvas(
                            move |bounds, _, _| {
                                capture_vol.set(Some(bounds));
                            },
                            |_, _, _, _| {},
                        )
                        .absolute()
                        .inset_0(),
                    )
                    .child(
                        div()
                            .w(px(6.0))
                            .h_full()
                            .rounded(px(999.0))
                            .bg(tokens.slider_track)
                            .flex()
                            .flex_col()
                            .justify_end()
                            .overflow_hidden()
                            .child(
                                div()
                                    .w_full()
                                    .rounded(px(999.0))
                                    .bg(fill_color)
                                    .with_spring(
                                        "vol-rail-fill-spring",
                                        crate::components::motion::snappy_spring(clamped_pct),
                                        |el, p| el.h(gpui::relative(p.clamp(0.0, 1.0))),
                                    ),
                            ),
                    )
            });

        // Seamless bottom hover-bridge (`bottom: 28px`, `pb: 16px` overlapping top 4px of the 32px button)
        // with its own `on_hover` so moving upward from the icon into the floating card never closes it!
        let bridge = div()
            .id("vertical-volume-popover")
            .absolute()
            .bottom(px(28.0))
            .left(px(-6.0))
            .pb(px(16.0))
            .bg(gpui::rgba(0x00000001))
            .on_hover(cx.listener(|this, hovered: &bool, _, cx| {
                let now = std::time::Instant::now();
                this.ctrl.volume_card_hovered = *hovered;
                if this.ctrl.volume_btn_hovered || this.ctrl.volume_card_hovered {
                    this.ctrl.volume_leave_close_at = None;
                    this.ctrl.volume_closing_until = None;
                    this.ctrl.volume_hover_open = true;
                } else if this.ctrl.volume_hover_open {
                    this.ctrl.volume_leave_close_at =
                        Some(now + std::time::Duration::from_millis(140));
                }
                cx.notify();
            }))
            .child(card);

        let anim_id = gpui::SharedString::from(if vol_closing {
            format!("vol-popover-exit-{}", ctrl.volume_seq)
        } else {
            format!("vol-popover-rise-{}", ctrl.volume_seq)
        });
        let reduced = is_reduced_motion();
        let ms = if vol_closing { 130 } else { 185 };
        let travel = if reduced { 0.0 } else if vol_closing { 6.0 } else { 8.0 };
        wrap = wrap.child(bridge.with_animation(
            anim_id,
            gpui::Animation::new(motion_duration(ms)).with_easing(gpui::ease_out_quint()),
            move |d, t| {
                if vol_closing {
                    d.opacity((1.0 - t).max(0.0)).bottom(px(28.0 - travel * t))
                } else {
                    d.opacity(t).bottom(px(28.0 - travel * (1.0 - t)))
                }
            },
        ));
    }

    wrap.into_any_element()
}
