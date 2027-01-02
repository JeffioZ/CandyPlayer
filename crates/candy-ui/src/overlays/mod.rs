//! Overlays Orchestrator:
//! - Floating Bottom Control Popovers (`Speed 312`, `Video 376`, `Audio 376`, `Subtitle 376`, `Lyrics 312`, `Tools 312`)
//! - Top-Left Media Specs Card (`400px`, `[概览 | 详情]`)
//! - Right Floating Playlist Drawer (`340px`, `right: 16, top: 48, bottom: 90, r: 16`)
//! - L4 Scrim + L3 Modals (`OpenUrl 520×236`, `GotoTime 420×244`, `FolderImport 496×284`, `QuickSearch 540×344`, `ContactSheet 620×524`, `GifSnap 460×398`, `Settings 780×540`)
//! - Top-Left Status HUD (`h: 30, r: 9`, semantic icon + 3px meter, true MinimalText mode), Hold-Speed Pill,
//!   15s After-Play Power Countdown Banner, Centered Loading Pill, Top-Right Format Certification OSD (`48px`),
//!   Split Drag-Drop Zones, Scrollable Right-Click Context Menus, Bottom-Left Undo Toast (`Ctrl+Z`), and Error Recovery Card.

pub mod modals;
pub mod playlist_drawer;
pub mod popovers;
pub mod settings_modal;

use crate::components::icons::{IconKind, icon_button, paint_icon_in_rect};
use crate::components::widgets::{
    ButtonTone, measure_kbd_badge_width, menu_item_row, menu_item_row_ex, menu_separator,
    modal_footer_bar, paint_galley_centered_y, primary_button, secondary_button, show_modal_dialog,
    truncate_text_to_width,
};
use crate::state::{
    ActivePopover, ContextMenuKind, PlayerState, PlaylistSource, StageMode, ToastKind,
};
use crate::theme::tokens::{
    FONT_LG, FONT_MD, FONT_SM, FONT_XS, RADIUS_PILL, ThemeTokens, font_semibold, format_timecode,
};
use candy_core::state::{AfterPlayAction, OsdStyle};
use egui::{
    Align, Align2, Area, Color32, CornerRadius, FontId, Frame, Id, Layout, Margin, Order, Pos2,
    Rect, ScrollArea, Sense, Stroke, StrokeKind, Vec2,
};
use std::time::{Duration, Instant};

/// Shared split X coordinate between Left (Play Now ~70%) and Right (Add to Queue ~30%) drop zones.
/// Used by both `render_split_drop_zones` and `app.rs` file drop ingestion so hit-testing matches visuals 1:1.
pub fn drop_split_x(stage_rect: Rect) -> f32 {
    let inner = stage_rect.shrink(16.0);
    inner.left() + (inner.width() * 0.70).min(inner.width() - 176.0).max(160.0)
}

pub fn render_overlays(
    state: &mut PlayerState,
    ctx: &egui::Context,
    stage_rect: Rect,
    hud_t: f32,
) {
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

    // 2. Bottom Control Bar Popovers — single-popover mutual exclusion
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
    let switched =
        matches!((prev_pop, active_bottom_pop), (Some(prev), Some(curr)) if prev != curr);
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

    // 5. Centered Loading Spinner Pill (debounced so fast local opens never flash a spinner!)
    if (state.ui.loading_since.is_some() || state.telemetry.paused_for_cache) && !state.mini_mode {
        render_loading_overlay(state, ctx, stage_rect, &tokens);
    }

    // 6. Top-Right Format Certification OSD (`48px`, Dolby / HDR10 / DTS / Hi-Res)
    if !state.mini_mode && state.stage_mode != StageMode::Empty && state.media_loaded {
        render_format_certification_osd(state, ctx, stage_rect, hud_t, &tokens);
    }

    // 7. Split Drag-and-Drop Overlay (`70% 立即播放` / `30% 加入播放列表`)
    let hovering_files =
        ctx.input(|i| !i.raw.hovered_files.is_empty()) || state.ui.drag_hovered;
    if hovering_files
        && !state.mini_mode
        && (!state.any_modal_open() || state.is_decoder_missing())
    {
        render_split_drop_zones(state, ctx, stage_rect, &tokens);
    }

    // 8. L4 Scrim + L3 Centered Modals (reset enter animation & autofocus flags cleanly on close)
    if state.show_settings {
        settings_modal::render_settings_modal(state, ctx, stage_rect, &tokens);
    } else {
        crate::components::motion::reset_enter(ctx, "candy_settings_modal_enter");
        crate::components::widgets::close_active_dropdown(ctx);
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
        ctx.data_mut(|d| d.insert_temp(Id::unique("candy_open_url_autofocused"), false));
    }
    if state.show_goto_time {
        modals::render_goto_time_modal(state, ctx, stage_rect, &tokens);
    } else {
        crate::components::motion::reset_enter(ctx, "candy_goto_time_enter");
        ctx.data_mut(|d| d.insert_temp(Id::unique("candy_goto_time_autofocused"), false));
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
        if state.mini_mode {
            // Never squeeze a 420px modal into the 364×58px Mini Bar — convert to a crisp warning toast!
            if let Some((title, detail, _)) = state.ui.error_card.take() {
                let msg = if detail.is_empty() {
                    title
                } else {
                    format!("{title} · {detail}")
                };
                state.show_toast_kind(msg, ToastKind::Warning, None);
            }
            crate::components::motion::reset_enter(ctx, "candy_error_recovery_enter");
        } else {
            render_error_recovery_card(state, ctx, stage_rect, &tokens);
        }
    } else {
        crate::components::motion::reset_enter(ctx, "candy_error_recovery_enter");
    }

    // 9. 15-Second After-Play Power Countdown Banner (suppresses Hold-Speed pill while active)
    if state.ui.power_countdown_until.is_some() && !state.mini_mode {
        render_power_countdown_banner(state, ctx, stage_rect, hud_t, &tokens);
    } else if let Some(rate) = state.ui.hold_speed_active {
        // 10. Hold-Speed Top-Center Pill (`2.0x 倍速播放中`)
        render_hold_speed_pill(state, ctx, stage_rect, rate, hud_t, &tokens);
    }

    // 11. Top-Left Status Toast HUD (`left: 20, top: 48/18, h: 30, r: 9`, semantic icon + 3px meter)
    if let Some((msg, ts)) = state.toast_message.clone() {
        render_status_toast_hud(state, ctx, stage_rect, &msg, ts, hud_t, &tokens);
    }

    // 12. Bottom-Left Playlist Undo Toast (`Ctrl+Z` / `Cmd+Z`, 4.5s with smooth entrance & fade-out)
    if let Some((_, _, _, ts)) = state.ui.undo_deleted_playlist {
        let elapsed = ts.elapsed().as_secs_f32();
        if elapsed < 4.5 {
            render_undo_toast(state, ctx, stage_rect, elapsed, &tokens);
            let in_dur = crate::components::motion::motion_secs(160.0);
            let out_dur = crate::components::motion::motion_secs(260.0);
            if elapsed < in_dur || elapsed >= 4.5 - out_dur - 0.02 {
                ctx.request_repaint();
            } else {
                let wait = (4.5 - out_dur - elapsed).max(0.016);
                ctx.request_repaint_after(Duration::from_secs_f32(wait));
            }
        } else {
            state.ui.undo_deleted_playlist = None;
        }
    }
}

/// Centered Loading Pill (`h: 34, px: 14, r: 999, l_osd_badge, border_subtle`, animated arc spinner).
/// Debounced (`350ms` local, `120ms` remote, immediate on network `paused-for-cache`) so instant
/// local opens and track skips never flash a loading pill.
fn render_loading_overlay(
    state: &mut PlayerState,
    ctx: &egui::Context,
    stage_rect: Rect,
    tokens: &ThemeTokens,
) {
    if !state.telemetry.paused_for_cache
        && let Some(since) = state.ui.loading_since
    {
        let is_remote = state.current_index.is_some_and(|i| {
            matches!(
                state.playlist.get(i).map(|e| &e.source),
                Some(PlaylistSource::RemoteUri(_))
            )
        });
        let delay = Duration::from_millis(if is_remote { 120 } else { 350 });
        let elapsed = since.elapsed();
        if elapsed < delay {
            ctx.request_repaint_after(delay.saturating_sub(elapsed).max(Duration::from_millis(16)));
            return;
        }
    }

    let label = state.i18n.tr("loading_default").to_string();
    let t = ctx.input(|i| i.time) as f32;
    ctx.request_repaint();

    Area::new(Id::unique("candy_loading_overlay"))
        .fixed_pos(stage_rect.center())
        .pivot(Align2::CENTER_CENTER)
        .constrain_to(stage_rect.shrink(6.0))
        .order(Order::Middle)
        .fade_in(false)
        .interactable(false)
        .show(ctx, |ui| {
            Frame::new()
                .fill(tokens.l_osd_badge)
                .stroke(Stroke::new(1.0, tokens.border_subtle))
                .corner_radius(CornerRadius::same(RADIUS_PILL))
                .inner_margin(Margin::symmetric(14, 7))
                .shadow(tokens.shadow_toast())
                .show(ui, |ui| {
                    ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                        ui.spacing_mut().item_spacing.x = 8.0;
                        let (sr, _) = ui.allocate_exact_size(Vec2::splat(16.0), Sense::hover());
                        let center = sr.center();
                        let rad = 6.0;
                        ui.painter()
                            .circle_stroke(center, rad, Stroke::new(1.75, tokens.slider_track));
                        let start = t * 5.2;
                        let segs = 12;
                        let arc_len = std::f32::consts::PI * 0.85;
                        let pts: Vec<Pos2> = (0..=segs)
                            .map(|k| {
                                let a = start + arc_len * (k as f32 / segs as f32);
                                Pos2::new(center.x + rad * a.cos(), center.y + rad * a.sin())
                            })
                            .collect();
                        ui.painter().add(egui::Shape::line(
                            pts,
                            Stroke::new(1.9, tokens.accent_primary),
                        ));
                        ui.label(
                            egui::RichText::new(&label)
                                .size(FONT_SM)
                                .color(tokens.fg_primary),
                        );
                    });
                });
        });
}

/// 15-second After-Play Power Countdown Banner (`top-center`, amber accent + `立即执行` / `取消`).
fn render_power_countdown_banner(
    state: &mut PlayerState,
    ctx: &egui::Context,
    stage_rect: Rect,
    hud_t: f32,
    tokens: &ThemeTokens,
) {
    let Some(until) = state.ui.power_countdown_until else {
        return;
    };
    let Some(action) = state.ui.power_countdown_action else {
        state.ui.power_countdown_until = None;
        return;
    };
    let rem_secs = until.saturating_duration_since(Instant::now()).as_secs().max(1);
    ctx.request_repaint_after(Duration::from_millis(250));

    let action_key = match action {
        AfterPlayAction::QuitPlayer => "after_play_quit",
        AfterPlayAction::SystemSleep => "after_play_sleep",
        AfterPlayAction::LockScreen => "after_play_lock",
        AfterPlayAction::Shutdown => "after_play_shutdown",
        AfterPlayAction::None => return,
    };
    let action_txt = state.i18n.tr(action_key).to_string();
    let sec_s = rem_secs.to_string();
    let msg = state
        .i18n
        .tr_fmt("power_countdown_fmt", &[("sec", &sec_s), ("action", &action_txt)]);
    let run_now_lbl = state.i18n.tr("action_run_now").to_string();
    let cancel_lbl = state.i18n.tr("action_cancel").to_string();

    let top_y = stage_rect.top() + 18.0 + 34.0 * hud_t;
    let mut act: Option<u8> = None;

    Area::new(Id::unique("candy_power_countdown"))
        .fixed_pos(Pos2::new(stage_rect.center().x, top_y))
        .pivot(Align2::CENTER_TOP)
        .constrain_to(stage_rect.shrink(6.0))
        .order(Order::Tooltip)
        .fade_in(false)
        .interactable(true)
        .show(ctx, |ui| {
            Frame::new()
                .fill(tokens.l2_popover)
                .stroke(Stroke::new(1.0, tokens.accent_hdr))
                .corner_radius(CornerRadius::same(12))
                .inner_margin(Margin::symmetric(14, 7))
                .shadow(tokens.shadow_toast())
                .show(ui, |ui| {
                    ui.set_max_width((stage_rect.width() - 48.0).clamp(240.0, 520.0));
                    ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                        ui.spacing_mut().item_spacing.x = 10.0;
                        let (ir, _) = ui.allocate_exact_size(Vec2::splat(16.0), Sense::hover());
                        paint_icon_in_rect(
                            ui,
                            &mut state.icons,
                            IconKind::WarningTriangle,
                            ir,
                            15.0,
                            tokens.accent_hdr,
                        );
                        ui.add(
                            egui::Label::new(
                                egui::RichText::new(&msg)
                                    .font(font_semibold(FONT_SM))
                                    .color(tokens.fg_primary),
                            )
                            .truncate(),
                        );
                        if secondary_button(ui, &run_now_lbl, ButtonTone::Amber, false, tokens)
                            .clicked()
                        {
                            act = Some(1);
                        }
                        if secondary_button(ui, &cancel_lbl, ButtonTone::Normal, false, tokens)
                            .clicked()
                        {
                            act = Some(2);
                        }
                    });
                });
        });

    if act == Some(1) {
        state.ui.power_countdown_until = None;
        state.ui.power_countdown_action = None;
        state.execute_after_play_action(ctx, action);
    } else if act == Some(2) {
        state.ui.power_countdown_until = None;
        state.ui.power_countdown_action = None;
    }
}

/// Top-Left Status Toast HUD (`left: 20, top: 48/18, h: 30, max_w: 360, px: 12, r: 9`)
/// with true borderless/backgroundless `OsdStyle::MinimalText`, 3px meter, and smooth fade.
/// Warning toasts remain visible even when `OsdStyle::Off` so errors are never silently lost.
fn render_status_toast_hud(
    state: &mut PlayerState,
    ctx: &egui::Context,
    stage_rect: Rect,
    msg: &str,
    updated_at: Instant,
    hud_t: f32,
    tokens: &ThemeTokens,
) {
    let osd_style = state.settings.playback.osd_style;
    if osd_style == OsdStyle::Off && state.ui.toast_kind != ToastKind::Warning {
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
        ctx.request_repaint();
    } else {
        // Schedule a single exact wakeup when fade-out begins -> 0 FPS during steady hold.
        let wait = (total - out_dur - out_elapsed).max(0.016);
        ctx.request_repaint_after(Duration::from_secs_f32(wait));
    }
    let drop_y = -crate::components::motion::travel_px(5.0) * (1.0 - t_in);

    let base_top = if state.mini_mode {
        8.0
    } else {
        18.0 + 30.0 * hud_t
    };
    let top_y = stage_rect.top() + base_top + drop_y;
    let (pos, pivot) = if state.show_specs_card && !state.mini_mode {
        let right_x = if state.show_playlist {
            (stage_rect.right() - 372.0).max(stage_rect.left() + 140.0)
        } else {
            stage_rect.right() - 20.0
        };
        (Pos2::new(right_x, top_y), Align2::RIGHT_TOP)
    } else {
        (Pos2::new(stage_rect.left() + 20.0, top_y), Align2::LEFT_TOP)
    };
    let (icon_kind, icon_color, text_color) = match state.ui.toast_kind {
        ToastKind::Success => (IconKind::Check, tokens.accent_ok, tokens.fg_primary),
        ToastKind::Warning => (
            IconKind::WarningTriangle,
            tokens.accent_hdr,
            tokens.accent_hdr,
        ),
        ToastKind::Play => (IconKind::Play, tokens.accent_primary, tokens.fg_primary),
        ToastKind::Pause => (IconKind::Pause, tokens.accent_primary, tokens.fg_primary),
        ToastKind::Seek | ToastKind::Speed => {
            (IconKind::FastForward, tokens.accent_primary, tokens.fg_primary)
        }
        ToastKind::VolumeMute => (
            IconKind::VolumeMute,
            tokens.fg_muted,
            tokens.fg_primary,
        ),
        ToastKind::Volume => (
            if state.muted || state.volume == 0 {
                IconKind::VolumeMute
            } else {
                IconKind::VolumeOn
            },
            if state.volume > 100 {
                tokens.accent_hdr
            } else {
                tokens.accent_primary
            },
            tokens.fg_primary,
        ),
        ToastKind::Info => (IconKind::Check, tokens.accent_primary, tokens.fg_primary),
    };
    let meter = state.ui.toast_meter;
    let minimal = osd_style == OsdStyle::MinimalText;
    let max_toast_w = (stage_rect.width() - 40.0).clamp(160.0, 360.0);

    Area::new(Id::unique("candy_status_toast_hud"))
        .fixed_pos(pos)
        .pivot(pivot)
        .constrain_to(stage_rect.shrink(6.0))
        .order(Order::Tooltip)
        .fade_in(false)
        .interactable(false)
        .show(ctx, |ui| {
            ui.multiply_opacity(alpha);
            if minimal {
                // `MinimalText`: pure text with subtle readability shadow, zero pill chrome!
                ui.set_max_width(max_toast_w);
                let g = ui.painter().layout(
                    msg.to_owned(),
                    font_semibold(13.0),
                    text_color,
                    max_toast_w,
                );
                let (tr, _) = ui.allocate_exact_size(g.size() + Vec2::new(4.0, 2.0), Sense::hover());
                let shadow_g = ui.painter().layout(
                    msg.to_owned(),
                    font_semibold(13.0),
                    Color32::from_black_alpha(190),
                    max_toast_w,
                );
                ui.painter()
                    .galley(tr.min + Vec2::new(1.0, 1.5), shadow_g, Color32::BLACK);
                ui.painter().galley(tr.min, g, text_color);
                return;
            }
            Frame::new()
                .fill(tokens.l_osd_badge)
                .stroke(Stroke::new(1.0, tokens.border_subtle))
                .corner_radius(CornerRadius::same(9))
                .inner_margin(Margin::symmetric(12, 5))
                .shadow(tokens.shadow_toast())
                .show(ui, |ui| {
                    ui.set_max_width(max_toast_w);
                    ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                        ui.spacing_mut().item_spacing.x = 8.0;
                        let (ir, _) = ui.allocate_exact_size(Vec2::splat(16.0), Sense::hover());
                        paint_icon_in_rect(ui, &mut state.icons, icon_kind, ir, 14.0, icon_color);
                        ui.add(
                            egui::Label::new(
                                egui::RichText::new(msg)
                                    .font(font_semibold(13.0))
                                    .color(text_color),
                            )
                            .truncate(),
                        );
                        if let Some(frac) = meter {
                            let (mr, _) =
                                ui.allocate_exact_size(Vec2::new(54.0, 3.0), Sense::hover());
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
                                icon_color,
                            );
                        }
                    });
                });
        });
}

/// Top-Center Hold-Speed Pill (`h: 30, px: 14, r: 999, l2_popover, border_glass`).
fn render_hold_speed_pill(
    state: &mut PlayerState,
    ctx: &egui::Context,
    stage_rect: Rect,
    rate: f64,
    hud_t: f32,
    tokens: &ThemeTokens,
) {
    let suffix = state.i18n.tr("hold_speed_suffix").to_string();
    let top_y = stage_rect.top() + 18.0 + 36.0 * hud_t;

    Area::new(Id::unique("candy_hold_speed_pill"))
        .fixed_pos(Pos2::new(stage_rect.center().x, top_y))
        .pivot(Align2::CENTER_TOP)
        .constrain_to(stage_rect.shrink(6.0))
        .order(Order::Tooltip)
        .fade_in(false)
        .interactable(false)
        .show(ctx, |ui| {
            Frame::new()
                .fill(tokens.l2_popover)
                .stroke(Stroke::new(1.0, tokens.border_glass))
                .corner_radius(CornerRadius::same(RADIUS_PILL))
                .inner_margin(Margin::symmetric(14, 5))
                .shadow(tokens.shadow_toast())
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
                            egui::RichText::new(format!("{rate:.1}x {suffix}"))
                                .font(font_semibold(FONT_SM))
                                .color(tokens.fg_primary),
                        );
                    });
                });
        });
}

#[derive(Clone, Copy)]
struct CertOsdTrack {
    key: u64,
    started_at: Instant,
}

impl Default for CertOsdTrack {
    fn default() -> Self {
        Self {
            key: 0,
            started_at: Instant::now(),
        }
    }
}

/// Top-Right Format Certification OSD (`h: 48, px: 14, r: 12, l_osd_badge, border_osd`).
/// Reads real engine `state.telemetry.certification` (with audio spec fallback), plays a restrained
/// `220ms` right-slide + fade-in on media/format change, holds `4.0s` at 0 FPS, then fades out cleanly.
fn render_format_certification_osd(
    state: &mut PlayerState,
    ctx: &egui::Context,
    stage_rect: Rect,
    hud_t: f32,
    tokens: &ThemeTokens,
) {
    if state.settings.playback.osd_style == OsdStyle::Off || state.show_playlist {
        return;
    }
    let cert = &state.telemetry.certification;
    let v_upper = cert
        .video_badge
        .as_deref()
        .unwrap_or("")
        .to_ascii_uppercase();
    let a_upper = cert
        .audio_badge
        .as_deref()
        .unwrap_or("")
        .to_ascii_uppercase();
    let spec_upper = state.track_spec_badge.to_ascii_uppercase();

    let is_dolby = cert.is_dual_dolby
        || v_upper.contains("DOLBY")
        || a_upper.contains("DOLBY")
        || a_upper.contains("ATMOS");
    let is_hdr = cert.is_hdr_active && !state.audio_only_mode && state.stage_mode == StageMode::Video;
    let is_dts = a_upper.contains("DTS") || spec_upper.contains("DTS");
    let is_hires = state.is_audio_stage()
        && (a_upper.contains("HI-RES")
            || spec_upper.contains("HI-RES")
            || spec_upper.contains("FLAC")
            || spec_upper.contains("DSD")
            || spec_upper.contains("24-BIT"));

    let hdr_mode = if state.display_hdr_enabled && !state.force_sdr_map_override {
        state.i18n.tr("specs_hdr_passthrough").to_string()
    } else {
        state.i18n.tr("specs_sdr_tonemap").to_string()
    };
    let join_sub = |base: Option<&String>, suffix: &str| -> String {
        match base {
            Some(b) if !b.is_empty() && !b.eq_ignore_ascii_case(suffix) => {
                format!("{b} · {suffix}")
            }
            _ => suffix.to_string(),
        }
    };

    // Up to two certification columns: `(icon, title, sub)` separated by a 1×26px `border_osd` divider.
    let mut cols: Vec<(IconKind, String, String)> = Vec::with_capacity(2);
    let badge_tag: u8;
    if cert.is_dual_dolby {
        badge_tag = 10;
        let v_ttl = cert
            .video_badge
            .clone()
            .unwrap_or_else(|| "DOLBY VISION".to_string());
        let v_sub = join_sub(cert.video_sub.as_ref(), &hdr_mode);
        let a_ttl = cert
            .audio_badge
            .clone()
            .unwrap_or_else(|| "DOLBY ATMOS".to_string());
        let a_sub = cert
            .audio_sub
            .clone()
            .unwrap_or_else(|| state.i18n.tr("osd_bitstream").to_string());
        cols.push((IconKind::DolbyDoubleD, v_ttl, v_sub));
        cols.push((IconKind::DolbyDoubleD, a_ttl, a_sub));
    } else if is_hdr && (a_upper.contains("DOLBY") || a_upper.contains("ATMOS") || is_dts) {
        badge_tag = if is_dts { 11 } else { 12 };
        let v_icon = if v_upper.contains("DOLBY") {
            IconKind::DolbyDoubleD
        } else {
            IconKind::Hdr10Badge
        };
        let v_ttl = cert
            .video_badge
            .clone()
            .unwrap_or_else(|| "HDR10".to_string());
        let v_sub = join_sub(cert.video_sub.as_ref(), &hdr_mode);
        let (a_icon, a_default) = if is_dts {
            (IconKind::DtsBadge, "DTS-HD MA")
        } else {
            (IconKind::DolbyDoubleD, "DOLBY ATMOS")
        };
        let a_ttl = cert
            .audio_badge
            .clone()
            .unwrap_or_else(|| a_default.to_string());
        let a_sub = cert
            .audio_sub
            .clone()
            .unwrap_or_else(|| state.i18n.tr("osd_bitstream").to_string());
        cols.push((v_icon, v_ttl, v_sub));
        cols.push((a_icon, a_ttl, a_sub));
    } else if is_dolby {
        badge_tag = 1;
        let is_video_dolby = v_upper.contains("DOLBY");
        let ttl = if is_video_dolby {
            cert.video_badge
                .clone()
                .unwrap_or_else(|| "DOLBY VISION".to_string())
        } else {
            cert.audio_badge
                .clone()
                .unwrap_or_else(|| "DOLBY ATMOS".to_string())
        };
        let s = if is_video_dolby {
            join_sub(cert.video_sub.as_ref(), &hdr_mode)
        } else {
            cert.audio_sub
                .clone()
                .unwrap_or_else(|| state.i18n.tr("osd_bitstream").to_string())
        };
        cols.push((IconKind::DolbyDoubleD, ttl, s));
    } else if is_hdr {
        badge_tag = 2;
        let ttl = cert
            .video_badge
            .clone()
            .unwrap_or_else(|| "HDR10".to_string());
        let s = join_sub(cert.video_sub.as_ref(), &hdr_mode);
        cols.push((IconKind::Hdr10Badge, ttl, s));
    } else if is_dts {
        badge_tag = 3;
        let ttl = cert
            .audio_badge
            .clone()
            .unwrap_or_else(|| "DTS-HD MA".to_string());
        let s = cert
            .audio_sub
            .clone()
            .unwrap_or_else(|| state.i18n.tr("osd_bitstream").to_string());
        cols.push((IconKind::DtsBadge, ttl, s));
    } else if is_hires {
        badge_tag = 4;
        cols.push((
            IconKind::HiResWave,
            "Hi-Res Audio".to_string(),
            state.i18n.tr("osd_lossless").to_string(),
        ));
    } else {
        ctx.data_mut(|d| d.remove_temp::<CertOsdTrack>(Id::unique("candy_format_cert_track")));
        return;
    }

    let track_key = crate::components::motion::hash_key(&(
        state.current_index,
        state.track_gen,
        &state.filename,
        badge_tag,
    ));
    let now = Instant::now();
    let started_at = ctx.data_mut(|d| {
        let track = d.get_temp_mut_or_insert_with(Id::unique("candy_format_cert_track"), || {
            CertOsdTrack {
                key: track_key,
                started_at: now,
            }
        });
        if track.key != track_key {
            track.key = track_key;
            track.started_at = now;
        }
        track.started_at
    });

    let in_dur = crate::components::motion::motion_secs(220.0);
    let sheen_end = crate::components::motion::motion_secs(1150.0);
    let out_dur = crate::components::motion::motion_secs(280.0);
    let hold_until = 4.0f32;
    let total_dur = hold_until + out_dur;
    let elapsed = now.saturating_duration_since(started_at).as_secs_f32();
    if elapsed >= total_dur {
        return;
    }

    let (alpha, slide_x) = if elapsed < in_dur {
        let p = crate::components::motion::ease_out_quint((elapsed / in_dur).clamp(0.0, 1.0));
        ctx.request_repaint();
        (p, crate::components::motion::travel_px(12.0) * (1.0 - p))
    } else if elapsed < hold_until {
        if elapsed < sheen_end && !crate::components::motion::is_reduced_motion() {
            ctx.request_repaint();
        } else {
            let wait = (hold_until - elapsed).max(0.016);
            ctx.request_repaint_after(Duration::from_secs_f32(wait));
        }
        (1.0, 0.0)
    } else {
        let p = crate::components::motion::ease_out_quint(
            ((elapsed - hold_until) / out_dur).clamp(0.0, 1.0),
        );
        ctx.request_repaint();
        (1.0 - p, crate::components::motion::travel_px(6.0) * p)
    };
    if alpha <= 0.005 {
        return;
    }

    // Offset smoothly below Status Toast if Specs Card moved Status Toast into top-right.
    let toast_stack_off = if state.show_specs_card && state.toast_message.is_some() {
        38.0
    } else {
        0.0
    };
    let top_y = stage_rect.top() + 18.0 + 36.0 * hud_t + toast_stack_off;
    Area::new(Id::unique("candy_format_cert_osd"))
        .fixed_pos(Pos2::new(stage_rect.right() - 22.0 + slide_x, top_y))
        .pivot(Align2::RIGHT_TOP)
        .constrain_to(stage_rect.shrink(6.0))
        .order(Order::Middle)
        .fade_in(false)
        .interactable(false)
        .show(ctx, |ui| {
            ui.multiply_opacity(alpha);
            let card_resp = Frame::new()
                .fill(tokens.l_osd_badge)
                .stroke(Stroke::new(1.0, tokens.border_osd))
                .corner_radius(CornerRadius::same(12))
                .inner_margin(Margin::symmetric(14, 7))
                .shadow(tokens.shadow_toast())
                .show(ui, |ui| {
                    ui.set_min_height(34.0);
                    ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                        ui.spacing_mut().item_spacing.x = 10.0;
                        for (ci, (kind, title, sub)) in cols.iter().enumerate() {
                            if ci > 0 {
                                // `1×26px` `border_osd` vertical lockup divider between columns.
                                let (dr, _) =
                                    ui.allocate_exact_size(Vec2::new(5.0, 26.0), Sense::hover());
                                ui.painter().line_segment(
                                    [
                                        Pos2::new(dr.center().x, dr.top()),
                                        Pos2::new(dr.center().x, dr.bottom()),
                                    ],
                                    Stroke::new(1.0, tokens.border_osd),
                                );
                            }
                            let icon_w = (22.0 * kind.aspect_ratio()).ceil().max(24.0);
                            let (ir, _) =
                                ui.allocate_exact_size(Vec2::new(icon_w, 24.0), Sense::hover());
                            paint_icon_in_rect(
                                ui,
                                &mut state.icons,
                                *kind,
                                ir,
                                22.0,
                                tokens.fg_primary,
                            );
                            ui.vertical(|ui| {
                                ui.spacing_mut().item_spacing.y = 1.0;
                                ui.add(
                                    egui::Label::new(
                                        egui::RichText::new(title)
                                            .font(font_semibold(13.0))
                                            .color(tokens.fg_primary),
                                    )
                                    .wrap_mode(egui::TextWrapMode::Extend),
                                );
                                ui.add(
                                    egui::Label::new(
                                        egui::RichText::new(sub)
                                            .size(FONT_XS)
                                            .color(tokens.accent_hdr),
                                    )
                                    .wrap_mode(egui::TextWrapMode::Extend),
                                );
                            });
                        }
                    });
                });

            // Subtle 110° arrival sheen sweep across the badge card (`0.18s -> 1.15s`, zero cost afterward).
            if !crate::components::motion::is_reduced_motion()
                && elapsed >= 0.18
                && elapsed < sheen_end
            {
                let span = (sheen_end - 0.18).max(0.01);
                let u = ((elapsed - 0.18) / span).clamp(0.0, 1.0);
                let eased = crate::components::motion::ease_out_quint(u);
                let rect = card_resp.response.rect.shrink(1.0);
                let band_w = 26.0;
                let slant = rect.height() * 0.36; // ~110° diagonal angle
                let cx = rect.left() - band_w - slant
                    + eased * (rect.width() + band_w * 2.0 + slant * 2.0);
                let sheen_alpha = ((1.0 - (u - 0.45).abs() * 2.0).clamp(0.0, 1.0) * 34.0 * alpha)
                    .round() as u8;
                if sheen_alpha > 0 {
                    let clip_painter = ui.painter().with_clip_rect(rect);
                    let pts = vec![
                        Pos2::new(cx - band_w * 0.5, rect.top()),
                        Pos2::new(cx + band_w * 0.5, rect.top()),
                        Pos2::new(cx + band_w * 0.5 - slant, rect.bottom()),
                        Pos2::new(cx - band_w * 0.5 - slant, rect.bottom()),
                    ];
                    clip_painter.add(egui::Shape::convex_polygon(
                        pts,
                        Color32::from_white_alpha(sheen_alpha),
                        Stroke::NONE,
                    ));
                }
            }
        });
}

/// Split Drag-and-Drop Overlay (`inset: 16, gap: 12`, horizontal `[15px icon][8px][label]`).
fn render_split_drop_zones(
    state: &mut PlayerState,
    ctx: &egui::Context,
    stage_rect: Rect,
    tokens: &ThemeTokens,
) {
    let inner = stage_rect.shrink(16.0);
    let split_x = drop_split_x(stage_rect);
    let left_rect = Rect::from_min_max(inner.min, Pos2::new(split_x - 6.0, inner.max.y));
    let right_rect = Rect::from_min_max(Pos2::new(split_x + 6.0, inner.min.y), inner.max);
    let pointer = state
        .ui
        .drag_cursor_pos
        .or_else(|| ctx.input(|i| i.pointer.hover_pos()));
    let right_hot = pointer.is_some_and(|p| p.x >= split_x);

    let decoder_missing = state.is_decoder_missing();
    let decoder_drop_lbl = if decoder_missing {
        state.i18n.tr_fmt(
            "decoder_drop_overlay_fmt",
            &[("lib", candy_engine::mpv::ffi::expected_libmpv_filename())],
        )
    } else {
        String::new()
    };
    let play_lbl = state.i18n.tr("drop_play_now").to_string();
    let queue_lbl = state.i18n.tr("drop_add_queue").to_string();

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
                let txt_col = if active {
                    tokens.fg_primary
                } else {
                    tokens.fg_secondary
                };
                let max_lbl_w = (r.width() - 44.0).max(24.0);
                let disp = truncate_text_to_width(
                    ui,
                    txt,
                    FontId::proportional(FONT_LG),
                    max_lbl_w,
                );
                let g = ui.painter().layout_no_wrap(
                    disp.clone(),
                    FontId::proportional(FONT_LG),
                    txt_col,
                );
                let total_w = 16.0 + 8.0 + g.size().x;
                let sx = (r.center().x - total_w * 0.5).max(r.left() + 10.0);
                let ir = Rect::from_center_size(
                    Pos2::new(sx + 8.0, r.center().y),
                    Vec2::splat(16.0),
                );
                paint_icon_in_rect(
                    ui,
                    &mut state.icons,
                    kind,
                    ir,
                    15.0,
                    if active {
                        tokens.accent_primary_hover
                    } else {
                        tokens.fg_secondary
                    },
                );
                ui.painter().with_clip_rect(r.shrink(8.0)).text(
                    Pos2::new(sx + 24.0, r.center().y),
                    Align2::LEFT_CENTER,
                    disp,
                    FontId::proportional(FONT_LG),
                    txt_col,
                );
            };
            if decoder_missing {
                paint_zone(ui, inner, true, IconKind::Plus, &decoder_drop_lbl);
            } else {
                paint_zone(ui, left_rect, !right_hot, IconKind::Play, &play_lbl);
                paint_zone(ui, right_rect, right_hot, IconKind::Plus, &queue_lbl);
            }
        });
}

/// Bottom-Left Undo Toast (`left: 20, bottom: 96, h: 40, r: 11, l2_popover, border_glass` + `Ctrl+Z` / `Cmd+Z`).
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
    let msg = if state.ui.undo_deleted_count > 1 {
        let count_s = state.ui.undo_deleted_count.to_string();
        state
            .i18n
            .tr_fmt("undo_removed_many_fmt", &[("n", &count_s)])
    } else {
        state.i18n.tr("undo_removed_one").to_string()
    };
    let undo_lbl = state.i18n.tr("action_undo").to_string();
    let undo_chord = crate::theme::tokens::platform_chord("Ctrl+Z", "Cmd+Z");

    let mut do_undo = false;
    Area::new(Id::unique("candy_playlist_undo_toast"))
        .fixed_pos(Pos2::new(
            stage_rect.left() + 20.0,
            stage_rect.bottom() - 96.0 + rise_y,
        ))
        .pivot(Align2::LEFT_BOTTOM)
        .constrain_to(stage_rect.shrink(6.0))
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
                .shadow(tokens.shadow_toast())
                .show(ui, |ui| {
                    ui.set_max_width((stage_rect.width() - 40.0).clamp(220.0, 420.0));
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        ui.spacing_mut().item_spacing.x = 10.0;
                        // Interactive Undo button emitted first in RTL so `msg` truncates cleanly!
                        let btn_font = FontId::proportional(FONT_SM);
                        let btn_g = ui.painter().layout_no_wrap(
                            undo_lbl.clone(),
                            btn_font.clone(),
                            tokens.fg_primary,
                        );
                        let badge_w = measure_kbd_badge_width(ui, undo_chord);
                        let bw = (8.0 + btn_g.size().x + 6.0 + badge_w + 6.0).ceil();
                        let (br, resp) =
                            ui.allocate_exact_size(Vec2::new(bw, 26.0), Sense::click());
                        let fill = if resp.is_pointer_button_down_on() {
                            tokens.row_pressed
                        } else if resp.hovered() {
                            tokens.control_hover
                        } else {
                            tokens.control_fill
                        };
                        ui.painter().rect_filled(br, CornerRadius::same(7), fill);
                        ui.painter().rect_stroke(
                            br,
                            CornerRadius::same(7),
                            Stroke::new(1.0, tokens.border_control),
                            StrokeKind::Inside,
                        );
                        paint_galley_centered_y(
                            ui,
                            ui.painter(),
                            br.left() + 8.0,
                            br.center().y,
                            Align::Min,
                            &undo_lbl,
                            &btn_font,
                            btn_g,
                            tokens.fg_primary,
                        );
                        let _ = crate::components::widgets::paint_kbd_badge_right(
                            ui, br, 6.0, undo_chord, tokens,
                        );
                        if resp.hovered() {
                            ctx.set_cursor_icon(egui::CursorIcon::PointingHand);
                        }
                        if resp.clicked() {
                            do_undo = true;
                        }
                        ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                            ui.add(
                                egui::Label::new(
                                    egui::RichText::new(&msg)
                                        .size(FONT_SM)
                                        .color(tokens.fg_primary),
                                )
                                .truncate(),
                            );
                        });
                    });
                });
        });

    if do_undo {
        state.undo_playlist_delete(ctx);
    }
}

/// Error Recovery Card (`l4_scrim` + centered `w: 420, r: 16`, semantic warning/danger header, pinned footer).
fn render_error_recovery_card(
    state: &mut PlayerState,
    ctx: &egui::Context,
    stage_rect: Rect,
    tokens: &ThemeTokens,
) {
    let Some((title, detail, path_opt)) = state.ui.error_card.clone() else {
        return;
    };
    let accent = if state.ui.error_card_is_danger {
        tokens.accent_danger
    } else {
        tokens.accent_hdr
    };
    let relocate_lbl = state.i18n.tr("action_relocate").to_string();
    let skip_lbl = state.i18n.tr("action_skip_next").to_string();
    let remove_lbl = state.i18n.tr("action_remove_record").to_string();
    let show_detail = !detail.is_empty() && path_opt.as_deref() != Some(detail.as_str());
    let detail_line = if show_detail {
        state
            .i18n
            .tr_fmt("err_detail_fmt", &[("detail", &detail)])
    } else {
        state.i18n.tr("err_file_missing_body").to_string()
    };
    let can_skip = state.playlist.len() > 1;
    let can_remove = if let Some(target_path) = &path_opt {
        state.playlist.iter().any(|e| match &e.source {
            PlaylistSource::LocalFile(p) => p.to_string_lossy() == target_path.as_str(),
            PlaylistSource::RemoteUri(u) => u == target_path,
        }) || state.recent_history.iter().any(|h| h.path == *target_path)
    } else {
        state.current_index.is_some()
    };

    let mut action: Option<u8> = None;
    let dialog_h = (stage_rect.height() - 48.0).clamp(180.0, 268.0).round();
    let body_h = (dialog_h - 48.0 - 54.0).max(72.0);

    let (scrim_clicked, _) = show_modal_dialog(
        ctx,
        "candy_error_recovery",
        stage_rect,
        420.0,
        dialog_h,
        tokens,
        |ui| {
            // Custom semantic warning/danger header (`48px` with WarningTriangle + accent title + Close)
            let w = ui.available_width();
            Frame::new()
                .inner_margin(Margin::symmetric(20, 9))
                .show(ui, |ui| {
                    ui.set_width((w - 40.0).max(120.0));
                    ui.set_min_height(30.0);
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if icon_button(
                            ui,
                            &mut state.icons,
                            IconKind::Close,
                            28.0,
                            13.0,
                            tokens,
                            false,
                            false,
                        )
                        .clicked()
                        {
                            action = Some(0);
                        }
                        ui.add_space(8.0);
                        ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                            ui.spacing_mut().item_spacing.x = 8.0;
                            let (ir, _) =
                                ui.allocate_exact_size(Vec2::splat(16.0), Sense::hover());
                            paint_icon_in_rect(
                                ui,
                                &mut state.icons,
                                IconKind::WarningTriangle,
                                ir,
                                15.0,
                                accent,
                            );
                            ui.add(
                                egui::Label::new(
                                    egui::RichText::new(&title)
                                        .font(font_semibold(FONT_MD))
                                        .color(accent),
                                )
                                .truncate(),
                            );
                        });
                    });
                });
            let hy = ui.cursor().top();
            ui.painter().line_segment(
                [
                    Pos2::new(ui.cursor().left(), hy),
                    Pos2::new(ui.cursor().left() + w, hy),
                ],
                Stroke::new(1.0, tokens.border_subtle),
            );

            ScrollArea::vertical()
                .id_salt("candy_error_card_scroll")
                .max_height(body_h)
                .min_scrolled_height(body_h)
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    Frame::new()
                        .inner_margin(Margin::symmetric(20, 14))
                        .show(ui, |ui| {
                            ui.set_width((w - 40.0).max(120.0));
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
                                egui::RichText::new(&detail_line)
                                    .size(FONT_SM)
                                    .color(tokens.fg_secondary),
                            );
                        });
                });

            modal_footer_bar(ui, tokens, |ui| {
                if secondary_button(
                    ui,
                    &remove_lbl,
                    ButtonTone::Danger,
                    !can_remove,
                    tokens,
                )
                .clicked()
                {
                    action = Some(1);
                }
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    ui.spacing_mut().item_spacing.x = 8.0;
                    if primary_button(ui, &relocate_lbl, false, tokens).clicked() {
                        action = Some(3);
                    }
                    if secondary_button(
                        ui,
                        &skip_lbl,
                        ButtonTone::Normal,
                        !can_skip,
                        tokens,
                    )
                    .clicked()
                    {
                        action = Some(2);
                    }
                });
            });
        },
    );

    if scrim_clicked || action == Some(0) {
        state.ui.error_card = None;
        if !state.media_loaded {
            state.stop_playback();
        }
    } else if action == Some(1) {
        // Only remove the specific failed record (by path if provided) from both playlist & SQLite history!
        if let Some(target_path) = &path_opt {
            if let Some(idx) = state.playlist.iter().position(|e| match &e.source {
                PlaylistSource::LocalFile(p) => p.to_string_lossy() == target_path.as_str(),
                PlaylistSource::RemoteUri(u) => u == target_path,
            }) {
                state.remove_playlist_index(idx);
            }
            state.remove_history_entry(target_path);
        } else if let Some(cur) = state.current_index {
            state.remove_playlist_index(cur);
        }
        state.ui.error_card = None;
        if !state.media_loaded {
            state.stop_playback();
        }
    } else if action == Some(2) {
        state.ui.error_card = None;
        state.step_playlist(ctx, 1);
    } else if action == Some(3) {
        state.ui.error_card = None;
        state.open_files_dialog(ctx);
    }
}

/// Right-Click Context Menus (`p: 6, r: 12, l3_modal, border_modal`, `h: 26` rows, scroll only on tiny windows).
fn render_context_menu(
    state: &mut PlayerState,
    ctx: &egui::Context,
    stage_rect: Rect,
    menu: ContextMenuKind,
    tokens: &ThemeTokens,
) {
    let max_menu_h = (stage_rect.height() - 20.0).max(120.0);
    let (raw_pos, width, natural_h, anchor_above) = match &menu {
        ContextMenuKind::Canvas { pos } => (*pos, 268.0_f32, 496.0_f32, false),
        ContextMenuKind::PlaylistRow { pos, .. } => (*pos, 224.0_f32, 180.0_f32, false),
        ContextMenuKind::Timeline { pos, .. } => (*pos, 232.0_f32, 226.0_f32, true),
    };
    let width = width.min((stage_rect.width() - 16.0).max(200.0));
    let needs_scroll = natural_h > max_menu_h;
    let est_h = natural_h.min(max_menu_h);
    let pos_x = raw_pos.x.clamp(
        stage_rect.left() + 8.0,
        (stage_rect.right() - width - 8.0).max(stage_rect.left() + 8.0),
    );
    let pos_y = if anchor_above {
        (raw_pos.y - est_h - 8.0).clamp(
            stage_rect.top() + 8.0,
            (stage_rect.bottom() - est_h - 8.0).max(stage_rect.top() + 8.0),
        )
    } else {
        raw_pos.y.clamp(
            stage_rect.top() + 8.0,
            (stage_rect.bottom() - est_h - 8.0).max(stage_rect.top() + 8.0),
        )
    };
    let pos = Pos2::new(pos_x, pos_y);

    let t = crate::components::motion::animate_enter(
        ctx,
        "candy_context_menu_enter",
        crate::components::motion::hash_key(&(raw_pos.x.to_bits(), raw_pos.y.to_bits())),
        140.0,
    );
    let drop_y = -crate::components::motion::travel_px(5.0) * (1.0 - t);

    let is_empty = state.stage_mode == StageMode::Empty;
    let is_audio = state.is_audio_stage();
    let is_video = state.stage_mode == StageMode::Video && !state.audio_only_mode;

    let mut close_menu = false;
    let resp = Area::new(Id::unique("candy_context_menu"))
        .fixed_pos(Pos2::new(pos.x, pos.y + drop_y))
        .constrain_to(stage_rect.shrink(6.0))
        .order(Order::Tooltip)
        .fade_in(false)
        .interactable(true)
        .show(ctx, |ui| {
            ui.multiply_opacity(t);
            let frame_resp = Frame::new()
                .fill(tokens.l3_modal)
                .stroke(Stroke::new(1.0, tokens.border_modal))
                .corner_radius(CornerRadius::same(12))
                .inner_margin(Margin::same(6))
                .shadow(tokens.shadow_dropdown())
                .show(ui, |ui| {
                    let inner_w = width - 12.0;
                    ui.set_min_width(inner_w);
                    ui.set_max_width(inner_w);
                    let mut render_items = |ui: &mut egui::Ui| {
                        ui.spacing_mut().item_spacing.y = 1.0;
                        match &menu {
                            ContextMenuKind::Canvas { .. } => {
                                let play_lbl = if state.active_paused() {
                                    state.i18n.tr("tip_play").to_string()
                                } else {
                                    state.i18n.tr("tip_pause").to_string()
                                };
                                let play_icon = if state.active_paused() {
                                    IconKind::Play
                                } else {
                                    IconKind::Pause
                                };
                                let stop_lbl = state.i18n.tr("ctx_stop_playback").to_string();
                                let goto_lbl = state.i18n.tr("ctx_goto_time_dots").to_string();
                                let open_file_lbl =
                                    state.i18n.tr("ctx_open_file_dots").to_string();
                                let open_folder_lbl =
                                    state.i18n.tr("ctx_open_folder_dots").to_string();
                                let open_url_lbl =
                                    state.i18n.tr("ctx_open_url_dots").to_string();
                                let win_size_lbl = state.i18n.tr("window_size").to_string();
                                let video_lbl = state.i18n.tr("video_tune").to_string();
                                let audio_toggle_lbl = if state.audio_only_mode {
                                    state.i18n.tr("restore_video").to_string()
                                } else {
                                    state.i18n.tr("audio_only_mode").to_string()
                                };
                                let shot_lbl = state.i18n.tr("tools_screenshot").to_string();
                                let cs_lbl =
                                    state.i18n.tr("ctx_contact_sheet_dots").to_string();
                                let gif_lbl = state.i18n.tr("ctx_gif_snap_dots").to_string();
                                let mini_lbl = if state.mini_mode {
                                    state.i18n.tr("ctx_exit_mini").to_string()
                                } else {
                                    state.i18n.tr("ctx_enter_mini").to_string()
                                };
                                let qs_lbl = state.i18n.tr("ctx_quick_search").to_string();
                                let pl_lbl = state.i18n.tr("playlist").to_string();
                                let specs_lbl = state.i18n.tr("specs_title").to_string();
                                let settings_lbl = state.i18n.tr("settings_title").to_string();

                                if menu_item_row_ex(
                                    ui,
                                    &mut state.icons,
                                    Some(play_icon),
                                    &play_lbl,
                                    Some("Space"),
                                    false,
                                    is_empty,
                                    tokens,
                                )
                                .clicked()
                                {
                                    state.toggle_play_pause();
                                    close_menu = true;
                                }
                                if menu_item_row_ex(
                                    ui,
                                    &mut state.icons,
                                    Some(IconKind::Stop),
                                    &stop_lbl,
                                    None,
                                    false,
                                    is_empty,
                                    tokens,
                                )
                                .clicked()
                                {
                                    state.stop_playback();
                                    close_menu = true;
                                }
                                if menu_item_row_ex(
                                    ui,
                                    &mut state.icons,
                                    Some(IconKind::FastForward),
                                    &goto_lbl,
                                    Some(crate::theme::tokens::platform_chord("Ctrl+G", "Cmd+G")),
                                    false,
                                    is_empty,
                                    tokens,
                                )
                                .clicked()
                                {
                                    state.goto_time_input.clear();
                                    state.show_goto_time = true;
                                    close_menu = true;
                                }
                                menu_separator(ui, tokens);
                                if menu_item_row(
                                    ui,
                                    &mut state.icons,
                                    Some(IconKind::Folder),
                                    &open_file_lbl,
                                    Some(crate::theme::tokens::platform_chord("Ctrl+O", "Cmd+O")),
                                    false,
                                    tokens,
                                )
                                .clicked()
                                {
                                    state.open_files_dialog(ctx);
                                    close_menu = true;
                                }
                                if menu_item_row(
                                    ui,
                                    &mut state.icons,
                                    Some(IconKind::Folder),
                                    &open_folder_lbl,
                                    None,
                                    false,
                                    tokens,
                                )
                                .clicked()
                                {
                                    state.open_folder_dialog(ctx);
                                    close_menu = true;
                                }
                                if menu_item_row(
                                    ui,
                                    &mut state.icons,
                                    Some(IconKind::TabLink),
                                    &open_url_lbl,
                                    Some(crate::theme::tokens::platform_chord("Ctrl+U", "Cmd+U")),
                                    false,
                                    tokens,
                                )
                                .clicked()
                                {
                                    state.show_open_url = true;
                                    close_menu = true;
                                }
                                menu_separator(ui, tokens);
                                // inline Window Size preset chip row (`0.5x | 1.0x | 1.5x | 2.0x`), disabled on Empty/Mini
                                let scale_disabled = is_empty || state.mini_mode;
                                let presets = ["0.5x", "1.0x", "1.5x", "2.0x"];
                                let active_preset = (!scale_disabled)
                                    .then_some(state.ui.window_scale_preset)
                                    .flatten();
                                if inner_w < 236.0 {
                                    ui.horizontal(|ui| {
                                        ui.add_space(6.0);
                                        ui.add(
                                            egui::Label::new(
                                                egui::RichText::new(&win_size_lbl)
                                                    .size(FONT_XS)
                                                    .color(if scale_disabled {
                                                        tokens.fg_muted.gamma_multiply(0.35)
                                                    } else {
                                                        tokens.fg_muted
                                                    }),
                                            )
                                            .truncate(),
                                        );
                                    });
                                    ui.add_space(2.0);
                                    if let Some(p) = crate::components::widgets::pill_group_ex(
                                        ui,
                                        &presets,
                                        active_preset,
                                        scale_disabled,
                                        tokens,
                                    ) {
                                        state.apply_window_scale_preset(ctx, p);
                                        close_menu = true;
                                    }
                                } else {
                                    ui.allocate_ui_with_layout(
                                        Vec2::new(ui.available_width(), 28.0),
                                        Layout::right_to_left(Align::Center),
                                        |ui| {
                                            if let Some(p) =
                                                crate::components::widgets::pill_group_ex(
                                                    ui,
                                                    &presets,
                                                    active_preset,
                                                    scale_disabled,
                                                    tokens,
                                                )
                                            {
                                                state.apply_window_scale_preset(ctx, p);
                                                close_menu = true;
                                            }
                                            ui.with_layout(
                                                Layout::left_to_right(Align::Center),
                                                |ui| {
                                                    ui.add_space(6.0);
                                                    ui.add(
                                                        egui::Label::new(
                                                            egui::RichText::new(&win_size_lbl)
                                                                .size(FONT_XS)
                                                                .color(if scale_disabled {
                                                                    tokens
                                                                        .fg_muted
                                                                        .gamma_multiply(0.35)
                                                                } else {
                                                                    tokens.fg_muted
                                                                }),
                                                        )
                                                        .truncate(),
                                                    );
                                                },
                                            );
                                        },
                                    );
                                }
                                if menu_item_row_ex(
                                    ui,
                                    &mut state.icons,
                                    Some(IconKind::Sliders),
                                    &video_lbl,
                                    Some(crate::theme::tokens::platform_chord("Q", "Cmd+E")),
                                    false,
                                    !is_video,
                                    tokens,
                                )
                                .clicked()
                                {
                                    state.toggle_popover(ActivePopover::Video);
                                    close_menu = true;
                                }
                                let audio_only_disabled =
                                    is_empty || (is_audio && !state.audio_only_mode);
                                if menu_item_row_ex(
                                    ui,
                                    &mut state.icons,
                                    Some(IconKind::LyricsNote),
                                    &audio_toggle_lbl,
                                    None,
                                    false,
                                    audio_only_disabled,
                                    tokens,
                                )
                                .clicked()
                                {
                                    let next = !state.audio_only_mode;
                                    state.set_audio_only_mode(next);
                                    close_menu = true;
                                }
                                if menu_item_row_ex(
                                    ui,
                                    &mut state.icons,
                                    Some(IconKind::Camera),
                                    &shot_lbl,
                                    Some(crate::theme::tokens::platform_chord("Ctrl+E", "Cmd+S")),
                                    false,
                                    !is_video,
                                    tokens,
                                )
                                .clicked()
                                {
                                    state.take_screenshot();
                                    close_menu = true;
                                }
                                if menu_item_row_ex(
                                    ui,
                                    &mut state.icons,
                                    Some(IconKind::GridSheet),
                                    &cs_lbl,
                                    Some("Alt+S"),
                                    false,
                                    !is_video,
                                    tokens,
                                )
                                .clicked()
                                {
                                    state.ui.show_contact_sheet = true;
                                    close_menu = true;
                                }
                                if menu_item_row_ex(
                                    ui,
                                    &mut state.icons,
                                    Some(IconKind::TabPlayCircle),
                                    &gif_lbl,
                                    None,
                                    false,
                                    !is_video,
                                    tokens,
                                )
                                .clicked()
                                {
                                    state.ui.gif_start_sec = state.active_position_sec();
                                    state.ui.show_gif_snap = true;
                                    close_menu = true;
                                }
                                menu_separator(ui, tokens);
                                if menu_item_row_ex(
                                    ui,
                                    &mut state.icons,
                                    Some(IconKind::MiniPlayer),
                                    &mini_lbl,
                                    Some(crate::theme::tokens::platform_chord(
                                        "Ctrl+M",
                                        "Cmd+Shift+M",
                                    )),
                                    false,
                                    !is_audio && !state.mini_mode,
                                    tokens,
                                )
                                .clicked()
                                {
                                    state.toggle_mini_mode(ctx);
                                    close_menu = true;
                                }
                                if menu_item_row(
                                    ui,
                                    &mut state.icons,
                                    Some(IconKind::Search),
                                    &qs_lbl,
                                    Some(crate::theme::tokens::platform_chord("Ctrl+K", "Cmd+K")),
                                    false,
                                    tokens,
                                )
                                .clicked()
                                {
                                    state.ui.show_quick_search = true;
                                    close_menu = true;
                                }
                                if menu_item_row(
                                    ui,
                                    &mut state.icons,
                                    Some(IconKind::Playlist),
                                    &pl_lbl,
                                    Some("L"),
                                    false,
                                    tokens,
                                )
                                .clicked()
                                {
                                    state.show_playlist = !state.show_playlist;
                                    close_menu = true;
                                }
                                if menu_item_row_ex(
                                    ui,
                                    &mut state.icons,
                                    Some(IconKind::TabMonitorAv),
                                    &specs_lbl,
                                    Some("Tab"),
                                    false,
                                    is_empty,
                                    tokens,
                                )
                                .clicked()
                                {
                                    state.show_specs_card = !state.show_specs_card;
                                    close_menu = true;
                                }
                                if menu_item_row(
                                    ui,
                                    &mut state.icons,
                                    Some(IconKind::Settings),
                                    &settings_lbl,
                                    Some(crate::theme::tokens::platform_chord("Ctrl+,", "Cmd+,")),
                                    false,
                                    tokens,
                                )
                                .clicked()
                                {
                                    state.show_settings = true;
                                    close_menu = true;
                                }
                            }
                            ContextMenuKind::PlaylistRow { index, .. } => {
                                let idx = *index;
                                let has_row = state.playlist.get(idx).is_some();
                                let is_local = matches!(
                                    state.playlist.get(idx).map(|e| &e.source),
                                    Some(PlaylistSource::LocalFile(_))
                                );
                                let play_now = state.i18n.tr("ctx_play_now").to_string();
                                let reveal = state.i18n.tr("action_reveal_folder").to_string();
                                let siblings = state.i18n.tr("ctx_add_siblings").to_string();
                                let view_specs = state.i18n.tr("ctx_view_specs").to_string();
                                let remove =
                                    state.i18n.tr("ctx_remove_from_list").to_string();

                                if menu_item_row(
                                    ui,
                                    &mut state.icons,
                                    Some(IconKind::Play),
                                    &play_now,
                                    None,
                                    false,
                                    tokens,
                                )
                                .clicked()
                                {
                                    state.play_index(ctx, idx);
                                    close_menu = true;
                                }
                                if menu_item_row_ex(
                                    ui,
                                    &mut state.icons,
                                    Some(IconKind::Folder),
                                    &reveal,
                                    None,
                                    false,
                                    !is_local,
                                    tokens,
                                )
                                .clicked()
                                {
                                    if let Some(PlaylistSource::LocalFile(p)) =
                                        state.playlist.get(idx).map(|e| &e.source)
                                    {
                                        if state.platform.reveal_in_file_manager(p).is_ok() {
                                            let msg =
                                                state.i18n.tr("hud_revealed_folder").to_string();
                                            state.show_toast(msg);
                                        } else {
                                            let msg =
                                                state.i18n.tr("hud_reveal_failed").to_string();
                                            state.show_toast_kind(msg, ToastKind::Warning, None);
                                        }
                                    }
                                    close_menu = true;
                                }
                                if menu_item_row_ex(
                                    ui,
                                    &mut state.icons,
                                    Some(IconKind::Plus),
                                    &siblings,
                                    None,
                                    false,
                                    !is_local,
                                    tokens,
                                )
                                .clicked()
                                {
                                    state.add_sibling_episodes_for_index(ctx, idx);
                                    close_menu = true;
                                }
                                if menu_item_row_ex(
                                    ui,
                                    &mut state.icons,
                                    Some(IconKind::TabMonitorAv),
                                    &view_specs,
                                    Some("Tab"),
                                    false,
                                    !has_row,
                                    tokens,
                                )
                                .clicked()
                                {
                                    if state.current_index != Some(idx) {
                                        state.play_index(ctx, idx);
                                    }
                                    state.show_specs_card = true;
                                    close_menu = true;
                                }
                                menu_separator(ui, tokens);
                                if menu_item_row(
                                    ui,
                                    &mut state.icons,
                                    Some(IconKind::Trash),
                                    &remove,
                                    None,
                                    true,
                                    tokens,
                                )
                                .clicked()
                                {
                                    state.remove_playlist_index(idx);
                                    close_menu = true;
                                }
                            }
                            ContextMenuKind::Timeline { sec, .. } => {
                                let t = *sec;
                                let tc = format_timecode(t, false);
                                let hdr =
                                    state.i18n.tr_fmt("ctx_time_point_fmt", &[("tc", &tc)]);
                                let set_a = state.i18n.tr("ctx_set_ab_a").to_string();
                                let set_b = state.i18n.tr("ctx_set_ab_b").to_string();
                                let clear_ab = state.i18n.tr("ctx_clear_ab").to_string();
                                let set_intro = state.i18n.tr("ctx_set_intro").to_string();
                                let set_outro = state.i18n.tr("ctx_set_outro").to_string();
                                let goto_lbl = state.i18n.tr("ctx_goto_time_dots").to_string();
                                let has_ab =
                                    state.ab_loop_a.is_some() || state.ab_loop_b.is_some();

                                ui.label(
                                    egui::RichText::new(format!("  {hdr}"))
                                        .size(FONT_XS)
                                        .monospace()
                                        .color(tokens.fg_muted),
                                );
                                menu_separator(ui, tokens);
                                if menu_item_row(
                                    ui,
                                    &mut state.icons,
                                    Some(IconKind::RepeatOne),
                                    &set_a,
                                    None,
                                    false,
                                    tokens,
                                )
                                .clicked()
                                {
                                    state.ab_loop_a = Some(t);
                                    if state.ab_loop_b.is_some_and(|b| b <= t + 0.2) {
                                        state.ab_loop_b = None;
                                    }
                                    let msg = state
                                        .i18n
                                        .tr_fmt("hud_ab_a_set_fmt", &[("tc", &tc)]);
                                    state.show_toast(msg);
                                    close_menu = true;
                                }
                                if menu_item_row(
                                    ui,
                                    &mut state.icons,
                                    Some(IconKind::RepeatOne),
                                    &set_b,
                                    None,
                                    false,
                                    tokens,
                                )
                                .clicked()
                                {
                                    if let Some(a) = state.ab_loop_a {
                                        if t > a + 0.2 {
                                            state.ab_loop_b = Some(t);
                                            let a_tc = format_timecode(a, false);
                                            let msg = state.i18n.tr_fmt(
                                                "hud_ab_loop_fmt",
                                                &[("a", &a_tc), ("b", &tc)],
                                            );
                                            state.show_toast(msg);
                                        } else {
                                            let msg =
                                                state.i18n.tr("hud_ab_b_invalid").to_string();
                                            state.show_toast_kind(msg, ToastKind::Warning, None);
                                        }
                                    } else {
                                        state.ab_loop_a = Some(0.0);
                                        if t > 0.2 {
                                            state.ab_loop_b = Some(t);
                                            let msg = state.i18n.tr_fmt(
                                                "hud_ab_loop_fmt",
                                                &[("a", "00:00"), ("b", &tc)],
                                            );
                                            state.show_toast(msg);
                                        } else {
                                            let msg =
                                                state.i18n.tr("hud_ab_b_invalid").to_string();
                                            state.show_toast_kind(msg, ToastKind::Warning, None);
                                        }
                                    }
                                    close_menu = true;
                                }
                                if menu_item_row_ex(
                                    ui,
                                    &mut state.icons,
                                    Some(IconKind::Close),
                                    &clear_ab,
                                    None,
                                    false,
                                    !has_ab,
                                    tokens,
                                )
                                .clicked()
                                {
                                    state.ab_loop_a = None;
                                    state.ab_loop_b = None;
                                    let msg = state.i18n.tr("hud_ab_cleared").to_string();
                                    state.show_toast(msg);
                                    close_menu = true;
                                }
                                menu_separator(ui, tokens);
                                if menu_item_row(
                                    ui,
                                    &mut state.icons,
                                    Some(IconKind::FastForward),
                                    &set_intro,
                                    None,
                                    false,
                                    tokens,
                                )
                                .clicked()
                                {
                                    state.ui.intro_skip_sec = Some(t);
                                    let msg = state
                                        .i18n
                                        .tr_fmt("hud_intro_set_fmt", &[("tc", &tc)]);
                                    state.show_toast(msg);
                                    close_menu = true;
                                }
                                if menu_item_row(
                                    ui,
                                    &mut state.icons,
                                    Some(IconKind::Next),
                                    &set_outro,
                                    None,
                                    false,
                                    tokens,
                                )
                                .clicked()
                                {
                                    state.ui.outro_skip_sec = Some(t);
                                    let msg = state
                                        .i18n
                                        .tr_fmt("hud_outro_set_fmt", &[("tc", &tc)]);
                                    state.show_toast(msg);
                                    close_menu = true;
                                }
                                menu_separator(ui, tokens);
                                if menu_item_row(
                                    ui,
                                    &mut state.icons,
                                    Some(IconKind::FastForward),
                                    &goto_lbl,
                                    Some(crate::theme::tokens::platform_chord("Ctrl+G", "Cmd+G")),
                                    false,
                                    tokens,
                                )
                                .clicked()
                                {
                                    state.goto_time_input.clear();
                                    state.show_goto_time = true;
                                    close_menu = true;
                                }
                            }
                        }
                    };
                    if needs_scroll {
                        ScrollArea::vertical()
                            .id_salt("candy_ctx_menu_scroll")
                            .max_width(inner_w)
                            .max_height((max_menu_h - 12.0).max(100.0))
                            .auto_shrink([false, true])
                            .show(ui, render_items);
                    } else {
                        render_items(ui);
                    }
                });
            crate::components::widgets::paint_top_specular_line(
                ui.painter(),
                frame_resp.response.rect,
                12.0,
                t,
                ctx.pixels_per_point(),
            );
        });

    let outside_click = ctx.input(|i| i.pointer.any_pressed())
        && ctx
            .input(|i| i.pointer.interact_pos())
            .is_some_and(|p| !resp.response.rect.contains(p));
    if close_menu || outside_click || ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
        state.ui.context_menu = None;
        if outside_click {
            state.ui.suppress_next_stage_click = true;
        }
    }
}
