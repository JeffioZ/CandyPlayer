//! 1:1 GPUI Overlays Orchestrator:
//! - Floating Bottom Control Popovers (`Speed 312`, `Video 376`, `Audio 376`, `Subtitle 376`, `Lyrics 312`, `Tools 312`)
//! - Top-Left Media Specs Card (`400px`, `[概览 | 详情]`)
//! - Right Floating Playlist Drawer (`340px`, `right: 16, top: 48, bottom: 90, r: 16`)
//! - L4 Scrim + L3 Modals (`OpenUrl 520×236`, `GotoTime 420×244`, `FolderImport 496×284`, `QuickSearch 540×344`, `ContactSheet 620×524`, `GifSnap 460×398`, `Settings 780×540`)
//! - Top-Left Status HUD (`h: 30, r: 9`, semantic icon + meter), Hold-Speed Pill, Top-Right Format Certification OSD (`48px`), Split Drag-Drop Zones, Right-Click Context Menus, Bottom-Left Undo Toast (`Ctrl+Z`), Error Recovery Card, and Fullscreen Clock/Battery status pill.

pub mod modals;
pub mod playlist_drawer;
pub mod popovers;
pub mod settings_modal;

use crate::components::icons::{IconKind, paint_icon_in_rect};
use crate::components::widgets::{
    ButtonTone, kbd_badge_inline, menu_item_row, menu_separator, modal_footer_bar, modal_header_bar,
    primary_button, secondary_button, show_modal_dialog,
};
use crate::state::{ActivePopover, ContextMenuKind, PlayerState, StageMode, ToastKind};
use crate::theme::tokens::{
    FONT_LG, FONT_SM, FONT_XS, RADIUS_PILL, ThemeTokens, format_timecode,
};
use egui::{
    Align, Align2, Area, Color32, CornerRadius, FontId, Frame, Id, Layout, Margin, Order, Pos2,
    Rect, Sense, Shadow, Stroke, StrokeKind, Vec2,
};

pub fn render_overlays(state: &mut PlayerState, ctx: &egui::Context, stage_rect: Rect) {
    let tokens = state.tokens();

    // 1. Right floating Playlist Drawer (`340px`, `210ms` slide-in / `145ms` slide-out)
    let drawer_t = crate::components::motion::animate_presence(
        ctx,
        "candy_playlist_drawer_presence",
        state.show_playlist && !state.mini_mode,
        210.0,
        145.0,
    );
    if drawer_t > 0.005 {
        playlist_drawer::render_playlist_drawer(state, ctx, stage_rect, &tokens, drawer_t);
    }

    // 2. Bottom Control Bar Popovers — exact GPUI Iron Law #7:
    //    first open rises 8px (175ms), sibling switch glides horizontally (170ms) with zero bounce,
    //    close fades out cleanly (125ms).
    let active_bottom_pop = state
        .active_popover
        .filter(|p| *p != ActivePopover::OpenSplitMenu && !state.mini_mode);
    let pop_is_open = active_bottom_pop.is_some();
    let pop_t = crate::components::motion::animate_presence(
        ctx,
        "candy_bottom_popover_presence",
        pop_is_open,
        175.0,
        125.0,
    );
    let last_pop_id = Id::unique("candy_last_bottom_popover_kind");
    let prev_pop: Option<ActivePopover> = ctx
        .data(|d| d.get_temp::<Option<ActivePopover>>(last_pop_id))
        .flatten();
    let fresh_open = prev_pop.is_none() && active_bottom_pop.is_some();
    let switched = matches!((prev_pop, active_bottom_pop), (Some(prev), Some(curr)) if prev != curr);
    let display_pop = active_bottom_pop.or(prev_pop);
    if let Some(curr) = active_bottom_pop {
        ctx.data_mut(|d| d.insert_temp(last_pop_id, Some(curr)));
    } else if pop_t <= 0.005 {
        ctx.data_mut(|d| d.insert_temp(last_pop_id, None::<ActivePopover>));
        crate::components::motion::reset_enter(ctx, "candy_popover_sibling_fade");
    }
    if pop_t > 0.005
        && let Some(pop) = display_pop
    {
        popovers::render_control_popover(
            state,
            ctx,
            stage_rect,
            pop,
            &tokens,
            popovers::PopoverMotion {
                t: pop_t,
                fresh_open,
                switched,
                is_open: pop_is_open,
            },
        );
    }

    // 3. Top-Left Specs & Diagnostics Card (`left: 18, top: 56, w: 400`, `180ms` drop-in / `130ms` out)
    let specs_t = crate::components::motion::animate_presence(
        ctx,
        "candy_specs_card_presence",
        state.show_specs_card && !state.mini_mode,
        180.0,
        130.0,
    );
    if specs_t > 0.005 {
        popovers::render_specs_card(state, ctx, stage_rect, &tokens, specs_t);
    }

    // 4. Right-Click Context Menu (Canvas / Playlist Row / Timeline)
    if let Some(cm) = state.ui.context_menu.clone() {
        render_context_menu(state, ctx, stage_rect, cm, &tokens);
    } else {
        crate::components::motion::reset_enter(ctx, "candy_context_menu_enter");
    }

    // 5. Fullscreen Status Pill (Live Clock & Battery when fullscreen)
    if state.is_fullscreen && !state.mini_mode {
        render_fullscreen_status_pill(state, ctx, stage_rect, &tokens);
    }

    // 6. Top-Right Format Certification OSD (`48px`, Dolby / HDR10 / DTS / Hi-Res)
    if !state.mini_mode && state.stage_mode != StageMode::Empty {
        render_format_certification_osd(state, ctx, stage_rect, &tokens);
    }

    // 7. Split Drag-and-Drop Overlay (`70% 立即播放` / `30% 加入播放列表`)
    let hovering_files = ctx.input(|i| !i.raw.hovered_files.is_empty());
    if hovering_files && !state.mini_mode {
        render_split_drop_zones(state, ctx, stage_rect, &tokens);
    }

    // 8. L4 Scrim + L3 Centered Modals (reset enter animation cleanly on close)
    if state.show_settings {
        settings_modal::render_settings_modal(state, ctx, stage_rect, &tokens);
    } else {
        crate::components::motion::reset_enter(ctx, "candy_settings_modal_enter");
    }
    if state.pending_folder_import.is_some() {
        modals::render_folder_import_modal(state, ctx, stage_rect, &tokens);
    } else {
        crate::components::motion::reset_enter(ctx, "candy_folder_import_enter");
    }
    if state.show_open_url {
        modals::render_open_url_modal(state, ctx, stage_rect, &tokens);
    } else {
        crate::components::motion::reset_enter(ctx, "candy_open_url_enter");
    }
    if state.show_goto_time {
        modals::render_goto_time_modal(state, ctx, stage_rect, &tokens);
    } else {
        crate::components::motion::reset_enter(ctx, "candy_goto_time_enter");
    }
    if state.ui.show_quick_search {
        modals::render_quick_search_modal(state, ctx, stage_rect, &tokens);
    } else {
        crate::components::motion::reset_enter(ctx, "candy_qs_enter");
    }
    if state.ui.show_contact_sheet {
        modals::render_contact_sheet_modal(state, ctx, stage_rect, &tokens);
    } else {
        crate::components::motion::reset_enter(ctx, "candy_contact_sheet_enter");
    }
    if state.ui.show_gif_snap {
        modals::render_gif_snap_modal(state, ctx, stage_rect, &tokens);
    } else {
        crate::components::motion::reset_enter(ctx, "candy_gif_snap_enter");
    }
    if state.ui.error_card.is_some() {
        render_error_recovery_card(state, ctx, stage_rect, &tokens);
    } else {
        crate::components::motion::reset_enter(ctx, "candy_error_recovery_enter");
    }

    // 9. Hold-Speed Top-Center Pill (`2.0x 长按加速中`)
    if let Some(rate) = state.ui.hold_speed_active {
        render_hold_speed_pill(state, ctx, stage_rect, rate, &tokens);
    }

    // 10. Top-Left Status Toast HUD (`left: 20, top: 48/18, h: 30, r: 9`, semantic icon + meter)
    if let Some((msg, ts)) = state.toast_message.clone() {
        render_status_toast_hud(state, ctx, stage_rect, &msg, ts, &tokens);
    }

    // 11. Bottom-Left Playlist Undo Toast (`Ctrl+Z`, 4.5s with smooth entrance & fade-out)
    if let Some((_, _, _, ts)) = state.ui.undo_deleted_playlist {
        let elapsed = ts.elapsed().as_secs_f32();
        if elapsed < 4.5 {
            render_undo_toast(state, ctx, stage_rect, elapsed, &tokens);
            let next_ms = if elapsed < 0.2 || elapsed > 4.2 { 16 } else { 150 };
            ctx.request_repaint_after(std::time::Duration::from_millis(next_ms));
        } else {
            state.ui.undo_deleted_playlist = None;
        }
    }
}

/// Exact GPUI Top-Left Status Toast HUD (`left: 20, top: 48, h: 30, max_w: 360, px: 12, r: 9`)
/// with restrained `140ms` entrance and `240ms` fade-out before expiry.
fn render_status_toast_hud(
    state: &mut PlayerState,
    ctx: &egui::Context,
    stage_rect: Rect,
    msg: &str,
    updated_at: std::time::Instant,
    tokens: &ThemeTokens,
) {
    use candy_core::state::OsdStyle;
    let osd_style = state.settings.playback.osd_style;
    if osd_style == OsdStyle::Off {
        return;
    }

    let entered_at = state.ui.toast_entered_at.unwrap_or(updated_at);
    let in_elapsed = entered_at.elapsed().as_secs_f32();
    let out_elapsed = updated_at.elapsed().as_secs_f32();
    let in_dur = crate::components::motion::motion_secs(140.0);
    let out_dur = crate::components::motion::motion_secs(240.0);
    let total = 2.6f32;
    let t_in = crate::components::motion::ease_out_quint((in_elapsed / in_dur).clamp(0.0, 1.0));
    let t_out = if out_elapsed > total - out_dur {
        1.0 - crate::components::motion::ease_out_quint(
            ((out_elapsed - (total - out_dur)) / out_dur).clamp(0.0, 1.0),
        )
    } else {
        1.0
    };
    let alpha = (t_in * t_out).clamp(0.0, 1.0);
    if in_elapsed < in_dur || out_elapsed >= total - out_dur - 0.02 {
        ctx.request_repaint_after(std::time::Duration::from_millis(16));
    } else {
        let wait_ms = ((total - out_dur - out_elapsed).max(0.05) * 1000.0) as u64;
        ctx.request_repaint_after(std::time::Duration::from_millis(wait_ms.min(250)));
    }
    let drop_y = -crate::components::motion::travel_px(5.0) * (1.0 - t_in);

    let top_y = stage_rect.top() + 48.0 + drop_y;
    let (pos, pivot) = if state.show_specs_card {
        (Pos2::new(stage_rect.right() - 20.0, top_y), Align2::RIGHT_TOP)
    } else {
        (Pos2::new(stage_rect.left() + 20.0, top_y), Align2::LEFT_TOP)
    };
    let (icon_kind, icon_color) = match state.ui.toast_kind {
        ToastKind::Success => (IconKind::Check, tokens.accent_ok),
        ToastKind::Warning => (IconKind::WarningTriangle, tokens.accent_hdr),
        ToastKind::Volume => (
            if state.muted || state.volume == 0 {
                IconKind::VolumeMute
            } else {
                IconKind::VolumeOn
            },
            tokens.accent_primary,
        ),
        ToastKind::Info => (IconKind::Play, tokens.accent_primary),
    };
    let meter = state.ui.toast_meter;
    let minimal = osd_style == OsdStyle::MinimalText;

    Area::new(Id::unique("candy_status_toast_hud"))
        .fixed_pos(pos)
        .pivot(pivot)
        .order(Order::Tooltip)
        .fade_in(false)
        .interactable(false)
        .show(ctx, |ui| {
            ui.multiply_opacity(alpha);
            Frame::new()
                .fill(tokens.l_osd_badge)
                .stroke(Stroke::new(1.0, tokens.border_subtle))
                .corner_radius(CornerRadius::same(9))
                .inner_margin(Margin::symmetric(12, 5))
                .shadow(Shadow {
                    offset: [0, 6],
                    blur: 18,
                    spread: 0,
                    color: Color32::from_black_alpha(120),
                })
                .show(ui, |ui| {
                    ui.set_max_width(360.0);
                    ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                        ui.spacing_mut().item_spacing.x = 8.0;
                        if !minimal {
                            let (ir, _) = ui.allocate_exact_size(Vec2::splat(16.0), Sense::hover());
                            paint_icon_in_rect(ui, &mut state.icons, icon_kind, ir, 14.0, icon_color);
                        }
                        ui.label(
                            egui::RichText::new(msg)
                                .size(13.0)
                                .strong()
                                .color(tokens.fg_primary),
                        );
                        if !minimal
                            && let Some(frac) = meter
                        {
                            let (mr, _) = ui.allocate_exact_size(Vec2::new(54.0, 4.0), Sense::hover());
                            ui.painter().rect_filled(
                                mr,
                                CornerRadius::same(RADIUS_PILL),
                                tokens.slider_track,
                            );
                            let fill = Rect::from_min_size(
                                mr.min,
                                Vec2::new(mr.width() * frac.clamp(0.0, 1.0), mr.height()),
                            );
                            ui.painter().rect_filled(
                                fill,
                                CornerRadius::same(RADIUS_PILL),
                                tokens.accent_primary,
                            );
                        }
                    });
                });
        });
}

/// Exact GPUI Top-Center Hold-Speed Pill (`h: 30, px: 14, r: 999, l2_popover, border_glass`).
fn render_hold_speed_pill(
    state: &mut PlayerState,
    ctx: &egui::Context,
    stage_rect: Rect,
    rate: f64,
    tokens: &ThemeTokens,
) {
    Area::new(Id::unique("candy_hold_speed_pill"))
        .fixed_pos(Pos2::new(stage_rect.center().x, stage_rect.top() + 54.0))
        .pivot(Align2::CENTER_TOP)
        .order(Order::Tooltip)
        .fade_in(false)
        .interactable(false)
        .show(ctx, |ui| {
            Frame::new()
                .fill(tokens.l2_popover)
                .stroke(Stroke::new(1.0, tokens.border_glass))
                .corner_radius(CornerRadius::same(RADIUS_PILL))
                .inner_margin(Margin::symmetric(14, 5))
                .show(ui, |ui| {
                    ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                        ui.spacing_mut().item_spacing.x = 6.0;
                        let (ir, _) = ui.allocate_exact_size(Vec2::splat(15.0), Sense::hover());
                        paint_icon_in_rect(
                            ui,
                            &mut state.icons,
                            IconKind::FastForward,
                            ir,
                            13.0,
                            tokens.accent_hdr,
                        );
                        ui.label(
                            egui::RichText::new(format!("{rate:.1}x 长按加速中"))
                                .size(FONT_SM)
                                .strong()
                                .color(tokens.fg_primary),
                        );
                    });
                });
        });
}

/// Exact GPUI Top-Right Format Certification OSD (`h: 48, px: 14, r: 12, l_osd_badge, border_osd`).
fn render_format_certification_osd(
    state: &mut PlayerState,
    ctx: &egui::Context,
    stage_rect: Rect,
    tokens: &ThemeTokens,
) {
    if state.settings.playback.osd_style == candy_core::state::OsdStyle::Off {
        return;
    }
    // Only show briefly when media carries HDR / Hi-Res / Dolby / DTS badge or during active HDR passthrough.
    let badge_upper = state.track_spec_badge.to_ascii_uppercase();
    let is_hires = badge_upper.contains("HI-RES")
        || badge_upper.contains("FLAC")
        || badge_upper.contains("DSD")
        || badge_upper.contains("24-BIT");
    let is_hdr = badge_upper.contains("HDR") || badge_upper.contains("DV");
    let is_dolby = badge_upper.contains("DOLBY") || badge_upper.contains("ATMOS");
    let is_dts = badge_upper.contains("DTS");
    let idle_sec = state.hud_last_activity.elapsed().as_secs_f32();

    let (kind, title, sub) = if is_dolby {
        (IconKind::DolbyDoubleD, "Dolby Vision / Atmos", "硬件直通")
    } else if is_hdr {
        (IconKind::Hdr10Badge, "HDR10", "10-bit 广色域")
    } else if is_dts {
        (IconKind::DtsBadge, "DTS-HD MA", "多声道源码")
    } else if is_hires && state.stage_mode == StageMode::Audio && idle_sec < 3.5 {
        let rem = (3.5 - idle_sec).max(0.05);
        ctx.request_repaint_after(std::time::Duration::from_secs_f32(rem));
        (IconKind::HiResWave, "Hi-Res Audio", "无损母带解析")
    } else {
        return;
    };

    if state.show_playlist {
        return;
    }

    let icon_w = (22.0 * kind.aspect_ratio()).ceil().max(24.0);
    Area::new(Id::unique("candy_format_cert_osd"))
        .fixed_pos(Pos2::new(stage_rect.right() - 22.0, stage_rect.top() + 54.0))
        .pivot(Align2::RIGHT_TOP)
        .order(Order::Middle)
        .fade_in(false)
        .interactable(false)
        .show(ctx, |ui| {
            Frame::new()
                .fill(tokens.l_osd_badge)
                .stroke(Stroke::new(1.0, tokens.border_osd))
                .corner_radius(CornerRadius::same(12))
                .inner_margin(Margin::symmetric(14, 7))
                .show(ui, |ui| {
                    ui.set_min_height(34.0);
                    ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                        ui.spacing_mut().item_spacing.x = 10.0;
                        let (ir, _) = ui.allocate_exact_size(Vec2::new(icon_w, 24.0), Sense::hover());
                        paint_icon_in_rect(ui, &mut state.icons, kind, ir, 22.0, tokens.accent_hdr);
                        ui.vertical(|ui| {
                            ui.spacing_mut().item_spacing.y = 1.0;
                            ui.label(
                                egui::RichText::new(title)
                                    .size(13.0)
                                    .strong()
                                    .color(tokens.fg_primary),
                            );
                            ui.label(
                                egui::RichText::new(sub)
                                    .size(FONT_XS)
                                    .color(tokens.accent_hdr),
                            );
                        });
                    });
                });
        });
}

/// Fullscreen top-right live Clock & Battery pill using Win7-safe `PlatformServices`.
fn render_fullscreen_status_pill(
    state: &mut PlayerState,
    ctx: &egui::Context,
    stage_rect: Rect,
    tokens: &ThemeTokens,
) {
    if state.ui.cached_clock_hhmm.is_empty() || state.ui.last_clock_poll.elapsed().as_secs() >= 15 {
        state.ui.cached_clock_hhmm = state.platform.local_clock_hhmm();
        state.ui.last_clock_poll = std::time::Instant::now();
    }
    ctx.request_repaint_after(std::time::Duration::from_secs(15));
    let bat = state.platform.read_battery_status();
    let label = if bat.has_battery {
        let chg = if bat.is_charging { "⚡" } else { "" };
        format!("{} · {}{}%", state.ui.cached_clock_hhmm, chg, bat.percent)
    } else {
        state.ui.cached_clock_hhmm.clone()
    };

    Area::new(Id::unique("candy_fullscreen_clock_pill"))
        .fixed_pos(Pos2::new(stage_rect.right() - 20.0, stage_rect.top() + 14.0))
        .pivot(Align2::RIGHT_TOP)
        .order(Order::Middle)
        .fade_in(false)
        .interactable(false)
        .show(ctx, |ui| {
            Frame::new()
                .fill(tokens.l_osd_badge)
                .stroke(Stroke::new(1.0, tokens.border_subtle))
                .corner_radius(CornerRadius::same(RADIUS_PILL))
                .inner_margin(Margin::symmetric(10, 4))
                .show(ui, |ui| {
                    ui.label(
                        egui::RichText::new(label)
                            .size(FONT_XS)
                            .monospace()
                            .color(tokens.fg_secondary),
                    );
                });
        });
}

/// Exact GPUI Split Drag-and-Drop Overlay (`inset: 16, gap: 12`: Left `70%` 立即播放 / Right `30%` 加入列表).
fn render_split_drop_zones(
    state: &mut PlayerState,
    ctx: &egui::Context,
    stage_rect: Rect,
    tokens: &ThemeTokens,
) {
    let inner = stage_rect.shrink(16.0);
    let split_x = inner.left() + (inner.width() * 0.70).min(inner.width() - 176.0).max(160.0);
    let left_rect = Rect::from_min_max(inner.min, Pos2::new(split_x - 6.0, inner.max.y));
    let right_rect = Rect::from_min_max(Pos2::new(split_x + 6.0, inner.min.y), inner.max);
    let pointer = ctx.input(|i| i.pointer.hover_pos());
    let right_hot = pointer.is_some_and(|p| p.x >= split_x);

    Area::new(Id::unique("candy_split_drop_zones"))
        .fixed_pos(stage_rect.min)
        .order(Order::Tooltip)
        .fade_in(false)
        .interactable(false)
        .show(ctx, |ui| {
            let mut paint_zone = |ui: &mut egui::Ui, r: Rect, active: bool, kind: IconKind, txt: &str| {
                ui.painter().rect_filled(
                    r,
                    CornerRadius::same(14),
                    if active {
                        tokens.selected_row_bg
                    } else {
                        tokens.l4_scrim
                    },
                );
                ui.painter().rect_stroke(
                    r,
                    CornerRadius::same(14),
                    Stroke::new(
                        if active { 2.0 } else { 1.0 },
                        if active {
                            tokens.accent_primary
                        } else {
                            tokens.border_glass
                        },
                    ),
                    StrokeKind::Inside,
                );
                let ir = Rect::from_center_size(
                    Pos2::new(r.center().x, r.center().y - 16.0),
                    Vec2::splat(24.0),
                );
                paint_icon_in_rect(
                    ui,
                    &mut state.icons,
                    kind,
                    ir,
                    18.0,
                    if active {
                        tokens.accent_primary_hover
                    } else {
                        tokens.fg_secondary
                    },
                );
                ui.painter().text(
                    Pos2::new(r.center().x, r.center().y + 12.0),
                    Align2::CENTER_CENTER,
                    txt,
                    FontId::proportional(FONT_LG),
                    if active {
                        tokens.fg_primary
                    } else {
                        tokens.fg_secondary
                    },
                );
            };
            paint_zone(ui, left_rect, !right_hot, IconKind::Play, "松开立即播放");
            paint_zone(ui, right_rect, right_hot, IconKind::Plus, "加入播放列表");
        });
}

/// Exact GPUI Bottom-Left Undo Toast (`left: 20, bottom: 96, h: 40, r: 11, l2_popover, border_glass` + `Ctrl+Z` `kbd_badge`).
fn render_undo_toast(
    state: &mut PlayerState,
    ctx: &egui::Context,
    stage_rect: Rect,
    elapsed: f32,
    tokens: &ThemeTokens,
) {
    let in_dur = crate::components::motion::motion_secs(160.0);
    let out_dur = crate::components::motion::motion_secs(260.0);
    let t_in = crate::components::motion::ease_out_quint((elapsed / in_dur).clamp(0.0, 1.0));
    let t_out = if elapsed > 4.5 - out_dur {
        1.0 - crate::components::motion::ease_out_quint(
            ((elapsed - (4.5 - out_dur)) / out_dur).clamp(0.0, 1.0),
        )
    } else {
        1.0
    };
    let alpha = (t_in * t_out).clamp(0.0, 1.0);
    let rise_y = crate::components::motion::travel_px(8.0) * (1.0 - t_in);
    let mut do_undo = false;
    Area::new(Id::unique("candy_playlist_undo_toast"))
        .fixed_pos(Pos2::new(
            stage_rect.left() + 20.0,
            stage_rect.bottom() - 96.0 + rise_y,
        ))
        .pivot(Align2::LEFT_BOTTOM)
        .order(Order::Middle)
        .fade_in(false)
        .interactable(alpha > 0.35)
        .show(ctx, |ui| {
            ui.multiply_opacity(alpha);
            Frame::new()
                .fill(tokens.l2_popover)
                .stroke(Stroke::new(1.0, tokens.border_glass))
                .corner_radius(CornerRadius::same(11))
                .inner_margin(Margin {
                    left: 14,
                    right: 8,
                    top: 7,
                    bottom: 7,
                })
                .shadow(Shadow {
                    offset: [0, 8],
                    blur: 20,
                    spread: 0,
                    color: Color32::from_black_alpha(130),
                })
                .show(ui, |ui| {
                    ui.set_max_width(420.0);
                    ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                        ui.spacing_mut().item_spacing.x = 10.0;
                        ui.label(
                            egui::RichText::new("已从播放列表移除项目")
                                .size(FONT_SM)
                                .color(tokens.fg_primary),
                        );
                        let btn = Frame::new()
                            .fill(tokens.control_fill)
                            .stroke(Stroke::new(1.0, tokens.border_control))
                            .corner_radius(CornerRadius::same(7))
                            .inner_margin(Margin::symmetric(8, 3))
                            .show(ui, |ui| {
                                ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                                    ui.spacing_mut().item_spacing.x = 6.0;
                                    ui.label(
                                        egui::RichText::new("撤销")
                                            .size(FONT_SM)
                                            .color(tokens.accent_primary_hover),
                                    );
                                    kbd_badge_inline(ui, "Ctrl+Z", tokens);
                                });
                            })
                            .response
                            .interact(Sense::click());
                        if btn.hovered() {
                            ctx.set_cursor_icon(egui::CursorIcon::PointingHand);
                        }
                        if btn.clicked() {
                            do_undo = true;
                        }
                    });
                });
        });

    if do_undo {
        state.undo_playlist_delete(ctx);
    }
}

/// Exact GPUI Error Recovery Card (`l4_scrim` + centered `w: 420, r: 16, l3_modal, border_modal`).
fn render_error_recovery_card(
    state: &mut PlayerState,
    ctx: &egui::Context,
    stage_rect: Rect,
    tokens: &ThemeTokens,
) {
    let Some((title, detail, path_opt)) = state.ui.error_card.clone() else {
        return;
    };
    let mut action: Option<u8> = None;
    let (scrim_clicked, _) = show_modal_dialog(
        ctx,
        "candy_error_recovery",
        stage_rect,
        420.0,
        248.0,
        tokens,
        |ui| {
            if modal_header_bar(ui, &mut state.icons, &title, tokens) {
                action = Some(0);
            }
            Frame::new()
                .inner_margin(Margin::symmetric(20, 14))
                .show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    if let Some(p) = &path_opt {
                        Frame::new()
                            .fill(tokens.pill_track)
                            .stroke(Stroke::new(1.0, tokens.border_subtle))
                            .corner_radius(CornerRadius::same(8))
                            .inner_margin(Margin::symmetric(10, 8))
                            .show(ui, |ui| {
                                ui.set_width(ui.available_width());
                                ui.label(
                                    egui::RichText::new(p)
                                        .size(FONT_XS)
                                        .monospace()
                                        .color(tokens.fg_secondary),
                                );
                            });
                        ui.add_space(10.0);
                    }
                    ui.label(
                        egui::RichText::new(&detail)
                            .size(FONT_SM)
                            .color(tokens.fg_secondary),
                    );
                });
            modal_footer_bar(ui, tokens, |ui| {
                if secondary_button(ui, "移除记录", ButtonTone::Danger, false, tokens).clicked() {
                    action = Some(1);
                }
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    ui.spacing_mut().item_spacing.x = 8.0;
                    if primary_button(ui, "重新定位", false, tokens).clicked() {
                        action = Some(3);
                    }
                    if secondary_button(ui, "跳下一项", ButtonTone::Normal, false, tokens).clicked()
                    {
                        action = Some(2);
                    }
                });
            });
        },
    );

    if scrim_clicked || action == Some(0) {
        state.ui.error_card = None;
    } else if action == Some(1) {
        if let Some(cur) = state.current_index {
            state.remove_playlist_index(cur);
        }
        state.ui.error_card = None;
    } else if action == Some(2) {
        state.ui.error_card = None;
        state.step_playlist(ctx, 1);
    } else if action == Some(3) {
        state.ui.error_card = None;
        state.open_files_dialog(ctx);
    }
}

/// Exact GPUI Right-Click Context Menus (`p: 6, r: 12, l3_modal, border_modal`, `h: 30` rows + optical `kbd_badge`).
fn render_context_menu(
    state: &mut PlayerState,
    ctx: &egui::Context,
    stage_rect: Rect,
    menu: ContextMenuKind,
    tokens: &ThemeTokens,
) {
    let (raw_pos, width, est_h) = match &menu {
        ContextMenuKind::Canvas { pos } => (*pos, 260.0, 440.0),
        ContextMenuKind::PlaylistRow { pos, .. } => (*pos, 216.0, 176.0),
        ContextMenuKind::Timeline { pos, .. } => (*pos, 224.0, 200.0),
    };
    let pos = Pos2::new(
        raw_pos
            .x
            .clamp(stage_rect.left() + 8.0, (stage_rect.right() - width - 8.0).max(stage_rect.left() + 8.0)),
        raw_pos
            .y
            .clamp(stage_rect.top() + 8.0, (stage_rect.bottom() - est_h - 8.0).max(stage_rect.top() + 8.0)),
    );

    let t = crate::components::motion::animate_enter(
        ctx,
        "candy_context_menu_enter",
        crate::components::motion::hash_key(&(raw_pos.x.to_bits(), raw_pos.y.to_bits())),
        140.0,
    );
    let drop_y = -crate::components::motion::travel_px(5.0) * (1.0 - t);

    let mut close_menu = false;
    let resp = Area::new(Id::unique("candy_context_menu"))
        .fixed_pos(Pos2::new(pos.x, pos.y + drop_y))
        .order(Order::Tooltip)
        .fade_in(false)
        .interactable(true)
        .show(ctx, |ui| {
            ui.multiply_opacity(t);
            Frame::new()
                .fill(tokens.l3_modal)
                .stroke(Stroke::new(1.0, tokens.border_modal))
                .corner_radius(CornerRadius::same(12))
                .inner_margin(Margin::same(6))
                .shadow(Shadow {
                    offset: [0, 10],
                    blur: 26,
                    spread: 0,
                    color: Color32::from_black_alpha(150),
                })
                .show(ui, |ui| {
                    ui.set_width(width - 12.0);
                    ui.spacing_mut().item_spacing.y = 2.0;
                    match &menu {
                        ContextMenuKind::Canvas { .. } => {
                            let play_lbl = if state.active_paused() { "播放" } else { "暂停" };
                            let play_icon = if state.active_paused() {
                                IconKind::Play
                            } else {
                                IconKind::Pause
                            };
                            if menu_item_row(ui, &mut state.icons, Some(play_icon), play_lbl, Some("Space"), false, tokens).clicked() {
                                state.toggle_play_pause();
                                close_menu = true;
                            }
                            if menu_item_row(ui, &mut state.icons, Some(IconKind::Stop), "停止播放", None, false, tokens).clicked() {
                                state.stop_playback();
                                close_menu = true;
                            }
                            if menu_item_row(ui, &mut state.icons, Some(IconKind::FastForward), "跳转到时间…", Some("Ctrl+G"), false, tokens).clicked() {
                                state.show_goto_time = true;
                                close_menu = true;
                            }
                            menu_separator(ui, tokens);
                            if menu_item_row(ui, &mut state.icons, Some(IconKind::Folder), "打开文件…", Some("Ctrl+O"), false, tokens).clicked() {
                                state.open_files_dialog(ctx);
                                close_menu = true;
                            }
                            if menu_item_row(ui, &mut state.icons, Some(IconKind::Folder), "打开文件夹…", None, false, tokens).clicked() {
                                state.open_folder_dialog(ctx);
                                close_menu = true;
                            }
                            if menu_item_row(ui, &mut state.icons, Some(IconKind::TabLink), "打开网络地址 / NAS…", Some("Ctrl+U"), false, tokens).clicked() {
                                state.show_open_url = true;
                                close_menu = true;
                            }
                            menu_separator(ui, tokens);
                            if menu_item_row(ui, &mut state.icons, Some(IconKind::Sliders), "画面与色彩调节", None, false, tokens).clicked() {
                                state.toggle_popover(ActivePopover::Video);
                                close_menu = true;
                            }
                            if menu_item_row(ui, &mut state.icons, Some(IconKind::Camera), "视频截图", Some("S"), false, tokens).clicked() {
                                state.take_screenshot();
                                close_menu = true;
                            }
                            if menu_item_row(ui, &mut state.icons, Some(IconKind::GridSheet), "生成视频预览墙…", None, false, tokens).clicked() {
                                state.ui.show_contact_sheet = true;
                                close_menu = true;
                            }
                            if menu_item_row(ui, &mut state.icons, Some(IconKind::TabPlayCircle), "截取动态 GIF…", None, false, tokens).clicked() {
                                state.ui.gif_start_sec = state.active_position_sec();
                                state.ui.show_gif_snap = true;
                                close_menu = true;
                            }
                            menu_separator(ui, tokens);
                            if menu_item_row(ui, &mut state.icons, Some(IconKind::MiniPlayer), "迷你音乐模式", Some("Ctrl+M"), false, tokens).clicked() {
                                state.toggle_mini_mode(ctx);
                                close_menu = true;
                            }
                            if menu_item_row(ui, &mut state.icons, Some(IconKind::Search), "全局快速搜索", Some("Ctrl+K"), false, tokens).clicked() {
                                state.ui.show_quick_search = true;
                                close_menu = true;
                            }
                            if menu_item_row(ui, &mut state.icons, Some(IconKind::Playlist), "播放列表", Some("P"), false, tokens).clicked() {
                                state.show_playlist = !state.show_playlist;
                                close_menu = true;
                            }
                            if menu_item_row(ui, &mut state.icons, Some(IconKind::TabMonitorAv), "媒体与引擎规格", Some("Tab"), false, tokens).clicked() {
                                state.show_specs_card = !state.show_specs_card;
                                close_menu = true;
                            }
                            if menu_item_row(ui, &mut state.icons, Some(IconKind::Settings), "偏好设置", None, false, tokens).clicked() {
                                state.show_settings = true;
                                close_menu = true;
                            }
                        }
                        ContextMenuKind::PlaylistRow { index, .. } => {
                            let idx = *index;
                            if menu_item_row(ui, &mut state.icons, Some(IconKind::Play), "立即播放", None, false, tokens).clicked() {
                                state.play_index(ctx, idx);
                                close_menu = true;
                            }
                            if menu_item_row(ui, &mut state.icons, Some(IconKind::Folder), "在资源管理器中显示", None, false, tokens).clicked() {
                                if let Some(crate::state::PlaylistSource::LocalFile(p)) = state.playlist.get(idx).map(|e| &e.source) {
                                    let _ = state.platform.reveal_in_file_manager(p);
                                }
                                close_menu = true;
                            }
                            if menu_item_row(ui, &mut state.icons, Some(IconKind::TabMonitorAv), "查看媒体规格", Some("Tab"), false, tokens).clicked() {
                                state.show_specs_card = true;
                                close_menu = true;
                            }
                            menu_separator(ui, tokens);
                            if menu_item_row(ui, &mut state.icons, Some(IconKind::Trash), "从列表移除", None, true, tokens).clicked() {
                                state.remove_playlist_index(idx);
                                close_menu = true;
                            }
                        }
                        ContextMenuKind::Timeline { sec, .. } => {
                            let t = *sec;
                            ui.label(
                                egui::RichText::new(format!("时间点 {}", format_timecode(t, false)))
                                    .size(FONT_XS)
                                    .monospace()
                                    .color(tokens.fg_muted),
                            );
                            menu_separator(ui, tokens);
                            if menu_item_row(ui, &mut state.icons, Some(IconKind::RepeatOne), "设为 A-B 循环起点 A", None, false, tokens).clicked() {
                                state.ab_loop_a = Some(t);
                                state.show_toast(format!("已设 A 点: {}", format_timecode(t, false)));
                                close_menu = true;
                            }
                            if menu_item_row(ui, &mut state.icons, Some(IconKind::RepeatOne), "设为 A-B 循环终点 B", None, false, tokens).clicked() {
                                state.ab_loop_b = Some(t);
                                state.show_toast(format!("已设 B 点: {}", format_timecode(t, false)));
                                close_menu = true;
                            }
                            if menu_item_row(ui, &mut state.icons, Some(IconKind::FastForward), "跳转到此位置", None, false, tokens).clicked() {
                                state.seek_to(t);
                                close_menu = true;
                            }
                        }
                    }
                });
        });

    let outside_click = ctx.input(|i| i.pointer.any_pressed())
        && ctx
            .input(|i| i.pointer.interact_pos())
            .is_some_and(|p| !resp.response.rect.contains(p));
    if close_menu || outside_click || ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
        state.ui.context_menu = None;
    }
}
