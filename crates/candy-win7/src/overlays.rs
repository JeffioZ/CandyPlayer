//! 1:1 GPUI L2/L3 Obsidian Glass Overlays:
//! - Floating Playlist Drawer (`当前列表` / `章节` / `最近播放` backed by SQLite `HistoryRepo`)
//! - Control-bar Popovers (`Speed`, `Video`, `Audio`, `Subtitle`, `Tools`)
//! - Modals (`FolderImportModal`, `OpenUrlModal`, `GotoTimeModal`, `TabSpecs` MediaInfo/Win7 Diagnostics, 6-tab `SettingsModal`)
//! - Centered top `ToastHUD` pill OSD

use crate::components::icons::{IconKind, icon_button, paint_icon_in_rect, toggle_switch};
use crate::state::{
    ActivePopover, PlayerState, PlaylistTab, SPEED_PRESETS, SettingsTab, parse_time_input,
};
use crate::theme::tokens::{
    FONT_BASE, FONT_MD, FONT_SM, FONT_XS, RADIUS_MD, RADIUS_PILL, RADIUS_POPOVER, RADIUS_SM,
    ThemeTokens, format_timecode,
};
use candy_core::config::keymaps::KeymapPreset;
use candy_core::config::settings::UiLanguage;
use candy_core::state::LoopMode;
use egui::{
    Align, Align2, Area, Color32, CornerRadius, FontId, Frame, Id, Layout, Margin, Order, Pos2,
    Rect, RichText, ScrollArea, Sense, Stroke, Ui, Vec2,
};
use std::path::PathBuf;

pub fn render_overlays(state: &mut PlayerState, ctx: &egui::Context, rect: Rect) {
    if state.show_playlist {
        render_playlist_drawer(state, ctx, rect);
    }
    if let Some(pop) = state.active_popover
        && pop != ActivePopover::OpenSplitMenu
    {
        render_control_popover(state, ctx, rect, pop);
    }
    if state.show_specs_card {
        render_specs_card(state, ctx);
    }
    if state.show_settings {
        render_settings_modal(state, ctx);
    }
    if state.show_open_url {
        render_open_url_modal(state, ctx);
    }
    if state.show_goto_time {
        render_goto_time_modal(state, ctx);
    }
    if state.pending_folder_import.is_some() {
        render_folder_import_modal(state, ctx);
    }
    render_toast_hud(state, ctx, rect);
}

fn render_playlist_drawer(state: &mut PlayerState, ctx: &egui::Context, rect: Rect) {
    let tokens = state.tokens();
    let drawer_w = 304.0;
    let drawer_rect = Rect::from_min_max(
        Pos2::new(rect.right() - drawer_w - 12.0, rect.top() + 54.0),
        Pos2::new(rect.right() - 12.0, rect.bottom() - 102.0),
    );
    if drawer_rect.height() < 140.0 {
        return;
    }

    Area::new(Id::unique("candy_playlist_drawer_v2"))
        .order(Order::Foreground)
        .fixed_pos(drawer_rect.min)
        .show(ctx, |ui| {
            ui.set_min_size(drawer_rect.size());
            ui.set_max_size(drawer_rect.size());
            Frame::new()
                .fill(tokens.l2_popover)
                .stroke(Stroke::new(1.0, tokens.border_glass))
                .corner_radius(CornerRadius::same(RADIUS_POPOVER))
                .inner_margin(Margin::same(12))
                .show(ui, |ui| {
                    // Header tabs + action icons
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 4.0;
                        for (tab, lbl) in [
                            (PlaylistTab::Current, "列表"),
                            (PlaylistTab::Chapters, "章节"),
                            (PlaylistTab::Recent, "最近"),
                        ] {
                            let active = state.playlist_tab == tab;
                            let resp = Frame::new()
                                .fill(if active {
                                    tokens.selected_row_bg
                                } else {
                                    Color32::TRANSPARENT
                                })
                                .stroke(if active {
                                    Stroke::new(1.0, tokens.selected_row_border)
                                } else {
                                    Stroke::NONE
                                })
                                .corner_radius(CornerRadius::same(RADIUS_SM))
                                .inner_margin(Margin::symmetric(8, 4))
                                .show(ui, |ui| {
                                    ui.label(
                                        RichText::new(lbl)
                                            .size(FONT_SM)
                                            .color(if active {
                                                tokens.accent_primary_hover
                                            } else {
                                                tokens.fg_secondary
                                            }),
                                    );
                                })
                                .response
                                .interact(Sense::click());
                            if resp.clicked() {
                                state.playlist_tab = tab;
                                if tab == PlaylistTab::Recent {
                                    state.refresh_recent_history();
                                }
                            }
                        }

                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            ui.spacing_mut().item_spacing.x = 2.0;
                            if icon_button(
                                ui,
                                &mut state.icons,
                                IconKind::Close,
                                26.0,
                                12.0,
                                &tokens,
                                false,
                                false,
                            )
                            .on_hover_text("关闭列表")
                            .clicked()
                            {
                                state.show_playlist = false;
                            }
                            if icon_button(
                                ui,
                                &mut state.icons,
                                IconKind::Trash,
                                26.0,
                                13.0,
                                &tokens,
                                false,
                                state.playlist.is_empty(),
                            )
                            .on_hover_text("清空列表")
                            .clicked()
                            {
                                state.playlist.clear();
                                state.current_index = None;
                            }
                            let loop_icon = match state.loop_mode {
                                LoopMode::LoopPlaylist => IconKind::Repeat,
                                LoopMode::LoopSingle => IconKind::RepeatOne,
                                LoopMode::Shuffle => IconKind::Shuffle,
                                LoopMode::Sequential => IconKind::ListOrdered,
                                LoopMode::PauseAfterCurrent => IconKind::PauseCircle,
                            };
                            if icon_button(
                                ui,
                                &mut state.icons,
                                loop_icon,
                                26.0,
                                13.5,
                                &tokens,
                                state.loop_mode != LoopMode::LoopPlaylist,
                                false,
                            )
                            .on_hover_text("切换循环模式")
                            .clicked()
                            {
                                state.cycle_loop_mode();
                            }
                            if icon_button(
                                ui,
                                &mut state.icons,
                                IconKind::Folder,
                                26.0,
                                13.5,
                                &tokens,
                                false,
                                false,
                            )
                            .on_hover_text("添加文件夹")
                            .clicked()
                            {
                                state.open_folder_dialog(ctx);
                            }
                            if icon_button(
                                ui,
                                &mut state.icons,
                                IconKind::Plus,
                                26.0,
                                13.5,
                                &tokens,
                                false,
                                false,
                            )
                            .on_hover_text("添加文件")
                            .clicked()
                            {
                                state.open_files_dialog(ctx);
                            }
                        });
                    });

                    ui.add_space(8.0);

                    match state.playlist_tab {
                        PlaylistTab::Current => {
                            ui.add(
                                egui::TextEdit::singleline(&mut state.playlist_filter)
                                    .hint_text("搜索曲目或文件名…")
                                    .desired_width(f32::INFINITY),
                            );
                            ui.add_space(8.0);

                            if state.playlist.is_empty() {
                                ui.vertical_centered(|ui| {
                                    ui.add_space(34.0);
                                    ui.label(
                                        RichText::new("播放列表空空如也")
                                            .size(FONT_BASE)
                                            .color(tokens.fg_secondary),
                                    );
                                    ui.add_space(6.0);
                                    ui.label(
                                        RichText::new("拖入文件/文件夹，或选择下方快捷入口")
                                            .size(FONT_XS)
                                            .color(tokens.fg_muted),
                                    );
                                    ui.add_space(14.0);
                                    ui.horizontal(|ui| {
                                        ui.add_space(18.0);
                                        if pill_action_btn(ui, "打开文件", true, &tokens).clicked() {
                                            state.open_files_dialog(ctx);
                                        }
                                        if pill_action_btn(ui, "文件夹", false, &tokens).clicked() {
                                            state.open_folder_dialog(ctx);
                                        }
                                        if pill_action_btn(ui, "演示", false, &tokens).clicked() {
                                            state.load_demo_showcase(ctx);
                                        }
                                    });
                                });
                                return;
                            }

                            let needle = state.playlist_filter.trim().to_ascii_lowercase();
                            let mut clicked_idx: Option<usize> = None;
                            ScrollArea::vertical()
                                .id_salt("candy_drawer_current_list")
                                .auto_shrink([false, false])
                                .show(ui, |ui| {
                                    for (idx, item) in state.playlist.iter().enumerate() {
                                        if !needle.is_empty()
                                            && !item.title.to_ascii_lowercase().contains(&needle)
                                            && !item.subtitle.to_ascii_lowercase().contains(&needle)
                                        {
                                            continue;
                                        }
                                        let selected = state.current_index == Some(idx);
                                        let resp = Frame::new()
                                            .fill(if selected {
                                                tokens.selected_row_bg
                                            } else {
                                                Color32::TRANSPARENT
                                            })
                                            .stroke(if selected {
                                                Stroke::new(1.0, tokens.selected_row_border)
                                            } else {
                                                Stroke::NONE
                                            })
                                            .corner_radius(CornerRadius::same(RADIUS_SM))
                                            .inner_margin(Margin::symmetric(8, 6))
                                            .show(ui, |ui| {
                                                ui.set_min_width(drawer_w - 44.0);
                                                ui.horizontal(|ui| {
                                                    let (ic_rect, _) = ui.allocate_exact_size(
                                                        Vec2::splat(16.0),
                                                        Sense::hover(),
                                                    );
                                                    let kind = if item.is_audio {
                                                        IconKind::LyricsNote
                                                    } else {
                                                        IconKind::Play
                                                    };
                                                    paint_icon_in_rect(
                                                        ui,
                                                        &mut state.icons,
                                                        kind,
                                                        ic_rect,
                                                        13.0,
                                                        if selected {
                                                            tokens.accent_primary_hover
                                                        } else {
                                                            tokens.fg_muted
                                                        },
                                                    );
                                                    ui.vertical(|ui| {
                                                        ui.add(
                                                            egui::Label::new(
                                                                RichText::new(&item.title)
                                                                    .size(FONT_SM)
                                                                    .color(if selected {
                                                                        Color32::WHITE
                                                                    } else {
                                                                        tokens.fg_primary
                                                                    }),
                                                            )
                                                            .truncate(),
                                                        );
                                                        let meta = if item.subtitle.is_empty() {
                                                            item.badge.clone()
                                                        } else if item.badge.is_empty() {
                                                            item.subtitle.clone()
                                                        } else {
                                                            format!("{} · {}", item.badge, item.subtitle)
                                                        };
                                                        if !meta.is_empty() {
                                                            ui.add(
                                                                egui::Label::new(
                                                                    RichText::new(meta)
                                                                        .size(FONT_XS - 0.5)
                                                                        .color(tokens.fg_muted),
                                                                )
                                                                .truncate(),
                                                            );
                                                        }
                                                    });
                                                });
                                            })
                                            .response
                                            .interact(Sense::click());
                                        if resp.hovered() {
                                            ctx.set_cursor_icon(egui::CursorIcon::PointingHand);
                                        }
                                        if resp.clicked() {
                                            clicked_idx = Some(idx);
                                        }
                                        ui.add_space(2.0);
                                    }
                                });
                            if let Some(i) = clicked_idx {
                                state.play_index(ctx, i);
                            }
                        }
                        PlaylistTab::Chapters => {
                            if state.telemetry.chapters.is_empty() {
                                ui.vertical_centered(|ui| {
                                    ui.add_space(40.0);
                                    ui.label(
                                        RichText::new("当前媒体不包含章节信息")
                                            .size(FONT_SM)
                                            .color(tokens.fg_muted),
                                    );
                                });
                            } else {
                                let chapters = state.telemetry.chapters.clone();
                                let mut seek_sec = None;
                                ScrollArea::vertical()
                                    .id_salt("candy_drawer_chapters")
                                    .auto_shrink([false, false])
                                    .show(ui, |ui| {
                                        for ch in &chapters {
                                            let resp = Frame::new()
                                                .fill(tokens.control_fill)
                                                .corner_radius(CornerRadius::same(RADIUS_SM))
                                                .inner_margin(Margin::symmetric(10, 6))
                                                .show(ui, |ui| {
                                                    ui.set_min_width(drawer_w - 44.0);
                                                    ui.horizontal(|ui| {
                                                        ui.label(
                                                            RichText::new(format_timecode(ch.start_sec, false))
                                                                .font(FontId::monospace(FONT_XS))
                                                                .color(tokens.accent_primary_hover),
                                                        );
                                                        ui.add(
                                                            egui::Label::new(
                                                                RichText::new(&ch.title)
                                                                    .size(FONT_SM)
                                                                    .color(tokens.fg_primary),
                                                            )
                                                            .truncate(),
                                                        );
                                                    });
                                                })
                                                .response
                                                .interact(Sense::click());
                                            if resp.clicked() {
                                                seek_sec = Some(ch.start_sec);
                                            }
                                            ui.add_space(4.0);
                                        }
                                    });
                                if let Some(s) = seek_sec {
                                    state.seek_to(s);
                                }
                            }
                        }
                        PlaylistTab::Recent => {
                            if state.recent_history.is_empty() {
                                ui.vertical_centered(|ui| {
                                    ui.add_space(40.0);
                                    ui.label(
                                        RichText::new("暂无最近播放记录")
                                            .size(FONT_SM)
                                            .color(tokens.fg_muted),
                                    );
                                });
                            } else {
                                let recent = state.recent_history.clone();
                                let mut open_path: Option<PathBuf> = None;
                                ScrollArea::vertical()
                                    .id_salt("candy_drawer_recent")
                                    .auto_shrink([false, false])
                                    .show(ui, |ui| {
                                        for h in &recent {
                                            let resp = Frame::new()
                                                .fill(tokens.control_fill)
                                                .corner_radius(CornerRadius::same(RADIUS_SM))
                                                .inner_margin(Margin::symmetric(10, 6))
                                                .show(ui, |ui| {
                                                    ui.set_min_width(drawer_w - 44.0);
                                                    ui.vertical(|ui| {
                                                        ui.add(
                                                            egui::Label::new(
                                                                RichText::new(&h.title)
                                                                    .size(FONT_SM)
                                                                    .color(tokens.fg_primary),
                                                            )
                                                            .truncate(),
                                                        );
                                                        ui.label(
                                                            RichText::new(format!(
                                                                "{} / {}",
                                                                format_timecode(
                                                                    f64::from(h.progress_ratio) * h.duration_sec,
                                                                    false
                                                                ),
                                                                format_timecode(h.duration_sec, false)
                                                            ))
                                                            .font(FontId::monospace(FONT_XS - 0.5))
                                                            .color(tokens.fg_muted),
                                                        );
                                                    });
                                                })
                                                .response
                                                .interact(Sense::click());
                                            if resp.clicked() {
                                                open_path = Some(PathBuf::from(&h.path));
                                            }
                                            ui.add_space(4.0);
                                        }
                                    });
                                if let Some(p) = open_path {
                                    state.ingest_paths(ctx, &[p], true);
                                }
                            }
                        }
                    }
                });
        });
}

fn render_control_popover(
    state: &mut PlayerState,
    ctx: &egui::Context,
    rect: Rect,
    pop: ActivePopover,
) {
    let tokens = state.tokens();
    let (w, h) = match pop {
        ActivePopover::Speed => (230.0, 170.0),
        ActivePopover::Video => (284.0, 300.0),
        ActivePopover::Audio => (264.0, 236.0),
        ActivePopover::Subtitle => (272.0, 240.0),
        ActivePopover::Tools => (218.0, 290.0),
        ActivePopover::OpenSplitMenu => return,
    };

    let capsule_w = (rect.width() - 36.0).clamp(320.0, 800.0);
    let capsule_right = rect.center().x + capsule_w * 0.5;
    let x = (capsule_right - w).clamp(rect.left() + 14.0, rect.right() - w - 14.0);
    let y = (rect.bottom() - 102.0 - h).max(rect.top() + 54.0);

    Area::new(Id::unique("candy_active_popover"))
        .order(Order::Foreground)
        .fixed_pos(Pos2::new(x, y))
        .show(ctx, |ui| {
            ui.set_min_width(w);
            ui.set_max_width(w);
            Frame::new()
                .fill(tokens.l2_popover)
                .stroke(Stroke::new(1.0, tokens.border_glass))
                .corner_radius(CornerRadius::same(RADIUS_POPOVER))
                .inner_margin(Margin::same(12))
                .show(ui, |ui| match pop {
                    ActivePopover::Speed => {
                        ui.label(
                            RichText::new("播放倍速")
                                .size(FONT_SM)
                                .strong()
                                .color(tokens.fg_primary),
                        );
                        ui.add_space(8.0);
                        ui.horizontal_wrapped(|ui| {
                            ui.spacing_mut().item_spacing = Vec2::new(6.0, 6.0);
                            for &sp in SPEED_PRESETS {
                                let active = (state.speed - sp).abs() < 0.02;
                                if pill_action_btn(ui, &format!("{sp:.2}x"), active, &tokens).clicked()
                                {
                                    state.set_speed(sp);
                                }
                            }
                        });
                        ui.add_space(10.0);
                        let mut sp = state.speed as f32;
                        if ui
                            .add(egui::Slider::new(&mut sp, 0.25..=4.0).suffix("x"))
                            .changed()
                        {
                            state.set_speed(f64::from(sp));
                        }
                    }
                    ActivePopover::Video => {
                        ui.horizontal(|ui| {
                            ui.label(
                                RichText::new("画面调校")
                                    .size(FONT_SM)
                                    .strong()
                                    .color(tokens.fg_primary),
                            );
                            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                if pill_action_btn(ui, "重置", false, &tokens).clicked() {
                                    state.reset_video_tune();
                                }
                            });
                        });
                        ui.add_space(8.0);

                        // Aspect ratio presets
                        ui.horizontal_wrapped(|ui| {
                            ui.spacing_mut().item_spacing = Vec2::new(4.0, 4.0);
                            for (val, lbl) in [
                                ("auto", "自动"),
                                ("16:9", "16:9"),
                                ("4:3", "4:3"),
                                ("2.35:1", "2.35:1"),
                            ] {
                                let active = state.video_tune.aspect == val;
                                if pill_action_btn(ui, lbl, active, &tokens).clicked() {
                                    state.video_tune.aspect = val.into();
                                    state.apply_video_tune();
                                }
                            }
                        });

                        ui.add_space(8.0);
                        // Rotate & Flip buttons
                        ui.horizontal(|ui| {
                            ui.spacing_mut().item_spacing.x = 6.0;
                            if icon_button(ui, &mut state.icons, IconKind::RotateCcw, 30.0, 15.0, &tokens, false, false)
                                .on_hover_text("逆时针旋转 90°")
                                .clicked()
                            {
                                state.video_tune.rotate_deg = (state.video_tune.rotate_deg + 270) % 360;
                                state.apply_video_tune();
                            }
                            if icon_button(ui, &mut state.icons, IconKind::RotateCw, 30.0, 15.0, &tokens, false, false)
                                .on_hover_text("顺时针旋转 90°")
                                .clicked()
                            {
                                state.video_tune.rotate_deg = (state.video_tune.rotate_deg + 90) % 360;
                                state.apply_video_tune();
                            }
                            if icon_button(ui, &mut state.icons, IconKind::FlipH, 30.0, 15.0, &tokens, state.video_tune.flip_h, false)
                                .on_hover_text("水平镜像")
                                .clicked()
                            {
                                state.video_tune.flip_h = !state.video_tune.flip_h;
                                state.apply_video_tune();
                            }
                            if icon_button(ui, &mut state.icons, IconKind::FlipV, 30.0, 15.0, &tokens, state.video_tune.flip_v, false)
                                .on_hover_text("垂直翻转")
                                .clicked()
                            {
                                state.video_tune.flip_v = !state.video_tune.flip_v;
                                state.apply_video_tune();
                            }
                        });

                        ui.add_space(8.0);
                        let mut changed = false;
                        changed |= ui
                            .add(egui::Slider::new(&mut state.video_tune.brightness, -50..=50).text("亮度"))
                            .changed();
                        changed |= ui
                            .add(egui::Slider::new(&mut state.video_tune.contrast, -50..=50).text("对比度"))
                            .changed();
                        changed |= ui
                            .add(egui::Slider::new(&mut state.video_tune.saturation, -50..=50).text("饱和度"))
                            .changed();
                        changed |= ui
                            .add(egui::Slider::new(&mut state.video_tune.gamma, -50..=50).text("伽马"))
                            .changed();
                        if changed {
                            state.apply_video_tune();
                        }
                    }
                    ActivePopover::Audio => {
                        ui.label(
                            RichText::new("音轨与增益")
                                .size(FONT_SM)
                                .strong()
                                .color(tokens.fg_primary),
                        );
                        ui.add_space(8.0);
                        let mut vol_f = state.volume as f32;
                        if ui
                            .add(egui::Slider::new(&mut vol_f, 0.0..=500.0).text("音量增益").suffix("%"))
                            .changed()
                        {
                            state.set_volume(vol_f.round() as u16);
                        }
                        ui.add_space(6.0);
                        ui.horizontal(|ui| {
                            ui.label(RichText::new("仅音频模式").size(FONT_SM).color(tokens.fg_secondary));
                            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                toggle_switch(ui, &mut state.audio_only_mode, &tokens);
                            });
                        });
                        ui.add_space(8.0);
                        ui.label(RichText::new("音轨列表").size(FONT_XS).color(tokens.fg_muted));
                        if state.telemetry.audio_tracks.is_empty() {
                            ui.label(RichText::new("当前无可选内嵌音轨").size(FONT_XS).color(tokens.fg_muted));
                        } else {
                            let tracks = state.telemetry.audio_tracks.clone();
                            for t in tracks {
                                let active = state.telemetry.active_audio_id == Some(t.id);
                                let lbl = format!(
                                    "#{} {} ({})",
                                    t.id,
                                    if t.title.is_empty() { "Track" } else { &t.title },
                                    t.codec
                                );
                                if pill_action_btn(ui, &lbl, active, &tokens).clicked() {
                                    let _ = state.engine.select_audio_track(t.id);
                                    state.show_toast(format!("已切换音轨 #{id}", id = t.id));
                                }
                            }
                        }
                    }
                    ActivePopover::Subtitle => {
                        ui.label(
                            RichText::new("字幕与时间微调")
                                .size(FONT_SM)
                                .strong()
                                .color(tokens.fg_primary),
                        );
                        ui.add_space(8.0);
                        let mut delay = state.sub_delay_sec as f32;
                        if ui
                            .add(egui::Slider::new(&mut delay, -10.0..=10.0).text("延迟").suffix("s"))
                            .changed()
                        {
                            state.sub_delay_sec = f64::from(delay);
                            let _ = state
                                .engine
                                .set_property_str("sub-delay", &format!("{:.2}", state.sub_delay_sec));
                        }
                        let mut scale = state.sub_scale as f32;
                        if ui
                            .add(egui::Slider::new(&mut scale, 0.5..=2.0).text("字号").suffix("x"))
                            .changed()
                        {
                            state.sub_scale = f64::from(scale);
                            let _ = state
                                .engine
                                .set_property_str("sub-scale", &format!("{:.2}", state.sub_scale));
                        }
                        ui.add_space(8.0);
                        if pill_action_btn(ui, "加载外挂字幕 / 歌词…", false, &tokens).clicked() {
                            if let Some(p) = rfd::FileDialog::new()
                                .set_title("加载外挂字幕")
                                .add_filter("字幕", &["ass", "ssa", "srt", "vtt", "sup", "sub"])
                                .pick_file()
                            {
                                let _ = state.engine.add_external_subtitle(&p);
                                state.show_toast("已挂载外挂字幕");
                            }
                            state.active_popover = None;
                        }
                        ui.add_space(6.0);
                        let tracks = state.telemetry.sub_tracks.clone();
                        for t in tracks {
                            let active = state.telemetry.active_sub_id == Some(t.id);
                            let name = if t.title.is_empty() {
                                t.lang.as_deref().unwrap_or("Subtitle")
                            } else {
                                &t.title
                            };
                            let lbl = format!("#{} {name}", t.id);
                            if pill_action_btn(ui, &lbl, active, &tokens).clicked() {
                                let _ = state.engine.select_subtitles(Some(t.id), None);
                            }
                        }
                    }
                    ActivePopover::Tools => {
                        ui.spacing_mut().item_spacing.y = 3.0;
                        if menu_row(ui, &mut state.icons, IconKind::Plus, "打开本地文件", &tokens).clicked() {
                            state.active_popover = None;
                            state.open_files_dialog(ctx);
                        }
                        if menu_row(ui, &mut state.icons, IconKind::Folder, "添加文件夹", &tokens).clicked() {
                            state.active_popover = None;
                            state.open_folder_dialog(ctx);
                        }
                        if menu_row(ui, &mut state.icons, IconKind::TabLink, "打开网络地址 / NAS", &tokens).clicked() {
                            state.active_popover = None;
                            state.show_open_url = true;
                        }
                        if menu_row(ui, &mut state.icons, IconKind::FastForward, "精准跳转时间 (Ctrl+G)", &tokens).clicked() {
                            state.active_popover = None;
                            state.show_goto_time = true;
                        }
                        if menu_row(ui, &mut state.icons, IconKind::Repeat, "设置 / 清除 A-B 循环", &tokens).clicked() {
                            state.set_ab_loop_point();
                            state.active_popover = None;
                        }
                        if menu_row(ui, &mut state.icons, IconKind::Camera, "高清截图保存 (S)", &tokens).clicked() {
                            state.take_screenshot();
                            state.active_popover = None;
                        }
                        if menu_row(ui, &mut state.icons, IconKind::LyricsNote, "体验音频 / 歌词演示", &tokens).clicked() {
                            state.load_demo_showcase(ctx);
                        }
                        if menu_row(ui, &mut state.icons, IconKind::TabCode, "媒体规格 & Win7 诊断 (Tab)", &tokens).clicked() {
                            state.active_popover = None;
                            state.show_specs_card = true;
                        }
                        if menu_row(ui, &mut state.icons, IconKind::Settings, "播放器设置", &tokens).clicked() {
                            state.active_popover = None;
                            state.show_settings = true;
                        }
                    }
                    ActivePopover::OpenSplitMenu => {}
                });
        });
}

fn render_specs_card(state: &mut PlayerState, ctx: &egui::Context) {
    let tokens = state.tokens();
    let mut open = state.show_specs_card;
    egui::Window::new("媒体规格 & Windows 7 渲染管线诊断")
        .open(&mut open)
        .collapsible(false)
        .resizable(false)
        .anchor(Align2::CENTER_CENTER, Vec2::ZERO)
        .fixed_size(Vec2::new(500.0, 340.0))
        .show(ctx, |ui| {
            ui.spacing_mut().item_spacing.y = 7.0;
            spec_row(ui, "运行平台", &format!("{} / {}", std::env::consts::OS, std::env::consts::ARCH), &tokens);
            spec_row(ui, "渲染架构", "eframe 0.38 (OpenGL 2.1+ 单窗口合成 · 零 DirectComposition)", &tokens);
            spec_row(
                ui,
                "Win7 兼容层",
                if cfg!(target_os = "windows") {
                    "x86_64-win7-windows-msvc + OldWin (YY-Thunks & VC-LTL5) + combase→ole32"
                } else {
                    "非 Windows 主机构建（Windows CI 自动启用完整 Win7 兼容链）"
                },
                &tokens,
            );
            spec_row(ui, "OpenGL 显卡", &format!("{} ({})", state.gl_diag.renderer, state.gl_diag.vendor), &tokens);
            spec_row(ui, "OpenGL 版本", &state.gl_diag.version, &tokens);
            spec_row(
                ui,
                "CJK 系统字体",
                state.loaded_cjk_font.as_deref().unwrap_or("默认英文字体"),
                &tokens,
            );
            spec_row(ui, "解码引擎", state.engine.backend_name(), &tokens);
            if !state.telemetry.video_codec.is_empty() {
                spec_row(
                    ui,
                    "视频轨",
                    &format!(
                        "{} {}x{} @ {:.1}fps · hwdec={}",
                        state.telemetry.video_codec,
                        state.telemetry.video_width,
                        state.telemetry.video_height,
                        state.telemetry.fps,
                        if state.telemetry.hwdec_current.is_empty() {
                            "sw"
                        } else {
                            &state.telemetry.hwdec_current
                        }
                    ),
                    &tokens,
                );
            }
            if let Some(err) = &state.mpv_init_error {
                ui.add_space(4.0);
                Frame::new()
                    .fill(tokens.accent_hdr_bg)
                    .stroke(Stroke::new(1.0, tokens.accent_hdr_border))
                    .corner_radius(CornerRadius::same(RADIUS_SM))
                    .inner_margin(Margin::same(8))
                    .show(ui, |ui| {
                        ui.label(
                            RichText::new(format!(
                                "libmpv-2.dll 状态: {err}\n将兼容 Win7 的 libmpv-2.dll 放在程序同目录后重启即可开启实机视频硬解。"
                            ))
                            .size(FONT_XS)
                            .color(tokens.accent_hdr),
                        );
                    });
            }
        });
    state.show_specs_card = open;
}

fn render_settings_modal(state: &mut PlayerState, ctx: &egui::Context) {
    let tokens = state.tokens();
    let mut open = state.show_settings;
    egui::Window::new(state.i18n.tr("settings"))
        .open(&mut open)
        .collapsible(false)
        .resizable(false)
        .anchor(Align2::CENTER_CENTER, Vec2::ZERO)
        .fixed_size(Vec2::new(620.0, 400.0))
        .show(ctx, |ui| {
            ui.horizontal_top(|ui| {
                // Left 6-tab GPUI sidebar
                ui.vertical(|ui| {
                    ui.set_width(142.0);
                    ui.spacing_mut().item_spacing.y = 4.0;
                    for (tab, icon, label) in [
                        (SettingsTab::General, IconKind::TabWindow, "通用"),
                        (SettingsTab::Playback, IconKind::TabPlayCircle, "播放"),
                        (SettingsTab::Av, IconKind::TabMonitorAv, "音视频"),
                        (SettingsTab::Hotkeys, IconKind::TabKeyboard, "快捷键"),
                        (SettingsTab::Associations, IconKind::TabLink, "文件关联"),
                        (SettingsTab::Advanced, IconKind::TabCode, "高级"),
                    ] {
                        let active = state.settings_tab == tab;
                        let (r, resp) = ui.allocate_exact_size(Vec2::new(136.0, 32.0), Sense::click());
                        if active || resp.hovered() {
                            ui.painter().rect_filled(
                                r,
                                CornerRadius::same(RADIUS_SM),
                                if active {
                                    tokens.selected_row_bg
                                } else {
                                    tokens.control_hover
                                },
                            );
                        }
                        paint_icon_in_rect(
                            ui,
                            &mut state.icons,
                            icon,
                            Rect::from_min_size(Pos2::new(r.left() + 8.0, r.top() + 8.0), Vec2::splat(16.0)),
                            15.0,
                            if active {
                                tokens.accent_primary_hover
                            } else {
                                tokens.fg_icon
                            },
                        );
                        ui.painter().text(
                            Pos2::new(r.left() + 30.0, r.center().y),
                            Align2::LEFT_CENTER,
                            label,
                            FontId::proportional(FONT_SM),
                            if active {
                                Color32::WHITE
                            } else {
                                tokens.fg_primary
                            },
                        );
                        if resp.clicked() {
                            state.settings_tab = tab;
                        }
                    }
                });

                ui.separator();

                // Right settings pane
                ui.vertical(|ui| {
                    ui.set_min_width(440.0);
                    ui.spacing_mut().item_spacing.y = 10.0;
                    match state.settings_tab {
                        SettingsTab::General => {
                            ui.label(RichText::new("界面语言").size(FONT_SM).strong());
                            ui.horizontal_wrapped(|ui| {
                                for (lang, lbl) in [
                                    (UiLanguage::System, "跟随系统"),
                                    (UiLanguage::ZhCn, "简体中文"),
                                    (UiLanguage::ZhTw, "繁體中文"),
                                    (UiLanguage::En, "English"),
                                    (UiLanguage::Ja, "日本語"),
                                ] {
                                    let active = state.settings.general.language == lang;
                                    if pill_action_btn(ui, lbl, active, &tokens).clicked() {
                                        state.set_language(lang);
                                    }
                                }
                            });
                            ui.horizontal(|ui| {
                                ui.label(RichText::new("HDR 120-nit 柔光护眼模式").size(FONT_SM));
                                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                    toggle_switch(ui, &mut state.hdr_dimmed, &tokens);
                                });
                            });
                        }
                        SettingsTab::Playback => {
                            ui.horizontal(|ui| {
                                ui.label(RichText::new("自动记忆并续播上次进度").size(FONT_SM));
                                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                    if toggle_switch(ui, &mut state.settings.playback.resume_playback, &tokens)
                                        .clicked()
                                    {
                                        state.save_settings();
                                    }
                                });
                            });
                            ui.horizontal(|ui| {
                                ui.label(RichText::new("自动加载同目录下一集").size(FONT_SM));
                                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                    if toggle_switch(ui, &mut state.settings.playback.auto_queue_siblings, &tokens)
                                        .clicked()
                                    {
                                        state.save_settings();
                                    }
                                });
                            });
                        }
                        SettingsTab::Av => {
                            let mut vol = state.volume as f32;
                            if ui
                                .add(egui::Slider::new(&mut vol, 0.0..=500.0).text("当前音量").suffix("%"))
                                .changed()
                            {
                                state.set_volume(vol.round() as u16);
                            }
                            ui.label(
                                RichText::new(format!("渲染引擎: {}", state.engine.backend_name()))
                                    .size(FONT_XS)
                                    .color(tokens.fg_muted),
                            );
                        }
                        SettingsTab::Hotkeys => {
                            ui.label(RichText::new("快捷键预设方案").size(FONT_SM).strong());
                            ui.horizontal_wrapped(|ui| {
                                for (preset, lbl) in [
                                    (KeymapPreset::PotPlayer, "PotPlayer"),
                                    (KeymapPreset::Vlc, "VLC"),
                                    (KeymapPreset::Iina, "IINA"),
                                ] {
                                    let active = state.settings.keymap_preset == preset;
                                    if pill_action_btn(ui, lbl, active, &tokens).clicked() {
                                        state.set_keymap_preset(preset);
                                    }
                                }
                            });
                            ui.label(
                                RichText::new(
                                    "Space 播放/暂停 · ←/→ 快进退 5s · ↑/↓ 音量 · M 静音 · Ctrl+M 迷你模式 · P 列表 · Tab 规格诊断 · F11 全屏",
                                )
                                .size(FONT_XS)
                                .color(tokens.fg_secondary),
                            );
                        }
                        SettingsTab::Associations => {
                            ui.label(RichText::new("支持的媒体格式 (94 种全格式目录)").size(FONT_SM).strong());
                            ui.label(
                                RichText::new(
                                    "视频: MP4, MKV, MOV, AVI, WEBM, TS, M2TS, FLV, WMV, RMVB, BDMV/ISO\n音频: FLAC, ALAC, WAV, APE, DSF, DFF, MP3, AAC, M4A, OPUS, OGG, WV\n字幕/歌词: ASS, SSA, SRT, VTT, SUP, LRC, ELRC, TTML, YRC, QRC",
                                )
                                .size(FONT_XS)
                                .color(tokens.fg_secondary),
                            );
                        }
                        SettingsTab::Advanced => {
                            spec_row(ui, "配置目录", &state.data_dir.to_string_lossy(), &tokens);
                            spec_row(ui, "OpenGL 显卡", &state.gl_diag.renderer, &tokens);
                            spec_row(ui, "OpenGL 版本", &state.gl_diag.version, &tokens);
                            if pill_action_btn(ui, "打开完整 Win7 诊断卡片", false, &tokens).clicked() {
                                state.show_specs_card = true;
                            }
                        }
                    }
                });
            });
        });
    state.show_settings = open;
}

fn render_open_url_modal(state: &mut PlayerState, ctx: &egui::Context) {
    let tokens = state.tokens();
    let mut open = state.show_open_url;
    let mut submit = false;
    egui::Window::new(state.i18n.tr("open_url_nas"))
        .open(&mut open)
        .collapsible(false)
        .resizable(false)
        .anchor(Align2::CENTER_CENTER, Vec2::ZERO)
        .fixed_size(Vec2::new(460.0, 148.0))
        .show(ctx, |ui| {
            ui.label(
                RichText::new("支持 HTTP / HTTPS / HLS(m3u8) / RTSP / WebDAV / SMB 链接")
                    .size(FONT_XS)
                    .color(tokens.fg_secondary),
            );
            ui.add_space(8.0);
            let resp = ui.add(
                egui::TextEdit::singleline(&mut state.open_url_input)
                    .hint_text("https://example.com/video.mp4")
                    .desired_width(f32::INFINITY),
            );
            if resp.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) {
                submit = true;
            }
            ui.add_space(12.0);
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if pill_action_btn(ui, "立即播放", true, &tokens).clicked() {
                    submit = true;
                }
            });
        });
    if submit {
        let uri = std::mem::take(&mut state.open_url_input);
        state.show_open_url = false;
        state.open_remote_uri(ctx, uri);
    } else {
        state.show_open_url = open;
    }
}

fn render_goto_time_modal(state: &mut PlayerState, ctx: &egui::Context) {
    let tokens = state.tokens();
    let mut open = state.show_goto_time;
    let mut submit = false;
    egui::Window::new("精准跳转到时间点")
        .open(&mut open)
        .collapsible(false)
        .resizable(false)
        .anchor(Align2::CENTER_CENTER, Vec2::ZERO)
        .fixed_size(Vec2::new(340.0, 132.0))
        .show(ctx, |ui| {
            ui.label(
                RichText::new("输入秒数、MM:SS 或 HH:MM:SS")
                    .size(FONT_XS)
                    .color(tokens.fg_secondary),
            );
            ui.add_space(8.0);
            let resp = ui.add(
                egui::TextEdit::singleline(&mut state.goto_time_input)
                    .hint_text("例如 01:23 或 1:05:00")
                    .desired_width(f32::INFINITY),
            );
            if resp.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) {
                submit = true;
            }
            ui.add_space(10.0);
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if pill_action_btn(ui, "跳转", true, &tokens).clicked() {
                    submit = true;
                }
            });
        });
    if submit {
        if let Some(sec) = parse_time_input(&state.goto_time_input) {
            state.seek_to(sec);
            state.goto_time_input.clear();
            state.show_goto_time = false;
        } else {
            state.show_toast("时间格式无效，请输入 MM:SS 或秒数");
        }
    } else {
        state.show_goto_time = open;
    }
}

fn render_folder_import_modal(state: &mut PlayerState, ctx: &egui::Context) {
    let tokens = state.tokens();
    let Some(scan) = state.pending_folder_import.as_ref() else {
        return;
    };
    let folder_name = scan
        .root_dir
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_else(|| scan.root_dir.to_string_lossy().into_owned());
    let direct_count = scan.direct_files.len();
    let sub_files_count = scan.subdir_files.len();
    let sub_dirs_count = scan.subdir_count;

    let mut choice: Option<Option<bool>> = None;
    egui::Window::new("导入文件夹")
        .collapsible(false)
        .resizable(false)
        .anchor(Align2::CENTER_CENTER, Vec2::ZERO)
        .fixed_size(Vec2::new(420.0, 160.0))
        .show(ctx, |ui| {
            ui.label(
                RichText::new(format!("目录「{folder_name}」包含嵌套子目录："))
                    .size(FONT_MD)
                    .strong()
                    .color(tokens.fg_primary),
            );
            ui.add_space(6.0);
            ui.label(
                RichText::new(format!(
                    "当前目录 {direct_count} 个媒体文件，另外在 {sub_dirs_count} 个子目录中发现 {sub_files_count} 个媒体文件。是否一并导入？"
                ))
                .size(FONT_SM)
                .color(tokens.fg_secondary),
            );
            ui.add_space(16.0);
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if pill_action_btn(ui, "包含子目录全部导入", true, &tokens).clicked() {
                    choice = Some(Some(true));
                }
                if pill_action_btn(ui, "仅导入当前目录", false, &tokens).clicked() {
                    choice = Some(Some(false));
                }
                if pill_action_btn(ui, "取消", false, &tokens).clicked() {
                    choice = Some(None);
                }
            });
        });

    if let Some(opt) = choice {
        match opt {
            Some(include_subdirs) => state.confirm_folder_import(ctx, include_subdirs),
            None => state.pending_folder_import = None,
        }
    }
}

fn render_toast_hud(state: &PlayerState, ctx: &egui::Context, rect: Rect) {
    let Some((msg, _)) = &state.toast_message else {
        return;
    };
    let tokens = state.tokens();
    Area::new(Id::unique("candy_toast_hud"))
        .order(Order::Tooltip)
        .anchor(Align2::CENTER_TOP, Vec2::new(0.0, 60.0))
        .show(ctx, |ui| {
            ui.set_max_width((rect.width() - 40.0).max(180.0));
            Frame::new()
                .fill(tokens.l_osd_badge)
                .stroke(Stroke::new(1.0, tokens.border_osd))
                .corner_radius(CornerRadius::same(RADIUS_PILL))
                .inner_margin(Margin::symmetric(16, 7))
                .show(ui, |ui| {
                    ui.label(RichText::new(msg).size(FONT_SM).color(tokens.fg_primary));
                });
        });
}

fn pill_action_btn(ui: &mut Ui, label: &str, primary: bool, tokens: &ThemeTokens) -> egui::Response {
    let resp = ui.add(
        egui::Button::new(
            RichText::new(label)
                .size(FONT_XS + 0.5)
                .color(if primary {
                    tokens.fg_inverse
                } else {
                    tokens.fg_primary
                }),
        )
        .fill(if primary {
            tokens.accent_primary
        } else {
            tokens.control_fill
        })
        .stroke(if primary {
            Stroke::NONE
        } else {
            Stroke::new(1.0, tokens.border_control)
        })
        .corner_radius(CornerRadius::same(RADIUS_MD))
        .min_size(Vec2::new(0.0, 26.0)),
    );
    if resp.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    resp
}

fn menu_row(
    ui: &mut Ui,
    atlas: &mut crate::components::icons::IconAtlas,
    icon: IconKind,
    label: &str,
    tokens: &ThemeTokens,
) -> egui::Response {
    let (r, resp) = ui.allocate_exact_size(Vec2::new(194.0, 30.0), Sense::click());
    if resp.hovered() {
        ui.painter()
            .rect_filled(r, CornerRadius::same(RADIUS_SM), tokens.control_hover);
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    paint_icon_in_rect(
        ui,
        atlas,
        icon,
        Rect::from_min_size(Pos2::new(r.left() + 8.0, r.top() + 7.0), Vec2::splat(16.0)),
        14.0,
        tokens.fg_icon,
    );
    ui.painter().text(
        Pos2::new(r.left() + 30.0, r.center().y),
        Align2::LEFT_CENTER,
        label,
        FontId::proportional(FONT_SM),
        tokens.fg_primary,
    );
    resp
}

fn spec_row(ui: &mut Ui, label: &str, value: &str, tokens: &ThemeTokens) {
    ui.horizontal(|ui| {
        ui.add_sized(
            Vec2::new(104.0, 18.0),
            egui::Label::new(RichText::new(label).size(FONT_SM).color(tokens.fg_muted)),
        );
        ui.label(
            RichText::new(value)
                .font(FontId::monospace(FONT_XS))
                .color(tokens.fg_primary),
        );
    });
}
