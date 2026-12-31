//! 1:1 Empty-Stage Welcome Screen matching `candy-ui/src/chrome/empty_stage.rs`:
//! - Candy V3-B animated `CadenceAuraState` logo (0fps static rest, interactive Tap-to-Tick)
//! - Continuous height-driven responsive scaling (`270px..430px`)
//! - Exact pill-shaped split `＋ 打开文件 | ▾` combo button with upward/downward flip dropdown

use crate::components::icons::{IconKind, kbd_badge, paint_icon_in_rect};
use crate::state::{ActivePopover, PlayerState};
use crate::theme::tokens::{FONT_BASE, FONT_SM, RADIUS_PILL, RADIUS_POPOVER, RADIUS_SM};
use egui::{
    Area, Color32, CornerRadius, Frame, Id, Margin, Order, Pos2, Rect, Sense, Stroke, Vec2,
};

pub fn render_empty_stage(state: &mut PlayerState, ui: &mut egui::Ui, ctx: &egui::Context, rect: Rect) {
    let tokens = state.tokens();
    ui.painter().rect_filled(rect, 0.0, tokens.l0_stage);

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

    let title_size = lerp(15.0, 18.0, t_all);
    let cta_h = lerp(34.0, 38.0, t_all);
    let cta_mt = lerp(8.0, 10.0, t_all);

    let est_title_h = title_size * 1.33;
    let est_sub_h = if t_sub > 0.01 { 22.0 * t_sub } else { 0.0 };
    let est_content_h = logo_box + 4.0 + est_title_h + est_sub_h + cta_mt + cta_h;
    let safe_h = (win_h - 132.0).max(0.0);
    let top_y = rect.top() + 40.0 + (safe_h - est_content_h).max(0.0) * 0.5;
    let space_below_cta = 92.0 + (safe_h - est_content_h).max(0.0) * 0.5;
    let flip_dropdown_up = space_below_cta < 150.0;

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
        Color32::WHITE,
    );
    let logo_resp = ui.interact(logo_hit_rect, Id::unique("candy_cadence_hit"), Sense::click());
    state.cadence.set_pressed(logo_resp.is_pointer_button_down_on());
    if logo_resp.hovered() {
        ctx.set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    if logo_resp.clicked() {
        state.cadence.trigger_tap();
    }

    // 2. Title & Subtitle
    let mut cursor_y = top_y + logo_box + 4.0;
    ui.painter().text(
        Pos2::new(center_x, cursor_y + est_title_h * 0.5),
        egui::Align2::CENTER_CENTER,
        "CandyPlayer",
        egui::FontId::proportional(title_size),
        tokens.fg_primary,
    );
    cursor_y += est_title_h;

    if t_sub > 0.05 {
        let sub_alpha = (t_sub * 255.0).round() as u8;
        let sub_color = Color32::from_rgba_unmultiplied(
            tokens.fg_secondary.r(),
            tokens.fg_secondary.g(),
            tokens.fg_secondary.b(),
            sub_alpha,
        );
        ui.painter().text(
            Pos2::new(center_x, cursor_y + est_sub_h * 0.5),
            egui::Align2::CENTER_CENTER,
            state.i18n.tr("empty_sub"),
            egui::FontId::proportional(FONT_SM),
            sub_color,
        );
        cursor_y += est_sub_h;
    }

    // 3. Pill-shaped split `＋ 打开文件 | ▾` CTA button (exact GPUI proportions!)
    let cta_top = cursor_y + cta_mt;
    let main_w = 122.0;
    let caret_w = 34.0;
    let total_w = main_w + 1.0 + caret_w;
    let pill_rect = Rect::from_min_size(
        Pos2::new(center_x - total_w * 0.5, cta_top),
        Vec2::new(total_w, cta_h),
    );
    let main_rect = Rect::from_min_size(pill_rect.min, Vec2::new(main_w, cta_h));
    let div_rect = Rect::from_min_size(Pos2::new(main_rect.right(), cta_top), Vec2::new(1.0, cta_h));
    let caret_rect = Rect::from_min_size(Pos2::new(div_rect.right(), cta_top), Vec2::new(caret_w, cta_h));

    // Soft ambient shadow beneath CTA pill
    ui.painter().rect_filled(
        pill_rect.expand(2.0).translate(Vec2::new(0.0, 6.0)),
        CornerRadius::same(RADIUS_PILL),
        Color32::from_black_alpha(105),
    );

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

    ui.painter().rect_filled(
        main_rect,
        CornerRadius {
            nw: RADIUS_PILL,
            sw: RADIUS_PILL,
            ne: 0,
            se: 0,
        },
        main_fill,
    );
    ui.painter().rect_filled(div_rect, 0.0, Color32::from_black_alpha(48));
    ui.painter().rect_filled(
        caret_rect,
        CornerRadius {
            nw: 0,
            sw: 0,
            ne: RADIUS_PILL,
            se: RADIUS_PILL,
        },
        caret_fill,
    );

    let plus_box = Rect::from_center_size(
        Pos2::new(main_rect.left() + 26.0, main_rect.center().y),
        Vec2::splat(16.0),
    );
    paint_icon_in_rect(ui, &mut state.icons, IconKind::Plus, plus_box, 14.0, tokens.fg_inverse);
    ui.painter().text(
        Pos2::new(main_rect.left() + 42.0, main_rect.center().y),
        egui::Align2::LEFT_CENTER,
        state.i18n.tr("open_file"),
        egui::FontId::proportional(FONT_BASE),
        tokens.fg_inverse,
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
        tokens.fg_inverse,
    );

    if main_resp.hovered() || caret_resp.hovered() {
        ctx.set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    if main_resp.clicked() {
        state.active_popover = None;
        state.open_files_dialog(ctx);
    }
    if caret_resp.clicked() {
        state.toggle_popover(ActivePopover::OpenSplitMenu);
    }

    // 4. Split dropdown menu (`打开文件夹` / `打开网络地址` / `体验音频演示`)
    if split_open {
        let menu_w = 196.0;
        let menu_pos = if flip_dropdown_up {
            Pos2::new(pill_rect.center().x - menu_w * 0.5, pill_rect.top() - 124.0)
        } else {
            Pos2::new(pill_rect.center().x - menu_w * 0.5, pill_rect.bottom() + 8.0)
        };

        let mut action: Option<u8> = None;
        Area::new(Id::unique("candy_open_split_dropdown"))
            .order(Order::Foreground)
            .fixed_pos(menu_pos)
            .show(ctx, |ui| {
                ui.set_min_width(menu_w);
                Frame::new()
                    .fill(tokens.l2_popover)
                    .stroke(Stroke::new(1.0, tokens.border_glass))
                    .corner_radius(CornerRadius::same(RADIUS_POPOVER))
                    .inner_margin(Margin::same(6))
                    .show(ui, |ui| {
                        ui.spacing_mut().item_spacing.y = 2.0;
                        let lbl_folder = state.i18n.tr("open_folder").to_string();
                        let lbl_url = state.i18n.tr("open_url_nas").to_string();
                        if split_menu_row(ui, &mut state.icons, IconKind::Folder, &lbl_folder, Some("Ctrl+Shift+O"), &tokens).clicked() {
                            action = Some(1);
                        }
                        if split_menu_row(ui, &mut state.icons, IconKind::TabLink, &lbl_url, Some("Ctrl+U"), &tokens).clicked() {
                            action = Some(2);
                        }
                        if split_menu_row(ui, &mut state.icons, IconKind::LyricsNote, "体验音频 / 歌词演示", None, &tokens).clicked() {
                            action = Some(3);
                        }
                    });
            });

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
                state.load_demo_showcase(ctx);
            }
            _ => {}
        }
    }
}

fn split_menu_row(
    ui: &mut egui::Ui,
    atlas: &mut crate::components::icons::IconAtlas,
    icon: IconKind,
    label: &str,
    shortcut: Option<&str>,
    tokens: &crate::theme::tokens::ThemeTokens,
) -> egui::Response {
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(184.0, 32.0), Sense::click());
    if resp.hovered() {
        ui.painter()
            .rect_filled(rect, CornerRadius::same(RADIUS_SM), tokens.control_hover);
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    let icon_rect = Rect::from_min_size(Pos2::new(rect.left() + 8.0, rect.top() + 8.0), Vec2::splat(16.0));
    paint_icon_in_rect(ui, atlas, icon, icon_rect, 14.0, tokens.fg_icon);
    ui.painter().text(
        Pos2::new(rect.left() + 30.0, rect.center().y),
        egui::Align2::LEFT_CENTER,
        label,
        egui::FontId::proportional(FONT_SM),
        tokens.fg_primary,
    );
    if let Some(sc) = shortcut {
        ui.scope_builder(
            egui::UiBuilder::new().max_rect(Rect::from_min_max(
                Pos2::new(rect.right() - 78.0, rect.top() + 7.0),
                Pos2::new(rect.right() - 6.0, rect.bottom() - 7.0),
            )),
            |ui| {
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    kbd_badge(ui, sc, tokens);
                });
            },
        );
    }
    resp
}
