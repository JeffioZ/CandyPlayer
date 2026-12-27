//! Mineral Cobalt spring-animated toggle Switch (`DESIGN.md` Section 二 & `proto/styles.css` `.switch`).

use crate::components::motion::{pressed_inset_shadow, snappy_spring};
use crate::theme::tokens::ThemeTokens;
use gpui::{
    AnimationExt as _, AnyElement, ElementId, InteractiveElement, IntoElement, MouseButton,
    MouseDownEvent, ParentElement, Rgba, StatefulInteractiveElement, Styled, Window, div, px, rgba,
};

fn lerp_rgba(a: Rgba, b: Rgba, t: f32) -> Rgba {
    let t = t.clamp(0.0, 1.0);
    Rgba {
        r: a.r + (b.r - a.r) * t,
        g: a.g + (b.g - a.g) * t,
        b: a.b + (b.b - a.b) * t,
        a: a.a + (b.a - a.a) * t,
    }
}

pub fn toggle_switch(
    id: impl Into<ElementId>,
    checked: bool,
    disabled: bool,
    tokens: ThemeTokens,
    on_toggle: impl Fn(&MouseDownEvent, &mut Window, &mut gpui::App) + 'static,
) -> AnyElement {
    let elem_id: ElementId = id.into();
    let track_spring_id = ElementId::from((elem_id.clone(), "track-spring"));
    let target = if checked { 1.0 } else { 0.0 };
    let off_bg = tokens.switch_track;
    let on_bg = tokens.accent_primary;
    let off_border = tokens.border_glass;
    let on_border = rgba(0x00000000);
    let off_thumb = tokens.fg_primary;
    let on_thumb = tokens.fg_inverse;

    let mut track = div()
        .id(elem_id)
        .w(px(38.0))
        .h(px(22.0))
        .relative()
        .rounded(px(999.0))
        .border_1();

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
            .active(|s| s.opacity(0.84).shadow(pressed_inset_shadow()))
            .on_mouse_down(MouseButton::Left, on_toggle);
    }

    track
        .with_spring(track_spring_id, snappy_spring(target), move |el, p| {
            let p = p.clamp(0.0, 1.0);
            el.bg(lerp_rgba(off_bg, on_bg, p))
                .border_color(lerp_rgba(off_border, on_border, p))
                .child(
                    div()
                        .absolute()
                        .top(px(2.0))
                        .left(px(2.0 + 16.0 * p))
                        .w(px(16.0))
                        .h(px(16.0))
                        .rounded(px(999.0))
                        .bg(lerp_rgba(off_thumb, on_thumb, p)),
                )
        })
        .into_any_element()
}
