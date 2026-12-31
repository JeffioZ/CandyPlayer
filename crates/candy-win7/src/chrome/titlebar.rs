//! 1:1 Top Titlebar (`48px`) matching `candy-ui/src/chrome/titlebar.rs`:
//! blank filename on empty stage, pure filename when playing, feather-light ghost specs pill,
//! Mini Mode trigger in audio stage, Pin-on-Top, Settings, and Lucide SVG window caption controls.

use crate::components::icons::{IconKind, icon_button, window_caption_button};
use crate::state::{PlayerState, StageMode};
use crate::theme::tokens::{FONT_SM, FONT_XS};
use candy_core::state::PinMode;
use egui::{
    Align, Area, Color32, CornerRadius, Frame, Id, Layout, Margin, Order, Pos2, Rect, RichText,
    Sense, Stroke, Vec2, ViewportCommand,
};

pub fn render_titlebar(state: &mut PlayerState, ctx: &egui::Context, rect: Rect) {
    let tokens = state.tokens();
    let is_empty = state.stage_mode == StageMode::Empty;
    let is_audio = state.is_audio_stage();
    let is_mini_width = rect.width() < 640.0;
    let bar_rect = Rect::from_min_max(rect.min, Pos2::new(rect.right(), rect.top() + 48.0));

    // Subtle top cinema fade scrim when playing video, transparent calm top on empty/audio stage
    if state.stage_mode == StageMode::Video && !state.audio_only_mode {
        let painter = ctx.layer_painter(egui::LayerId::new(
            Order::Middle,
            Id::unique("candy_titlebar_scrim"),
        ));
        painter.rect_filled(
            bar_rect,
            0.0,
            Color32::from_rgba_unmultiplied(0x09, 0x0B, 0x0F, 0xB8),
        );
    }

    Area::new(Id::unique("candy_titlebar_area"))
        .order(Order::Foreground)
        .fixed_pos(bar_rect.min)
        .show(ctx, |ui| {
            ui.set_min_size(bar_rect.size());
            ui.set_max_size(bar_rect.size());
            Frame::new()
                .fill(Color32::TRANSPARENT)
                .inner_margin(Margin::symmetric(14, 9))
                .show(ui, |ui| {
                    ui.horizontal(|ui| {
                        // Left: Pure filename (strictly blank on empty stage — 1:1 with GPUI!)
                        if !is_empty {
                            ui.add(
                                egui::Label::new(
                                    RichText::new(&state.filename)
                                        .size(FONT_SM)
                                        .color(tokens.fg_primary),
                                )
                                .truncate(),
                            );
                        }

                        // Dedicated draggable empty titlebar strip
                        let right_reserved = if is_empty { 200.0 } else { 360.0 };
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
                            if window_caption_button(ui, &mut state.icons, IconKind::Close, true, &tokens)
                                .on_hover_text(state.i18n.tr("close"))
                                .clicked()
                            {
                                ctx.send_viewport_cmd(ViewportCommand::Close);
                            }
                            let max_icon = if state.is_maximized {
                                IconKind::Restore
                            } else {
                                IconKind::Maximize
                            };
                            if window_caption_button(ui, &mut state.icons, max_icon, false, &tokens)
                                .on_hover_text(if state.is_maximized { "还原" } else { "最大化" })
                                .clicked()
                            {
                                state.is_maximized = !state.is_maximized;
                                ctx.send_viewport_cmd(ViewportCommand::Maximized(state.is_maximized));
                            }
                            if window_caption_button(ui, &mut state.icons, IconKind::Minimize, false, &tokens)
                                .on_hover_text("最小化")
                                .clicked()
                            {
                                ctx.send_viewport_cmd(ViewportCommand::Minimized(true));
                            }

                            ui.add_space(4.0);

                            // Settings icon button
                            if icon_button(
                                ui,
                                &mut state.icons,
                                IconKind::Settings,
                                30.0,
                                15.0,
                                &tokens,
                                state.show_settings,
                                false,
                            )
                            .on_hover_text(state.i18n.tr("settings"))
                            .clicked()
                            {
                                state.show_settings = !state.show_settings;
                            }

                            // Pin-on-top toggle
                            let pinned = state.pin_mode != PinMode::Off;
                            if icon_button(
                                ui,
                                &mut state.icons,
                                if pinned { IconKind::Pin } else { IconKind::PinOff },
                                30.0,
                                15.0,
                                &tokens,
                                pinned,
                                false,
                            )
                            .on_hover_text(if pinned {
                                state.i18n.tr("unpin_window")
                            } else {
                                state.i18n.tr("pin_window")
                            })
                            .clicked()
                            {
                                state.toggle_pin(ctx);
                            }

                            // Mini Music Mode trigger in audio stage
                            if is_audio
                                && icon_button(
                                    ui,
                                    &mut state.icons,
                                    IconKind::MiniPlayer,
                                    30.0,
                                    15.0,
                                    &tokens,
                                    false,
                                    false,
                                )
                                .on_hover_text(format!("{} (Ctrl+M)", state.i18n.tr("mini_mode")))
                                .clicked()
                            {
                                state.toggle_mini_mode(ctx);
                            }

                            // Feather-light ghost specs pill (opens MediaInfo & Win7 Diagnostics)
                            if !is_empty && !is_mini_width {
                                let label = state.specs_anchor_label();
                                let active = state.show_specs_card;
                                let dot_color = if state.mpv_opengl.is_some() {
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
                                    .interact(Sense::click())
                                    .on_hover_text(format!("{} (Tab)", state.i18n.tr("specs_title")));
                                if resp.hovered() {
                                    ctx.set_cursor_icon(egui::CursorIcon::PointingHand);
                                }
                                if resp.clicked() {
                                    state.show_specs_card = !state.show_specs_card;
                                }
                            }
                        });
                    });
                });
        });
}
