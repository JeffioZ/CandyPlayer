//! Vertical `44x148px` hover volume micro-popover (`0-100%` continuous rail + seamless hover bridge + `>100%` boost dot).

use crate::app_shell::PlayerShell;
use crate::components::motion::animate_popover_rise;
use crate::components::svg_icon::{IconKind, render_icon_hoverable};
use gpui::{
    AnyElement, Bounds, Context, InteractiveElement, IntoElement, MouseButton, MouseDownEvent,
    MouseMoveEvent, ParentElement, Pixels, StatefulInteractiveElement, Styled, Window, canvas, div,
    px,
};
use std::cell::Cell;
use std::rc::Rc;

fn compute_vertical_vol_pct(
    mouse_y: f32,
    bounds: &Rc<Cell<Option<Bounds<Pixels>>>>,
    win: &Window,
) -> u16 {
    if let Some(b) = bounds.get() {
        let h = f32::from(b.size.height).max(1.0);
        let bottom = f32::from(b.origin.y) + h;
        let ratio = ((bottom - mouse_y) / h).clamp(0.0, 1.0);
        return (ratio * 100.0).round() as u16;
    }
    let win_h = f32::from(win.viewport_size().height).max(200.0);
    let rail_bottom_y = win_h - 114.0;
    let rail_top_y = rail_bottom_y - 96.0;
    let ratio = ((rail_bottom_y - mouse_y) / (rail_bottom_y - rail_top_y)).clamp(0.0, 1.0);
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
            this.ctrl.volume_hover_open = *hovered;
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
        .flex()
        .items_center()
        .justify_center()
        .cursor_pointer()
        .hover(|s| s.bg(tokens.icon_hover))
        .active(|s| s.bg(tokens.control_hover))
        .on_mouse_down(
            MouseButton::Left,
            cx.listener(|this, _, _, cx| {
                cx.stop_propagation();
                this.ctrl.toggle_mute();
                cx.notify();
            }),
        )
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

    if ctrl.volume_hover_open {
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
                    .on_mouse_move(cx.listener(|this, ev: &MouseMoveEvent, win, cx| {
                        if ev.pressed_button == Some(MouseButton::Left) {
                            let target = compute_vertical_vol_pct(
                                f32::from(ev.position.y),
                                &this.ctrl.bounds_cache.volume_rail,
                                win,
                            );
                            let delta =
                                i32::from(target) - i32::from(this.ctrl.snapshot.volume_percent);
                            if delta != 0 {
                                this.ctrl.adjust_volume(delta, false);
                                cx.notify();
                            }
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
                                    .h(gpui::relative(clamped_pct))
                                    .rounded(px(999.0))
                                    .bg(fill_color),
                            ),
                    )
            });

        // Seamless bottom hover-bridge (`pb(px(14.0))` at `bottom(px(30.0))`) so cursor never loses hover moving upward!
        let bridge = div()
            .id("vertical-volume-popover")
            .absolute()
            .bottom(px(30.0))
            .left(px(-6.0))
            .pb(px(14.0))
            .child(card);

        wrap = wrap.child(animate_popover_rise("vol-popover-rise", 30.0, bridge));
    }

    wrap.into_any_element()
}
