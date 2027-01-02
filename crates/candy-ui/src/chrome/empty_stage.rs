//! 1:1 Empty-Stage Welcome Screen matching `candy-ui/src/chrome/empty_stage.rs`:
//! - Candy V3-B animated `CadenceAuraState` logo (0fps static rest, interactive Tap-to-Tick)
//! - Continuous height-driven responsive scaling (`270px..430px`)
//! - Dynamic-width pill-shaped split `＋ 打开文件 | ▾` combo button with `Order::Foreground` flip dropdown

use crate::components::icons::{IconKind, paint_icon_in_rect};
use crate::components::widgets::{
    paint_galley_centered_y, paint_text_centered_y, paint_top_specular_line,
};
use crate::state::{ActivePopover, PlayerState};
use crate::theme::tokens::{FONT_BASE, RADIUS_PILL, font_medium, font_semibold};
use egui::{
    Align, Align2, Area, Color32, CornerRadius, FontId, Frame, Id, Margin, Order, Pos2, Rect,
    Sense, Stroke, Vec2,
};

pub fn render_empty_stage(
    state: &mut PlayerState,
    ui: &mut egui::Ui,
    ctx: &egui::Context,
    rect: Rect,
) {
    let tokens = state.tokens();
    ui.painter().rect_filled(rect, 0.0, tokens.l0_stage);

    let enter_t =
        crate::components::motion::animate_enter(ctx, "candy_empty_stage_enter", 1, 180.0);
    let win_h = rect.height();
    let lerp = |a: f32, b: f32, t: f32| a + (b - a) * t;
    let t_all = ((win_h - 270.0) / 160.0).clamp(0.0, 1.0);
    let t_scale = ((win_h - 270.0) / 80.0).clamp(0.0, 1.0);
    let t_pad = ((win_h - 340.0) / 90.0).clamp(0.0, 1.0);
    let t_sub = ((win_h - 355.0) / 35.0).clamp(0.0, 1.0);

    let icon_scale = lerp(0.70, 1.0, t_scale);
    let logo_img = 168.0 * icon_scale;
    let logo_pad = lerp(0.0, 6.0, t_scale) + lerp(0.0, 14.0, t_pad);
    let logo_box = 80.0 * icon_scale + logo_pad * 2.0;

    let title_size = lerp(15.0, 18.0, t_all).round();
    let cta_h = lerp(34.0, 38.0, t_all);
    let cta_mt = lerp(8.0, 10.0, t_all);
    let cta_pl = lerp(16.0, 20.0, t_all);
    let cta_pr = lerp(13.0, 16.0, t_all);

    let est_title_h = title_size * 1.33;
    let est_sub_h = if t_sub > 0.01 { 22.0 * t_sub } else { 0.0 };
    let est_content_h = logo_box + 4.0 + est_title_h + est_sub_h + cta_mt + cta_h;
    let safe_h = (win_h - 132.0).max(0.0);
    let rise_y = crate::components::motion::travel_px(8.0) * (1.0 - enter_t);
    let top_y = rect.top() + 40.0 + (safe_h - est_content_h).max(0.0) * 0.5 + rise_y;
    let space_below_cta = 92.0 + (safe_h - est_content_h).max(0.0) * 0.5;
    let flip_dropdown_up = space_below_cta < 129.0;

    let center_x = rect.center().x;

    // 1. Animated Candy V3-B CadenceAura logo (unclipped 168px centered on 80px hit area)
    let logo_hit_rect = Rect::from_center_size(
        Pos2::new(center_x, top_y + logo_box * 0.5),
        Vec2::splat(80.0 * icon_scale),
    );
    let logo_draw_rect = Rect::from_center_size(logo_hit_rect.center(), Vec2::splat(logo_img));
    let tex_id = state.cadence.update_and_texture(ctx);
    ui.painter().image(
        tex_id,
        logo_draw_rect,
        Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
        Color32::WHITE.gamma_multiply(enter_t),
    );
    let logo_resp = ui.interact(logo_hit_rect, Id::unique("candy_cadence_hit"), Sense::click());
    state
        .cadence
        .set_pressed(logo_resp.is_pointer_button_down_on());
    if logo_resp.hovered() {
        ctx.set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    if logo_resp.clicked() {
        state.cadence.trigger_tap();
    }

    // 2. Title & Subtitle (`FONT_BASE` 13px standard body scale)
    let mut cursor_y = top_y + logo_box + 4.0;
    let app_name = state.i18n.tr("app_name").to_string();
    paint_text_centered_y(
        ui,
        ui.painter(),
        center_x,
        cursor_y + est_title_h * 0.5,
        Align::Center,
        &app_name,
        font_semibold(title_size),
        tokens.fg_primary.gamma_multiply(enter_t),
    );
    cursor_y += est_title_h;

    if t_sub > 0.01 {
        let sub_alpha = (t_sub * enter_t * 255.0).round() as u8;
        let sub_color = Color32::from_rgba_unmultiplied(
            tokens.fg_secondary.r(),
            tokens.fg_secondary.g(),
            tokens.fg_secondary.b(),
            sub_alpha,
        );
        paint_text_centered_y(
            ui,
            ui.painter(),
            center_x,
            cursor_y + est_sub_h * 0.5,
            Align::Center,
            state.i18n.tr("empty_sub"),
            FontId::proportional(FONT_BASE),
            sub_color,
        );
        cursor_y += est_sub_h;
    }

    // 3. Dynamic-width pill-shaped split `＋ 打开文件 | ▾` CTA button (fits all 4 locales cleanly!)
    let open_label = state.i18n.tr("open_file").to_string();
    let cta_font = font_medium(FONT_BASE);
    let label_g = ui.painter().layout_no_wrap(
        open_label.clone(),
        cta_font.clone(),
        tokens.fg_inverse.gamma_multiply(enter_t),
    );
    let cta_top = cursor_y + cta_mt;
    let main_w = (cta_pl + 15.0 + 7.0 + label_g.size().x + cta_pr)
        .max(116.0)
        .ceil();
    let caret_w = 34.0;
    let total_w = main_w + 1.0 + caret_w;
    let pill_rect = Rect::from_min_size(
        Pos2::new(center_x - total_w * 0.5, cta_top),
        Vec2::new(total_w, cta_h),
    );
    let main_rect = Rect::from_min_size(pill_rect.min, Vec2::new(main_w, cta_h));
    let div_rect =
        Rect::from_min_size(Pos2::new(main_rect.right(), cta_top), Vec2::new(1.0, cta_h));
    let caret_rect =
        Rect::from_min_size(Pos2::new(div_rect.right(), cta_top), Vec2::new(caret_w, cta_h));

    // Soft calibrated ambient shadow beneath CTA pill
    let mut cta_shadow = tokens.shadow_cta();
    cta_shadow.color = cta_shadow.color.gamma_multiply(enter_t);
    ui.painter()
        .add(cta_shadow.as_shape(pill_rect, CornerRadius::same(RADIUS_PILL)));

    let main_resp = ui.interact(main_rect, Id::unique("candy_empty_open_main"), Sense::click());
    let caret_resp = ui.interact(caret_rect, Id::unique("candy_empty_open_caret"), Sense::click());

    let main_fill = if main_resp.is_pointer_button_down_on() {
        tokens.accent_primary_active
    } else if main_resp.hovered() {
        tokens.accent_primary_hover
    } else {
        tokens.accent_primary
    };
    let caret_fill = if caret_resp.is_pointer_button_down_on() {
        tokens.accent_primary_active
    } else if caret_resp.hovered() {
        tokens.accent_primary_hover
    } else {
        tokens.accent_primary
    };

    // Continuous base pill prevents a 1px black void through the divider seam
    ui.painter().rect_filled(
        pill_rect,
        CornerRadius::same(RADIUS_PILL),
        tokens.accent_primary.gamma_multiply(enter_t),
    );
    ui.painter().rect_filled(
        main_rect,
        CornerRadius {
            nw: RADIUS_PILL,
            sw: RADIUS_PILL,
            ne: 0,
            se: 0,
        },
        main_fill.gamma_multiply(enter_t),
    );
    ui.painter().rect_filled(
        caret_rect,
        CornerRadius {
            nw: 0,
            sw: 0,
            ne: RADIUS_PILL,
            se: RADIUS_PILL,
        },
        caret_fill.gamma_multiply(enter_t),
    );
    ui.painter().line_segment(
        [
            Pos2::new(div_rect.center().x, pill_rect.top() + 7.0),
            Pos2::new(div_rect.center().x, pill_rect.bottom() - 7.0),
        ],
        Stroke::new(1.0, Color32::from_white_alpha(52).gamma_multiply(enter_t)),
    );

    // Optically center `[+ label]` inside `main_rect` even when clamped to `116px`
    let content_w = 15.0 + 7.0 + label_g.size().x;
    let content_left = (main_rect.center().x - content_w * 0.5).max(main_rect.left() + cta_pl);
    let plus_box = Rect::from_center_size(
        Pos2::new(content_left + 7.5, main_rect.center().y),
        Vec2::splat(16.0),
    );
    paint_icon_in_rect(
        ui,
        &mut state.icons,
        IconKind::Plus,
        plus_box,
        14.0,
        tokens.fg_inverse.gamma_multiply(enter_t),
    );
    paint_galley_centered_y(
        ui,
        ui.painter(),
        content_left + 22.0,
        main_rect.center().y,
        Align::Min,
        &open_label,
        &cta_font,
        label_g,
        tokens.fg_inverse.gamma_multiply(enter_t),
    );

    let split_open = state.active_popover == Some(ActivePopover::OpenSplitMenu);
    paint_icon_in_rect(
        ui,
        &mut state.icons,
        if split_open {
            IconKind::ChevronUp
        } else {
            IconKind::ChevronDown
        },
        caret_rect.translate(Vec2::new(-1.0, 0.0)),
        13.0,
        tokens.fg_inverse.gamma_multiply(enter_t),
    );

    if main_resp.hovered()
        || caret_resp.hovered()
        || ctx
            .input(|i| i.pointer.hover_pos())
            .is_some_and(|p| pill_rect.contains(p))
    {
        ctx.set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    if main_resp.clicked() {
        state.active_popover = None;
        state.open_files_dialog(ctx);
    }
    if caret_resp.clicked() {
        state.toggle_popover(ActivePopover::OpenSplitMenu);
    }

    // 4. Split dropdown menu (`Order::Foreground` so it is NEVER occluded by control bar or titlebar!)
    let split_t = crate::components::motion::animate_presence(
        ctx,
        "candy_open_split_dropdown_presence",
        split_open,
        150.0,
        110.0,
    );
    if split_t > 0.005 {
        let menu_w = 236.0f32.min((rect.width() - 24.0).max(188.0));
        let travel = crate::components::motion::travel_px(6.0) * (1.0 - split_t);
        let (menu_pos, pivot) = if flip_dropdown_up {
            (
                Pos2::new(pill_rect.center().x, pill_rect.top() - 8.0 + travel),
                Align2::CENTER_BOTTOM,
            )
        } else {
            (
                Pos2::new(pill_rect.center().x, pill_rect.bottom() + 8.0 - travel),
                Align2::CENTER_TOP,
            )
        };

        let mut action: Option<u8> = None;
        let menu_resp = Area::new(Id::unique("candy_open_split_dropdown"))
            .order(Order::Foreground)
            .fade_in(false)
            .fixed_pos(menu_pos)
            .pivot(pivot)
            .constrain_to(rect.shrink(6.0))
            .interactable(split_open)
            .show(ctx, |ui| {
                ui.multiply_opacity(split_t);
                let frame_resp = Frame::new()
                    .fill(tokens.l3_modal)
                    .stroke(Stroke::new(1.0, tokens.border_glass))
                    .corner_radius(CornerRadius::same(12))
                    .inner_margin(Margin::same(5))
                    .shadow(tokens.shadow_dropdown())
                    .show(ui, |ui| {
                        ui.set_min_width(menu_w - 10.0);
                        ui.set_max_width(menu_w - 10.0);
                        ui.spacing_mut().item_spacing.y = 2.0;
                        let lbl_folder = state.i18n.tr("open_folder").to_string();
                        let lbl_url = state.i18n.tr("open_url_nas").to_string();
                        let lbl_disc = state.i18n.tr("open_disc").to_string();
                        if crate::components::widgets::menu_item_row(
                            ui,
                            &mut state.icons,
                            None,
                            &lbl_folder,
                            None,
                            false,
                            &tokens,
                        )
                        .clicked()
                        {
                            action = Some(1);
                        }
                        if crate::components::widgets::menu_item_row(
                            ui,
                            &mut state.icons,
                            None,
                            &lbl_url,
                            Some(crate::theme::tokens::platform_chord("Ctrl+U", "Cmd+U")),
                            false,
                            &tokens,
                        )
                        .clicked()
                        {
                            action = Some(2);
                        }
                        if crate::components::widgets::menu_item_row(
                            ui,
                            &mut state.icons,
                            None,
                            &lbl_disc,
                            None,
                            false,
                            &tokens,
                        )
                        .clicked()
                        {
                            action = Some(3);
                        }
                    });
                paint_top_specular_line(
                    ui.painter(),
                    frame_resp.response.rect,
                    12.0,
                    split_t,
                    ctx.pixels_per_point(),
                );
            });

        if split_open
            && action.is_none()
            && ctx.input(|i| i.pointer.any_pressed())
            && let Some(p) = ctx.input(|i| i.pointer.interact_pos())
            && !menu_resp.response.rect.contains(p)
            && !caret_rect.contains(p)
        {
            state.active_popover = None;
        }

        match action {
            Some(1) => {
                state.active_popover = None;
                state.open_folder_dialog(ctx);
            }
            Some(2) => {
                state.active_popover = None;
                state.show_open_url = true;
            }
            Some(3) => {
                // Open Disc / ISO opens file picker for `.iso` / media files!
                state.active_popover = None;
                state.open_files_dialog(ctx);
            }
            _ => {}
        }
    }
}
