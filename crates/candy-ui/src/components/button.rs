//! Unified multi-state buttons aligned 1:1 with `DESIGN.md` Section 二 & CandyKit `pin_toggle_icon_btn`.

use crate::components::svg_icon::{IconKind, render_icon};
use crate::theme::tokens::{FONT_BASE, FONT_SM, RADIUS_SM, ThemeTokens};
use gpui::{
    AnyElement, ElementId, InteractiveElement, IntoElement, MouseButton, MouseDownEvent,
    ParentElement, SharedString, StatefulInteractiveElement, Styled, Window, div, px, rgba,
};

/// Solid Mineral Cobalt primary button (Open File, Primary Play 36x36 anchor, Save).
pub fn primary_button(
    id: impl Into<ElementId>,
    label: impl Into<SharedString>,
    tokens: ThemeTokens,
    disabled: bool,
    on_click: impl Fn(&MouseDownEvent, &mut Window, &mut gpui::App) + 'static,
) -> AnyElement {
    let mut el = div()
        .id(id)
        .h(px(32.0))
        .px(px(14.0))
        .rounded(px(RADIUS_SM))
        .flex()
        .items_center()
        .justify_center()
        .bg(tokens.accent_primary)
        .text_color(tokens.fg_inverse)
        .text_size(px(FONT_BASE))
        .font_weight(gpui::FontWeight::SEMIBOLD)
        .child(label.into());

    if disabled {
        el = el.opacity(0.38);
    } else {
        el = el
            .cursor_pointer()
            .hover(|s| s.bg(tokens.accent_primary_hover))
            .active(|s| s.bg(tokens.accent_primary_active))
            .on_mouse_down(MouseButton::Left, on_click);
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
    on_click: impl Fn(&MouseDownEvent, &mut Window, &mut gpui::App) + 'static,
) -> AnyElement {
    let fg = if override_amber {
        tokens.accent_hdr
    } else {
        tokens.fg_primary
    };
    let mut el = div()
        .id(id)
        .h(px(28.0))
        .px(px(10.0))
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
            .hover(|s| s.bg(tokens.control_hover))
            .active(|s| s.bg(tokens.control_pressed))
            .on_mouse_down(MouseButton::Left, on_click);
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
    on_click: impl Fn(&MouseDownEvent, &mut Window, &mut gpui::App) + 'static,
) -> AnyElement {
    let bg = if is_active {
        tokens.pin_active_bg
    } else {
        rgba(0x00000000)
    };
    let fg = if is_active {
        tokens.accent_primary_hover
    } else {
        tokens.fg_primary
    };

    let mut el = div()
        .id(id)
        .w(px(box_px))
        .h(px(box_px))
        .rounded(px(8.0))
        .bg(bg)
        .flex()
        .items_center()
        .justify_center()
        .child(render_icon(icon, icon_px, fg));

    if disabled {
        el = el.opacity(0.32);
    } else {
        el = el
            .cursor_pointer()
            .hover(|s| s.bg(tokens.icon_hover))
            .active(|s| s.bg(tokens.control_hover))
            .on_mouse_down(MouseButton::Left, on_click);
    }
    el.into_any_element()
}

/// CandyKit-aligned `pin_toggle_icon_btn`: switches `Pin` <-> `PinOff` + borderless Cobalt tint (`0.14`) + `#9EBEFF`.
pub fn pin_toggle_icon_btn(
    id: impl Into<ElementId>,
    pinned: bool,
    tokens: ThemeTokens,
    on_click: impl Fn(&MouseDownEvent, &mut Window, &mut gpui::App) + 'static,
) -> AnyElement {
    let icon = if pinned { IconKind::PinOff } else { IconKind::Pin };
    let bg = if pinned {
        tokens.pin_active_bg
    } else {
        rgba(0x00000000)
    };
    let fg = if pinned {
        tokens.pin_active_fg
    } else {
        tokens.fg_secondary
    };

    div()
        .id(id)
        .w(px(30.0))
        .h(px(30.0))
        .rounded(px(8.0))
        .bg(bg)
        .flex()
        .items_center()
        .justify_center()
        .cursor_pointer()
        .hover(|s| s.bg(tokens.icon_hover))
        .on_mouse_down(MouseButton::Left, on_click)
        .child(render_icon(icon, 15.0, fg))
        .into_any_element()
}
