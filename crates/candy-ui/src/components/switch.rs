//! Mineral Cobalt spring-animated toggle Switch (`DESIGN.md` Section 二 & `proto/styles.css` `.switch`).

use crate::components::motion::snappy_spring;
use crate::theme::tokens::ThemeTokens;
use gpui::{
    AnimationExt as _, AnyElement, ElementId, InteractiveElement, IntoElement, MouseButton,
    MouseDownEvent, ParentElement, Styled, Window, div, px, rgba,
};

pub fn toggle_switch(
    id: impl Into<ElementId>,
    checked: bool,
    disabled: bool,
    tokens: ThemeTokens,
    on_toggle: impl Fn(&MouseDownEvent, &mut Window, &mut gpui::App) + 'static,
) -> AnyElement {
    let elem_id: ElementId = id.into();
    let spring_id = ElementId::from((elem_id.clone(), "thumb-spring"));
    let track_bg = if checked {
        tokens.accent_primary
    } else {
        tokens.switch_track
    };
    let thumb_color = if checked {
        tokens.fg_inverse
    } else {
        tokens.fg_primary
    };
    let target_x = if checked { 16.0 } else { 0.0 };

    let thumb = div()
        .absolute()
        .top(px(2.0))
        .w(px(16.0))
        .h(px(16.0))
        .rounded(px(999.0))
        .bg(thumb_color)
        .with_spring(spring_id, snappy_spring(target_x), |el, x| {
            el.left(px(2.0 + x))
        });

    let mut track = div()
        .id(elem_id)
        .w(px(38.0))
        .h(px(22.0))
        .relative()
        .rounded(px(999.0))
        .border_1()
        .border_color(if checked {
            rgba(0x00000000)
        } else {
            tokens.border_glass
        })
        .bg(track_bg)
        .child(thumb);

    if disabled {
        track = track.opacity(0.35);
    } else {
        track = track
            .cursor_pointer()
            .hover(|s| {
                if checked {
                    s.bg(tokens.accent_primary_hover)
                } else {
                    s.bg(tokens.switch_track_hover)
                }
            })
            .on_mouse_down(MouseButton::Left, on_toggle);
    }

    track.into_any_element()
}
