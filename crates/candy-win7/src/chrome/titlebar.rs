//! 1:1 Top Titlebar (`48px`) matching `candy-ui/src/chrome/titlebar.rs`:
//! blank filename on empty stage, pure filename when playing, feather-light ghost specs pill,
//! Mini Mode trigger in audio stage, Pin-on-Top, Settings, and Lucide SVG window caption controls.

use crate::components::icons::{IconKind, icon_button, window_caption_button};
use crate::components::widgets::show_tooltip_pill;
use crate::state::{PlayerState, StageMode};
use crate::theme::tokens::{FONT_SM, FONT_XS};
use candy_core::state::PinMode;
use egui::{
    Align, Area, Color32, CornerRadius, Frame, Id, Layout, Margin, Order, Pos2, Rect, RichText,
    Sense, Stroke, Vec2, ViewportCommand,
};

pub fn render_titlebar(state: &mut PlayerState, ctx: &egui::Context, rect: Rect, hud_t: f32) {
    let tokens = state.tokens();
    let is_empty = state.stage_mode == StageMode::Empty;
    let is_audio = state.is_audio_stage();
    let is_mini_width = rect.width() < 640.0;
    let slide_y = -crate::components::motion::travel_px(4.0) * (1.0 - hud_t);
    let bar_rect = Rect::from_min_max(
        Pos2::new(rect.left(), rect.top() + slide_y),
        Pos2::new(rect.right(), rect.top() + 48.0 + slide_y),
    );

    let mut hover_tip: Option<(Rect, String, Option<&'static str>)> = None;

    // Reserve exact width for right-hand cluster so long filenames always truncate cleanly.
    let specs_w = if !is_empty && !is_mini_width { 132.0 } else { 0.0 };
    let mini_btn_w = if is_audio { 34.0 } else { 0.0 };
    let right_reserved = 3.0 * 36.0 + 12.0 + 2.0 * 34.0 + mini_btn_w + specs_w + 18.0;

    Area::new(Id::unique("candy_titlebar_area"))
        .order(Order::Middle)
        .fade_in(false)
        .fixed_pos(bar_rect.min)
        .interactable(hud_t > 0.35)
        .show(ctx, |ui| {
            ui.multiply_opacity(hud_t);
            ui.set_min_size(bar_rect.size());
            ui.set_max_size(bar_rect.size());

            // Subtle top cinema fade scrim when playing video, transparent calm top on empty/audio stage
            if state.stage_mode == StageMode::Video && !state.audio_only_mode {
                ui.painter().rect_filled(
                    bar_rect,
                    0.0,
                    Color32::from_rgba_unmultiplied(0x09, 0x0B, 0x0F, 0xB8),
                );
            }

            Frame::new()
                .fill(Color32::TRANSPARENT)
                .inner_margin(Margin::symmetric(14, 9))
                .show(ui, |ui| {
                    let inner_w = (bar_rect.width() - 28.0).max(60.0);
                    ui.horizontal(|ui| {
                        // Left: Pure filename (strictly blank on empty stage — 1:1 with GPUI!),
                        // bounded to leave room for drag strip + right-side controls.
                        let max_name_w = (inner_w - right_reserved - 28.0).max(0.0);
                        if !is_empty && max_name_w > 24.0 {
                            ui.allocate_ui_with_layout(
                                Vec2::new(max_name_w, 30.0),
                                Layout::left_to_right(Align::Center),
                                |ui| {
                                    ui.set_max_width(max_name_w);
                                    ui.add(
                                        egui::Label::new(
                                            RichText::new(&state.filename)
                                                .size(FONT_SM)
                                                .color(tokens.fg_primary),
                                        )
                                        .truncate(),
                                    );
                                },
                            );
                        }

                        // Dedicated draggable empty titlebar strip
                        let drag_w = (ui.available_width() - right_reserved).max(24.0);
                        let (_, drag_resp) =
                            ui.allocate_exact_size(Vec2::new(drag_w, 30.0), Sense::click_and_drag());
                        if drag_resp.double_clicked() {
                            state.is_maximized = !state.is_maximized;
                            ctx.send_viewport_cmd(ViewportCommand::Maximized(state.is_maximized));
                        } else if drag_resp.drag_started_by(egui::PointerButton::Primary) {
                            ctx.send_viewport_cmd(ViewportCommand::StartDrag);
                        }

                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            ui.spacing_mut().item_spacing.x = 4.0;

                            // Native-style Windows caption controls (Lucide 12px SVGs)
                            let close_r =
                                window_caption_button(ui, &mut state.icons, IconKind::Close, true, &tokens);
                            if close_r.hovered() {
                                hover_tip = Some((close_r.rect, "关闭".to_string(), Some("Alt+F4")));
                            }
                            if close_r.clicked() {
                                ctx.send_viewport_cmd(ViewportCommand::Close);
                            }

                            let max_icon = if state.is_maximized {
                                IconKind::Restore
                            } else {
                                IconKind::Maximize
                            };
                            let max_r =
                                window_caption_button(ui, &mut state.icons, max_icon, false, &tokens);
                            if max_r.hovered() {
                                hover_tip = Some((
                                    max_r.rect,
                                    if state.is_maximized { "还原窗口" } else { "最大化" }.to_string(),
                                    None,
                                ));
                            }
                            if max_r.clicked() {
                                state.is_maximized = !state.is_maximized;
                                ctx.send_viewport_cmd(ViewportCommand::Maximized(state.is_maximized));
                            }

                            let min_r = window_caption_button(
                                ui,
                                &mut state.icons,
                                IconKind::Minimize,
                                false,
                                &tokens,
                            );
                            if min_r.hovered() {
                                hover_tip = Some((min_r.rect, "最小化".to_string(), None));
                            }
                            if min_r.clicked() {
                                ctx.send_viewport_cmd(ViewportCommand::Minimized(true));
                            }

                            ui.add_space(4.0);

                            // Settings icon button
                            let set_r = icon_button(
                                ui,
                                &mut state.icons,
                                IconKind::Settings,
                                30.0,
                                15.0,
                                &tokens,
                                state.show_settings,
                                false,
                            );
                            if set_r.hovered() {
                                hover_tip = Some((
                                    set_r.rect,
                                    state.i18n.tr("settings_title").to_string(),
                                    Some("Ctrl+,"),
                                ));
                            }
                            if set_r.clicked() {
                                state.show_settings = !state.show_settings;
                            }

                            // Pin-on-top toggle
                            let pinned = state.pin_mode != PinMode::Off;
                            let pin_r = icon_button(
                                ui,
                                &mut state.icons,
                                if pinned { IconKind::Pin } else { IconKind::PinOff },
                                30.0,
                                15.0,
                                &tokens,
                                pinned,
                                false,
                            );
                            if pin_r.hovered() {
                                let lbl = if pinned {
                                    state.i18n.tr("unpin_window")
                                } else {
                                    state.i18n.tr("pin_window")
                                };
                                hover_tip = Some((pin_r.rect, lbl.to_string(), Some("Ctrl+T")));
                            }
                            if pin_r.clicked() {
                                state.toggle_pin(ctx);
                            }

                            // Mini Music Mode trigger in audio stage
                            if is_audio {
                                let mini_r = icon_button(
                                    ui,
                                    &mut state.icons,
                                    IconKind::MiniPlayer,
                                    30.0,
                                    15.0,
                                    &tokens,
                                    false,
                                    false,
                                );
                                if mini_r.hovered() {
                                    hover_tip = Some((
                                        mini_r.rect,
                                        state.i18n.tr("mini_mode").to_string(),
                                        Some("Ctrl+M"),
                                    ));
                                }
                                if mini_r.clicked() {
                                    state.toggle_mini_mode(ctx);
                                }
                            }

                            // Feather-light ghost specs pill (opens MediaInfo & Win7 Diagnostics)
                            if !is_empty && !is_mini_width {
                                let label = state.specs_anchor_label();
                                let active = state.show_specs_card;
                                let dot_color = if state.mpv_opengl.is_some() || state.has_d3d11_video {
                                    tokens.accent_ok
                                } else {
                                    tokens.accent_hdr
                                };
                                let fill = if active {
                                    tokens.selected_row_bg
                                } else {
                                    Color32::TRANSPARENT
                                };
                                let stroke = if active {
                                    Stroke::new(1.0, tokens.selected_row_border)
                                } else {
                                    Stroke::NONE
                                };
                                let resp = Frame::new()
                                    .fill(fill)
                                    .stroke(stroke)
                                    .corner_radius(CornerRadius::same(6))
                                    .inner_margin(Margin::symmetric(7, 4))
                                    .show(ui, |ui| {
                                        ui.horizontal(|ui| {
                                            ui.spacing_mut().item_spacing.x = 5.0;
                                            let (dot_rect, _) =
                                                ui.allocate_exact_size(Vec2::splat(6.0), Sense::hover());
                                            ui.painter().circle_filled(dot_rect.center(), 2.6, dot_color);
                                            ui.label(
                                                RichText::new(label)
                                                    .size(FONT_XS)
                                                    .color(if active {
                                                        tokens.fg_primary
                                                    } else {
                                                        tokens.fg_secondary
                                                    }),
                                            );
                                        });
                                    })
                                    .response
                                    .interact(Sense::click());
                                if resp.hovered() {
                                    ctx.set_cursor_icon(egui::CursorIcon::PointingHand);
                                    hover_tip = Some((
                                        resp.rect,
                                        state.i18n.tr("specs_title").to_string(),
                                        Some("Tab"),
                                    ));
                                }
                                if resp.clicked() {
                                    state.show_specs_card = !state.show_specs_card;
                                }
                            }
                        });
                    });
                });
        });

    if let Some((anchor, label, shortcut)) = hover_tip {
        show_tooltip_pill(ctx, anchor, &label, shortcut, &tokens);
    }
}
