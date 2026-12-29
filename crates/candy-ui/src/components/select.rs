//! Reusable Mineral Cobalt Dropdown / Select component with L3 floating menu and checkmark indicator.

use crate::components::motion::{animate_card_drop, snappy_spring};
use crate::components::svg_icon::{IconKind, render_icon};
use crate::theme::tokens::{FONT_SM, RADIUS_SM, ThemeTokens};
use gpui::{
    AnimationExt as _, AnyElement, ElementId, InteractiveElement, IntoElement, MouseButton,
    MouseDownEvent, ParentElement, SharedString, StatefulInteractiveElement, Styled,
    Transformation, Window, deferred, div, px, radians, rgba, svg,
};
use std::rc::Rc;

#[allow(clippy::too_many_arguments)]
pub fn dropdown_select<T: Copy + PartialEq + 'static>(
    id_prefix: &'static str,
    options: &[(T, String)],
    selected: T,
    is_open: bool,
    width_px: f32,
    tokens: ThemeTokens,
    on_toggle: impl Fn(&MouseDownEvent, &mut Window, &mut gpui::App) + 'static,
    on_select: impl Fn(&T, &mut Window, &mut gpui::App) + 'static,
) -> AnyElement {
    let current_label = options
        .iter()
        .find(|(v, _)| *v == selected)
        .map(|(_, l)| l.clone())
        .unwrap_or_default();

    let trigger_id: ElementId = SharedString::from(format!("{id_prefix}-trigger")).into();
    let trigger = div()
        .id(trigger_id)
        .w(px(width_px))
        .h(px(30.0))
        .px(px(10.0))
        .rounded(px(RADIUS_SM))
        .border_1()
        .border_color(if is_open {
            tokens.focus_ring
        } else {
            tokens.border_control
        })
        .bg(tokens.control_fill)
        .flex()
        .items_center()
        .justify_between()
        .gap(px(6.0))
        .cursor_pointer()
        .hover(|s| {
            s.bg(tokens.control_hover)
                .border_color(tokens.border_control_hover)
        })
        .active(|s| {
            s.bg(tokens.control_pressed)
                .border_color(tokens.border_control_pressed)
                .shadow(crate::components::motion::pressed_inset_shadow())
                .pt(px(1.0))
        })
        .on_mouse_down(MouseButton::Left, on_toggle)
        .child(
            div()
                .flex_1()
                .overflow_hidden()
                .whitespace_nowrap()
                .text_ellipsis()
                .text_size(px(FONT_SM))
                .font_weight(gpui::FontWeight::MEDIUM)
                .text_color(tokens.fg_primary)
                .child(current_label),
        )
        .child(
            svg()
                .data(crate::components::svg_icon::icon_svg_bytes(IconKind::ChevronDown))
                .size(px(12.0))
                .text_color(tokens.fg_secondary)
                .with_spring(
                    SharedString::from(format!("{id_prefix}-chevron-rot")),
                    snappy_spring(if is_open { std::f32::consts::PI } else { 0.0 }),
                    |el, rad| el.with_transformation(Transformation::rotate(radians(rad))),
                ),
        );

    let menu = is_open.then(|| {
        let on_sel = Rc::new(on_select);
        let mut list = div()
            .id(SharedString::from(format!("{id_prefix}-menu")))
            .absolute()
            .right_0()
            .w(px(width_px))
            .max_h(px(240.0))
            .overflow_y_scroll()
            .p(px(5.0))
            .rounded(px(12.0))
            .border_1()
            .border_color(tokens.border_modal)
            .bg(tokens.l3_modal)
            .flex()
            .flex_col()
            .gap(px(2.0))
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .on_mouse_up(MouseButton::Left, |_, _, cx| cx.stop_propagation());

        for (idx, (val, label)) in options.iter().enumerate() {
            let val = *val;
            let active = val == selected;
            let cb = Rc::clone(&on_sel);
            let opt_id: ElementId = SharedString::from(format!("{id_prefix}-opt-{idx}")).into();
            list = list.child(
                div()
                    .id(opt_id)
                    .w_full()
                    .h(px(30.0))
                    .px(px(10.0))
                    .rounded(px(7.0))
                    .bg(if active {
                        tokens.selected_row_bg
                    } else {
                        rgba(0x00000000)
                    })
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap(px(6.0))
                    .cursor_pointer()
                    .hover(|s| {
                        if active {
                            s
                        } else {
                            s.bg(tokens.control_hover)
                        }
                    })
                    .active(|s| s.bg(tokens.row_pressed))
                    .on_mouse_down(MouseButton::Left, move |_, win, cx| {
                        cx.stop_propagation();
                        cb(&val, win, cx);
                    })
                    .child(
                        div()
                            .flex_1()
                            .overflow_hidden()
                            .whitespace_nowrap()
                            .text_ellipsis()
                            .text_size(px(FONT_SM))
                            .font_weight(if active {
                                gpui::FontWeight::SEMIBOLD
                            } else {
                                gpui::FontWeight::NORMAL
                            })
                            .text_color(if active {
                                tokens.accent_primary_hover
                            } else {
                                tokens.fg_primary
                            })
                            .child(label.clone()),
                    )
                    .children(active.then(|| {
                        render_icon(IconKind::Check, 12.0, tokens.accent_primary)
                    })),
            );
        }

        deferred(animate_card_drop(
            SharedString::from(format!("{id_prefix}-drop")),
            34.0,
            list,
        ))
        .with_priority(5)
    });

    div()
        .relative()
        .child(trigger)
        .children(menu)
        .into_any_element()
}
