//! Unified multi-state buttons aligned 1:1 with `DESIGN.md` Section 二 & CandyKit `pin_toggle_icon_btn`.

use crate::components::motion::pressed_inset_shadow;
use crate::components::svg_icon::{IconKind, render_icon_hoverable};
use crate::theme::tokens::{FONT_SM, RADIUS_SM, ThemeTokens};
use gpui::{
    AnyElement, ClickEvent, ElementId, InteractiveElement, IntoElement, MouseButton,
    ParentElement, SharedString, StatefulInteractiveElement, Styled, Window, div, px, rgba,
};

/// Solid Mineral Cobalt primary button (Open File, Primary Play 36x36 anchor, Save).
pub fn primary_button(
    id: impl Into<ElementId>,
    label: impl Into<SharedString>,
    tokens: ThemeTokens,
    disabled: bool,
    on_click: impl Fn(&ClickEvent, &mut Window, &mut gpui::App) + 'static,
) -> AnyElement {
    primary_button_busy(id, label, false, tokens, disabled, on_click)
}

/// Primary button with integrated inline busy spinner (keeps button width stable, no floating external spinner).
pub fn primary_button_busy(
    id: impl Into<ElementId>,
    label: impl Into<SharedString>,
    busy: bool,
    tokens: ThemeTokens,
    disabled: bool,
    on_click: impl Fn(&ClickEvent, &mut Window, &mut gpui::App) + 'static,
) -> AnyElement {
    let elem_id: ElementId = id.into();
    let spinner_id: ElementId = ElementId::from((elem_id.clone(), "busy-spinner"));
    let is_disabled = disabled || busy;
    let mut el = div()
        .id(elem_id)
        .h(px(30.0))
        .px(px(14.0))
        .rounded(px(RADIUS_SM))
        .flex()
        .items_center()
        .justify_center()
        .gap(px(6.0))
        .bg(tokens.accent_primary)
        .text_color(tokens.fg_inverse)
        .text_size(px(FONT_SM))
        .font_weight(gpui::FontWeight::SEMIBOLD)
        .children(busy.then(|| {
            crate::components::spinner::spinner_arc_colored(
                spinner_id,
                crate::components::spinner::SpinnerSize::Small13,
                tokens.fg_inverse,
            )
        }))
        .child(label.into());

    if is_disabled {
        el = el.opacity(if busy { 0.72 } else { 0.38 });
    } else {
        el = el
            .cursor_pointer()
            .hover(|s| s.bg(tokens.accent_primary_hover))
            .active(|s| {
                s.bg(tokens.accent_primary_active)
                    .shadow(pressed_inset_shadow())
                    .pt(px(1.0))
            })
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .on_click(on_click);
    }
    el.into_any_element()
}

/// Quiet ghost button for secondary modal left-side actions (e.g. Paste, Cancel, Clear).
pub fn ghost_button(
    id: impl Into<ElementId>,
    label: impl Into<SharedString>,
    tokens: ThemeTokens,
    disabled: bool,
    on_click: impl Fn(&ClickEvent, &mut Window, &mut gpui::App) + 'static,
) -> AnyElement {
    let mut el = div()
        .id(id)
        .h(px(28.0))
        .px(px(10.0))
        .rounded(px(RADIUS_SM))
        .flex()
        .items_center()
        .justify_center()
        .text_color(tokens.fg_secondary)
        .text_size(px(FONT_SM))
        .font_weight(gpui::FontWeight::MEDIUM)
        .child(label.into());

    if disabled {
        el = el.opacity(0.35);
    } else {
        el = el
            .cursor_pointer()
            .hover(|s| s.bg(tokens.control_fill).text_color(tokens.fg_primary))
            .active(|s| s.bg(tokens.row_pressed).pt(px(1.0)))
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .on_click(on_click);
    }
    el.into_any_element()
}

/// Secondary / status-is-toggle button (`H/W 硬解`, `HDR 直通`, `检查更新`, `恢复默认` — anti-melt border).
pub fn secondary_button(
    id: impl Into<ElementId>,
    label: impl Into<SharedString>,
    tokens: ThemeTokens,
    override_amber: bool,
    disabled: bool,
    on_click: impl Fn(&ClickEvent, &mut Window, &mut gpui::App) + 'static,
) -> AnyElement {
    let fg = if override_amber {
        tokens.accent_hdr
    } else {
        tokens.fg_primary
    };
    let mut el = div()
        .id(id)
        .h(px(30.0))
        .px(px(12.0))
        .rounded(px(RADIUS_SM))
        .border_1()
        .border_color(tokens.border_control)
        .bg(tokens.control_fill)
        .text_color(fg)
        .text_size(px(FONT_SM))
        .font_weight(gpui::FontWeight::MEDIUM)
        .flex()
        .items_center()
        .justify_center()
        .child(label.into());

    if disabled {
        el = el.opacity(0.38);
    } else {
        el = el
            .cursor_pointer()
            .hover(|s| {
                s.bg(tokens.control_hover)
                    .border_color(tokens.border_control_hover)
            })
            .active(|s| {
                s.bg(tokens.control_pressed)
                    .border_color(tokens.border_control_pressed)
                    .shadow(pressed_inset_shadow())
                    .pt(px(2.5))
            })
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .on_click(on_click);
    }
    el.into_any_element()
}

/// Secondary destructive button (e.g. "移除" in error recovery card — uses `accent_danger` text).
pub fn secondary_danger_button(
    id: impl Into<ElementId>,
    label: impl Into<SharedString>,
    tokens: ThemeTokens,
    disabled: bool,
    on_click: impl Fn(&ClickEvent, &mut Window, &mut gpui::App) + 'static,
) -> AnyElement {
    let mut el = div()
        .id(id)
        .h(px(30.0))
        .px(px(12.0))
        .rounded(px(RADIUS_SM))
        .border_1()
        .border_color(tokens.border_control)
        .bg(tokens.control_fill)
        .text_color(tokens.accent_danger)
        .text_size(px(FONT_SM))
        .font_weight(gpui::FontWeight::MEDIUM)
        .flex()
        .items_center()
        .justify_center()
        .child(label.into());

    if disabled {
        el = el.opacity(0.38);
    } else {
        el = el
            .cursor_pointer()
            .hover(|s| {
                s.bg(tokens.control_hover)
                    .border_color(tokens.border_control_hover)
            })
            .active(|s| {
                s.bg(tokens.control_pressed)
                    .border_color(tokens.border_control_pressed)
                    .shadow(pressed_inset_shadow())
                    .pt(px(2.5))
            })
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .on_click(on_click);
    }
    el.into_any_element()
}

/// Fixed-slot (`32x32` or custom) pure icon button with active highlight support.
#[allow(clippy::too_many_arguments)]
pub fn icon_button(
    id: impl Into<ElementId>,
    icon: IconKind,
    box_px: f32,
    icon_px: f32,
    tokens: ThemeTokens,
    is_active: bool,
    disabled: bool,
    on_click: impl Fn(&ClickEvent, &mut Window, &mut gpui::App) + 'static,
) -> AnyElement {
    let elem_id: ElementId = id.into();
    let group_name = SharedString::from(format!("ibtn-{elem_id:?}"));
    let bg = if is_active {
        tokens.pin_active_bg
    } else {
        rgba(0x00000000)
    };
    let fg = if is_active {
        tokens.accent_primary_hover
    } else {
        tokens.fg_icon
    };
    let hover_fg = (!disabled && !is_active).then_some(tokens.fg_icon_hover);

    let mut el = div()
        .id(elem_id)
        .group(group_name.clone())
        .w(px(box_px))
        .h(px(box_px))
        .rounded(px(8.0))
        .border_1()
        .border_color(rgba(0x00000000))
        .bg(bg)
        .flex()
        .items_center()
        .justify_center()
        .child(render_icon_hoverable(icon, icon_px, fg, hover_fg, group_name));

    if disabled {
        el = el.opacity(0.32);
    } else {
        el = el
            .cursor_pointer()
            .hover(|s| s.bg(tokens.icon_hover))
            .active(|s| {
                s.bg(tokens.icon_pressed)
                    .border_color(tokens.border_control_pressed)
                    .shadow(pressed_inset_shadow())
                    .pt(px(2.5))
            })
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .on_click(on_click);
    }
    el.into_any_element()
}

/// CandyKit-aligned `pin_toggle_icon_btn`: switches `Pin` <-> `PinOff` + borderless Cobalt tint (`0.14`) + `#9EBEFF`.
pub fn pin_toggle_icon_btn(
    id: impl Into<ElementId>,
    pinned: bool,
    tokens: ThemeTokens,
    on_click: impl Fn(&ClickEvent, &mut Window, &mut gpui::App) + 'static,
) -> AnyElement {
    let elem_id: ElementId = id.into();
    let group_name = SharedString::from(format!("pbtn-{elem_id:?}"));
    let icon = if pinned { IconKind::PinOff } else { IconKind::Pin };
    let bg = if pinned {
        tokens.pin_active_bg
    } else {
        rgba(0x00000000)
    };
    let fg = if pinned {
        tokens.pin_active_fg
    } else {
        tokens.fg_icon
    };
    let hover_fg = (!pinned).then_some(tokens.fg_icon_hover);

    div()
        .id(elem_id)
        .group(group_name.clone())
        .w(px(30.0))
        .h(px(30.0))
        .rounded(px(8.0))
        .border_1()
        .border_color(rgba(0x00000000))
        .bg(bg)
        .flex()
        .items_center()
        .justify_center()
        .cursor_pointer()
        .hover(|s| s.bg(tokens.icon_hover))
        .active(|s| {
            s.bg(tokens.icon_pressed)
                .border_color(tokens.border_control_pressed)
                .shadow(pressed_inset_shadow())
                .pt(px(2.5))
        })
        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
        .on_click(on_click)
        .child(render_icon_hoverable(icon, 15.0, fg, hover_fg, group_name))
        .into_any_element()
}
