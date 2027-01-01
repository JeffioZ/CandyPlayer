//! Mineral Cobalt Cinema design system primitives (`egui 0.38.1`).
//!
//! Eliminates all stock `egui` widget drift (chunky sliders, native `egui::Window` titlebars,
//! top-biased `Frame`-wrapped hotkey pills) and enforces pixel-geometry, shadows,
//! dividers, segmented pills, optical ink centering, and bottom-popover anchoring.

use crate::components::icons::{IconAtlas, IconKind, paint_icon_in_rect};
use crate::theme::tokens::{
    FONT_BASE, FONT_MD, FONT_SM, FONT_XS, RADIUS_MODAL, RADIUS_PILL, RADIUS_SM,
    ThemeTokens,
};
use egui::{
    Align, Align2, Area, Color32, CornerRadius, FontId, Frame, Id, Layout, Margin, Order, Pos2,
    Rect, Response, ScrollArea, Sense, Shadow, Stroke, StrokeKind, Ui, Vec2,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ButtonTone {
    Normal,
    Amber,
    Danger,
}

/// Compute horizontal popover origin aligned with its control-bar trigger.
/// Centers each bottom popover above its exact control-bar trigger icon offset from capsule right.
pub fn compute_control_popover_left(
    stage_rect: Rect,
    popover_w: f32,
    offset_from_capsule_right: f32,
) -> f32 {
    let win_w = stage_rect.width();
    let capsule_w = (win_w - 36.0).clamp(280.0, 800.0);
    let capsule_right = stage_rect.center().x + capsule_w * 0.5;
    let trigger_cx = capsule_right - offset_from_capsule_right;
    let raw_left = (trigger_cx - popover_w * 0.5).min(capsule_right - popover_w);
    let min_x = stage_rect.left() + 12.0;
    let max_x = (stage_rect.right() - popover_w - 12.0).max(min_x);
    raw_left.clamp(min_x, max_x)
}

/// Optical-ink-centered `kbd_badge` painted inside an arbitrary `pill_rect` (`h = 19px`).
/// Uses `galley.mesh_bounds` so cap-height shortcut glyphs (`Ctrl+U`, `Space`, `Esc`) sit
/// mathematically dead-center vertically with ZERO high-bias across all Windows/macOS/Linux fonts.
pub fn paint_kbd_badge_at(ui: &Ui, center: Pos2, shortcut: &str, tokens: &ThemeTokens) -> Rect {
    let galley = ui.painter().layout_no_wrap(
        shortcut.to_owned(),
        FontId::proportional(FONT_XS),
        tokens.fg_muted,
    );
    let w = (galley.size().x + 10.0).max(19.0).ceil();
    let pill_rect = Rect::from_center_size(
        Pos2::new(center.x.round(), center.y.round()),
        Vec2::new(w, 19.0),
    );
    ui.painter()
        .rect_filled(pill_rect, CornerRadius::same(4), tokens.pill_track);
    ui.painter().rect_stroke(
        pill_rect,
        CornerRadius::same(4),
        Stroke::new(1.0, tokens.border_subtle),
        StrokeKind::Inside,
    );
    let ink = if galley.mesh_bounds.is_positive() {
        galley.mesh_bounds
    } else {
        galley.rect
    };
    let text_pos = Pos2::new(
        (pill_rect.center().x - ink.center().x).round(),
        (pill_rect.center().y - ink.center().y).round(),
    );
    ui.painter().galley(text_pos, galley, tokens.fg_muted);
    pill_rect
}

/// Paint a `kbd_badge` right-aligned and vertically centered inside `row_rect` without
/// touching the parent `Ui` layout cursor (prevents `scope_builder` cursor-rewind overlap!).
pub fn paint_kbd_badge_right(
    ui: &Ui,
    row_rect: Rect,
    right_pad: f32,
    shortcut: &str,
    tokens: &ThemeTokens,
) -> f32 {
    let galley = ui.painter().layout_no_wrap(
        shortcut.to_owned(),
        FontId::proportional(FONT_XS),
        tokens.fg_muted,
    );
    let w = (galley.size().x + 10.0).max(19.0).ceil();
    let center = Pos2::new(row_rect.right() - right_pad - w * 0.5, row_rect.center().y);
    paint_kbd_badge_at(ui, center, shortcut, tokens);
    w
}

/// Inline `kbd_badge` (`h = 19px`, `min_w = 19px`, `px = 5px`, `r = 4px`, `tokens.pill_track`).
pub fn kbd_badge_inline(ui: &mut Ui, shortcut: &str, tokens: &ThemeTokens) -> Response {
    let galley = ui.painter().layout_no_wrap(
        shortcut.to_owned(),
        FontId::proportional(FONT_XS),
        tokens.fg_muted,
    );
    let w = (galley.size().x + 10.0).max(19.0).ceil();
    let (pill_rect, resp) = ui.allocate_exact_size(Vec2::new(w, 19.0), Sense::hover());
    paint_kbd_badge_at(ui, pill_rect.center(), shortcut, tokens);
    resp
}

/// popover surface (`px: 14, pt: 12, pb: 14, r: 14, l2_popover, border_glass, deep shadow`).
pub fn popover_card_frame(tokens: &ThemeTokens) -> Frame {
    Frame::new()
        .fill(tokens.l2_popover)
        .stroke(Stroke::new(1.0, tokens.border_glass))
        .corner_radius(CornerRadius::same(14))
        .inner_margin(Margin {
            left: 14,
            right: 14,
            top: 12,
            bottom: 14,
        })
        .shadow(Shadow {
            offset: [0, 12],
            blur: 32,
            spread: 0,
            color: Color32::from_black_alpha(148),
        })
}

/// Paint a full-window L4 scrim (`#04060A8F`) + centered L3 modal card (`r = 16`)
/// with restrained `180ms ease_out_quint` fade & `10px` gentle rise.
/// Returns `true` if the user clicked the scrim outside the card to dismiss.
pub fn show_modal_dialog<R>(
    ctx: &egui::Context,
    id: &str,
    stage_rect: Rect,
    width: f32,
    height: f32,
    tokens: &ThemeTokens,
    add_contents: impl FnOnce(&mut Ui) -> R,
) -> (bool, R) {
    let t = crate::components::motion::animate_enter(ctx, &format!("{id}_enter"), 1, 180.0);
    let rise_y = crate::components::motion::travel_px(10.0) * (1.0 - t);
    let mut scrim_clicked = false;
    Area::new(Id::unique(format!("{id}_scrim")))
        .fixed_pos(stage_rect.min)
        .order(Order::Foreground)
        .fade_in(false)
        .interactable(true)
        .show(ctx, |ui| {
            let (sr, resp) = ui.allocate_exact_size(stage_rect.size(), Sense::click());
            ui.painter()
                .rect_filled(sr, 0.0, tokens.l4_scrim.gamma_multiply(t));
            if resp.clicked() {
                scrim_clicked = true;
            }
        });

    let clamped_w = width.min((stage_rect.width() - 32.0).max(280.0)).round();
    let clamped_h = height.min((stage_rect.height() - 32.0).max(180.0)).round();
    let card_pos = Pos2::new(
        (stage_rect.center().x - clamped_w * 0.5).round(),
        (stage_rect.center().y - clamped_h * 0.5 + rise_y).round(),
    );
    let card_rect = Rect::from_min_size(card_pos, Vec2::new(clamped_w, clamped_h));
    let mut inner_ret = None;

    let card_resp = Area::new(Id::unique(format!("{id}_card")))
        .fixed_pos(card_pos)
        .default_size(card_rect.size())
        .order(Order::Foreground)
        .fade_in(false)
        .interactable(true)
        .show(ctx, |ui| {
            ui.set_min_size(card_rect.size());
            ui.set_max_size(card_rect.size());
            ui.multiply_opacity(t);
            let modal_shadow = Shadow {
                offset: [0, 10],
                blur: 28,
                spread: 0,
                color: Color32::from_black_alpha(132),
            };
            ui.painter()
                .add(modal_shadow.as_shape(card_rect, CornerRadius::same(RADIUS_MODAL)));
            ui.painter().rect_filled(
                card_rect,
                CornerRadius::same(RADIUS_MODAL),
                tokens.l3_modal,
            );
            ui.scope_builder(egui::UiBuilder::new().max_rect(card_rect), |ui| {
                ui.set_clip_rect(card_rect);
                ui.set_min_size(card_rect.size());
                ui.set_max_size(card_rect.size());
                ui.spacing_mut().item_spacing = Vec2::ZERO;
                inner_ret = Some(add_contents(ui));
            });
            ui.painter().rect_stroke(
                card_rect,
                CornerRadius::same(RADIUS_MODAL),
                Stroke::new(1.0, tokens.border_modal),
                StrokeKind::Inside,
            );
        });
    ctx.move_to_top(card_resp.response.layer_id);

    (scrim_clicked, inner_ret.expect("modal contents rendered"))
}

/// `modal_header_bar` (`h: 48px, px: 20px, border_b: 1px border_subtle, 14px semibold` + `28×28` Close).
pub fn modal_header_bar(
    ui: &mut Ui,
    atlas: &mut IconAtlas,
    title: &str,
    tokens: &ThemeTokens,
) -> bool {
    let mut closed = false;
    let width = ui.available_width();
    let (rect, _) = ui.allocate_exact_size(Vec2::new(width, 48.0), Sense::hover());
    ui.painter().line_segment(
        [
            Pos2::new(rect.left(), rect.bottom() - 0.5),
            Pos2::new(rect.right(), rect.bottom() - 0.5),
        ],
        Stroke::new(1.0, tokens.border_subtle),
    );
    let title_clip = Rect::from_min_max(
        Pos2::new(rect.left() + 20.0, rect.top()),
        Pos2::new((rect.right() - 56.0).max(rect.left() + 40.0), rect.bottom()),
    );
    ui.painter().with_clip_rect(title_clip).text(
        Pos2::new(rect.left() + 20.0, rect.center().y),
        Align2::LEFT_CENTER,
        title,
        FontId::proportional(FONT_MD),
        tokens.fg_primary,
    );
    let close_rect = Rect::from_center_size(
        Pos2::new(rect.right() - 20.0 - 14.0, rect.center().y),
        Vec2::splat(28.0),
    );
    let resp = ui.interact(
        close_rect,
        ui.make_persistent_id(format!("modal_close_{title}")),
        Sense::click(),
    );
    let hovered = resp.hovered();
    let pressed = resp.is_pointer_button_down_on();
    if pressed {
        ui.painter()
            .rect_filled(close_rect, CornerRadius::same(RADIUS_SM), tokens.icon_pressed);
    } else if hovered {
        ui.painter()
            .rect_filled(close_rect, CornerRadius::same(RADIUS_SM), tokens.icon_hover);
    }
    if hovered {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    paint_icon_in_rect(
        ui,
        atlas,
        IconKind::Close,
        if pressed {
            close_rect.translate(Vec2::new(0.0, 1.0))
        } else {
            close_rect
        },
        13.0,
        if hovered || pressed {
            tokens.fg_icon_hover
        } else {
            tokens.fg_icon
        },
    );
    if resp.clicked() {
        closed = true;
    }
    closed
}

/// `modal_footer_bar` (`px: 20, py: 12, border_t: 1px border_subtle`, fixed `30px` row).
pub fn modal_footer_bar(ui: &mut Ui, tokens: &ThemeTokens, add_contents: impl FnOnce(&mut Ui)) {
    let w = ui.available_width().max(120.0);
    let (outer, _) = ui.allocate_exact_size(Vec2::new(w, 54.0), Sense::hover());
    ui.painter().line_segment(
        [
            Pos2::new(outer.left(), outer.top() + 0.5),
            Pos2::new(outer.right(), outer.top() + 0.5),
        ],
        Stroke::new(1.0, tokens.border_subtle),
    );
    let inner = Rect::from_min_max(
        Pos2::new(outer.left() + 20.0, outer.top() + 12.0),
        Pos2::new(outer.right() - 20.0, outer.bottom() - 12.0),
    );
    ui.scope_builder(
        egui::UiBuilder::new()
            .max_rect(inner)
            .layout(Layout::left_to_right(Align::Center)),
        add_contents,
    );
}

/// Primary CTA button (`h: 30, px: 14, r: 8, accent_primary, fg_inverse, 12px`).
pub fn primary_button(
    ui: &mut Ui,
    label: &str,
    disabled: bool,
    tokens: &ThemeTokens,
) -> Response {
    let galley = ui.painter().layout_no_wrap(
        label.to_owned(),
        FontId::proportional(FONT_SM),
        if disabled {
            tokens.fg_muted
        } else {
            tokens.fg_inverse
        },
    );
    let w = (galley.size().x + 28.0).max(60.0).ceil();
    let sense = if disabled {
        Sense::hover()
    } else {
        Sense::click()
    };
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(w, 30.0), sense);
    let pressed = !disabled && resp.is_pointer_button_down_on();
    let bg = if disabled {
        tokens.control_fill
    } else if pressed {
        tokens.accent_primary_active
    } else if resp.hovered() {
        tokens.accent_primary_hover
    } else {
        tokens.accent_primary
    };
    ui.painter()
        .rect_filled(rect, CornerRadius::same(RADIUS_SM), bg);
    let fg = if disabled {
        tokens.fg_muted
    } else {
        tokens.fg_inverse
    };
    let text_center = if pressed {
        rect.center() + Vec2::new(0.0, 1.0)
    } else {
        rect.center()
    };
    ui.painter()
        .text(text_center, Align2::CENTER_CENTER, label, FontId::proportional(FONT_SM), fg);
    if !disabled && resp.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    resp
}

/// Secondary bordered button (`h: 30, px: 12, r: 8, border: border_control, bg: control_fill`).
pub fn secondary_button(
    ui: &mut Ui,
    label: &str,
    tone: ButtonTone,
    disabled: bool,
    tokens: &ThemeTokens,
) -> Response {
    let galley = ui.painter().layout_no_wrap(
        label.to_owned(),
        FontId::proportional(FONT_SM),
        tokens.fg_primary,
    );
    let w = (galley.size().x + 24.0).max(48.0).ceil();
    let sense = if disabled {
        Sense::hover()
    } else {
        Sense::click()
    };
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(w, 30.0), sense);
    let pressed = !disabled && resp.is_pointer_button_down_on();
    let (bg, border, fg) = if disabled {
        (
            tokens.pill_track,
            tokens.border_subtle,
            tokens.fg_muted.gamma_multiply(0.55),
        )
    } else {
        let fg = match tone {
            ButtonTone::Normal => tokens.fg_primary,
            ButtonTone::Amber => tokens.accent_hdr,
            ButtonTone::Danger => tokens.accent_danger,
        };
        let border = if pressed {
            tokens.border_control_pressed
        } else if resp.hovered() {
            tokens.border_control_hover
        } else {
            tokens.border_control
        };
        // Danger & Amber keep crisp `control_hover` bg on hover (never red-on-red!)
        let bg = if pressed {
            tokens.control_pressed
        } else if resp.hovered() {
            tokens.control_hover
        } else {
            tokens.control_fill
        };
        (bg, border, fg)
    };
    ui.painter()
        .rect_filled(rect, CornerRadius::same(RADIUS_SM), bg);
    ui.painter().rect_stroke(
        rect,
        CornerRadius::same(RADIUS_SM),
        Stroke::new(1.0, border),
        StrokeKind::Inside,
    );
    let text_center = if pressed {
        rect.center() + Vec2::new(0.0, 1.0)
    } else {
        rect.center()
    };
    ui.painter()
        .text(text_center, Align2::CENTER_CENTER, label, FontId::proportional(FONT_SM), fg);
    if !disabled && resp.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    resp
}

/// Ghost text button (`h: 28, px: 10, r: 8, transparent -> control_fill`).
pub fn ghost_button(ui: &mut Ui, label: &str, disabled: bool, tokens: &ThemeTokens) -> Response {
    let galley = ui.painter().layout_no_wrap(
        label.to_owned(),
        FontId::proportional(FONT_SM),
        tokens.fg_secondary,
    );
    let w = (galley.size().x + 20.0).max(40.0).ceil();
    let sense = if disabled {
        Sense::hover()
    } else {
        Sense::click()
    };
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(w, 28.0), sense);
    let pressed = !disabled && resp.is_pointer_button_down_on();
    if pressed {
        ui.painter()
            .rect_filled(rect, CornerRadius::same(RADIUS_SM), tokens.row_pressed);
    } else if !disabled && resp.hovered() {
        ui.painter()
            .rect_filled(rect, CornerRadius::same(RADIUS_SM), tokens.control_fill);
    }
    if !disabled && resp.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    let fg = if disabled {
        tokens.fg_muted.gamma_multiply(0.55)
    } else if resp.hovered() || pressed {
        tokens.fg_primary
    } else {
        tokens.fg_secondary
    };
    ui.painter().text(
        if pressed {
            rect.center() + Vec2::new(0.0, 1.0)
        } else {
            rect.center()
        },
        Align2::CENTER_CENTER,
        label,
        FontId::proportional(FONT_SM),
        fg,
    );
    resp
}

/// Full-width dashed add button (`h: 32, r: 8, 1px dashed border_glass, bg: pill_track`).
pub fn dashed_add_button(ui: &mut Ui, label: &str, tokens: &ThemeTokens) -> Response {
    let w = ui.available_width();
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(w, 32.0), Sense::click());
    let pressed = resp.is_pointer_button_down_on();
    let bg = if pressed {
        tokens.row_pressed
    } else if resp.hovered() {
        tokens.control_hover
    } else {
        tokens.pill_track
    };
    ui.painter()
        .rect_filled(rect, CornerRadius::same(RADIUS_SM), bg);
    let stroke = Stroke::new(
        1.0,
        if resp.hovered() || pressed {
            tokens.border_control_hover
        } else {
            tokens.border_glass
        },
    );
    let dash = 5.0;
    let gap = 4.0;
    let mut x = rect.left() + 6.0;
    while x < rect.right() - 6.0 {
        let x2 = (x + dash).min(rect.right() - 6.0);
        ui.painter()
            .line_segment([Pos2::new(x, rect.top() + 0.5), Pos2::new(x2, rect.top() + 0.5)], stroke);
        ui.painter().line_segment(
            [Pos2::new(x, rect.bottom() - 0.5), Pos2::new(x2, rect.bottom() - 0.5)],
            stroke,
        );
        x += dash + gap;
    }
    let mut y = rect.top() + 6.0;
    while y < rect.bottom() - 6.0 {
        let y2 = (y + dash).min(rect.bottom() - 6.0);
        ui.painter()
            .line_segment([Pos2::new(rect.left() + 0.5, y), Pos2::new(rect.left() + 0.5, y2)], stroke);
        ui.painter().line_segment(
            [Pos2::new(rect.right() - 0.5, y), Pos2::new(rect.right() - 0.5, y2)],
            stroke,
        );
        y += dash + gap;
    }
    ui.painter().text(
        if pressed {
            rect.center() + Vec2::new(0.0, 1.0)
        } else {
            rect.center()
        },
        Align2::CENTER_CENTER,
        label,
        FontId::proportional(FONT_SM),
        if resp.hovered() || pressed {
            tokens.fg_primary
        } else {
            tokens.fg_secondary
        },
    );
    if resp.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    resp
}

/// `pill_group` (`p: 2, r: 8, bg: pill_track, border: border_subtle`; items `h: 24, px: 10, r: 6`,
/// active `accent_primary / fg_inverse`).
pub fn pill_group(
    ui: &mut Ui,
    options: &[&str],
    active: Option<usize>,
    tokens: &ThemeTokens,
) -> Option<usize> {
    pill_group_ex(ui, options, active, false, tokens)
}

/// Segmented pill group with optional `disabled` state with optional `disabled` state.
pub fn pill_group_ex(
    ui: &mut Ui,
    options: &[&str],
    active: Option<usize>,
    disabled: bool,
    tokens: &ThemeTokens,
) -> Option<usize> {
    let mut clicked = None;
    let item_widths: Vec<f32> = options
        .iter()
        .map(|s| {
            let g = ui
                .painter()
                .layout_no_wrap((*s).to_owned(), FontId::proportional(FONT_SM), tokens.fg_primary);
            (g.size().x + 18.0).max(28.0).ceil()
        })
        .collect();
    let total_w = item_widths.iter().sum::<f32>() + 4.0 + (options.len().saturating_sub(1) as f32) * 2.0;
    let (outer, outer_resp) = ui.allocate_exact_size(Vec2::new(total_w, 28.0), Sense::hover());
    let alpha = if disabled { 0.42 } else { 1.0 };
    ui.painter().rect_filled(
        outer,
        CornerRadius::same(RADIUS_SM),
        tokens.pill_track.gamma_multiply(alpha),
    );
    ui.painter().rect_stroke(
        outer,
        CornerRadius::same(RADIUS_SM),
        Stroke::new(1.0, tokens.border_subtle.gamma_multiply(alpha)),
        StrokeKind::Inside,
    );

    let mut x = outer.left() + 2.0;
    for (idx, (&label, &w)) in options.iter().zip(item_widths.iter()).enumerate() {
        let item_rect = Rect::from_min_size(Pos2::new(x, outer.top() + 2.0), Vec2::new(w, 24.0));
        let sense = if disabled { Sense::hover() } else { Sense::click() };
        let resp = ui.interact(item_rect, outer_resp.id.with(idx), sense);
        let is_active = active == Some(idx);
        let pressed = !disabled && resp.is_pointer_button_down_on();
        if is_active {
            ui.painter().rect_filled(
                item_rect,
                CornerRadius::same(6),
                tokens.accent_primary.gamma_multiply(alpha),
            );
        } else if pressed {
            ui.painter()
                .rect_filled(item_rect, CornerRadius::same(6), tokens.row_pressed);
        } else if !disabled && resp.hovered() {
            ui.painter()
                .rect_filled(item_rect, CornerRadius::same(6), tokens.control_fill);
        }
        let fg = if is_active {
            tokens.fg_inverse.gamma_multiply(alpha)
        } else if !disabled && resp.hovered() {
            tokens.fg_primary
        } else {
            tokens.fg_secondary.gamma_multiply(alpha)
        };
        ui.painter().with_clip_rect(item_rect).text(
            item_rect.center(),
            Align2::CENTER_CENTER,
            label,
            FontId::proportional(FONT_SM),
            fg,
        );
        if !disabled && resp.hovered() {
            ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
        }
        if !disabled && resp.clicked() {
            clicked = Some(idx);
        }
        x += w + 2.0;
    }
    clicked
}

/// `pill_tabs_full` / `pill_group_optional_full` (full available width, equal segments,
/// `h: 30` outer / `h: 26` item, smooth sliding active thumb).
pub fn pill_tabs_full(
    ui: &mut Ui,
    id_salt: &str,
    options: &[&str],
    active: Option<usize>,
    tokens: &ThemeTokens,
) -> Option<usize> {
    let mut clicked = None;
    let total_w = ui.available_width().max(80.0);
    let (outer, _) = ui.allocate_exact_size(Vec2::new(total_w, 30.0), Sense::hover());
    ui.painter()
        .rect_filled(outer, CornerRadius::same(RADIUS_SM), tokens.pill_track);
    ui.painter().rect_stroke(
        outer,
        CornerRadius::same(RADIUS_SM),
        Stroke::new(1.0, tokens.border_subtle),
        StrokeKind::Inside,
    );
    let n = options.len().max(1);
    let item_w = ((total_w - 4.0) / (n as f32)).max(24.0);

    if let Some(active_idx) = active {
        let target_x = (active_idx.min(n - 1) as f32) * item_w;
        let anim_x = crate::components::motion::animate_scalar(
            ui.ctx(),
            ui.make_persistent_id(format!("{id_salt}_thumb_x")),
            target_x,
            150.0,
        );
        let thumb_rect = Rect::from_min_size(
            Pos2::new(outer.left() + 2.0 + anim_x, outer.top() + 2.0),
            Vec2::new(item_w, 26.0),
        );
        ui.painter()
            .rect_filled(thumb_rect, CornerRadius::same(6), tokens.accent_primary);
    }

    for (idx, &label) in options.iter().enumerate() {
        let x = outer.left() + 2.0 + (idx as f32) * item_w;
        let item_rect = Rect::from_min_size(Pos2::new(x, outer.top() + 2.0), Vec2::new(item_w, 26.0));
        let resp = ui.interact(
            item_rect,
            ui.make_persistent_id(format!("{id_salt}_{idx}")),
            Sense::click(),
        );
        let is_active = active == Some(idx);
        if !is_active {
            if resp.is_pointer_button_down_on() {
                ui.painter()
                    .rect_filled(item_rect, CornerRadius::same(6), tokens.row_pressed);
            } else if resp.hovered() {
                ui.painter()
                    .rect_filled(item_rect, CornerRadius::same(6), tokens.control_fill);
            }
        }
        let fg = if is_active {
            tokens.fg_inverse
        } else if resp.hovered() {
            tokens.fg_primary
        } else {
            tokens.fg_secondary
        };
        ui.painter().with_clip_rect(item_rect).text(
            item_rect.center(),
            Align2::CENTER_CENTER,
            label,
            FontId::proportional(FONT_SM),
            fg,
        );
        if resp.hovered() {
            ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
        }
        if resp.clicked() {
            clicked = Some(idx);
        }
    }
    clicked
}

/// `clickable_slider_bar` (`h: 20` hit area, `4px` pill track, filled bar + `12×12` circular thumb).
#[allow(clippy::too_many_arguments)]
pub fn clickable_slider_bar(
    ui: &mut Ui,
    value: &mut f32,
    min: f32,
    max: f32,
    step: f32,
    amber: bool,
    width: f32,
    tokens: &ThemeTokens,
) -> bool {
    clickable_slider_bar_ex(ui, value, min, max, step, amber, false, width, tokens)
}

/// Slider bar with optional `disabled` state with optional `disabled` state.
#[allow(clippy::too_many_arguments)]
pub fn clickable_slider_bar_ex(
    ui: &mut Ui,
    value: &mut f32,
    min: f32,
    max: f32,
    step: f32,
    amber: bool,
    disabled: bool,
    width: f32,
    tokens: &ThemeTokens,
) -> bool {
    let sense = if disabled {
        Sense::hover()
    } else {
        Sense::click_and_drag()
    };
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(width.max(48.0), 20.0), sense);
    let mut changed = false;
    if !disabled
        && (resp.clicked() || resp.dragged() || resp.is_pointer_button_down_on())
        && let Some(pos) = resp.interact_pointer_pos()
    {
        let usable = (rect.width() - 12.0).max(1.0);
        let t = ((pos.x - (rect.left() + 6.0)) / usable).clamp(0.0, 1.0);
        let mut raw = min + t * (max - min);
        if step > 0.0 {
            raw = (raw / step).round() * step;
        }
        let clamped = raw.clamp(min, max);
        if (clamped - *value).abs() > 1e-5 {
            *value = clamped;
            changed = true;
        }
    }

    let alpha = if disabled { 0.38 } else { 1.0 };
    let frac = ((*value - min) / (max - min).max(1e-5)).clamp(0.0, 1.0);
    let track_rect = Rect::from_min_max(
        Pos2::new(rect.left() + 6.0, rect.center().y - 2.0),
        Pos2::new(rect.right() - 6.0, rect.center().y + 2.0),
    );
    ui.painter().rect_filled(
        track_rect,
        CornerRadius::same(RADIUS_PILL),
        tokens.slider_track.gamma_multiply(alpha),
    );

    let thumb_x = track_rect.left() + track_rect.width() * frac;
    let fill_color = if amber {
        tokens.accent_hdr
    } else {
        tokens.accent_primary
    }
    .gamma_multiply(alpha);
    let fill_rect = Rect::from_min_max(track_rect.min, Pos2::new(thumb_x, track_rect.max.y));
    ui.painter()
        .rect_filled(fill_rect, CornerRadius::same(RADIUS_PILL), fill_color);

    let thumb_center = Pos2::new(thumb_x, rect.center().y);
    ui.painter().circle_filled(thumb_center, 6.0, fill_color);
    ui.painter().circle_stroke(
        thumb_center,
        6.0,
        Stroke::new(1.0, tokens.border_osd.gamma_multiply(alpha)),
    );
    if !disabled && (resp.hovered() || resp.dragged()) {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    changed
}

/// Standard `4px` drag-threshold guard so native OS `StartDrag` never swallows single-click or double-click.
pub fn should_start_window_drag(
    ctx: &egui::Context,
    resp: &egui::Response,
    is_fullscreen: bool,
) -> bool {
    if is_fullscreen {
        return false;
    }
    let latch_id = Id::unique(("candy_win_drag_latch", resp.id));
    let primary_down = ctx.input(|i| i.pointer.primary_down());
    if !primary_down {
        ctx.data_mut(|d| d.insert_temp(latch_id, false));
        return false;
    }
    let already_sent = ctx.data(|d| d.get_temp::<bool>(latch_id).unwrap_or(false));
    if already_sent || !resp.dragged_by(egui::PointerButton::Primary) {
        return false;
    }
    let moved_enough = ctx.input(|i| {
        i.pointer
            .press_origin()
            .zip(i.pointer.interact_pos())
            .is_some_and(|(o, p)| o.distance(p) >= 4.0)
    });
    if moved_enough {
        ctx.data_mut(|d| d.insert_temp(latch_id, true));
        true
    } else {
        false
    }
}

/// `tune_slider_row_with_reset` (`h: 24, gap: 10`: `w: 68` clipped label + flex slider + clickable `44×20` borderless amber reset readout).
#[allow(clippy::too_many_arguments)]
pub fn tune_slider_row_with_reset(
    ui: &mut Ui,
    label: &str,
    value: &mut i32,
    min: i32,
    max: i32,
    suffix: &str,
    tokens: &ThemeTokens,
) -> bool {
    let mut changed = false;
    let total_w = ui.available_width();
    let slider_w = (total_w - 68.0 - 44.0 - 20.0).max(80.0);
    let modified = *value != 0;

    ui.allocate_ui_with_layout(
        Vec2::new(total_w, 24.0),
        Layout::left_to_right(Align::Center),
        |ui| {
            ui.spacing_mut().item_spacing.x = 10.0;
            let (lbl_rect, _) = ui.allocate_exact_size(Vec2::new(68.0, 24.0), Sense::hover());
            ui.painter().with_clip_rect(lbl_rect).text(
                Pos2::new(lbl_rect.left(), lbl_rect.center().y),
                Align2::LEFT_CENTER,
                label,
                FontId::proportional(FONT_SM),
                tokens.fg_secondary,
            );

            let mut fv = *value as f32;
            if clickable_slider_bar(ui, &mut fv, min as f32, max as f32, 1.0, modified, slider_w, tokens) {
                *value = fv.round() as i32;
                changed = true;
            }

            let val_sense = if modified { Sense::click() } else { Sense::hover() };
            let (val_rect, val_resp) = ui.allocate_exact_size(Vec2::new(44.0, 20.0), val_sense);
            if modified {
                let bg = if val_resp.hovered() {
                    tokens.accent_hdr_border
                } else {
                    tokens.accent_hdr_bg
                };
                ui.painter().rect_filled(val_rect, CornerRadius::same(5), bg);
                if val_resp.hovered() {
                    ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                }
                if val_resp.clicked() {
                    *value = 0;
                    changed = true;
                }
            }
            let txt = if *value == 0 {
                format!("0{suffix}")
            } else {
                format!("{:+}{suffix}", *value)
            };
            ui.painter().with_clip_rect(val_rect).text(
                val_rect.center(),
                Align2::CENTER_CENTER,
                txt,
                FontId::monospace(FONT_XS),
                if modified {
                    tokens.accent_hdr
                } else {
                    tokens.fg_muted
                },
            );
        },
    );
    changed
}

/// `popover_divider_row` (`min_h: 34, py: 5, 1px row_divider` omitted on last row).
pub fn popover_divider_row(
    ui: &mut Ui,
    label: &str,
    is_last: bool,
    tokens: &ThemeTokens,
    add_right: impl FnOnce(&mut Ui),
) {
    popover_divider_row_ex(ui, label, false, is_last, tokens, add_right);
}

/// Collision-free `popover_divider_row` with optional `disabled` dim state (`0.42` opacity).
/// Lays out right controls first so left label never pushes controls off-screen or overlaps.
pub fn popover_divider_row_ex(
    ui: &mut Ui,
    label: &str,
    disabled: bool,
    is_last: bool,
    tokens: &ThemeTokens,
    add_right: impl FnOnce(&mut Ui),
) {
    let w = ui.available_width().max(120.0);
    let (row_rect, _) = ui.allocate_exact_size(Vec2::new(w, 36.0), Sense::hover());
    let right_scope = ui.scope_builder(
        egui::UiBuilder::new()
            .max_rect(row_rect)
            .layout(Layout::right_to_left(Align::Center)),
        add_right,
    );
    let right_w = right_scope.response.rect.width().max(0.0);
    let left_max_w = (w - right_w - 8.0).max(28.0);
    let left_clip = Rect::from_min_max(
        row_rect.min,
        Pos2::new(row_rect.left() + left_max_w, row_rect.bottom()),
    );
    let fg = if disabled {
        tokens.fg_secondary.gamma_multiply(0.42)
    } else {
        tokens.fg_secondary
    };
    ui.painter().with_clip_rect(left_clip).text(
        Pos2::new(row_rect.left(), row_rect.center().y),
        Align2::LEFT_CENTER,
        label,
        FontId::proportional(FONT_SM),
        fg,
    );
    if !is_last {
        let y = row_rect.bottom() - 0.5;
        ui.painter().line_segment(
            [Pos2::new(row_rect.left(), y), Pos2::new(row_rect.right(), y)],
            Stroke::new(1.0, tokens.row_divider),
        );
    }
}

/// Localized `popover_footer_bar` with right-first layout so left hint never pushes the reset button off-screen.
pub fn popover_footer_bar_i18n(
    ui: &mut Ui,
    hint: &str,
    reset_label: &str,
    reset_enabled: bool,
    tokens: &ThemeTokens,
) -> bool {
    let mut reset_clicked = false;
    let w = ui.available_width().max(120.0);
    let (outer, _) = ui.allocate_exact_size(Vec2::new(w, 40.0), Sense::hover());
    ui.painter().line_segment(
        [
            Pos2::new(outer.left(), outer.top() + 0.5),
            Pos2::new(outer.right(), outer.top() + 0.5),
        ],
        Stroke::new(1.0, tokens.border_subtle),
    );
    let row_rect = Rect::from_min_max(Pos2::new(outer.left(), outer.top() + 10.0), outer.max);
    let right_scope = ui.scope_builder(
        egui::UiBuilder::new()
            .max_rect(row_rect)
            .layout(Layout::right_to_left(Align::Center)),
        |ui| {
            if secondary_button(ui, reset_label, ButtonTone::Normal, !reset_enabled, tokens)
                .clicked()
            {
                reset_clicked = true;
            }
        },
    );
    let btn_w = right_scope.response.rect.width().max(0.0);
    let hint_w = (w - btn_w - 10.0).max(24.0);
    let hint_clip = Rect::from_min_max(
        row_rect.min,
        Pos2::new(row_rect.left() + hint_w, row_rect.bottom()),
    );
    ui.painter().with_clip_rect(hint_clip).text(
        Pos2::new(row_rect.left(), row_rect.center().y),
        Align2::LEFT_CENTER,
        hint,
        FontId::proportional(FONT_XS),
        tokens.fg_muted,
    );
    reset_clicked
}

/// `selectable_track_row` (`px: 10, py: 7, r: 9`, title `13px`, subtitle `11px`, right badge `px: 7, py: 2, r: 5`).
pub fn selectable_track_row(
    ui: &mut Ui,
    title: &str,
    subtitle: Option<&str>,
    badge: Option<(&str, bool)>,
    selected: bool,
    tokens: &ThemeTokens,
) -> Response {
    let w = ui.available_width();
    let h = if subtitle.is_some() { 46.0 } else { 34.0 };
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(w, h), Sense::click());
    let pressed = resp.is_pointer_button_down_on();
    let bg = if selected {
        tokens.selected_row_bg
    } else if pressed {
        tokens.row_pressed
    } else if resp.hovered() {
        tokens.control_fill
    } else {
        Color32::TRANSPARENT
    };
    if bg != Color32::TRANSPARENT {
        ui.painter().rect_filled(rect, CornerRadius::same(9), bg);
    }
    if selected {
        ui.painter().rect_stroke(
            rect,
            CornerRadius::same(9),
            Stroke::new(1.0, tokens.selected_row_border),
            StrokeKind::Inside,
        );
    }
    let mut right_limit = rect.right() - 10.0;
    if let Some((btxt, amber)) = badge {
        let g = ui
            .painter()
            .layout_no_wrap(btxt.to_owned(), FontId::proportional(FONT_XS), tokens.fg_secondary);
        let bw = (g.size().x + 14.0).ceil();
        let brect = Rect::from_center_size(
            Pos2::new(right_limit - bw * 0.5, rect.center().y),
            Vec2::new(bw, 20.0),
        );
        ui.painter().rect_filled(
            brect,
            CornerRadius::same(5),
            if amber {
                tokens.accent_hdr_bg
            } else {
                tokens.control_fill
            },
        );
        ui.painter().rect_stroke(
            brect,
            CornerRadius::same(5),
            Stroke::new(
                1.0,
                if amber {
                    tokens.accent_hdr_border
                } else {
                    tokens.border_subtle
                },
            ),
            StrokeKind::Inside,
        );
        ui.painter().text(
            brect.center(),
            Align2::CENTER_CENTER,
            btxt,
            FontId::proportional(FONT_XS),
            if amber {
                tokens.accent_hdr
            } else {
                tokens.fg_secondary
            },
        );
        right_limit = brect.left() - 8.0;
    }

    let text_x = rect.left() + 10.0;
    let max_text_w = (right_limit - text_x).max(40.0);
    let title_color = tokens.fg_primary;
    let clip = Rect::from_min_max(
        Pos2::new(text_x, rect.top()),
        Pos2::new(text_x + max_text_w, rect.bottom()),
    );
    if let Some(sub) = subtitle {
        ui.painter().with_clip_rect(clip).text(
            Pos2::new(text_x, rect.top() + 14.0),
            Align2::LEFT_CENTER,
            title,
            FontId::proportional(FONT_BASE),
            title_color,
        );
        ui.painter().with_clip_rect(clip).text(
            Pos2::new(text_x, rect.bottom() - 12.0),
            Align2::LEFT_CENTER,
            sub,
            FontId::proportional(FONT_XS),
            tokens.fg_secondary,
        );
    } else {
        ui.painter().with_clip_rect(clip).text(
            Pos2::new(text_x, rect.center().y),
            Align2::LEFT_CENTER,
            title,
            FontId::proportional(FONT_BASE),
            title_color,
        );
    }
    if resp.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    resp
}

/// `settings_group` card (`11px fg_muted` header + `r: 12, bg: pill_track, border: border_subtle`).
pub fn settings_group(
    ui: &mut Ui,
    heading: &str,
    tokens: &ThemeTokens,
    add_rows: impl FnOnce(&mut Ui),
) {
    ui.add_space(12.0);
    ui.horizontal(|ui| {
        ui.add_space(2.0);
        ui.label(
            egui::RichText::new(heading)
                .size(FONT_XS)
                .strong()
                .color(tokens.fg_muted),
        );
    });
    ui.add_space(6.0);
    let card_w = ui.available_width().max(120.0);
    Frame::new()
        .fill(tokens.pill_track)
        .stroke(Stroke::new(1.0, tokens.border_subtle))
        .corner_radius(CornerRadius::same(12))
        .inner_margin(Margin::ZERO)
        .show(ui, |ui| {
            ui.set_min_width(card_w);
            ui.set_max_width(card_w);
            ui.spacing_mut().item_spacing = Vec2::ZERO;
            add_rows(ui);
        });
}

/// `settings_row` / `settings_row_with_hint` (`min_h: 42` or `54`, `px: 16`, `1px border_subtle` bottom).
pub fn settings_row(
    ui: &mut Ui,
    label: &str,
    hint: Option<&str>,
    is_last: bool,
    tokens: &ThemeTokens,
    add_right: impl FnOnce(&mut Ui),
) {
    settings_row_ex(ui, label, label, hint, false, is_last, tokens, add_right);
}

/// Collision-free settings row supporting `dim_label_only` and multi-line wrapped hints.
///
/// Lays out `add_right` flush-right FIRST inside `Layout::right_to_left(Align::Center)`, then
/// paints the wrapped left `label` + optional `hint` vertically centered in the exact remaining
/// width `[left, right - right_w - 14px]` so controls are NEVER pushed off-screen or overlapped.
#[allow(clippy::too_many_arguments)]
pub fn settings_row_ex(
    ui: &mut Ui,
    id_salt: &str,
    label: &str,
    hint: Option<&str>,
    dim_label_only: bool,
    is_last: bool,
    tokens: &ThemeTokens,
    add_right: impl FnOnce(&mut Ui),
) {
    let total_w = ui.available_width().max(200.0);
    let inner_w = (total_w - 32.0).max(168.0);
    let pad_y = if hint.is_some() { 8.0 } else { 7.0 };
    let min_outer_h = if hint.is_some() { 54.0 } else { 42.0 };

    let rw_id = ui.make_persistent_id(format!("candy_set_rw_{id_salt}"));
    let max_right_w = (inner_w - 74.0).max(38.0);
    let cached_right_w = ui
        .ctx()
        .data(|d| d.get_temp::<f32>(rw_id))
        .unwrap_or(140.0);
    let est_right_w = cached_right_w.clamp(38.0, max_right_w);
    let est_left_w = (inner_w - est_right_w - 14.0).max(60.0);

    let label_color = if dim_label_only {
        tokens.fg_muted
    } else {
        tokens.fg_primary
    };
    let label_galley = ui.painter().layout(
        label.to_owned(),
        FontId::proportional(FONT_BASE),
        label_color,
        est_left_w,
    );
    let hint_galley = hint.map(|h| {
        ui.painter().layout(
            h.to_owned(),
            FontId::proportional(FONT_XS),
            tokens.fg_muted,
            est_left_w,
        )
    });
    let text_h = label_galley.size().y
        + hint_galley
            .as_ref()
            .map_or(0.0, |g| 2.5 + g.size().y);
    let inner_h = text_h.max(30.0).max(min_outer_h - pad_y * 2.0);
    let outer_h = (inner_h + pad_y * 2.0).ceil();

    let (outer_rect, _) = ui.allocate_exact_size(Vec2::new(total_w, outer_h), Sense::hover());
    let inner_rect = Rect::from_min_max(
        Pos2::new(outer_rect.left() + 16.0, outer_rect.top() + pad_y),
        Pos2::new(outer_rect.right() - 16.0, outer_rect.bottom() - pad_y),
    );

    // 1. Render right-side control(s) flush-right first so their exact width is known immediately.
    let right_scope = ui.scope_builder(
        egui::UiBuilder::new()
            .max_rect(inner_rect)
            .layout(Layout::right_to_left(Align::Center)),
        add_right,
    );
    let actual_right_w = right_scope.response.rect.width().max(0.0);

    if (actual_right_w - cached_right_w).abs() > 1.5 {
        ui.ctx().data_mut(|d| d.insert_temp(rw_id, actual_right_w));
        ui.ctx().request_repaint();
    }

    // 2. Paint left label + optional hint strictly inside the remaining left column.
    let actual_left_w = (inner_w - actual_right_w.min(max_right_w) - 14.0).max(60.0);
    let (final_label, final_hint) = if (actual_left_w - est_left_w).abs() > 2.0 {
        (
            ui.painter().layout(
                label.to_owned(),
                FontId::proportional(FONT_BASE),
                label_color,
                actual_left_w,
            ),
            hint.map(|h| {
                ui.painter().layout(
                    h.to_owned(),
                    FontId::proportional(FONT_XS),
                    tokens.fg_muted,
                    actual_left_w,
                )
            }),
        )
    } else {
        (label_galley, hint_galley)
    };

    let final_text_h = final_label.size().y
        + final_hint
            .as_ref()
            .map_or(0.0, |g| 2.5 + g.size().y);
    let text_top = (outer_rect.center().y - final_text_h * 0.5).round();
    let clip_rect = Rect::from_min_max(
        Pos2::new(inner_rect.left(), outer_rect.top()),
        Pos2::new(inner_rect.left() + actual_left_w, outer_rect.bottom()),
    );
    let painter = ui.painter().with_clip_rect(clip_rect);
    let label_h = final_label.size().y;
    painter.galley(Pos2::new(inner_rect.left(), text_top), final_label, label_color);
    if let Some(hg) = final_hint {
        painter.galley(
            Pos2::new(inner_rect.left(), text_top + label_h + 2.5),
            hg,
            tokens.fg_muted,
        );
    }

    // 3. Full-width row divider (`1px tokens.border_subtle`), omitted on last row.
    if !is_last {
        let y = outer_rect.bottom() - 0.5;
        ui.painter().line_segment(
            [Pos2::new(outer_rect.left(), y), Pos2::new(outer_rect.right(), y)],
            Stroke::new(1.0, tokens.border_subtle),
        );
    }
}

const ACTIVE_DROPDOWN_KEY: &str = "candy_active_dropdown_id";

/// Sum raw discrete `MouseWheel` Y deltas for the current frame (avoids `smooth_scroll_delta`
/// multi-frame inertia causing one physical notch to fire multiple volume/seek steps).
pub fn raw_wheel_delta_y(ctx: &egui::Context) -> f32 {
    ctx.input(|i| {
        i.events
            .iter()
            .filter_map(|ev| match ev {
                egui::Event::MouseWheel { delta, .. } => Some(delta.y),
                _ => None,
            })
            .sum()
    })
}

/// Returns true when any `dropdown_select` menu is currently open.
pub fn has_active_dropdown(ctx: &egui::Context) -> bool {
    ctx.data(|d| {
        d.get_temp::<Option<Id>>(Id::unique(ACTIVE_DROPDOWN_KEY))
            .flatten()
            .is_some()
    })
}

/// Close any currently open `dropdown_select` menu (e.g. when the enclosing Settings modal closes).
pub fn close_active_dropdown(ctx: &egui::Context) {
    ctx.data_mut(|d| d.insert_temp::<Option<Id>>(Id::unique(ACTIVE_DROPDOWN_KEY), None));
}

/// `dropdown_select` (`w: 156, h: 30, px: 10, r: 8` trigger + `l3_modal r=12` scrollable popup with `12px Check`).
pub fn dropdown_select(
    ui: &mut Ui,
    atlas: &mut IconAtlas,
    id: &str,
    options: &[&str],
    selected: usize,
    width: f32,
    tokens: &ThemeTokens,
) -> Option<usize> {
    let mut picked = None;
    let open_id = ui.make_persistent_id(format!("dd_open_{id}"));
    let active_key = Id::unique(ACTIVE_DROPDOWN_KEY);
    let mut is_open = ui.data(|d| d.get_temp::<Option<Id>>(active_key).flatten() == Some(open_id));

    let (rect, resp) = ui.allocate_exact_size(Vec2::new(width, 30.0), Sense::click());
    if resp.clicked() {
        is_open = !is_open;
    }
    let pressed = resp.is_pointer_button_down_on();
    let bg = if pressed {
        tokens.control_pressed
    } else if resp.hovered() {
        tokens.control_hover
    } else {
        tokens.control_fill
    };
    let border = if is_open {
        tokens.focus_ring
    } else if pressed {
        tokens.border_control_pressed
    } else if resp.hovered() {
        tokens.border_control_hover
    } else {
        tokens.border_control
    };
    ui.painter()
        .rect_filled(rect, CornerRadius::same(RADIUS_SM), bg);
    ui.painter().rect_stroke(
        rect,
        CornerRadius::same(RADIUS_SM),
        Stroke::new(1.0, border),
        StrokeKind::Inside,
    );
    let cur_label = options.get(selected).copied().unwrap_or("");
    let trigger_clip = Rect::from_min_max(
        Pos2::new(rect.left() + 10.0, rect.top()),
        Pos2::new((rect.right() - 26.0).max(rect.left() + 20.0), rect.bottom()),
    );
    ui.painter().with_clip_rect(trigger_clip).text(
        Pos2::new(rect.left() + 10.0, rect.center().y),
        Align2::LEFT_CENTER,
        cur_label,
        FontId::proportional(FONT_SM),
        tokens.fg_primary,
    );
    let chev_rect = Rect::from_center_size(
        Pos2::new(rect.right() - 14.0, rect.center().y),
        Vec2::splat(16.0),
    );
    paint_icon_in_rect(
        ui,
        atlas,
        if is_open {
            IconKind::ChevronUp
        } else {
            IconKind::ChevronDown
        },
        chev_rect,
        12.0,
        tokens.fg_secondary,
    );
    if resp.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }

    if is_open && ui.input(|i| i.key_pressed(egui::Key::Escape)) {
        is_open = false;
    }

    if is_open && !ui.clip_rect().intersects(rect) {
        is_open = false;
    }

    if is_open {
        let vp = ui.ctx().input(|i| i.viewport_rect());
        let enter_id = format!("candy_dd_enter_{id}");
        let dd_t = crate::components::motion::animate_enter(ui.ctx(), &enter_id, 1, 130.0);
        let est_menu_h = ((options.len() as f32) * 32.0 + 10.0).min(250.0);
        let flip_above =
            rect.bottom() + 4.0 + est_menu_h > vp.bottom() - 8.0 && rect.top() - vp.top() > est_menu_h + 12.0;
        let travel = crate::components::motion::travel_px(5.0) * (1.0 - dd_t);
        let (anchor_pos, pivot) = if flip_above {
            (Pos2::new(rect.left(), rect.top() - 4.0 + travel), Align2::LEFT_BOTTOM)
        } else {
            (Pos2::new(rect.left(), rect.bottom() + 4.0 - travel), Align2::LEFT_TOP)
        };

        // Full-viewport transparent click-capture backdrop prevents outside clicks from leaking into
        // underlying toggles or closing the parent Settings modal scrim!
        let mut backdrop_clicked = false;
        Area::new(Id::unique(format!("dd_backdrop_{id}")))
            .fixed_pos(vp.min)
            .order(Order::Tooltip)
            .fade_in(false)
            .interactable(true)
            .show(ui.ctx(), |ui| {
                let (_, b_resp) = ui.allocate_exact_size(vp.size(), Sense::click());
                if b_resp.clicked() || b_resp.secondary_clicked() {
                    backdrop_clicked = true;
                }
            });

        let popup_resp = Area::new(Id::unique(format!("dd_menu_{id}")))
            .fixed_pos(anchor_pos)
            .pivot(pivot)
            .constrain_to(vp.shrink(6.0))
            .order(Order::Tooltip)
            .fade_in(false)
            .interactable(true)
            .show(ui.ctx(), |ui| {
                ui.multiply_opacity(dd_t);
                Frame::new()
                    .fill(tokens.l3_modal)
                    .stroke(Stroke::new(1.0, tokens.border_modal))
                    .corner_radius(CornerRadius::same(12))
                    .inner_margin(Margin::same(5))
                    .shadow(Shadow {
                        offset: [0, 8],
                        blur: 20,
                        spread: 0,
                        color: Color32::from_black_alpha(140),
                    })
                    .show(ui, |ui| {
                        let inner_w = (width - 10.0).max(120.0);
                        ui.set_min_width(inner_w);
                        ui.set_max_width(inner_w);
                        ScrollArea::vertical()
                            .id_salt(format!("dd_scroll_{id}"))
                            .max_width(inner_w)
                            .max_height(240.0)
                            .auto_shrink([false, true])
                            .show(ui, |ui| {
                                ui.spacing_mut().item_spacing.y = 2.0;
                                for (idx, &opt) in options.iter().enumerate() {
                                    let (r, r_resp) = ui.allocate_exact_size(
                                        Vec2::new(inner_w, 30.0),
                                        Sense::click(),
                                    );
                                    let active = idx == selected;
                                    if active {
                                        ui.painter().rect_filled(
                                            r,
                                            CornerRadius::same(7),
                                            tokens.selected_row_bg,
                                        );
                                    } else if r_resp.is_pointer_button_down_on() {
                                        ui.painter().rect_filled(
                                            r,
                                            CornerRadius::same(7),
                                            tokens.row_pressed,
                                        );
                                    } else if r_resp.hovered() {
                                        ui.painter().rect_filled(
                                            r,
                                            CornerRadius::same(7),
                                            tokens.control_hover,
                                        );
                                    }
                                    let opt_clip = Rect::from_min_max(
                                        Pos2::new(r.left() + 10.0, r.top()),
                                        Pos2::new(
                                            (r.right() - if active { 26.0 } else { 10.0 })
                                                .max(r.left() + 20.0),
                                            r.bottom(),
                                        ),
                                    );
                                    let disp_opt = truncate_text_to_width(
                                        ui,
                                        opt,
                                        FontId::proportional(FONT_SM),
                                        opt_clip.width().max(12.0),
                                    );
                                    ui.painter().with_clip_rect(opt_clip).text(
                                        Pos2::new(r.left() + 10.0, r.center().y),
                                        Align2::LEFT_CENTER,
                                        &disp_opt,
                                        FontId::proportional(FONT_SM),
                                        if active {
                                            tokens.accent_primary_hover
                                        } else {
                                            tokens.fg_primary
                                        },
                                    );
                                    if active {
                                        let ck = Rect::from_center_size(
                                            Pos2::new(r.right() - 14.0, r.center().y),
                                            Vec2::splat(16.0),
                                        );
                                        paint_icon_in_rect(
                                            ui,
                                            atlas,
                                            IconKind::Check,
                                            ck,
                                            12.0,
                                            tokens.accent_primary,
                                        );
                                    }
                                    if r_resp.hovered() {
                                        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                                    }
                                    if r_resp.clicked() {
                                        picked = Some(idx);
                                        is_open = false;
                                    }
                                }
                            });
                    });
            });
        ui.ctx().move_to_top(popup_resp.response.layer_id);
        if backdrop_clicked {
            is_open = false;
        }
    } else {
        crate::components::motion::reset_enter(ui.ctx(), &format!("candy_dd_enter_{id}"));
    }

    ui.data_mut(|d| {
        if is_open {
            d.insert_temp::<Option<Id>>(active_key, Some(open_id));
        } else if d.get_temp::<Option<Id>>(active_key).flatten() == Some(open_id) {
            d.insert_temp::<Option<Id>>(active_key, None);
        }
    });
    picked
}

pub fn paint_candy_checkbox_in(
    ui: &Ui,
    atlas: &mut IconAtlas,
    rect: Rect,
    checked: bool,
    tokens: &ThemeTokens,
) {
    ui.painter().rect_filled(
        rect,
        CornerRadius::same(4),
        if checked {
            tokens.accent_primary
        } else {
            tokens.control_fill
        },
    );
    if !checked {
        ui.painter().rect_stroke(
            rect,
            CornerRadius::same(4),
            Stroke::new(1.0, tokens.border_control),
            StrokeKind::Inside,
        );
    } else {
        paint_icon_in_rect(ui, atlas, IconKind::Check, rect, 10.0, tokens.fg_inverse);
    }
}

/// Paint a right-click / dropdown menu item row (`h: 30, px: 10, r: 7, 12px` + optional optical-centered `kbd_badge`).
pub fn menu_item_row(
    ui: &mut Ui,
    atlas: &mut IconAtlas,
    icon: Option<IconKind>,
    label: &str,
    shortcut: Option<&str>,
    danger: bool,
    tokens: &ThemeTokens,
) -> Response {
    menu_item_row_ex(ui, atlas, icon, label, shortcut, danger, false, tokens)
}

/// Menu item row with explicit `disabled` state (`0.38` alpha) with explicit `disabled` state.
#[allow(clippy::too_many_arguments)]
pub fn menu_item_row_ex(
    ui: &mut Ui,
    atlas: &mut IconAtlas,
    icon: Option<IconKind>,
    label: &str,
    shortcut: Option<&str>,
    danger: bool,
    disabled: bool,
    tokens: &ThemeTokens,
) -> Response {
    let w = ui.available_width();
    let sense = if disabled { Sense::hover() } else { Sense::click() };
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(w, 26.0), sense);
    let pressed = !disabled && resp.is_pointer_button_down_on();
    if !disabled {
        if pressed {
            ui.painter()
                .rect_filled(rect, CornerRadius::same(6), tokens.row_pressed);
        } else if resp.hovered() {
            ui.painter()
                .rect_filled(rect, CornerRadius::same(6), tokens.control_hover);
        }
        if resp.hovered() {
            ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
        }
    }
    let fg = if disabled {
        tokens.fg_primary.gamma_multiply(0.36)
    } else if danger {
        tokens.accent_danger
    } else {
        tokens.fg_primary
    };
    let y_center = if pressed {
        rect.center().y + 1.0
    } else {
        rect.center().y
    };
    let mut text_x = rect.left() + 10.0;
    if let Some(kind) = icon {
        let ir = Rect::from_center_size(Pos2::new(rect.left() + 17.0, y_center), Vec2::splat(16.0));
        paint_icon_in_rect(ui, atlas, kind, ir, 13.5, fg);
        text_x = rect.left() + 30.0;
    }
    let kbd_w = shortcut
        .map(|sc| {
            let galley = ui.painter().layout_no_wrap(
                sc.to_owned(),
                FontId::proportional(FONT_XS),
                tokens.fg_muted,
            );
            let bw = (galley.size().x + 10.0).max(19.0).ceil();
            let center = Pos2::new(rect.right() - 10.0 - bw * 0.5, y_center);
            if disabled {
                let badge_rect = Rect::from_center_size(center, Vec2::new(bw, 19.0));
                ui.painter().rect_filled(
                    badge_rect,
                    CornerRadius::same(4),
                    tokens.pill_track.gamma_multiply(0.36),
                );
                ui.painter().rect_stroke(
                    badge_rect,
                    CornerRadius::same(4),
                    Stroke::new(1.0, tokens.border_subtle.gamma_multiply(0.36)),
                    StrokeKind::Inside,
                );
                ui.painter().text(
                    badge_rect.center(),
                    Align2::CENTER_CENTER,
                    sc,
                    FontId::proportional(FONT_XS),
                    tokens.fg_muted.gamma_multiply(0.36),
                );
            } else {
                paint_kbd_badge_at(ui, center, sc, tokens);
            }
            bw + 18.0
        })
        .unwrap_or(10.0);
    let clip = Rect::from_min_max(
        Pos2::new(text_x, rect.top()),
        Pos2::new((rect.right() - kbd_w).max(text_x + 12.0), rect.bottom()),
    );
    let disp_label = truncate_text_to_width(
        ui,
        label,
        FontId::proportional(FONT_SM),
        clip.width().max(12.0),
    );
    ui.painter().with_clip_rect(clip).text(
        Pos2::new(text_x, y_center),
        Align2::LEFT_CENTER,
        &disp_label,
        FontId::proportional(FONT_SM),
        fg,
    );
    resp
}

pub fn menu_separator(ui: &mut Ui, tokens: &ThemeTokens) {
    let w = ui.available_width();
    let (rect, _) = ui.allocate_exact_size(Vec2::new(w, 7.0), Sense::hover());
    ui.painter().line_segment(
        [
            Pos2::new(rect.left() + 6.0, rect.center().y),
            Pos2::new(rect.right() - 6.0, rect.center().y),
        ],
        Stroke::new(1.0, tokens.border_subtle),
    );
}

/// Binary-search single-line text truncation ending with `…` so no UI surface slices characters mid-glyph.
pub fn truncate_text_to_width(ui: &Ui, text: &str, font: FontId, max_w: f32) -> String {
    if text.is_empty() || max_w <= 4.0 {
        return String::new();
    }
    let full = ui
        .painter()
        .layout_no_wrap(text.to_owned(), font.clone(), Color32::WHITE);
    if full.size().x <= max_w {
        return text.to_owned();
    }
    let ellipsis = "…";
    let mut chars: Vec<char> = text.chars().collect();
    let mut lo = 0usize;
    let mut hi = chars.len();
    while lo < hi {
        let mid = (lo + hi).div_ceil(2);
        let mut candidate: String = chars[..mid].iter().collect();
        candidate.push_str(ellipsis);
        let w = ui
            .painter()
            .layout_no_wrap(candidate, font.clone(), Color32::WHITE)
            .size()
            .x;
        if w <= max_w {
            lo = mid;
        } else {
            hi = mid - 1;
        }
    }
    chars.truncate(lo);
    let mut out: String = chars.into_iter().collect();
    out.push_str(ellipsis);
    out
}

/// Mac tooltip pill (`h: 28, px: 10, r: 8, l3_modal, border_modal`, optical-centered label + optional `kbd_badge`).
/// Uses a `160ms` hover-intent delay, zero 1-frame pivot jump (keyed by content hash), `6px` anchor gap, auto-flips below near top edge.
pub fn show_tooltip_pill(
    ctx: &egui::Context,
    anchor_rect: Rect,
    label: &str,
    shortcut: Option<&str>,
    tokens: &ThemeTokens,
) {
    let key_hash = crate::components::motion::hash_key(&(label, shortcut));
    let Some(t) = crate::components::motion::tooltip_hover_alpha(ctx, key_hash) else {
        return;
    };
    let travel = crate::components::motion::travel_px(4.0) * (1.0 - t);
    let vp = ctx.input(|i| i.viewport_rect());
    let flip_below = anchor_rect.top() < vp.top() + 58.0;
    let pivot = if flip_below {
        Align2::CENTER_TOP
    } else {
        Align2::CENTER_BOTTOM
    };
    let y = if flip_below {
        anchor_rect.bottom() + 6.0 - travel
    } else {
        anchor_rect.top() - 6.0 + travel
    };
    let x = anchor_rect.center().x.clamp(vp.left() + 8.0, vp.right() - 8.0);
    let max_pill_w = (vp.width() - 24.0).clamp(120.0, 380.0);

    Area::new(Id::unique(("candy_hover_tooltip_pill", key_hash)))
        .fixed_pos(Pos2::new(x, y))
        .pivot(pivot)
        .constrain_to(vp.shrink(6.0))
        .order(Order::Tooltip)
        .fade_in(false)
        .interactable(false)
        .show(ctx, |ui| {
            ui.multiply_opacity(t);
            Frame::new()
                .fill(tokens.l3_modal)
                .stroke(Stroke::new(1.0, tokens.border_modal))
                .corner_radius(CornerRadius::same(RADIUS_SM))
                .inner_margin(Margin::symmetric(10, 0))
                .shadow(Shadow {
                    offset: [0, 6],
                    blur: 16,
                    spread: 0,
                    color: Color32::from_black_alpha(120),
                })
                .show(ui, |ui| {
                    let kbd_w = shortcut.map(|sc| {
                        let g = ui.painter().layout_no_wrap(
                            sc.to_owned(),
                            FontId::proportional(FONT_XS),
                            tokens.fg_muted,
                        );
                        (g.size().x + 10.0).max(19.0).ceil()
                    });
                    let kbd_reserve = kbd_w.map(|bw| bw + 8.0).unwrap_or(0.0);
                    let max_lbl_w = (max_pill_w - 20.0 - kbd_reserve).max(60.0);
                    let disp = truncate_text_to_width(
                        ui,
                        label,
                        FontId::proportional(FONT_SM),
                        max_lbl_w,
                    );
                    let lbl_w = ui
                        .painter()
                        .layout_no_wrap(
                            disp.clone(),
                            FontId::proportional(FONT_SM),
                            tokens.fg_primary,
                        )
                        .size()
                        .x
                        .ceil();
                    let inner_w = (lbl_w + kbd_reserve).min(max_pill_w - 20.0);
                    let (row_rect, _) =
                        ui.allocate_exact_size(Vec2::new(inner_w, 28.0), Sense::hover());
                    ui.painter().text(
                        Pos2::new(row_rect.left(), row_rect.center().y),
                        Align2::LEFT_CENTER,
                        &disp,
                        FontId::proportional(FONT_SM),
                        tokens.fg_primary,
                    );
                    if let (Some(sc), Some(bw)) = (shortcut, kbd_w) {
                        paint_kbd_badge_at(
                            ui,
                            Pos2::new(row_rect.right() - bw * 0.5, row_rect.center().y),
                            sc,
                            tokens,
                        );
                    }
                });
        });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn control_popover_left_clamps_within_viewport() {
        let wide = Rect::from_min_size(Pos2::ZERO, Vec2::new(1280.0, 720.0));
        let left_wide = compute_control_popover_left(wide, 312.0, 120.0);
        assert!(left_wide >= 12.0);
        assert!(left_wide + 312.0 <= 1280.0 - 12.0);

        let narrow = Rect::from_min_size(Pos2::ZERO, Vec2::new(380.0, 480.0));
        let left_narrow = compute_control_popover_left(narrow, 376.0, 40.0);
        assert!(left_narrow >= 12.0);
    }
}
