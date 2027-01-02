//! Settings Modal (`egui 0.38.1`):
//! - `780 × 540`, `r: 16`, `l3_modal` + `l4_scrim`
//! - Full-height `196px` vertical `pill_track` left sidebar (`settings_title`, 6 `36px` nav items
//!   with smooth active pill indicator, bottom `vX.Y.Z · 便携版` + optional update status badge)
//! - Right `48px` header bar + scrollable collision-free `settings_group` / `settings_row_ex` cards
//!   with all 6 tabs (`通用`, `播放`, `影音`, `快捷键`, `文件关联`, `高级`).

use crate::components::icons::{IconKind, paint_icon_in_rect, toggle_switch, toggle_switch_ex};
use crate::components::widgets::{
    ButtonTone, dropdown_select, modal_header_bar, paint_candy_checkbox_in,
    paint_galley_centered_y, paint_text_centered_y, pill_group, primary_button, secondary_button,
    settings_group, settings_row, settings_row_ex, show_modal_dialog,
};
use crate::state::{PlayerState, SettingsTab, middle_elide_path};
use crate::theme::loader::I18nDict;
use crate::theme::tokens::{FONT_LG, FONT_MD, FONT_SM, FONT_XS, ThemeTokens, font_semibold};
use candy_core::associations::{AssocCategory, ExtensionMediaRole, FORMAT_CATALOG};
use candy_core::config::keymaps::{KeymapPreset, SHORTCUT_ACTIONS};
use candy_core::config::settings::{
    DecodeStrategy, FolderDropBehavior, GpuPreference, MouseClickAction, MouseWheelAction,
    OpenWindowBehavior, ScreenshotFormat, Settings, UiLanguage,
};
use candy_core::state::{AfterPlayAction, OsdStyle, PinMode};
use candy_network::updater::UpdateStage;
use egui::{
    Align, CornerRadius, FontId, Frame, Id, Key, Layout, Margin, Pos2, Rect, ScrollArea, Sense,
    Stroke, StrokeKind, Vec2,
};
use std::time::{Duration, Instant};

const SEEK_STEPS: &[u16] = &[3, 5, 10, 15, 30];
const SEEK_STEP_LABELS: &[&str] = &["3s", "5s", "10s", "15s", "30s"];

const AUDIO_DEVICE_KEYS: &[&str] = &["auto", "avr-earc", "usb-dac", "headphone"];

const SUB_FONT_KEYS: &[&str] = &["default", "hei", "kai", "song", "mono"];

pub fn render_settings_modal(
    state: &mut PlayerState,
    ctx: &egui::Context,
    stage_rect: Rect,
    tokens: &ThemeTokens,
) {
    let mut close = false;
    let total_w = 780.0f32.min((stage_rect.width() - 32.0).max(280.0)).round();
    let total_h = 540.0f32.min((stage_rect.height() - 32.0).max(180.0)).round();

    let (scrim_clicked, _) = show_modal_dialog(
        ctx,
        "candy_settings_modal",
        stage_rect,
        total_w,
        total_h,
        tokens,
        |ui| {
            ui.allocate_ui_with_layout(
                Vec2::new(total_w, total_h),
                Layout::left_to_right(Align::Min),
                |ui| {
                    ui.spacing_mut().item_spacing = Vec2::ZERO;

                    // 1. Left `196px` vertical `pill_track` Sidebar (shrinks cleanly on narrow windows)
                    let sidebar_w = if total_w < 540.0 {
                        (total_w * 0.34).clamp(108.0, 136.0).round()
                    } else {
                        196.0
                    };
                    ui.allocate_ui_with_layout(
                        Vec2::new(sidebar_w, total_h),
                        Layout::top_down(Align::Min),
                        |ui| {
                            ui.spacing_mut().item_spacing = Vec2::ZERO;
                            Frame::new()
                                .fill(tokens.pill_track)
                                .corner_radius(CornerRadius {
                                    nw: 15,
                                    sw: 15,
                                    ne: 0,
                                    se: 0,
                                })
                                .inner_margin(Margin {
                                    left: 10,
                                    right: 10,
                                    top: 14,
                                    bottom: 14,
                                })
                                .show(ui, |ui| {
                                    let inner_w = (sidebar_w - 20.0).max(80.0);
                                    let inner_h = (total_h - 28.0).max(120.0);
                                    ui.set_min_width(inner_w);
                                    ui.set_max_width(inner_w);
                                    ui.set_min_height(inner_h);
                                    ui.set_max_height(inner_h);
                                    ui.spacing_mut().item_spacing = Vec2::ZERO;

                                    // Title (`settings_title`, 14px semibold, px: 10, py: 2, mb: 10)
                                    let (title_r, _) = ui.allocate_exact_size(
                                        Vec2::new(inner_w, 22.0),
                                        Sense::hover(),
                                    );
                                    let clipped = ui.painter().with_clip_rect(title_r);
                                    paint_text_centered_y(
                                        ui,
                                        &clipped,
                                        title_r.left() + 10.0,
                                        title_r.center().y,
                                        Align::Min,
                                        state.i18n.tr("settings_title"),
                                        font_semibold(FONT_LG),
                                        tokens.fg_primary,
                                    );
                                    ui.add_space(10.0);

                                    let nav = [
                                        (
                                            SettingsTab::General,
                                            IconKind::TabWindow,
                                            state.i18n.tr("tab_general").to_string(),
                                        ),
                                        (
                                            SettingsTab::Playback,
                                            IconKind::TabPlayCircle,
                                            state.i18n.tr("tab_playback").to_string(),
                                        ),
                                        (
                                            SettingsTab::Av,
                                            IconKind::TabMonitorAv,
                                            state.i18n.tr("tab_av").to_string(),
                                        ),
                                        (
                                            SettingsTab::Hotkeys,
                                            IconKind::TabKeyboard,
                                            state.i18n.tr("tab_hotkeys").to_string(),
                                        ),
                                        (
                                            SettingsTab::Associations,
                                            IconKind::TabLink,
                                            state.i18n.tr("tab_assoc").to_string(),
                                        ),
                                        (
                                            SettingsTab::Advanced,
                                            IconKind::TabCode,
                                            state.i18n.tr("tab_advanced").to_string(),
                                        ),
                                    ];

                                    let footer_h = 28.0;
                                    let nav_avail_h = (inner_h - 32.0 - footer_h - 6.0).max(60.0);
                                    let nav_natural_h = (nav.len() as f32) * 40.0 - 4.0;
                                    let active_idx = nav
                                        .iter()
                                        .position(|(tab, _, _)| *tab == state.settings_tab)
                                        .unwrap_or(0);
                                    let stride = 40.0;
                                    let target_pill_y = (active_idx as f32) * stride;
                                    let anim_pill_y = crate::components::motion::animate_scalar(
                                        ctx,
                                        Id::unique("candy_settings_nav_pill_y"),
                                        target_pill_y,
                                        160.0,
                                    );

                                    let mut draw_nav = |ui: &mut egui::Ui| {
                                        let nav_top = ui.cursor().top();
                                        let nav_left = ui.cursor().left();
                                        let pill_rect = Rect::from_min_size(
                                            Pos2::new(nav_left, nav_top + anim_pill_y),
                                            Vec2::new(inner_w, 36.0),
                                        );
                                        ui.painter().rect_filled(
                                            pill_rect,
                                            CornerRadius::same(9),
                                            tokens.selected_row_bg,
                                        );
                                        ui.painter().rect_stroke(
                                            pill_rect,
                                            CornerRadius::same(9),
                                            Stroke::new(1.0, tokens.selected_row_border),
                                            StrokeKind::Inside,
                                        );

                                        for (idx, (tab, icon, label)) in nav.iter().enumerate() {
                                            let active = state.settings_tab == *tab;
                                            let (r, resp) = ui.allocate_exact_size(
                                                Vec2::new(inner_w, 36.0),
                                                Sense::click(),
                                            );
                                            if !active && resp.is_pointer_button_down_on() {
                                                ui.painter().rect_filled(
                                                    r,
                                                    CornerRadius::same(9),
                                                    tokens.row_pressed,
                                                );
                                            } else if !active && resp.hovered() {
                                                ui.painter().rect_filled(
                                                    r,
                                                    CornerRadius::same(9),
                                                    tokens.control_fill,
                                                );
                                            }
                                            let fg = if active {
                                                tokens.accent_primary_hover
                                            } else if resp.hovered() {
                                                tokens.fg_primary
                                            } else {
                                                tokens.fg_secondary
                                            };
                                            let ir = Rect::from_center_size(
                                                Pos2::new(r.left() + 18.5, r.center().y),
                                                Vec2::splat(16.0),
                                            );
                                            paint_icon_in_rect(
                                                ui,
                                                &mut state.icons,
                                                *icon,
                                                ir,
                                                15.0,
                                                fg,
                                            );
                                            let lbl_clip = Rect::from_min_max(
                                                Pos2::new(r.left() + 35.0, r.top()),
                                                Pos2::new(
                                                    (r.right() - 6.0).max(r.left() + 40.0),
                                                    r.bottom(),
                                                ),
                                            );
                                            let nav_font = if active {
                                                font_semibold(FONT_MD)
                                            } else {
                                                FontId::proportional(FONT_MD)
                                            };
                                            let disp =
                                                crate::components::widgets::truncate_text_to_width(
                                                    ui,
                                                    label,
                                                    nav_font.clone(),
                                                    lbl_clip.width(),
                                                );
                                            let clipped = ui.painter().with_clip_rect(lbl_clip);
                                            paint_text_centered_y(
                                                ui,
                                                &clipped,
                                                r.left() + 35.0,
                                                r.center().y,
                                                Align::Min,
                                                &disp,
                                                nav_font,
                                                fg,
                                            );
                                            if resp.hovered() {
                                                ctx.set_cursor_icon(egui::CursorIcon::PointingHand);
                                            }
                                            if resp.clicked() {
                                                state.settings_tab = *tab;
                                                state.ui.recording_hotkey_id = None;
                                                state.ui.hotkey_conflict_notice = None;
                                                if *tab == SettingsTab::Advanced {
                                                    state.refresh_advanced_caches();
                                                }
                                            }
                                            if idx + 1 < nav.len() {
                                                ui.add_space(4.0);
                                            }
                                        }
                                    };

                                    if nav_natural_h > nav_avail_h {
                                        ScrollArea::vertical()
                                            .id_salt("candy_settings_nav_scroll")
                                            .max_width(inner_w)
                                            .max_height(nav_avail_h)
                                            .auto_shrink([false, false])
                                            .show(ui, draw_nav);
                                    } else {
                                        draw_nav(ui);
                                    }

                                    // Bottom sidebar footer (`border_t`, `vX.Y.Z` or `vX.Y.Z · 便携版` + optional update pill)
                                    let rem_h = (ui.available_height() - footer_h).max(6.0);
                                    ui.add_space(rem_h);
                                    let (foot_r, _) = ui.allocate_exact_size(
                                        Vec2::new(inner_w, footer_h),
                                        Sense::hover(),
                                    );
                                    ui.painter().line_segment(
                                        [
                                            Pos2::new(foot_r.left(), foot_r.top() + 0.5),
                                            Pos2::new(foot_r.right(), foot_r.top() + 0.5),
                                        ],
                                        Stroke::new(1.0, tokens.border_subtle),
                                    );
                                    let mode_tag = if state.is_portable {
                                        format!(
                                            "v{} · {}",
                                            env!("CARGO_PKG_VERSION"),
                                            state.i18n.tr("portable_badge")
                                        )
                                    } else {
                                        format!("v{}", env!("CARGO_PKG_VERSION"))
                                    };
                                    let foot_cy = foot_r.top() + 18.0;
                                    let update_pill = match &state.ui.update_stage {
                                        UpdateStage::UpToDate { .. } => Some((
                                            tokens.accent_ok_bg,
                                            tokens.accent_ok,
                                            state.i18n.tr("latest_badge").to_string(),
                                        )),
                                        UpdateStage::Available { .. }
                                        | UpdateStage::ReadyToInstallOnExit { .. } => Some((
                                            tokens.accent_hdr_bg,
                                            tokens.accent_hdr,
                                            state.i18n.tr("update_available_badge").to_string(),
                                        )),
                                        _ => None,
                                    };
                                    let mut tag_right_lim = foot_r.right() - 6.0;
                                    if let Some((bg, fg, lbl)) = update_pill {
                                        let pill_font = FontId::proportional(FONT_XS);
                                        let g = ui.painter().layout_no_wrap(
                                            lbl.clone(),
                                            pill_font.clone(),
                                            fg,
                                        );
                                        let pw = (g.size().x + 12.0).ceil();
                                        let pr = Rect::from_center_size(
                                            Pos2::new(foot_r.right() - 6.0 - pw * 0.5, foot_cy),
                                            Vec2::new(pw, 18.0),
                                        );
                                        ui.painter().rect_filled(
                                            pr,
                                            CornerRadius::same(99),
                                            bg,
                                        );
                                        paint_galley_centered_y(
                                            ui,
                                            ui.painter(),
                                            pr.center().x,
                                            pr.center().y,
                                            Align::Center,
                                            &lbl,
                                            &pill_font,
                                            g,
                                            fg,
                                        );
                                        tag_right_lim = (pr.left() - 6.0).max(foot_r.left() + 24.0);
                                    }
                                    let tag_clip = Rect::from_min_max(
                                        Pos2::new(foot_r.left() + 8.0, foot_r.top()),
                                        Pos2::new(tag_right_lim, foot_r.bottom()),
                                    );
                                    let tag_font = FontId::proportional(FONT_XS);
                                    let disp_tag = crate::components::widgets::truncate_text_to_width(
                                        ui,
                                        &mode_tag,
                                        tag_font.clone(),
                                        tag_clip.width(),
                                    );
                                    let clipped = ui.painter().with_clip_rect(tag_clip);
                                    paint_text_centered_y(
                                        ui,
                                        &clipped,
                                        foot_r.left() + 8.0,
                                        foot_cy,
                                        Align::Min,
                                        &disp_tag,
                                        tag_font,
                                        tokens.fg_muted,
                                    );
                                });
                        },
                    );

                    // 1px vertical sidebar divider
                    let sx = ui.cursor().left();
                    ui.painter().line_segment(
                        [
                            Pos2::new(sx, ui.cursor().top()),
                            Pos2::new(sx, ui.cursor().top() + total_h),
                        ],
                        Stroke::new(1.0, tokens.border_subtle),
                    );

                    // 2. Right Pane (`48px` header + scrollable grouped cards)
                    let right_w = (total_w - sidebar_w).max(140.0);
                    ui.allocate_ui_with_layout(
                        Vec2::new(right_w, total_h),
                        Layout::top_down(Align::Min),
                        |ui| {
                            ui.set_min_width(right_w);
                            ui.set_max_width(right_w);
                            ui.set_min_height(total_h);
                            ui.set_max_height(total_h);
                            ui.spacing_mut().item_spacing = Vec2::ZERO;
                            let title = match state.settings_tab {
                                SettingsTab::General => state.i18n.tr("tab_general").to_string(),
                                SettingsTab::Playback => state.i18n.tr("tab_playback").to_string(),
                                SettingsTab::Av => state.i18n.tr("tab_av").to_string(),
                                SettingsTab::Hotkeys => state.i18n.tr("tab_hotkeys").to_string(),
                                SettingsTab::Associations => state.i18n.tr("tab_assoc").to_string(),
                                SettingsTab::Advanced => state.i18n.tr("tab_advanced").to_string(),
                            };
                            if modal_header_bar(ui, &mut state.icons, &title, tokens) {
                                close = true;
                            }

                            let tab_alpha = crate::components::motion::animate_tab_reveal(
                                ctx,
                                "candy_settings_tab_reveal",
                                state.settings_tab as u64,
                                150.0,
                            );

                            ScrollArea::vertical()
                                .id_salt(format!("candy_settings_scroll_{:?}", state.settings_tab))
                                .max_width(right_w)
                                .max_height(total_h - 48.0)
                                .auto_shrink([false, false])
                                .show(ui, |ui| {
                                    ui.multiply_opacity(tab_alpha);
                                    Frame::new()
                                        .inner_margin(Margin {
                                            left: 20,
                                            right: 20,
                                            top: 2,
                                            bottom: 22,
                                        })
                                        .show(ui, |ui| {
                                            let body_w = (right_w - 40.0).max(120.0);
                                            ui.set_min_width(body_w);
                                            ui.set_max_width(body_w);
                                            ui.spacing_mut().item_spacing = Vec2::ZERO;
                                            match state.settings_tab {
                                                SettingsTab::General => {
                                                    render_tab_general(state, ui, ctx, tokens)
                                                }
                                                SettingsTab::Playback => {
                                                    render_tab_playback(state, ui, tokens)
                                                }
                                                SettingsTab::Av => render_tab_av(state, ui, tokens),
                                                SettingsTab::Hotkeys => {
                                                    render_tab_hotkeys(state, ui, ctx, tokens)
                                                }
                                                SettingsTab::Associations => {
                                                    render_tab_associations(state, ui, tokens)
                                                }
                                                SettingsTab::Advanced => {
                                                    render_tab_advanced(state, ui, ctx, tokens)
                                                }
                                            }
                                        });
                                });
                        },
                    );
                },
            );
        },
    );

    if scrim_clicked || close {
        state.show_settings = false;
        state.ui.recording_hotkey_id = None;
        state.ui.hotkey_conflict_notice = None;
    }
}

/// Tab 1 — General (`crates/candy-ui/src/settings/tab_general.rs` 1:1).
fn render_tab_general(
    state: &mut PlayerState,
    ui: &mut egui::Ui,
    ctx: &egui::Context,
    tokens: &ThemeTokens,
) {
    let grp_appearance = state.i18n.tr("set_grp_appearance").to_string();
    let lbl_lang = state.i18n.tr("set_lang").to_string();
    let lbl_lang_sys = state.i18n.tr("lang_system").to_string();

    settings_group(ui, &grp_appearance, tokens, |ui| {
        let langs = [
            UiLanguage::System,
            UiLanguage::ZhCn,
            UiLanguage::ZhTw,
            UiLanguage::En,
            UiLanguage::Ja,
        ];
        let labels = [
            lbl_lang_sys.as_str(),
            "简体中文",
            "繁體中文",
            "English",
            "日本語",
        ];
        let cur = langs
            .iter()
            .position(|l| *l == state.settings.general.language)
            .unwrap_or(0);
        settings_row(ui, &lbl_lang, None, true, tokens, |ui| {
            if let Some(idx) =
                dropdown_select(ui, &mut state.icons, "set_lang", &labels, cur, 156.0, tokens)
            {
                state.set_language(langs[idx]);
            }
        });
    });

    let grp_win = state.i18n.tr("set_grp_window").to_string();
    let lbl_open_win = state.i18n.tr("set_open_win").to_string();
    let lbl_pin = state.i18n.tr("set_pin_mode").to_string();
    let lbl_snap = state.i18n.tr("set_edge_snap").to_string();
    let hint_snap = state.i18n.tr("set_edge_snap_hint").to_string();
    let lbl_chrome = state.i18n.tr("set_chrome_lock").to_string();
    let hint_chrome = state.i18n.tr("set_chrome_lock_hint").to_string();

    let o_fit_win = state.i18n.tr("opt_win_fit_window").to_string();
    let o_fit_med = state.i18n.tr("opt_win_fit_media").to_string();
    let o_fit_fix = state.i18n.tr("opt_win_fixed_width").to_string();
    let lbl_rem_geom = state.i18n.tr("set_remember_geom").to_string();
    let hint_rem_geom = state.i18n.tr("set_remember_geom_hint").to_string();
    let o_pin_off = state.i18n.tr("opt_pin_off").to_string();
    let o_pin_play = state.i18n.tr("opt_pin_playing").to_string();
    let o_pin_always = state.i18n.tr("opt_pin_always").to_string();
    let lbl_multi = state.i18n.tr("set_multi_instance").to_string();
    let hint_multi = state.i18n.tr("set_multi_instance_hint").to_string();

    let (beh_idx, open_win_hint_key) = match state.settings.general.open_window_behavior {
        OpenWindowBehavior::KeepWindow => (0, "opt_win_fit_window_hint"),
        OpenWindowBehavior::FitVideo => (1, "opt_win_fit_media_hint"),
        OpenWindowBehavior::FitAspect => (2, "opt_win_fixed_width_hint"),
    };
    let open_win_hint = state.i18n.tr(open_win_hint_key).to_string();

    settings_group(ui, &grp_win, tokens, |ui| {
        settings_row(ui, &lbl_open_win, Some(&open_win_hint), false, tokens, |ui| {
            if let Some(i) = pill_group(
                ui,
                &[o_fit_win.as_str(), o_fit_med.as_str(), o_fit_fix.as_str()],
                Some(beh_idx),
                tokens,
            ) {
                state.settings.general.open_window_behavior = match i {
                    0 => OpenWindowBehavior::KeepWindow,
                    1 => OpenWindowBehavior::FitVideo,
                    _ => OpenWindowBehavior::FitAspect,
                };
                state.save_settings();
                state.request_auto_fit_video();
            }
        });
        settings_row(
            ui,
            &lbl_rem_geom,
            Some(&hint_rem_geom),
            false,
            tokens,
            |ui| {
                if toggle_switch(ui, &mut state.settings.general.remember_window_geometry, tokens)
                    .clicked()
                {
                    state.save_settings();
                }
            },
        );
        let pin_idx = match state.settings.general.pin_mode {
            PinMode::Off => 0,
            PinMode::WhilePlaying => 1,
            PinMode::Always => 2,
        };
        settings_row(ui, &lbl_pin, None, false, tokens, |ui| {
            if let Some(i) = pill_group(
                ui,
                &[o_pin_off.as_str(), o_pin_play.as_str(), o_pin_always.as_str()],
                Some(pin_idx),
                tokens,
            ) {
                state.settings.general.pin_mode = match i {
                    0 => PinMode::Off,
                    1 => PinMode::WhilePlaying,
                    _ => PinMode::Always,
                };
                state.pin_mode = state.settings.general.pin_mode;
                state.sync_window_always_on_top(ctx, false);
                state.save_settings();
            }
        });
        settings_row(ui, &lbl_snap, Some(&hint_snap), false, tokens, |ui| {
            if toggle_switch(ui, &mut state.settings.general.edge_snap, tokens).clicked() {
                candy_platform::video_host::set_global_edge_snap(state.settings.general.edge_snap);
                state.save_settings();
            }
        });
        settings_row(ui, &lbl_chrome, Some(&hint_chrome), false, tokens, |ui| {
            if toggle_switch(ui, &mut state.settings.general.chrome_always_visible, tokens)
                .clicked()
            {
                state.save_settings();
            }
        });
        settings_row(
            ui,
            &lbl_multi,
            Some(&hint_multi),
            true,
            tokens,
            |ui| {
                if toggle_switch(ui, &mut state.settings.general.allow_multi_instance, tokens)
                    .clicked()
                {
                    state.save_settings();
                }
            },
        );
    });

    let grp_privacy = state.i18n.tr("set_grp_privacy").to_string();
    let lbl_stealth = state.i18n.tr("set_stealth").to_string();
    let hint_stealth = state.i18n.tr("set_stealth_hint").to_string();
    let lbl_boss = state.i18n.tr("set_boss_key").to_string();
    let hint_boss = state.i18n.tr("set_boss_key_hint").to_string();
    let lbl_clear = state.i18n.tr("set_clear_exit").to_string();
    let hint_clear = state.i18n.tr("set_clear_exit_hint").to_string();

    settings_group(ui, &grp_privacy, tokens, |ui| {
        settings_row(ui, &lbl_stealth, Some(&hint_stealth), false, tokens, |ui| {
            if toggle_switch(ui, &mut state.settings.general.stealth_mode, tokens).clicked() {
                if state.settings.general.stealth_mode {
                    state.stealth_armed = true;
                } else {
                    state.stealth_armed = false;
                    state.stealth_hidden = false;
                }
                state.save_settings();
            }
        });
        settings_row(ui, &lbl_boss, Some(&hint_boss), false, tokens, |ui| {
            if toggle_switch(ui, &mut state.settings.general.boss_key_enabled, tokens).clicked() {
                state.save_settings();
            }
        });
        settings_row(ui, &lbl_clear, Some(&hint_clear), true, tokens, |ui| {
            if toggle_switch(ui, &mut state.settings.general.clear_history_on_exit, tokens)
                .clicked()
            {
                state.save_settings();
            }
        });
    });

    let grp_update = state.i18n.tr("set_grp_update").to_string();
    let lbl_auto_upd = state.i18n.tr("set_auto_update").to_string();
    let lbl_cur_ver = format!(
        "{} v{}",
        state.i18n.tr("set_cur_version"),
        env!("CARGO_PKG_VERSION")
    );
    let (update_hint, checking_updates) = match &state.ui.update_stage {
        UpdateStage::Idle { .. } => (state.i18n.tr("update_idle_hint").to_string(), false),
        UpdateStage::Checking { .. } => (state.i18n.tr("update_checking_hint").to_string(), true),
        UpdateStage::UpToDate { .. } => (state.i18n.tr("set_cur_version_hint").to_string(), false),
        UpdateStage::Available { version, .. } => (
            state.i18n.tr_fmt("update_found_fmt", &[("version", version)]),
            false,
        ),
        UpdateStage::Downloading { version, progress } => {
            let pct = format!("{:.0}", progress * 100.0);
            (
                state.i18n.tr_fmt(
                    "update_downloading_fmt",
                    &[("version", version), ("pct", &pct)],
                ),
                true,
            )
        }
        UpdateStage::ReadyToInstallOnExit { version, .. } => (
            state.i18n.tr_fmt("update_ready_fmt", &[("version", version)]),
            false,
        ),
        UpdateStage::VerificationFailed { reason } => {
            let localized = match reason.as_str() {
                "unconfigured" => state.i18n.tr("update_err_unconfigured").to_string(),
                "insecure_url" => state.i18n.tr("update_err_insecure").to_string(),
                "unreachable" => state.i18n.tr("update_err_unreachable").to_string(),
                "aborted" => state.i18n.tr("update_err_aborted").to_string(),
                other => other.to_string(),
            };
            (localized, false)
        }
    };
    let btn_upd_lbl = if checking_updates {
        state.i18n.tr("update_checking_btn").to_string()
    } else {
        state.i18n.tr("set_check_update").to_string()
    };

    settings_group(ui, &grp_update, tokens, |ui| {
        settings_row(ui, &lbl_auto_upd, None, false, tokens, |ui| {
            if toggle_switch(
                ui,
                &mut state.settings.general.auto_install_updates_on_exit,
                tokens,
            )
            .clicked()
            {
                state.save_settings();
            }
        });
        settings_row(ui, &lbl_cur_ver, Some(&update_hint), true, tokens, |ui| {
            if secondary_button(ui, &btn_upd_lbl, ButtonTone::Normal, checking_updates, tokens)
                .clicked()
            {
                state.start_update_check(ctx);
            }
        });
    });
}

/// Tab 2 — Playback (`crates/candy-ui/src/settings/tab_playback.rs` 1:1).
fn render_tab_playback(state: &mut PlayerState, ui: &mut egui::Ui, tokens: &ThemeTokens) {
    let grp_habits = state.i18n.tr("set_grp_habits").to_string();
    let lbl_resume = state.i18n.tr("set_resume").to_string();
    let hint_resume = state.i18n.tr("set_resume_hint").to_string();
    let lbl_siblings = state.i18n.tr("set_siblings").to_string();
    let hint_siblings = state.i18n.tr("set_siblings_hint").to_string();
    let lbl_keep_speed = state.i18n.tr("set_keep_speed").to_string();
    let hint_keep_speed = state.i18n.tr("set_keep_speed_hint").to_string();
    let lbl_after_play = state.i18n.tr("set_after_play").to_string();
    let hint_after_play = state.i18n.tr("set_after_play_hint").to_string();

    settings_group(ui, &grp_habits, tokens, |ui| {
        settings_row(ui, &lbl_resume, Some(&hint_resume), false, tokens, |ui| {
            if toggle_switch(ui, &mut state.settings.playback.resume_playback, tokens).clicked() {
                state.save_settings();
            }
        });
        settings_row(ui, &lbl_siblings, Some(&hint_siblings), false, tokens, |ui| {
            if toggle_switch(ui, &mut state.settings.playback.auto_queue_siblings, tokens).clicked()
            {
                state.save_settings();
            }
        });
        let f_idx = match state.settings.playback.folder_drop_behavior {
            FolderDropBehavior::Ask => 0,
            FolderDropBehavior::IncludeSubfolders => 1,
            FolderDropBehavior::CurrentOnly => 2,
        };
        let lbl_folder_drop = state.i18n.tr("set_folder_drop").to_string();
        let hint_folder_drop = state.i18n.tr("set_folder_drop_hint").to_string();
        let o_f_ask = state.i18n.tr("opt_folder_ask").to_string();
        let o_f_sub = state.i18n.tr("opt_folder_sub").to_string();
        let o_f_dir = state.i18n.tr("opt_folder_direct").to_string();
        settings_row(
            ui,
            &lbl_folder_drop,
            Some(&hint_folder_drop),
            false,
            tokens,
            |ui| {
                if let Some(i) = pill_group(
                    ui,
                    &[o_f_ask.as_str(), o_f_sub.as_str(), o_f_dir.as_str()],
                    Some(f_idx),
                    tokens,
                ) {
                    state.settings.playback.folder_drop_behavior = match i {
                        0 => FolderDropBehavior::Ask,
                        1 => FolderDropBehavior::IncludeSubfolders,
                        _ => FolderDropBehavior::CurrentOnly,
                    };
                    state.save_settings();
                }
            },
        );
        settings_row(
            ui,
            &lbl_keep_speed,
            Some(&hint_keep_speed),
            false,
            tokens,
            |ui| {
                if toggle_switch(
                    ui,
                    &mut state.settings.playback.keep_speed_across_episodes,
                    tokens,
                )
                .clicked()
                {
                    state.save_settings();
                }
            },
        );
        let after_idx = match state.ui.after_play_action {
            AfterPlayAction::None => 0,
            AfterPlayAction::QuitPlayer => 1,
            AfterPlayAction::SystemSleep => 2,
            AfterPlayAction::LockScreen => 3,
            AfterPlayAction::Shutdown => 4,
        };
        let a_none = state.i18n.tr("opt_no_action").to_string();
        let a_quit = state.i18n.tr("after_play_quit").to_string();
        let a_sleep = state.i18n.tr("after_play_sleep").to_string();
        let a_lock = state.i18n.tr("after_play_lock").to_string();
        let a_shut = state.i18n.tr("after_play_shutdown").to_string();
        settings_row(
            ui,
            &lbl_after_play,
            Some(&hint_after_play),
            true,
            tokens,
            |ui| {
                if let Some(i) = pill_group(
                    ui,
                    &[
                        a_none.as_str(),
                        a_quit.as_str(),
                        a_sleep.as_str(),
                        a_lock.as_str(),
                        a_shut.as_str(),
                    ],
                    Some(after_idx),
                    tokens,
                ) {
                    state.ui.after_play_action = match i {
                        0 => AfterPlayAction::None,
                        1 => AfterPlayAction::QuitPlayer,
                        2 => AfterPlayAction::SystemSleep,
                        3 => AfterPlayAction::LockScreen,
                        _ => AfterPlayAction::Shutdown,
                    };
                }
            },
        );
    });

    let grp_ctrl = state.i18n.tr("set_grp_control").to_string();
    let lbl_seek_fwd = state.i18n.tr("set_seek_fwd").to_string();
    let lbl_seek_back = state.i18n.tr("set_seek_back").to_string();
    let lbl_pause_frame = state.i18n.tr("set_pause_frame").to_string();
    let hint_pause_frame = state.i18n.tr("set_pause_frame_hint").to_string();
    let lbl_scrub = state.i18n.tr("set_scrub_preview").to_string();
    let hint_scrub = state.i18n.tr("set_scrub_preview_hint").to_string();
    let lbl_osd = state.i18n.tr("set_osd_style").to_string();
    let o_osd_rich = state.i18n.tr("opt_osd_rich").to_string();
    let o_osd_text = state.i18n.tr("opt_osd_text").to_string();
    let o_osd_off = state.i18n.tr("opt_osd_off").to_string();
    let lbl_click_pause = state.i18n.tr("set_click_pause").to_string();
    let hint_click_pause = state.i18n.tr("set_click_pause_hint").to_string();
    let lbl_unplug = state.i18n.tr("set_unplug_pause").to_string();
    let hint_unplug = state.i18n.tr("set_unplug_pause_hint").to_string();
    let lbl_pause_min = state.i18n.tr("set_pause_minimize").to_string();
    let hint_pause_min = state.i18n.tr("set_pause_minimize_hint").to_string();

    settings_group(ui, &grp_ctrl, tokens, |ui| {
        let fwd_idx = SEEK_STEPS
            .iter()
            .position(|&s| s == state.settings.playback.seek_forward_secs)
            .unwrap_or(1);
        settings_row(ui, &lbl_seek_fwd, None, false, tokens, |ui| {
            if let Some(i) = pill_group(ui, SEEK_STEP_LABELS, Some(fwd_idx), tokens) {
                state.settings.playback.seek_forward_secs = SEEK_STEPS[i];
                state.save_settings();
            }
        });
        let bwd_idx = SEEK_STEPS
            .iter()
            .position(|&s| s == state.settings.playback.seek_backward_secs)
            .unwrap_or(1);
        settings_row(ui, &lbl_seek_back, None, false, tokens, |ui| {
            if let Some(i) = pill_group(ui, SEEK_STEP_LABELS, Some(bwd_idx), tokens) {
                state.settings.playback.seek_backward_secs = SEEK_STEPS[i];
                state.save_settings();
            }
        });
        settings_row(
            ui,
            &lbl_pause_frame,
            Some(&hint_pause_frame),
            false,
            tokens,
            |ui| {
                if toggle_switch(
                    ui,
                    &mut state.settings.playback.pause_arrow_frame_step,
                    tokens,
                )
                .clicked()
                {
                    state.save_settings();
                }
            },
        );
        settings_row(
            ui,
            &lbl_scrub,
            Some(&hint_scrub),
            false,
            tokens,
            |ui| {
                if toggle_switch(ui, &mut state.settings.playback.scrub_thumbnails, tokens).clicked()
                {
                    if !state.settings.playback.scrub_thumbnails {
                        state.ui.scrub_thumb_cache.clear();
                        state.ui.scrub_thumb_inflight.clear();
                        state.ui.scrub_thumb_failed.clear();
                    }
                    state.save_settings();
                }
            },
        );
        let osd_idx = match state.settings.playback.osd_style {
            OsdStyle::CompactGraphic => 0,
            OsdStyle::MinimalText => 1,
            OsdStyle::Off => 2,
        };
        settings_row(ui, &lbl_osd, None, false, tokens, |ui| {
            if let Some(i) = pill_group(
                ui,
                &[o_osd_rich.as_str(), o_osd_text.as_str(), o_osd_off.as_str()],
                Some(osd_idx),
                tokens,
            ) {
                state.settings.playback.osd_style = match i {
                    0 => OsdStyle::CompactGraphic,
                    1 => OsdStyle::MinimalText,
                    _ => OsdStyle::Off,
                };
                state.save_settings();
            }
        });
        let mut click_to_pause = state.settings.playback.click_canvas_to_pause
            || state.settings.playback.mouse_left_click == MouseClickAction::TogglePlayPause;
        settings_row(
            ui,
            &lbl_click_pause,
            Some(&hint_click_pause),
            false,
            tokens,
            |ui| {
                if toggle_switch(ui, &mut click_to_pause, tokens).clicked() {
                    state.settings.playback.click_canvas_to_pause = click_to_pause;
                    state.settings.playback.mouse_left_click = if click_to_pause {
                        MouseClickAction::TogglePlayPause
                    } else {
                        MouseClickAction::DragWindow
                    };
                    state.save_settings();
                }
            },
        );
        settings_row(ui, &lbl_unplug, Some(&hint_unplug), false, tokens, |ui| {
            if toggle_switch(
                ui,
                &mut state.settings.playback.pause_on_headphone_unplug,
                tokens,
            )
            .clicked()
            {
                state.save_settings();
            }
        });
        settings_row(
            ui,
            &lbl_pause_min,
            Some(&hint_pause_min),
            true,
            tokens,
            |ui| {
                if toggle_switch(
                    ui,
                    &mut state.settings.playback.pause_on_minimize_or_lock,
                    tokens,
                )
                .clicked()
                {
                    state.save_settings();
                }
            },
        );
    });

    let grp_shot = state.i18n.tr("set_grp_shot").to_string();
    let lbl_shot_sub = state.i18n.tr("set_shot_sub").to_string();
    let lbl_shot_fmt = state.i18n.tr("set_shot_fmt").to_string();
    let lbl_shot_dir = state.i18n.tr("set_shot_dir").to_string();
    let lbl_def = state.i18n.tr("opt_default").to_string();
    let lbl_open = state.i18n.tr("action_open").to_string();
    let lbl_chg_dir = state.i18n.tr("action_change_dir").to_string();
    let shot_dir_display = middle_elide_path(&state.screenshot_dir_path().to_string_lossy(), 42);
    let has_custom_shot_dir = state.settings.playback.screenshot_dir.is_some();

    settings_group(ui, &grp_shot, tokens, |ui| {
        settings_row(ui, &lbl_shot_sub, None, false, tokens, |ui| {
            if toggle_switch(
                ui,
                &mut state.settings.playback.screenshot_include_subtitles,
                tokens,
            )
            .clicked()
            {
                state.save_settings();
            }
        });
        let fmt_idx =
            usize::from(state.settings.playback.screenshot_format == ScreenshotFormat::Jpeg);
        settings_row(ui, &lbl_shot_fmt, None, false, tokens, |ui| {
            if let Some(i) = pill_group(ui, &["PNG", "JPEG"], Some(fmt_idx), tokens) {
                state.settings.playback.screenshot_format = if i == 0 {
                    ScreenshotFormat::PngLossless
                } else {
                    ScreenshotFormat::Jpeg
                };
                state.save_settings();
            }
        });
        settings_row(
            ui,
            &lbl_shot_dir,
            Some(&shot_dir_display),
            true,
            tokens,
            |ui| {
                ui.spacing_mut().item_spacing.x = 6.0;
                // Right-to-left emit order so visually L->R: [Change] [Open] [Default]
                if has_custom_shot_dir
                    && secondary_button(ui, &lbl_def, ButtonTone::Normal, false, tokens).clicked()
                {
                    state.settings.playback.screenshot_dir = None;
                    state.save_settings();
                    state.show_toast("已恢复默认截图目录");
                }
                if secondary_button(ui, &lbl_open, ButtonTone::Normal, false, tokens).clicked() {
                    let dir = state.resolved_screenshot_dir();
                    let _ = state.platform.open_directory(&dir);
                }
                if secondary_button(ui, &lbl_chg_dir, ButtonTone::Normal, false, tokens).clicked() {
                    state.pick_screenshot_dir();
                }
            },
        );
    });
}

/// Tab 3 — Audio & Video (`crates/candy-ui/src/settings/tab_av.rs` 1:1).
fn render_tab_av(state: &mut PlayerState, ui: &mut egui::Ui, tokens: &ThemeTokens) {
    let grp_hdr = state.i18n.tr("set_grp_hdr").to_string();
    let lbl_hdr_dim = state.i18n.tr("set_hdr_dim").to_string();
    #[cfg(target_os = "windows")]
    let lbl_sdr_fix = state.i18n.tr("set_sdr_gamma_fix").to_string();
    #[cfg(target_os = "windows")]
    let hint_sdr_fix = state.i18n.tr("set_sdr_gamma_fix_hint").to_string();
    #[cfg(any(target_os = "windows", target_os = "macos"))]
    let (lbl_hdr_calib, btn_hdr_calib) = if cfg!(target_os = "macos") {
        (
            state.i18n.tr("set_mac_hdr_calib").to_string(),
            state.i18n.tr("set_open_mac_hdr_calib").to_string(),
        )
    } else {
        (
            state.i18n.tr("set_win_hdr_calib").to_string(),
            state.i18n.tr("set_open_hdr_calib").to_string(),
        )
    };

    let opt_hdr_dim = state.i18n.tr("opt_hdr_dim").to_string();
    let opt_hdr_std = state.i18n.tr("opt_hdr_std").to_string();
    settings_group(ui, &grp_hdr, tokens, |ui| {
        let dim_idx = usize::from(!state.settings.av.hdr_ui_dim_120nit);
        let dim_is_last = !cfg!(any(target_os = "windows", target_os = "macos"));
        settings_row(ui, &lbl_hdr_dim, None, dim_is_last, tokens, |ui| {
            if let Some(i) = pill_group(
                ui,
                &[opt_hdr_dim.as_str(), opt_hdr_std.as_str()],
                Some(dim_idx),
                tokens,
            ) {
                state.settings.av.hdr_ui_dim_120nit = i == 0;
                state.apply_engine_smart_policy();
                state.save_settings();
            }
        });
        #[cfg(target_os = "windows")]
        settings_row(ui, &lbl_sdr_fix, Some(&hint_sdr_fix), false, tokens, |ui| {
            if toggle_switch(ui, &mut state.settings.av.sdr_gamma_fix_on_hdr, tokens).clicked() {
                state.apply_engine_smart_policy();
                state.save_settings();
            }
        });
        #[cfg(any(target_os = "windows", target_os = "macos"))]
        settings_row(ui, &lbl_hdr_calib, None, true, tokens, |ui| {
            if secondary_button(ui, &btn_hdr_calib, ButtonTone::Normal, false, tokens).clicked() {
                let _ = state.platform.open_os_hdr_calibration_tool();
            }
        });
    });

    let grp_audio = state.i18n.tr("set_grp_audio").to_string();
    let lbl_audio_dev = state.i18n.tr("set_audio_dev").to_string();
    let lbl_hdmi = state.i18n.tr("set_hdmi_pass").to_string();
    let hint_hdmi = state.i18n.tr("set_hdmi_pass_hint").to_string();
    let lbl_bp = state.i18n.tr("set_bit_perfect").to_string();
    let hint_bp = state.i18n.tr("set_bit_perfect_hint").to_string();
    let lbl_rg = state.i18n.tr("set_replaygain").to_string();
    let hint_rg = state.i18n.tr("set_replaygain_hint").to_string();

    let opt_dev_def = state.i18n.tr("opt_default").to_string();
    let opt_dev_hp = state.i18n.tr("opt_headphones").to_string();

    settings_group(ui, &grp_audio, tokens, |ui| {
        let dev_idx = AUDIO_DEVICE_KEYS
            .iter()
            .position(|k| *k == state.settings.av.audio_device.as_str())
            .unwrap_or(0);
        let dev_labels: [&str; 4] = [
            opt_dev_def.as_str(),
            "HDMI AVR",
            "USB DAC",
            opt_dev_hp.as_str(),
        ];
        settings_row(ui, &lbl_audio_dev, None, false, tokens, |ui| {
            if let Some(i) = pill_group(ui, &dev_labels, Some(dev_idx), tokens) {
                state.settings.av.audio_device = AUDIO_DEVICE_KEYS[i].to_string();
                state.apply_engine_smart_policy();
                state.save_settings();
            }
        });
        settings_row(ui, &lbl_hdmi, Some(&hint_hdmi), false, tokens, |ui| {
            if toggle_switch(ui, &mut state.settings.av.hdmi_passthrough, tokens).clicked() {
                state.apply_engine_smart_policy();
                state.save_settings();
            }
        });
        settings_row(ui, &lbl_bp, Some(&hint_bp), false, tokens, |ui| {
            if toggle_switch(ui, &mut state.settings.av.exclusive_bit_perfect, tokens).clicked() {
                state.apply_engine_smart_policy();
                state.save_settings();
            }
        });
        let exclusive = state.settings.av.exclusive_bit_perfect;
        settings_row_ex(
            ui,
            "set_replaygain",
            &lbl_rg,
            Some(&hint_rg),
            exclusive,
            true,
            tokens,
            |ui| {
                let mut vis_checked = state.settings.av.replay_gain && !exclusive;
                if toggle_switch_ex(ui, &mut vis_checked, exclusive, tokens).clicked() {
                    state.settings.av.replay_gain = vis_checked;
                    state.apply_engine_smart_policy();
                    state.save_settings();
                }
            },
        );
    });

    let grp_sub = state.i18n.tr("set_grp_sub").to_string();
    let lbl_sub_font = state.i18n.tr("set_sub_font").to_string();
    let lbl_sandbox = state.i18n.tr("set_sandbox_fonts").to_string();
    let hint_sandbox = state.i18n.tr("set_sandbox_fonts_hint").to_string();
    let lbl_ass = state.i18n.tr("set_ass_policy").to_string();
    let lbl_smart = state.i18n.tr("set_smart_auto").to_string();
    let hint_smart = state.i18n.tr("set_smart_auto_hint").to_string();
    let lbl_gyro = state.i18n.tr("set_gyro").to_string();
    let hint_gyro = state.i18n.tr("set_gyro_hint").to_string();
    let f_auto = state.i18n.tr("sub_font_auto").to_string();
    let f_sans = state.i18n.tr("sub_font_sans").to_string();
    let f_kai = state.i18n.tr("sub_font_kai").to_string();
    let f_serif = state.i18n.tr("sub_font_serif").to_string();
    let f_mono = state.i18n.tr("sub_font_mono").to_string();

    settings_group(ui, &grp_sub, tokens, |ui| {
        let font_idx = SUB_FONT_KEYS
            .iter()
            .position(|k| *k == state.settings.av.subtitle_font_preset.as_str())
            .unwrap_or(0);
        let font_labels: [&str; 5] = [
            f_auto.as_str(),
            f_sans.as_str(),
            f_kai.as_str(),
            f_serif.as_str(),
            f_mono.as_str(),
        ];
        settings_row(ui, &lbl_sub_font, None, false, tokens, |ui| {
            if let Some(i) = pill_group(ui, &font_labels, Some(font_idx), tokens) {
                state.settings.av.subtitle_font_preset = SUB_FONT_KEYS[i].to_string();
                state.apply_engine_smart_policy();
                state.save_settings();
            }
        });
        settings_row(ui, &lbl_sandbox, Some(&hint_sandbox), false, tokens, |ui| {
            if toggle_switch(ui, &mut state.settings.av.auto_load_sibling_fonts, tokens).clicked() {
                state.save_settings();
            }
        });
        let ass_idx = usize::from(state.settings.av.ass_override_default);
        let opt_ass_keep = state.i18n.tr("opt_ass_keep").to_string();
        let opt_ass_override = state.i18n.tr("opt_ass_override").to_string();
        settings_row(ui, &lbl_ass, None, false, tokens, |ui| {
            if let Some(i) = pill_group(
                ui,
                &[opt_ass_keep.as_str(), opt_ass_override.as_str()],
                Some(ass_idx),
                tokens,
            ) {
                state.settings.av.ass_override_default = i == 1;
                state.apply_engine_smart_policy();
                state.save_settings();
            }
        });
        settings_row(ui, &lbl_smart, Some(&hint_smart), false, tokens, |ui| {
            if toggle_switch(ui, &mut state.settings.av.smart_auto_adapt, tokens).clicked() {
                state.apply_engine_smart_policy();
                state.save_settings();
            }
        });
        settings_row(ui, &lbl_gyro, Some(&hint_gyro), true, tokens, |ui| {
            if toggle_switch(ui, &mut state.settings.av.gyro_stabilization, tokens).clicked() {
                state.save_settings();
            }
        });
    });
}

/// Tab 4 — Hotkeys (`crates/candy-ui/src/settings/tab_hotkeys.rs` 1:1).
fn render_tab_hotkeys(
    state: &mut PlayerState,
    ui: &mut egui::Ui,
    ctx: &egui::Context,
    tokens: &ThemeTokens,
) {
    // Capture keypress when actively recording a custom hotkey (Esc cancels, unmodified Backspace/Delete unbinds, conflict checks!)
    let was_recording_at_start = state.ui.recording_hotkey_id.is_some();
    if let Some(rec_id) = state.ui.recording_hotkey_id.clone() {
        let bare_unbind = ctx.input(|i| {
            let m = i.modifiers;
            !m.ctrl
                && !m.alt
                && !m.shift
                && !m.mac_cmd
                && (i.key_pressed(Key::Backspace) || i.key_pressed(Key::Delete))
        });
        if ctx.input(|i| i.key_pressed(Key::Escape)) {
            state.ui.recording_hotkey_id = None;
            state.ui.hotkey_conflict_notice = None;
        } else if bare_unbind {
            state.keymaps.bind_custom(&rec_id, "");
            state.save_settings();
            state.ui.recording_hotkey_id = None;
            state.ui.hotkey_conflict_notice = None;
            let msg = state.i18n.tr("hud_hotkey_unbound").to_string();
            state.show_toast(msg);
        } else if let Some(chord) = capture_pressed_chord(ctx) {
            let target_action = SHORTCUT_ACTIONS
                .iter()
                .find(|s| s.id == rec_id)
                .map(|s| s.action);
            if let Some(action) = target_action
                && let Some(conflict_lbl) =
                    state
                        .keymaps
                        .find_conflict(state.settings.keymap_preset, action, &chord)
            {
                state.ui.hotkey_conflict_notice =
                    Some(format!("键位 {chord} 已被「{conflict_lbl}」占用，请换一个按键"));
            } else {
                state.keymaps.bind_custom(&rec_id, chord);
                state.save_settings();
                state.ui.recording_hotkey_id = None;
                state.ui.hotkey_conflict_notice = None;
            }
        }
    }

    let grp_mouse = state.i18n.tr("set_grp_mouse").to_string();
    let lbl_left = state.i18n.tr("set_mouse_left").to_string();
    let lbl_dbl = state.i18n.tr("set_mouse_dbl").to_string();
    let lbl_mid = state.i18n.tr("set_mouse_mid").to_string();
    let lbl_wheel = state.i18n.tr("set_mouse_wheel").to_string();
    let opt_drag = state.i18n.tr("opt_drag_window").to_string();
    let opt_play_pause = state.i18n.tr("opt_play_pause").to_string();
    let opt_none = state.i18n.tr("opt_no_action").to_string();
    let opt_fullscreen = state.i18n.tr("opt_fullscreen").to_string();
    let opt_mute = state.i18n.tr("opt_mute").to_string();
    let opt_volume = state.i18n.tr("opt_volume").to_string();
    let opt_seek = state.i18n.tr("opt_seek").to_string();

    settings_group(ui, &grp_mouse, tokens, |ui| {
        let effective_left = if state.settings.playback.click_canvas_to_pause {
            MouseClickAction::TogglePlayPause
        } else {
            state.settings.playback.mouse_left_click
        };
        let click_idx = match effective_left {
            MouseClickAction::DragWindow => 0,
            MouseClickAction::TogglePlayPause => 1,
            _ => 2,
        };
        settings_row(ui, &lbl_left, None, false, tokens, |ui| {
            if let Some(i) = pill_group(
                ui,
                &[
                    opt_drag.as_str(),
                    opt_play_pause.as_str(),
                    opt_none.as_str(),
                ],
                Some(click_idx),
                tokens,
            ) {
                let act = match i {
                    0 => MouseClickAction::DragWindow,
                    1 => MouseClickAction::TogglePlayPause,
                    _ => MouseClickAction::None,
                };
                state.settings.playback.mouse_left_click = act;
                state.settings.playback.click_canvas_to_pause =
                    act == MouseClickAction::TogglePlayPause;
                state.save_settings();
            }
        });
        let dbl_idx = match state.settings.playback.mouse_left_double_click {
            MouseClickAction::ToggleFullscreen => 0,
            MouseClickAction::TogglePlayPause => 1,
            _ => 2,
        };
        settings_row(ui, &lbl_dbl, None, false, tokens, |ui| {
            if let Some(i) = pill_group(
                ui,
                &[
                    opt_fullscreen.as_str(),
                    opt_play_pause.as_str(),
                    opt_none.as_str(),
                ],
                Some(dbl_idx),
                tokens,
            ) {
                state.settings.playback.mouse_left_double_click = match i {
                    0 => MouseClickAction::ToggleFullscreen,
                    1 => MouseClickAction::TogglePlayPause,
                    _ => MouseClickAction::None,
                };
                state.save_settings();
            }
        });
        let mid_idx = match state.settings.playback.mouse_middle_click {
            MouseClickAction::TogglePlayPause => 0,
            MouseClickAction::ToggleFullscreen => 1,
            MouseClickAction::ToggleMute => 2,
            _ => 3,
        };
        settings_row(ui, &lbl_mid, None, false, tokens, |ui| {
            if let Some(i) = pill_group(
                ui,
                &[
                    opt_play_pause.as_str(),
                    opt_fullscreen.as_str(),
                    opt_mute.as_str(),
                    opt_none.as_str(),
                ],
                Some(mid_idx),
                tokens,
            ) {
                state.settings.playback.mouse_middle_click = match i {
                    0 => MouseClickAction::TogglePlayPause,
                    1 => MouseClickAction::ToggleFullscreen,
                    2 => MouseClickAction::ToggleMute,
                    _ => MouseClickAction::None,
                };
                state.save_settings();
            }
        });
        let wheel_idx = match state.settings.playback.mouse_wheel {
            MouseWheelAction::Volume => 0,
            MouseWheelAction::Seek => 1,
            MouseWheelAction::None => 2,
        };
        settings_row(ui, &lbl_wheel, None, true, tokens, |ui| {
            if let Some(i) = pill_group(
                ui,
                &[opt_volume.as_str(), opt_seek.as_str(), opt_none.as_str()],
                Some(wheel_idx),
                tokens,
            ) {
                state.settings.playback.mouse_wheel = match i {
                    0 => MouseWheelAction::Volume,
                    1 => MouseWheelAction::Seek,
                    _ => MouseWheelAction::None,
                };
                state.save_settings();
            }
        });
    });

    let grp_keymap = state.i18n.tr("set_grp_keymap").to_string();
    let lbl_base = state.i18n.tr("set_keymap_base").to_string();
    let btn_reset = state.i18n.tr("set_keymap_reset").to_string();
    let hint_record = state.i18n.tr("hk_record_hint").to_string();
    let lbl_press_key = state.i18n.tr("hk_press_key").to_string();
    let lbl_unbound = state.i18n.tr("hk_unbound").to_string();

    settings_group(ui, &grp_keymap, tokens, |ui| {
        let cur = match state.settings.keymap_preset {
            KeymapPreset::PotPlayer => 0,
            KeymapPreset::Iina => 1,
            KeymapPreset::Vlc => 2,
        };
        settings_row(
            ui,
            &lbl_base,
            Some(&hint_record),
            true,
            tokens,
            |ui| {
                ui.spacing_mut().item_spacing.x = 8.0;
                // Right-to-left emit order -> visually L->R: [PotPlayer | IINA | VLC] [恢复默认]
                if secondary_button(ui, &btn_reset, ButtonTone::Normal, false, tokens).clicked() {
                    state.keymaps.reset_all();
                    state.ui.recording_hotkey_id = None;
                    state.ui.hotkey_conflict_notice = None;
                    state.save_settings();
                    state.show_toast("快捷键已恢复默认");
                }
                if let Some(i) = pill_group(ui, &["PotPlayer", "IINA", "VLC"], Some(cur), tokens) {
                    let preset = match i {
                        0 => KeymapPreset::PotPlayer,
                        1 => KeymapPreset::Iina,
                        _ => KeymapPreset::Vlc,
                    };
                    state.ui.recording_hotkey_id = None;
                    state.ui.hotkey_conflict_notice = None;
                    state.set_keymap_preset(preset);
                }
            },
        );
    });

    if let Some(conflict) = state.ui.hotkey_conflict_notice.clone() {
        ui.add_space(8.0);
        Frame::new()
            .fill(tokens.accent_hdr_bg)
            .stroke(Stroke::new(1.0, tokens.accent_hdr))
            .corner_radius(CornerRadius::same(8))
            .inner_margin(Margin::same(8))
            .show(ui, |ui| {
                ui.set_width(ui.available_width().max(120.0));
                ui.label(
                    egui::RichText::new(conflict)
                        .size(FONT_SM)
                        .color(tokens.accent_hdr),
                );
            });
    }

    let grp_list = state.i18n.tr("set_grp_keymap_list").to_string();
    let bindings = state.keymaps.resolve_all(state.settings.keymap_preset);
    let total = bindings.len();
    let mut clicked_any_hotkey_btn = false;
    settings_group(ui, &grp_list, tokens, |ui| {
        for (idx, (spec, bound)) in bindings.iter().enumerate() {
            let recording = state.ui.recording_hotkey_id.as_deref() == Some(spec.id);
            let is_unbound = !recording && bound.is_empty();
            settings_row_ex(
                ui,
                &format!("hk_{}", spec.id),
                spec.label_zh,
                None,
                false,
                idx + 1 == total,
                tokens,
                |ui| {
                    let text = if recording {
                        lbl_press_key.clone()
                    } else if bound.is_empty() {
                        lbl_unbound.clone()
                    } else {
                        bound.clone()
                    };
                    let max_bw = (ui.available_width() - 80.0).clamp(80.0, 260.0);
                    let disp = crate::components::widgets::truncate_text_to_width(
                        ui,
                        &text,
                        FontId::proportional(FONT_SM),
                        (max_bw - 20.0).max(40.0),
                    );
                    let g = ui.painter().layout_no_wrap(
                        disp.clone(),
                        FontId::proportional(FONT_SM),
                        tokens.fg_primary,
                    );
                    let bw = (g.size().x + 22.0).clamp(60.0, max_bw).ceil();
                    let (r, resp) = ui.allocate_exact_size(Vec2::new(bw, 30.0), Sense::click());
                    let pressed = resp.is_pointer_button_down_on();
                    ui.painter().rect_filled(
                        r,
                        CornerRadius::same(8),
                        if recording {
                            tokens.accent_hdr_bg
                        } else if pressed {
                            tokens.control_pressed
                        } else if resp.hovered() {
                            tokens.control_hover
                        } else {
                            tokens.control_fill
                        },
                    );
                    ui.painter().rect_stroke(
                        r,
                        CornerRadius::same(8),
                        Stroke::new(
                            1.0,
                            if recording {
                                tokens.accent_hdr
                            } else if pressed {
                                tokens.border_control_pressed
                            } else if resp.hovered() {
                                tokens.border_control_hover
                            } else {
                                tokens.border_control
                            },
                        ),
                        StrokeKind::Inside,
                    );
                    let hk_font = FontId::proportional(FONT_SM);
                    let clipped = ui.painter().with_clip_rect(r.shrink(4.0));
                    paint_text_centered_y(
                        ui,
                        &clipped,
                        r.center().x,
                        r.center().y,
                        Align::Center,
                        &disp,
                        hk_font,
                        if recording {
                            tokens.accent_hdr
                        } else if is_unbound {
                            tokens.fg_muted
                        } else {
                            tokens.fg_primary
                        },
                    );
                    if resp.hovered() {
                        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                    }
                    if resp.clicked() {
                        clicked_any_hotkey_btn = true;
                        state.ui.hotkey_conflict_notice = None;
                        state.ui.recording_hotkey_id = if recording {
                            None
                        } else {
                            Some(spec.id.to_string())
                        };
                    }
                },
            );
        }
    });

    if was_recording_at_start
        && !clicked_any_hotkey_btn
        && ctx.input(|i| i.pointer.primary_clicked())
    {
        state.ui.recording_hotkey_id = None;
        state.ui.hotkey_conflict_notice = None;
    }
}

/// Tab 5 — File Associations (`crates/candy-ui/src/settings/tab_assoc.rs` 1:1).
fn render_tab_associations(state: &mut PlayerState, ui: &mut egui::Ui, tokens: &ThemeTokens) {
    let total_formats = FORMAT_CATALOG.len();
    let sel_count = state.settings.associations.selected_extensions.len();

    let grp_assoc = state.i18n.tr_fmt(
        "assoc_selected_fmt",
        &[
            ("sel", &sel_count.to_string()),
            ("total", &total_formats.to_string()),
        ],
    );
    let lbl_quick = state.i18n.tr("assoc_quick_presets").to_string();
    let btn_clear = state.i18n.tr("assoc_btn_clear").to_string();
    let btn_audio = state.i18n.tr("assoc_btn_audio_only").to_string();
    let btn_video = state.i18n.tr("assoc_btn_video_only").to_string();
    let btn_all = state
        .i18n
        .tr_fmt("assoc_btn_select_all_fmt", &[("total", &total_formats.to_string())]);
    let lbl_keep = state.i18n.tr("assoc_keep_startup").to_string();
    let hint_keep = state.i18n.tr("assoc_keep_startup_hint").to_string();
    let lbl_ctx = state.i18n.tr("assoc_explorer_menu").to_string();
    let hint_ctx = state.i18n.tr("assoc_explorer_menu_hint").to_string();
    let lbl_apply = state.i18n.tr("assoc_apply_row").to_string();
    let btn_apply = state.i18n.tr("assoc_btn_apply").to_string();
    let btn_open_sys = state.i18n.tr("assoc_btn_open_sys").to_string();

    settings_group(ui, &grp_assoc, tokens, |ui| {
        settings_row(ui, &lbl_quick, None, false, tokens, |ui| {
            ui.spacing_mut().item_spacing.x = 6.0;
            // Right-to-left emit order -> visually L->R: [全选 (N)] [仅视频] [仅音频] [清空]
            if secondary_button(ui, &btn_clear, ButtonTone::Normal, false, tokens).clicked() {
                state.settings.associations.selected_extensions.clear();
                state.save_settings();
            }
            if secondary_button(ui, &btn_audio, ButtonTone::Normal, false, tokens).clicked() {
                state.settings.associations.selected_extensions = FORMAT_CATALOG
                    .iter()
                    .filter(|f| f.role == ExtensionMediaRole::Audio)
                    .map(|f| f.ext.to_string())
                    .collect();
                state.save_settings();
            }
            if secondary_button(ui, &btn_video, ButtonTone::Normal, false, tokens).clicked() {
                state.settings.associations.selected_extensions = FORMAT_CATALOG
                    .iter()
                    .filter(|f| f.role == ExtensionMediaRole::Video)
                    .map(|f| f.ext.to_string())
                    .collect();
                state.save_settings();
            }
            if secondary_button(ui, &btn_all, ButtonTone::Normal, false, tokens).clicked() {
                state.settings.associations.selected_extensions = FORMAT_CATALOG
                    .iter()
                    .map(|f| f.ext.to_string())
                    .collect();
                state.save_settings();
            }
        });
        settings_row(
            ui,
            &lbl_keep,
            Some(&hint_keep),
            false,
            tokens,
            |ui| {
                if toggle_switch(ui, &mut state.settings.associations.keep_on_startup, tokens)
                    .clicked()
                {
                    state.save_settings();
                }
            },
        );
        settings_row(
            ui,
            &lbl_ctx,
            Some(&hint_ctx),
            false,
            tokens,
            |ui| {
                let mut next = state.settings.associations.explorer_context_menu;
                if toggle_switch(ui, &mut next, tokens).clicked() {
                    match state.platform.set_explorer_context_menu(next) {
                        Ok(()) => {
                            state.settings.associations.explorer_context_menu = next;
                            state.save_settings();
                            state.show_toast(if next {
                                "已添加到系统右键菜单"
                            } else {
                                "已从系统右键菜单移除"
                            });
                        }
                        Err(e) => {
                            state.show_toast(format!("操作失败：{e}"));
                        }
                    }
                }
            },
        );
        settings_row(ui, &lbl_apply, None, true, tokens, |ui| {
            ui.spacing_mut().item_spacing.x = 8.0;
            // Right-to-left emit order -> visually L->R: [打开系统默认应用] [应用关联]
            if primary_button(ui, &btn_apply, sel_count == 0, tokens).clicked() {
                let exts = state.settings.associations.selected_extensions.clone();
                match state.platform.apply_file_associations(&exts) {
                    Ok(n) => state.show_toast(format!("已注册 {n} 种格式关联")),
                    Err(e) => state.show_toast(format!(
                        "注册文件关联失败（{e}），可点击「打开系统默认应用」手动设置"
                    )),
                }
            }
            if secondary_button(ui, &btn_open_sys, ButtonTone::Normal, false, tokens).clicked() {
                let _ = state.platform.open_os_default_apps_settings();
            }
        });
    });

    // 5 Collapsible Category Cards with `94×30px` extension chips + `15×15` checkboxes
    let categories = [
        AssocCategory::MainVideo,
        AssocCategory::DiscBroadcastVideo,
        AssocCategory::HiResAudio,
        AssocCategory::StandardAudio,
        AssocCategory::LegacyVideoAndPlaylist,
    ];
    for (cat_idx, cat) in categories.into_iter().enumerate() {
        let entries: Vec<&'static str> = FORMAT_CATALOG
            .iter()
            .filter(|f| f.category == cat)
            .map(|f| f.ext)
            .collect();
        let checked_n = entries
            .iter()
            .filter(|e| {
                state
                    .settings
                    .associations
                    .selected_extensions
                    .iter()
                    .any(|s| s == **e)
            })
            .count();
        let all_selected = checked_n == entries.len() && !entries.is_empty();
        let expanded = state.ui.assoc_expanded[cat_idx];
        let exp_t = crate::components::motion::animate_presence_id_cubic(
            ui.ctx(),
            Id::unique(("candy_assoc_accordion", cat_idx)),
            expanded,
            160.0,
            130.0,
        );

        ui.add_space(10.0);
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

                let (hdr, hdr_resp) =
                    ui.allocate_exact_size(Vec2::new(card_w, 38.0), Sense::click());
                if hdr_resp.is_pointer_button_down_on() {
                    ui.painter().rect_filled(
                        hdr,
                        if expanded {
                            CornerRadius {
                                nw: 11,
                                ne: 11,
                                sw: 0,
                                se: 0,
                            }
                        } else {
                            CornerRadius::same(11)
                        },
                        tokens.row_pressed,
                    );
                } else if hdr_resp.hovered() {
                    ui.painter().rect_filled(
                        hdr,
                        if expanded {
                            CornerRadius {
                                nw: 11,
                                ne: 11,
                                sw: 0,
                                se: 0,
                            }
                        } else {
                            CornerRadius::same(11)
                        },
                        tokens.control_fill,
                    );
                }
                if expanded {
                    ui.painter().line_segment(
                        [
                            Pos2::new(hdr.left(), hdr.bottom() - 0.5),
                            Pos2::new(hdr.right(), hdr.bottom() - 0.5),
                        ],
                        Stroke::new(1.0, tokens.border_subtle),
                    );
                }

                // Category label + inline rounded count pill badge (clamped cleanly on narrow widths)
                let cat_lbl = state
                    .i18n
                    .tr(match cat {
                        AssocCategory::MainVideo => "assoc_cat_main_video",
                        AssocCategory::DiscBroadcastVideo => "assoc_cat_disc_video",
                        AssocCategory::HiResAudio => "assoc_cat_hires_audio",
                        AssocCategory::StandardAudio => "assoc_cat_std_audio",
                        AssocCategory::LegacyVideoAndPlaylist => "assoc_cat_legacy_pl",
                    })
                    .to_string();
                let badge_txt = format!("{checked_n} / {}", entries.len());
                let badge_fg = if all_selected {
                    tokens.accent_primary_hover
                } else {
                    tokens.fg_muted
                };
                let badge_font = FontId::proportional(FONT_XS);
                let badge_g = ui.painter().layout_no_wrap(
                    badge_txt.clone(),
                    badge_font.clone(),
                    badge_fg,
                );
                let badge_w = (badge_g.size().x + 14.0).ceil();
                let max_lbl_w = (card_w - 14.0 - 8.0 - badge_w - 36.0).max(40.0);
                let lbl_font = FontId::proportional(FONT_MD);
                let disp_cat = crate::components::widgets::truncate_text_to_width(
                    ui,
                    &cat_lbl,
                    lbl_font.clone(),
                    max_lbl_w,
                );
                let lbl_galley =
                    ui.painter()
                        .layout_no_wrap(disp_cat.clone(), lbl_font.clone(), tokens.fg_primary);
                let lbl_w = lbl_galley.size().x;
                let lbl_clip = Rect::from_min_max(
                    Pos2::new(hdr.left() + 14.0, hdr.top()),
                    Pos2::new(hdr.left() + 14.0 + max_lbl_w, hdr.bottom()),
                );
                let clipped_lbl = ui.painter().with_clip_rect(lbl_clip);
                paint_galley_centered_y(
                    ui,
                    &clipped_lbl,
                    hdr.left() + 14.0,
                    hdr.center().y,
                    Align::Min,
                    &disp_cat,
                    &lbl_font,
                    lbl_galley,
                    tokens.fg_primary,
                );

                let badge_rect = Rect::from_center_size(
                    Pos2::new(hdr.left() + 14.0 + lbl_w + 8.0 + badge_w * 0.5, hdr.center().y),
                    Vec2::new(badge_w, 18.0),
                );
                ui.painter().rect_filled(
                    badge_rect,
                    CornerRadius::same(99),
                    if all_selected {
                        tokens.selected_row_bg
                    } else {
                        tokens.control_fill
                    },
                );
                paint_galley_centered_y(
                    ui,
                    ui.painter(),
                    badge_rect.center().x,
                    badge_rect.center().y,
                    Align::Center,
                    &badge_txt,
                    &badge_font,
                    badge_g,
                    badge_fg,
                );

                // Smoothly rotating vector chevron (`0deg -> 180deg`) synced to `exp_t`
                let chev_center = Pos2::new(hdr.right() - 20.0, hdr.center().y);
                let angle = exp_t * std::f32::consts::PI;
                let (sin_a, cos_a) = angle.sin_cos();
                let rot = |dx: f32, dy: f32| -> Pos2 {
                    Pos2::new(
                        chev_center.x + dx * cos_a - dy * sin_a,
                        chev_center.y + dx * sin_a + dy * cos_a,
                    )
                };
                let chev_col = if hdr_resp.hovered() {
                    tokens.fg_primary
                } else {
                    tokens.fg_muted
                };
                ui.painter().add(egui::Shape::line(
                    vec![rot(-4.0, -1.8), rot(0.0, 2.2), rot(4.0, -1.8)],
                    Stroke::new(1.5, chev_col),
                ));
                if hdr_resp.hovered() {
                    ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                }
                if hdr_resp.clicked() {
                    state.ui.assoc_expanded[cat_idx] = !expanded;
                }

                if expanded {
                    Frame::new()
                        .inner_margin(Margin::same(12))
                        .show(ui, |ui| {
                            ui.multiply_opacity(0.25 + 0.75 * exp_t);
                            let grid_w = (card_w - 24.0).max(100.0);
                            ui.set_min_width(grid_w);
                            ui.set_max_width(grid_w);
                            ui.spacing_mut().item_spacing = Vec2::new(6.5, 6.5);
                            let cols = ((grid_w + 6.5) / 100.5).floor().max(1.0) as usize;
                            for chunk in entries.chunks(cols) {
                                ui.horizontal(|ui| {
                                    ui.spacing_mut().item_spacing = Vec2::new(6.5, 6.5);
                                    for &ext in chunk {
                                        let is_sel = state
                                            .settings
                                            .associations
                                            .selected_extensions
                                            .iter()
                                            .any(|s| s == ext);
                                        let (cr, cresp) = ui.allocate_exact_size(
                                            Vec2::new(94.0, 30.0),
                                            Sense::click(),
                                        );
                                        ui.painter().rect_filled(
                                            cr,
                                            CornerRadius::same(8),
                                            if is_sel {
                                                if cresp.hovered() {
                                                    tokens.control_hover
                                                } else {
                                                    tokens.selected_row_bg
                                                }
                                            } else if cresp.hovered() {
                                                tokens.control_fill
                                            } else {
                                                egui::Color32::from_white_alpha(5)
                                            },
                                        );
                                        ui.painter().rect_stroke(
                                            cr,
                                            CornerRadius::same(8),
                                            Stroke::new(
                                                1.0,
                                                if is_sel {
                                                    tokens.selected_row_border
                                                } else {
                                                    tokens.border_subtle
                                                },
                                            ),
                                            StrokeKind::Inside,
                                        );
                                        let cb = Rect::from_center_size(
                                            Pos2::new(cr.left() + 16.5, cr.center().y),
                                            Vec2::splat(15.0),
                                        );
                                        paint_candy_checkbox_in(
                                            ui,
                                            &mut state.icons,
                                            cb,
                                            is_sel,
                                            tokens,
                                        );
                                        let ext_txt = format!(".{ext}");
                                        paint_text_centered_y(
                                            ui,
                                            ui.painter(),
                                            cr.left() + 31.0,
                                            cr.center().y,
                                            Align::Min,
                                            &ext_txt,
                                            FontId::proportional(FONT_SM),
                                            if is_sel || cresp.hovered() {
                                                tokens.fg_primary
                                            } else {
                                                tokens.fg_secondary
                                            },
                                        );
                                        if cresp.hovered() {
                                            ui.ctx()
                                                .set_cursor_icon(egui::CursorIcon::PointingHand);
                                        }
                                        if cresp.clicked() {
                                            if is_sel {
                                                state
                                                    .settings
                                                    .associations
                                                    .selected_extensions
                                                    .retain(|s| s != ext);
                                            } else {
                                                state
                                                    .settings
                                                    .associations
                                                    .selected_extensions
                                                    .push(ext.to_string());
                                            }
                                            state.save_settings();
                                        }
                                    }
                                });
                            }
                        });
                }
            });
    }
}

/// Tab 6 — Advanced (`crates/candy-ui/src/settings/tab_advanced.rs` 1:1).
fn render_tab_advanced(
    state: &mut PlayerState,
    ui: &mut egui::Ui,
    ctx: &egui::Context,
    tokens: &ThemeTokens,
) {
    if state.ui.cached_gpu_count.is_none() || state.ui.cached_cache_bytes.is_none() {
        state.refresh_advanced_caches();
    }
    let gpu_count = state.ui.cached_gpu_count.unwrap_or(1);

    let grp_hw = state.i18n.tr("set_grp_hw").to_string();
    let lbl_hwdec = state.i18n.tr("set_hwdec").to_string();
    let lbl_gpu = state.i18n.tr("set_gpu_pref").to_string();
    let lbl_log = state.i18n.tr("set_debug_log").to_string();
    let hint_log = state.i18n.tr("set_debug_log_hint").to_string();

    let opt_hwdec_auto = state.i18n.tr("opt_hwdec_auto").to_string();
    let opt_hwdec_sw = state.i18n.tr("opt_hwdec_sw").to_string();
    let opt_auto = state.i18n.tr("opt_auto").to_string();
    let opt_gpu_igpu = state.i18n.tr("opt_gpu_igpu").to_string();
    let opt_gpu_dgpu = state.i18n.tr("opt_gpu_dgpu").to_string();
    let lbl_open_dir = state.i18n.tr("action_open_dir").to_string();

    settings_group(ui, &grp_hw, tokens, |ui| {
        let dec_idx =
            usize::from(state.settings.advanced.decode_strategy == DecodeStrategy::ForceSoftware);
        settings_row(ui, &lbl_hwdec, None, false, tokens, |ui| {
            if let Some(i) = pill_group(
                ui,
                &[opt_hwdec_auto.as_str(), opt_hwdec_sw.as_str()],
                Some(dec_idx),
                tokens,
            ) {
                state.settings.advanced.decode_strategy = if i == 0 {
                    DecodeStrategy::AutoHardwareZeroCopy
                } else {
                    DecodeStrategy::ForceSoftware
                };
                state.apply_engine_smart_policy();
                state.save_settings();
            }
        });
        if gpu_count > 1 {
            let gpu_idx = match state.settings.advanced.gpu_preference {
                GpuPreference::Auto => 0,
                GpuPreference::Integrated => 1,
                GpuPreference::Discrete => 2,
            };
            settings_row(ui, &lbl_gpu, None, false, tokens, |ui| {
                if let Some(i) = pill_group(
                    ui,
                    &[
                        opt_auto.as_str(),
                        opt_gpu_igpu.as_str(),
                        opt_gpu_dgpu.as_str(),
                    ],
                    Some(gpu_idx),
                    tokens,
                ) {
                    state.settings.advanced.gpu_preference = match i {
                        0 => GpuPreference::Auto,
                        1 => GpuPreference::Integrated,
                        _ => GpuPreference::Discrete,
                    };
                    state.apply_engine_smart_policy();
                    state.save_settings();
                }
            });
        }
        let mut log_on = state.settings.advanced.debug_logging;
        settings_row(ui, &lbl_log, Some(&hint_log), true, tokens, |ui| {
            ui.spacing_mut().item_spacing.x = 8.0;
            // Right-to-left emit order -> visually L->R: [打开目录 (when on)] [Toggle]
            if toggle_switch(ui, &mut log_on, tokens).clicked() {
                state.set_debug_logging(log_on);
            }
            if state.settings.advanced.debug_logging
                && secondary_button(ui, &lbl_open_dir, ButtonTone::Normal, false, tokens).clicked()
            {
                let log_dir = state.data_dir.join("logs");
                let _ = std::fs::create_dir_all(&log_dir);
                let _ = state.platform.open_directory(&log_dir);
            }
        });
    });

    let grp_maint = state.i18n.tr("set_grp_maint").to_string();
    let lbl_cache = state.i18n.tr("set_cache").to_string();
    let btn_cache = state.i18n.tr("set_clear_cache").to_string();
    let lbl_reset = state.i18n.tr("set_factory_reset").to_string();
    let hint_reset = state.i18n.tr("set_factory_reset_hint").to_string();
    let cache_mb = state.ui.cached_cache_bytes.unwrap_or(0) as f64 / (1024.0 * 1024.0);
    let confirm = state
        .ui
        .factory_reset_confirm_until
        .is_some_and(|t| Instant::now() < t);
    if confirm {
        ctx.request_repaint_after(Duration::from_millis(250));
    }
    let btn_reset = if confirm {
        state.i18n.tr("set_factory_reset_confirm").to_string()
    } else {
        state.i18n.tr("set_factory_reset_btn").to_string()
    };

    let cache_hint = state
        .i18n
        .tr_fmt("set_cache_used_fmt", &[("mb", &format!("{cache_mb:.1}"))]);
    settings_group(ui, &grp_maint, tokens, |ui| {
        settings_row(
            ui,
            &lbl_cache,
            Some(&cache_hint),
            false,
            tokens,
            |ui| {
                if secondary_button(ui, &btn_cache, ButtonTone::Normal, false, tokens).clicked() {
                    state.clear_local_cache();
                }
            },
        );
        settings_row(ui, &lbl_reset, Some(&hint_reset), true, tokens, |ui| {
            if secondary_button(ui, &btn_reset, ButtonTone::Danger, false, tokens).clicked() {
                if confirm {
                    let had_ctx_menu = state.settings.associations.explorer_context_menu;
                    state.ui.factory_reset_confirm_until = None;
                    state.settings = Settings::default();
                    state.i18n = I18nDict::load(state.settings.general.language);
                    state.keymaps.reset_all();
                    state.ui.after_play_action = AfterPlayAction::None;
                    state.ui.sleep_timer_deadline = None;
                    state.ui.recording_hotkey_id = None;
                    state.ui.hotkey_conflict_notice = None;
                    state.pin_mode = state.settings.general.pin_mode;
                    state.stealth_armed = false;
                    state.stealth_hidden = false;
                    state.apply_engine_smart_policy();
                    state.sync_window_always_on_top(ctx, true);
                    candy_platform::video_host::set_global_edge_snap(
                        state.settings.general.edge_snap,
                    );
                    if had_ctx_menu {
                        let _ = state.platform.set_explorer_context_menu(false);
                    }
                    state.set_debug_logging(false);
                    state.show_toast("已恢复默认设置（播放列表与观看进度已保留）");
                } else {
                    state.ui.factory_reset_confirm_until =
                        Some(Instant::now() + Duration::from_secs(3));
                }
            }
        });
    });
}

fn capture_pressed_chord(ctx: &egui::Context) -> Option<String> {
    ctx.input(|i| {
        for ev in &i.events {
            if let egui::Event::Key {
                key,
                pressed: true,
                modifiers,
                ..
            } = ev
            {
                // Normalize `Shift+=` and `Shift++` to `"+"` (matching `app.rs` runtime matcher).
                let is_plus_normalized =
                    matches!(key, Key::Plus) || (matches!(key, Key::Equals) && modifiers.shift);
                let mut parts: Vec<&str> = Vec::new();
                if modifiers.mac_cmd {
                    parts.push("Cmd");
                }
                if modifiers.ctrl {
                    parts.push("Ctrl");
                }
                if modifiers.alt {
                    parts.push("Alt");
                }
                if modifiers.shift && !is_plus_normalized {
                    parts.push("Shift");
                }
                let name = match key {
                    Key::Space => "Space",
                    Key::Enter => "Enter",
                    Key::Tab => "Tab",
                    Key::ArrowLeft => "Left",
                    Key::ArrowRight => "Right",
                    Key::ArrowUp => "Up",
                    Key::ArrowDown => "Down",
                    Key::Home => "Home",
                    Key::End => "End",
                    Key::PageUp => "PageUp",
                    Key::PageDown => "PageDown",
                    Key::OpenBracket => "[",
                    Key::CloseBracket => "]",
                    Key::Comma => ",",
                    Key::Period => ".",
                    Key::Slash => "/",
                    Key::Backslash => "\\",
                    Key::Semicolon => ";",
                    Key::Quote => "'",
                    Key::Backtick => "`",
                    Key::Minus => "-",
                    Key::Plus => "+",
                    Key::Equals if is_plus_normalized => "+",
                    Key::Equals => "=",
                    Key::Num0 => "0",
                    Key::Num1 => "1",
                    Key::Num2 => "2",
                    Key::Num3 => "3",
                    Key::Num4 => "4",
                    Key::Num5 => "5",
                    Key::Num6 => "6",
                    Key::Num7 => "7",
                    Key::Num8 => "8",
                    Key::Num9 => "9",
                    Key::A => "A",
                    Key::B => "B",
                    Key::C => "C",
                    Key::D => "D",
                    Key::E => "E",
                    Key::F => "F",
                    Key::G => "G",
                    Key::H => "H",
                    Key::I => "I",
                    Key::J => "J",
                    Key::K => "K",
                    Key::L => "L",
                    Key::M => "M",
                    Key::N => "N",
                    Key::O => "O",
                    Key::P => "P",
                    Key::Q => "Q",
                    Key::R => "R",
                    Key::S => "S",
                    Key::T => "T",
                    Key::U => "U",
                    Key::V => "V",
                    Key::W => "W",
                    Key::X => "X",
                    Key::Y => "Y",
                    Key::Z => "Z",
                    Key::F1 => "F1",
                    Key::F2 => "F2",
                    Key::F3 => "F3",
                    Key::F4 => "F4",
                    Key::F5 => "F5",
                    Key::F6 => "F6",
                    Key::F7 => "F7",
                    Key::F8 => "F8",
                    Key::F9 => "F9",
                    Key::F10 => "F10",
                    Key::F11 => "F11",
                    Key::F12 => "F12",
                    _ => continue,
                };
                parts.push(name);
                return Some(parts.join("+"));
            }
        }
        None
    })
}
