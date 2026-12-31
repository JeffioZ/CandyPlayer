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

    // 1. Right floating Playlist Drawer (`340px`, `right: 16, top: 48, bottom: 90, r: 16`)
    if state.show_playlist && !state.mini_mode {
        playlist_drawer::render_playlist_drawer(state, ctx, stage_rect, &tokens);
    }

    // 2. Bottom Control Bar Popovers (`compute_control_popover_left` + `Align2::LEFT_BOTTOM`)
    if let Some(pop) = state.active_popover
        && pop != ActivePopover::OpenSplitMenu
        && !state.mini_mode
    {
        popovers::render_control_popover(state, ctx, stage_rect, pop, &tokens);
    }

    // 3. Top-Left Specs & Diagnostics Card (`left: 18, top: 56, w: 400`)
    if state.show_specs_card && !state.mini_mode {
        popovers::render_specs_card(state, ctx, stage_rect, &tokens);
    }

    // 4. Right-Click Context Menu (Canvas / Playlist Row / Timeline)
    if let Some(cm) = state.ui.context_menu.clone() {
        render_context_menu(state, ctx, stage_rect, cm, &tokens);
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

    // 8. L4 Scrim + L3 Centered Modals
    if state.show_settings {
        settings_modal::render_settings_modal(state, ctx, stage_rect, &tokens);
    }
    if state.pending_folder_import.is_some() {
        modals::render_folder_import_modal(state, ctx, stage_rect, &tokens);
    }
    if state.show_open_url {
        modals::render_open_url_modal(state, ctx, stage_rect, &tokens);
    }
    if state.show_goto_time {
        modals::render_goto_time_modal(state, ctx, stage_rect, &tokens);
    }
    if state.ui.show_quick_search {
        modals::render_quick_search_modal(state, ctx, stage_rect, &tokens);
    }
    if state.ui.show_contact_sheet {
        modals::render_contact_sheet_modal(state, ctx, stage_rect, &tokens);
    }
    if state.ui.show_gif_snap {
        modals::render_gif_snap_modal(state, ctx, stage_rect, &tokens);
    }
    if state.ui.error_card.is_some() {
        render_error_recovery_card(state, ctx, stage_rect, &tokens);
    }

    // 9. Hold-Speed Top-Center Pill (`2.0x 长按加速中`)
    if let Some(rate) = state.ui.hold_speed_active {
        render_hold_speed_pill(state, ctx, stage_rect, rate, &tokens);
    }

    // 10. Top-Left Status Toast HUD (`left: 20, top: 48/18, h: 30, r: 9`, semantic icon + meter)
    if let Some((msg, _)) = &state.toast_message.clone() {
        render_status_toast_hud(state, ctx, stage_rect, msg, &tokens);
    }

    // 11. Bottom-Left Playlist Undo Toast (`Ctrl+Z`, 4.5s)
    if let Some((_, _, ts)) = &state.ui.undo_deleted_playlist {
        if ts.elapsed().as_secs_f32() < 4.5 {
            render_undo_toast(state, ctx, stage_rect, &tokens);
            ctx.request_repaint_after(std::time::Duration::from_millis(120));
        } else {
            state.ui.undo_deleted_playlist = None;
        }
    }
}

/// Exact GPUI Top-Left Status Toast HUD (`left: 20, top: 48, h: 30, max_w: 360, px: 12, r: 9`).
fn render_status_toast_hud(
    state: &mut PlayerState,
    ctx: &egui::Context,
    stage_rect: Rect,
    msg: &str,
    tokens: &ThemeTokens,
) {
    let top_y = stage_rect.top() + 48.0;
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

    Area::new(Id::unique("candy_status_toast_hud"))
        .fixed_pos(pos)
        .pivot(pivot)
        .order(Order::Tooltip)
        .interactable(false)
        .show(ctx, |ui| {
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
                        let (ir, _) = ui.allocate_exact_size(Vec2::splat(16.0), Sense::hover());
                        paint_icon_in_rect(ui, &mut state.icons, icon_kind, ir, 14.0, icon_color);
                        ui.label(
                            egui::RichText::new(msg)
                                .size(13.0)
                                .strong()
                                .color(tokens.fg_primary),
                        );
                        if let Some(frac) = meter {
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
    // Only show briefly when media carries HDR / Hi-Res / Dolby / DTS badge or during active HDR passthrough.
    let badge_upper = state.track_spec_badge.to_ascii_uppercase();
    let is_hires = badge_upper.contains("HI-RES")
        || badge_upper.contains("FLAC")
        || badge_upper.contains("DSD")
        || badge_upper.contains("24-BIT");
    let is_hdr = badge_upper.contains("HDR") || badge_upper.contains("DV");
    let is_dolby = badge_upper.contains("DOLBY") || badge_upper.contains("ATMOS");
    let is_dts = badge_upper.contains("DTS");

    let (kind, title, sub) = if is_dolby {
        (IconKind::DolbyDoubleD, "Dolby Vision / Atmos", "硬件直通")
    } else if is_hdr {
        (IconKind::Hdr10Badge, "HDR10", "10-bit 广色域")
    } else if is_dts {
        (IconKind::DtsBadge, "DTS-HD MA", "多声道源码")
    } else if is_hires && state.stage_mode == StageMode::Audio && state.hud_last_activity.elapsed().as_secs_f32() < 3.5 {
        (IconKind::HiResWave, "Hi-Res Audio", "无损母带解析")
    } else {
        return;
    };

    if state.show_playlist {
        return;
    }

    Area::new(Id::unique("candy_format_cert_osd"))
        .fixed_pos(Pos2::new(stage_rect.right() - 22.0, stage_rect.top() + 54.0))
        .pivot(Align2::RIGHT_TOP)
        .order(Order::Foreground)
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
                        let (ir, _) = ui.allocate_exact_size(Vec2::splat(24.0), Sense::hover());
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
        .order(Order::Foreground)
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
    tokens: &ThemeTokens,
) {
    let mut do_undo = false;
    Area::new(Id::unique("candy_playlist_undo_toast"))
        .fixed_pos(Pos2::new(stage_rect.left() + 20.0, stage_rect.bottom() - 96.0))
        .pivot(Align2::LEFT_BOTTOM)
        .order(Order::Foreground)
        .interactable(true)
        .show(ctx, |ui| {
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

    let mut close_menu = false;
    let resp = Area::new(Id::unique("candy_context_menu"))
        .fixed_pos(pos)
        .order(Order::Tooltip)
        .interactable(true)
        .show(ctx, |ui| {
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

    if close_menu
        || (ctx.input(|i| i.pointer.any_pressed()) && !resp.response.hovered())
        || ctx.input(|i| i.key_pressed(egui::Key::Escape))
    {
        state.ui.context_menu = None;
    }
}
