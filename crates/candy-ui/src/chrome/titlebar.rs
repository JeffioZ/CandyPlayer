//! 1:1 Top Titlebar (`40px` bar + `14px` smooth vertical fade scrim) matching `candy-ui/src/chrome/titlebar.rs`:
//! blank filename on empty stage, single unified draggable filename strip, left-to-right ghost specs pill,
//! fullscreen live Clock & Battery pills, Mini Mode trigger in audio stage, Pin-on-Top (`Pin`/`PinOff`),
//! Settings, `1×14px` glass divider, and Lucide SVG window caption controls.

#[cfg(not(target_os = "macos"))]
use crate::components::icons::window_caption_button;
use crate::components::icons::{IconKind, icon_button};
use crate::components::widgets::show_tooltip_pill;
use crate::state::{PlayerState, StageMode};
use crate::theme::tokens::{FONT_BASE, FONT_XS, RADIUS_PILL};
use candy_core::state::PinMode;
use egui::{
    Align, Align2, Area, Color32, CornerRadius, FontId, Frame, Id, Layout, Margin, Order, Pos2,
    Rect, RichText, Sense, Stroke, StrokeKind, Vec2, ViewportCommand,
};

pub fn render_titlebar(state: &mut PlayerState, ctx: &egui::Context, rect: Rect, hud_t: f32) {
    let tokens = state.tokens();
    let is_empty = state.stage_mode == StageMode::Empty || state.is_decoder_missing();
    let is_audio = state.is_audio_stage() && !state.is_decoder_missing();
    let is_mini_width = rect.width() < 640.0;
    let slide_y = -crate::components::motion::travel_px(8.0) * (1.0 - hud_t);
    let bar_h = 40.0;
    let bar_rect = Rect::from_min_max(
        Pos2::new(rect.left(), rect.top() + slide_y),
        Pos2::new(rect.right(), rect.top() + bar_h + slide_y),
    );

    let mut hover_tip: Option<(Rect, String, Option<&'static str>)> = None;

    // Reserve right-side width so long filenames always truncate cleanly before hitting right controls.
    let specs_w = if !is_empty && !is_mini_width { 174.0 } else { 0.0 };
    let mini_btn_w = if is_audio { 34.0 } else { 0.0 };
    let fs_pills_w = if state.is_fullscreen { 126.0 } else { 0.0 };
    let caption_w = if cfg!(target_os = "macos") {
        0.0
    } else {
        3.0 * 34.0 + 14.0
    };
    let mac_traffic_pad = if cfg!(target_os = "macos") && !state.is_fullscreen {
        72.0
    } else {
        0.0
    };
    let right_reserved = caption_w + 2.0 * 34.0 + mini_btn_w + specs_w + fs_pills_w + 16.0;

    Area::new(Id::unique("candy_titlebar_area"))
        .order(Order::Middle)
        .fade_in(false)
        .fixed_pos(bar_rect.min)
        .interactable(hud_t > 0.35)
        .show(ctx, |ui| {
            ui.multiply_opacity(hud_t);
            ui.set_min_size(bar_rect.size());
            ui.set_max_size(bar_rect.size());

            // Paint continuous GPU-interpolated 68px top vertical fade scrim FIRST inside the titlebar
            // Area with expanded clip rect so it sits strictly BEHIND titlebar controls AND behind
            // Specs Card / Playlist Drawer (which call `move_to_top`). `ui.multiply_opacity(hud_t)`
            // automatically scales its alpha in lockstep with the bar!
            if !is_empty {
                let scrim_total_h = 68.0;
                let segments = 24usize;
                let scrim_rect = Rect::from_min_max(
                    bar_rect.min,
                    Pos2::new(bar_rect.right(), bar_rect.top() + scrim_total_h),
                );
                let mut mesh = egui::epaint::Mesh::default();
                mesh.vertices.reserve((segments + 1) * 2);
                mesh.indices.reserve(segments * 6);
                let left = bar_rect.left();
                let right = bar_rect.right();
                let top = bar_rect.top();
                for i in 0..=segments {
                    let u = (i as f32) / (segments as f32);
                    let alpha = if i == segments {
                        0
                    } else {
                        ((1.0 - u).powf(2.2) * 188.0).round().clamp(0.0, 255.0) as u8
                    };
                    let color = Color32::from_rgba_unmultiplied(0x09, 0x0B, 0x0F, alpha);
                    let y = top + u * scrim_total_h;
                    mesh.vertices.push(egui::epaint::Vertex {
                        pos: Pos2::new(left, y),
                        uv: egui::epaint::WHITE_UV,
                        color,
                    });
                    mesh.vertices.push(egui::epaint::Vertex {
                        pos: Pos2::new(right, y),
                        uv: egui::epaint::WHITE_UV,
                        color,
                    });
                    if i < segments {
                        let base = (i * 2) as u32;
                        mesh.indices.extend_from_slice(&[
                            base,
                            base + 1,
                            base + 2,
                            base + 1,
                            base + 3,
                            base + 2,
                        ]);
                    }
                }
                ui.painter()
                    .with_clip_rect(scrim_rect)
                    .add(egui::Shape::mesh(mesh));
            }

            Frame::new()
                .fill(Color32::TRANSPARENT)
                .inner_margin(Margin::symmetric(14, 5))
                .show(ui, |ui| {
                    let inner_w = (bar_rect.width() - 28.0).max(60.0);
                    ui.horizontal(|ui| {
                        if mac_traffic_pad > 0.0 {
                            ui.add_space(mac_traffic_pad);
                        }
                        // Left: Single unified draggable & double-clickable filename region
                        let drag_w = (inner_w - mac_traffic_pad - right_reserved).max(40.0);
                        let (drag_rect, drag_resp) =
                            ui.allocate_exact_size(Vec2::new(drag_w, 30.0), Sense::click_and_drag());
                        if !is_empty && !state.filename.is_empty() && drag_w > 32.0 {
                            let clip = Rect::from_min_max(
                                drag_rect.min,
                                Pos2::new(drag_rect.right() - 8.0, drag_rect.bottom()),
                            );
                            let disp_name = crate::components::widgets::truncate_text_to_width(
                                ui,
                                &state.filename,
                                FontId::proportional(FONT_BASE),
                                (clip.width() - 2.0).max(12.0),
                            );
                            ui.painter().with_clip_rect(clip).text(
                                Pos2::new(drag_rect.left() + 2.0, drag_rect.center().y),
                                Align2::LEFT_CENTER,
                                &disp_name,
                                FontId::proportional(FONT_BASE),
                                tokens.fg_primary,
                            );
                        }
                        if drag_resp.double_clicked() && !state.is_fullscreen {
                            state.is_maximized = !state.is_maximized;
                            ctx.send_viewport_cmd(ViewportCommand::Maximized(state.is_maximized));
                        } else if crate::components::widgets::should_start_window_drag(
                            ctx,
                            &drag_resp,
                            state.is_fullscreen,
                        ) {
                            ctx.send_viewport_cmd(ViewportCommand::StartDrag);
                        } else if drag_resp.clicked() {
                            state.active_popover = None;
                            state.ui.context_menu = None;
                        }

                        // Right cluster (right-to-left)
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            ui.spacing_mut().item_spacing.x = 4.0;

                            // Native-style Windows/Linux caption controls (`30×30`, `r=8`); hidden on macOS where traffic lights own window controls.
                            #[cfg(not(target_os = "macos"))]
                            {
                                let close_r = window_caption_button(
                                    ui,
                                    &mut state.icons,
                                    IconKind::Close,
                                    true,
                                    &tokens,
                                );
                                if close_r.hovered() {
                                    hover_tip = Some((
                                        close_r.rect,
                                        state.i18n.tr("tip_close").to_string(),
                                        Some("Alt+F4"),
                                    ));
                                }
                                if close_r.clicked() {
                                    ctx.send_viewport_cmd(ViewportCommand::Close);
                                }

                                let max_icon = if state.is_maximized {
                                    IconKind::Restore
                                } else {
                                    IconKind::Maximize
                                };
                                let max_r = window_caption_button(
                                    ui,
                                    &mut state.icons,
                                    max_icon,
                                    false,
                                    &tokens,
                                );
                                if max_r.hovered() {
                                    hover_tip = Some((
                                        max_r.rect,
                                        state
                                            .i18n
                                            .tr(if state.is_maximized {
                                                "tip_restore"
                                            } else {
                                                "tip_maximize"
                                            })
                                            .to_string(),
                                        None,
                                    ));
                                }
                                if max_r.clicked() {
                                    if state.is_fullscreen {
                                        state.toggle_fullscreen(ctx);
                                    } else {
                                        state.is_maximized = !state.is_maximized;
                                        ctx.send_viewport_cmd(ViewportCommand::Maximized(
                                            state.is_maximized,
                                        ));
                                    }
                                }

                                let min_r = window_caption_button(
                                    ui,
                                    &mut state.icons,
                                    IconKind::Minimize,
                                    false,
                                    &tokens,
                                );
                                if min_r.hovered() {
                                    hover_tip = Some((
                                        min_r.rect,
                                        state.i18n.tr("tip_minimize").to_string(),
                                        None,
                                    ));
                                }
                                if min_r.clicked() {
                                    ctx.send_viewport_cmd(ViewportCommand::Minimized(true));
                                }

                                // `1×14px` vertical `border_glass` divider between caption & tools
                                let (div_rect, _) =
                                    ui.allocate_exact_size(Vec2::new(7.0, 30.0), Sense::hover());
                                ui.painter().line_segment(
                                    [
                                        Pos2::new(div_rect.center().x, div_rect.center().y - 7.0),
                                        Pos2::new(div_rect.center().x, div_rect.center().y + 7.0),
                                    ],
                                    Stroke::new(1.0, tokens.border_glass),
                                );
                            }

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
                                    Some(crate::theme::tokens::platform_chord("Ctrl+,", "Cmd+,")),
                                ));
                            }
                            if set_r.clicked() {
                                state.show_settings = !state.show_settings;
                            }

                            // Pin-on-top toggle — icon parity: PinOff when pinned, Pin when unpinned!
                            let pinned = state.pin_mode != PinMode::Off;
                            let pin_r = icon_button(
                                ui,
                                &mut state.icons,
                                if pinned {
                                    IconKind::PinOff
                                } else {
                                    IconKind::Pin
                                },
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
                                hover_tip = Some((pin_r.rect, lbl.to_string(), Some(crate::theme::tokens::platform_chord("Ctrl+T", "Cmd+T"))));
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
                                        Some(crate::theme::tokens::platform_chord("Ctrl+M", "Cmd+M")),
                                    ));
                                }
                                if mini_r.clicked() {
                                    state.toggle_mini_mode(ctx);
                                }
                            }

                            // Feather-light ghost specs pill (`h: 24, max_w: 168`, explicit LTR `[● text]`)
                            if !is_empty && !is_mini_width {
                                let label = state.specs_anchor_label();
                                let active = state.show_specs_card;
                                let is_hdr = state
                                    .track_spec_badge
                                    .to_ascii_uppercase()
                                    .contains("HDR")
                                    || state.hdr_dimmed;
                                let is_video_sw_fallback = state.stage_mode == StageMode::Video
                                    && !state.audio_only_mode
                                    && (state.telemetry.hwdec_current.eq_ignore_ascii_case("no")
                                        || (state.mpv_opengl.is_none() && !state.has_d3d11_video));
                                let dot_color = if is_hdr || is_video_sw_fallback {
                                    tokens.accent_hdr
                                } else {
                                    tokens.accent_ok
                                };
                                let g = ui.painter().layout_no_wrap(
                                    label.clone(),
                                    FontId::proportional(FONT_XS),
                                    tokens.fg_secondary,
                                );
                                let pill_w = (g.size().x + 26.0).clamp(48.0, 168.0).ceil();
                                let (pill_rect, resp) = ui.allocate_exact_size(
                                    Vec2::new(pill_w, 24.0),
                                    Sense::click(),
                                );
                                let fill = if active {
                                    tokens.selected_row_bg
                                } else if resp.is_pointer_button_down_on() {
                                    tokens.row_pressed
                                } else if resp.hovered() {
                                    tokens.control_fill
                                } else {
                                    Color32::TRANSPARENT
                                };
                                if fill != Color32::TRANSPARENT {
                                    ui.painter().rect_filled(
                                        pill_rect,
                                        CornerRadius::same(6),
                                        fill,
                                    );
                                }
                                if active {
                                    ui.painter().rect_stroke(
                                        pill_rect,
                                        CornerRadius::same(6),
                                        Stroke::new(1.0, tokens.selected_row_border),
                                        StrokeKind::Inside,
                                    );
                                }
                                // Strictly Left-to-Right `[● label]` so it never reverses inside parent RTL!
                                ui.painter().circle_filled(
                                    Pos2::new(pill_rect.left() + 10.0, pill_rect.center().y),
                                    2.6,
                                    dot_color,
                                );
                                let text_clip = Rect::from_min_max(
                                    Pos2::new(pill_rect.left() + 17.0, pill_rect.top()),
                                    Pos2::new(pill_rect.right() - 6.0, pill_rect.bottom()),
                                );
                                let disp_spec = crate::components::widgets::truncate_text_to_width(
                                    ui,
                                    &label,
                                    FontId::proportional(FONT_XS),
                                    text_clip.width().max(12.0),
                                );
                                ui.painter().with_clip_rect(text_clip).text(
                                    Pos2::new(pill_rect.left() + 17.0, pill_rect.center().y),
                                    Align2::LEFT_CENTER,
                                    &disp_spec,
                                    FontId::proportional(FONT_XS),
                                    if active || resp.hovered() {
                                        tokens.fg_primary
                                    } else {
                                        tokens.fg_secondary
                                    },
                                );
                                if resp.hovered() {
                                    ctx.set_cursor_icon(egui::CursorIcon::PointingHand);
                                    hover_tip = Some((
                                        pill_rect,
                                        state.i18n.tr("tip_specs").to_string(),
                                        Some("Tab"),
                                    ));
                                }
                                if resp.clicked() {
                                    state.show_specs_card = !state.show_specs_card;
                                }
                            }

                            // Fullscreen live Clock & Battery pills cleanly integrated inside Titlebar (zero overlap!)
                            if state.is_fullscreen {
                                if state.ui.cached_clock_hhmm.is_empty()
                                    || state.ui.last_clock_poll.elapsed().as_secs() >= 15
                                {
                                    state.ui.cached_clock_hhmm = state.platform.local_clock_hhmm();
                                    state.ui.cached_battery =
                                        state.platform.read_battery_status();
                                    state.ui.last_clock_poll = std::time::Instant::now();
                                }
                                ctx.request_repaint_after(std::time::Duration::from_secs(15));
                                let bat = &state.ui.cached_battery;
                                if bat.has_battery {
                                    let chg = if bat.is_charging { "⚡" } else { "" };
                                    let bat_col = if bat.is_charging {
                                        tokens.accent_ok
                                    } else if bat.percent <= 20 {
                                        tokens.accent_hdr
                                    } else {
                                        tokens.fg_secondary
                                    };
                                    Frame::new()
                                        .fill(tokens.l_osd_badge)
                                        .stroke(Stroke::new(1.0, tokens.border_subtle))
                                        .corner_radius(CornerRadius::same(RADIUS_PILL))
                                        .inner_margin(Margin::symmetric(8, 3))
                                        .show(ui, |ui| {
                                            ui.add(
                                                egui::Label::new(
                                                    RichText::new(format!("{chg}{}%", bat.percent))
                                                        .font(FontId::monospace(FONT_XS))
                                                        .color(bat_col),
                                                )
                                                .wrap_mode(egui::TextWrapMode::Extend),
                                            );
                                        });
                                }
                                Frame::new()
                                    .fill(tokens.l_osd_badge)
                                    .stroke(Stroke::new(1.0, tokens.border_subtle))
                                    .corner_radius(CornerRadius::same(RADIUS_PILL))
                                    .inner_margin(Margin::symmetric(8, 3))
                                    .show(ui, |ui| {
                                        ui.add(
                                            egui::Label::new(
                                                RichText::new(&state.ui.cached_clock_hhmm)
                                                    .font(FontId::monospace(FONT_XS))
                                                    .color(tokens.fg_secondary),
                                            )
                                            .wrap_mode(egui::TextWrapMode::Extend),
                                        );
                                    });
                            }
                        });
                    });
                });
        });

    if let Some((anchor, label, shortcut)) = hover_tip {
        show_tooltip_pill(ctx, anchor, &label, shortcut, &tokens);
    }
}
