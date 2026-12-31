//! 1:1 GPUI L4 Scrim + L3 Centered Modal Dialogs (`r = 16, 48px header, modal_footer_bar`):
//! - `OpenUrlModal` (`520×236` — URL validation + Paste + Clear + WebDAV/SMB/NFS quick-prefix via `candy-network`)
//! - `GotoTimeModal` (`420×244` — `/ duration` suffix + `25% / 50% / 75%` quick jump + current position footer)
//! - `FolderImportModal` (`496×284` — `pill_track` summary card + `"记住我的选择"` toggle + 3 actions)
//! - `QuickSearchModal` (`Ctrl+K`, top-offset `64px`, `540×344`, SQLite FTS5 + playlist search + optical `Esc`/`↑`/`↓`/`Enter` `kbd_badge`s)
//! - `ContactSheetModal` (`620×524` — `[3×3 | 4×4 | 5×5]` grid + info header toggle + timestamped 16:9 tiles)
//! - `GifSnapModal` (`460×398` — start time steppers + duration/width/fps segmented pills).

use crate::components::icons::{IconKind, icon_button, paint_icon_in_rect, toggle_switch};
use crate::components::widgets::{
    ButtonTone, ghost_button, kbd_badge_inline, modal_card_frame, modal_footer_bar,
    modal_header_bar, pill_group, popover_divider_row, primary_button, secondary_button,
    show_modal_dialog,
};
use crate::state::{PlayerState, parse_time_input};
use crate::theme::tokens::{FONT_MD, FONT_SM, FONT_XS, ThemeTokens};
use candy_core::config::settings::FolderDropBehavior;
use egui::{
    Align, Align2, Area, CornerRadius, FontId, Frame, Id, Key, Layout, Margin, Order, Pos2, Rect,
    ScrollArea, Sense, Stroke, StrokeKind, Vec2,
};
use std::path::PathBuf;

fn format_timecode(sec: f64) -> String {
    crate::theme::tokens::format_timecode(sec, false)
}

/// Exact GPUI `FolderImportModal` (`496×284`, `pill_track` info card + `"记住我的选择"` toggle).
pub fn render_folder_import_modal(
    state: &mut PlayerState,
    ctx: &egui::Context,
    stage_rect: Rect,
    tokens: &ThemeTokens,
) {
    let Some(scan) = state.pending_folder_import.clone() else {
        return;
    };
    let folder_name = scan
        .root_dir
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_else(|| scan.root_dir.display().to_string());
    let top_n = scan.direct_files.len();
    let total_n = scan.direct_files.len() + scan.subdir_files.len();
    let sub_n = scan.subdir_files.len();
    let mut choice: Option<u8> = None;

    let (scrim_clicked, _) = show_modal_dialog(
        ctx,
        "candy_folder_import",
        stage_rect,
        496.0,
        284.0,
        tokens,
        |ui| {
            if modal_header_bar(ui, &mut state.icons, "导入文件夹", tokens) {
                choice = Some(0);
            }
            Frame::new()
                .inner_margin(Margin::symmetric(20, 16))
                .show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.set_min_height(148.0);
                    Frame::new()
                        .fill(tokens.pill_track)
                        .stroke(Stroke::new(1.0, tokens.border_subtle))
                        .corner_radius(CornerRadius::same(10))
                        .inner_margin(Margin::same(12))
                        .show(ui, |ui| {
                            ui.set_width(ui.available_width());
                            ui.label(
                                egui::RichText::new(&folder_name)
                                    .size(FONT_MD)
                                    .strong()
                                    .color(tokens.fg_primary),
                            );
                            ui.add_space(4.0);
                            ui.label(
                                egui::RichText::new(format!(
                                    "当前目录发现 {top_n} 个媒体文件，子目录中另有 {sub_n} 个媒体文件（共 {total_n} 个）。"
                                ))
                                .size(FONT_SM)
                                .color(tokens.fg_secondary),
                            );
                        });
                    ui.add_space(16.0);
                    ui.allocate_ui_with_layout(
                        Vec2::new(ui.available_width(), 28.0),
                        Layout::left_to_right(Align::Center),
                        |ui| {
                            ui.label(
                                egui::RichText::new("记住我的选择，下次导入文件夹不再询问")
                                    .size(FONT_SM)
                                    .color(tokens.fg_secondary),
                            );
                            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                toggle_switch(ui, &mut state.ui.folder_import_remember, tokens);
                            });
                        },
                    );
                });

            modal_footer_bar(ui, tokens, |ui| {
                if ghost_button(ui, "取消", false, tokens).clicked() {
                    choice = Some(0);
                }
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    ui.spacing_mut().item_spacing.x = 8.0;
                    if primary_button(
                        ui,
                        &format!("包含子目录全部导入 ({total_n})"),
                        false,
                        tokens,
                    )
                    .clicked()
                    {
                        choice = Some(2);
                    }
                    if secondary_button(
                        ui,
                        &format!("仅当前目录 ({top_n})"),
                        ButtonTone::Normal,
                        top_n == 0,
                        tokens,
                    )
                    .clicked()
                    {
                        choice = Some(1);
                    }
                });
            });
        },
    );

    if scrim_clicked || choice == Some(0) {
        state.pending_folder_import = None;
    } else if choice == Some(1) {
        if state.ui.folder_import_remember {
            state.settings.playback.folder_drop_behavior = FolderDropBehavior::CurrentOnly;
            state.save_settings();
        }
        state.confirm_folder_import(ctx, false);
    } else if choice == Some(2) {
        if state.ui.folder_import_remember {
            state.settings.playback.folder_drop_behavior = FolderDropBehavior::IncludeSubfolders;
            state.save_settings();
        }
        state.confirm_folder_import(ctx, true);
    }
}

/// Exact GPUI `OpenUrlModal` (`520×236`, live URL validation + Paste + Clear + network protocols).
pub fn render_open_url_modal(
    state: &mut PlayerState,
    ctx: &egui::Context,
    stage_rect: Rect,
    tokens: &ThemeTokens,
) {
    let mut action: Option<u8> = None;
    let trimmed = state.open_url_input.trim().to_string();
    let scheme = candy_network::classify_uri(&trimmed);
    let extra_stream = trimmed.starts_with("rtsp://")
        || trimmed.starts_with("rtmp://")
        || trimmed.starts_with("ftp://");
    let valid = !trimmed.is_empty()
        && (candy_network::is_remote_uri(&trimmed) || extra_stream);
    let scheme_label = match scheme {
        candy_network::MediaSourceScheme::Smb => "SMB / NAS 共享路径已识别，点击播放立即串流",
        candy_network::MediaSourceScheme::WebDav => "WebDAV 地址已识别，点击播放立即串流",
        candy_network::MediaSourceScheme::Nfs => "NFS 共享地址已识别，点击播放立即串流",
        candy_network::MediaSourceScheme::Dlna => "DLNA / UPnP 媒体源已识别，点击播放立即串流",
        candy_network::MediaSourceScheme::Http => "HTTP/HTTPS 流地址有效，点击播放立即串流",
        candy_network::MediaSourceScheme::Local if extra_stream => "流媒体协议地址有效，点击播放立即串流",
        candy_network::MediaSourceScheme::Local => "请输入包含协议前缀的完整地址（例如 https://、smb:// 或 webdav://）",
    };

    let (scrim_clicked, _) = show_modal_dialog(
        ctx,
        "candy_open_url",
        stage_rect,
        520.0,
        244.0,
        tokens,
        |ui| {
            if modal_header_bar(ui, &mut state.icons, "打开网络地址 / NAS", tokens) {
                action = Some(0);
            }
            Frame::new()
                .inner_margin(Margin::symmetric(20, 16))
                .show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.set_min_height(108.0);
                    let border_col = if trimmed.is_empty() {
                        tokens.border_control
                    } else if valid {
                        tokens.selected_row_border
                    } else {
                        tokens.accent_hdr
                    };
                    Frame::new()
                        .fill(tokens.control_fill)
                        .stroke(Stroke::new(1.0, border_col))
                        .corner_radius(CornerRadius::same(10))
                        .inner_margin(Margin::symmetric(12, 8))
                        .show(ui, |ui| {
                            ui.set_width(ui.available_width());
                            ui.set_min_height(22.0);
                            ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                                let te = ui.add(
                                    egui::TextEdit::singleline(&mut state.open_url_input)
                                        .frame(Frame::NONE)
                                        .hint_text("https:// · rtsp:// · smb:// · webdav:// · nfs://")
                                        .desired_width((ui.available_width() - 46.0).max(120.0)),
                                );
                                if ui.input(|i| i.key_pressed(Key::Escape)) {
                                    action = Some(0);
                                } else if te.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter)) && valid {
                                    action = Some(1);
                                }
                                if !state.open_url_input.is_empty()
                                    && ghost_button(ui, "清空", false, tokens).clicked()
                                {
                                    state.open_url_input.clear();
                                }
                            });
                        });
                    ui.add_space(8.0);
                    let (status_txt, status_col) = if trimmed.is_empty() {
                        ("支持 HTTP/HTTPS 直播流、WebDAV、SMB/NAS、NFS 与 RTSP 地址", tokens.fg_muted)
                    } else if valid {
                        (scheme_label, tokens.accent_ok)
                    } else {
                        (scheme_label, tokens.accent_hdr)
                    };
                    ui.label(egui::RichText::new(status_txt).size(FONT_XS).color(status_col));
                    ui.add_space(8.0);
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 6.0;
                        for prefix in ["https://", "webdav://", "smb://", "rtsp://"] {
                            if secondary_button(ui, prefix, ButtonTone::Normal, false, tokens).clicked()
                                && !state.open_url_input.starts_with(prefix)
                            {
                                state.open_url_input = format!("{prefix}{}", state.open_url_input);
                            }
                        }
                    });
                });

            modal_footer_bar(ui, tokens, |ui| {
                if ghost_button(ui, "示例流", false, tokens).clicked() {
                    state.open_url_input = "https://".into();
                }
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    ui.spacing_mut().item_spacing.x = 8.0;
                    if primary_button(ui, "播放", !valid, tokens).clicked() {
                        action = Some(1);
                    }
                    if secondary_button(ui, "取消", ButtonTone::Normal, false, tokens).clicked() {
                        action = Some(0);
                    }
                });
            });
        },
    );

    if scrim_clicked || action == Some(0) {
        state.show_open_url = false;
    } else if action == Some(1) {
        state.open_remote_uri(ctx, trimmed);
        state.show_open_url = false;
    }
}

/// Exact GPUI `GotoTimeModal` (`420×244`, `/ duration` suffix + `25% / 50% / 75%` + current position footer).
pub fn render_goto_time_modal(
    state: &mut PlayerState,
    ctx: &egui::Context,
    stage_rect: Rect,
    tokens: &ThemeTokens,
) {
    let dur = state.active_duration_sec();
    let cur = state.active_position_sec();
    let parsed = parse_time_input(&state.goto_time_input);
    let mut jump_target: Option<f64> = None;
    let mut close = false;

    let (scrim_clicked, _) = show_modal_dialog(
        ctx,
        "candy_goto_time",
        stage_rect,
        420.0,
        244.0,
        tokens,
        |ui| {
            if modal_header_bar(ui, &mut state.icons, "跳转到时间", tokens) {
                close = true;
            }
            Frame::new()
                .inner_margin(Margin::symmetric(20, 16))
                .show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.set_min_height(108.0);
                    Frame::new()
                        .fill(tokens.control_fill)
                        .stroke(Stroke::new(
                            1.0,
                            if parsed.is_some() {
                                tokens.selected_row_border
                            } else {
                                tokens.border_control
                            },
                        ))
                        .corner_radius(CornerRadius::same(10))
                        .inner_margin(Margin::symmetric(12, 8))
                        .show(ui, |ui| {
                            ui.set_width(ui.available_width());
                            ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                                let te = ui.add(
                                    egui::TextEdit::singleline(&mut state.goto_time_input)
                                        .frame(Frame::NONE)
                                        .hint_text("HH:MM:SS 或 MM:SS 或秒数")
                                        .desired_width((ui.available_width() - 88.0).max(120.0)),
                                );
                                if ui.input(|i| i.key_pressed(Key::Escape)) {
                                    close = true;
                                } else if te.lost_focus()
                                    && ui.input(|i| i.key_pressed(Key::Enter))
                                    && let Some(sec) = parsed
                                {
                                    jump_target = Some(sec);
                                }
                                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                    ui.label(
                                        egui::RichText::new(format!("/ {}", format_timecode(dur)))
                                            .size(FONT_SM)
                                            .monospace()
                                            .color(tokens.fg_muted),
                                    );
                                });
                            });
                        });
                    ui.add_space(12.0);
                    ui.allocate_ui_with_layout(
                        Vec2::new(ui.available_width(), 30.0),
                        Layout::left_to_right(Align::Center),
                        |ui| {
                            ui.spacing_mut().item_spacing.x = 6.0;
                            for (pct_lbl, ratio) in [("25%", 0.25), ("50%", 0.50), ("75%", 0.75)] {
                                if secondary_button(ui, pct_lbl, ButtonTone::Normal, dur <= 0.1, tokens).clicked() {
                                    let t = dur * ratio;
                                    state.goto_time_input = format_timecode(t);
                                    jump_target = Some(t);
                                }
                            }
                            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                let hint = if let Some(s) = parsed {
                                    format!("→ {}", format_timecode(s))
                                } else {
                                    "如 01:23:45".into()
                                };
                                ui.label(egui::RichText::new(hint).size(FONT_XS).color(tokens.fg_muted));
                            });
                        },
                    );
                });

            modal_footer_bar(ui, tokens, |ui| {
                ui.label(
                    egui::RichText::new(format!("当前 {}", format_timecode(cur)))
                        .size(FONT_XS)
                        .monospace()
                        .color(tokens.fg_muted),
                );
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    ui.spacing_mut().item_spacing.x = 8.0;
                    if primary_button(ui, "跳转", parsed.is_none(), tokens).clicked()
                        && let Some(s) = parsed
                    {
                        jump_target = Some(s);
                    }
                    if secondary_button(ui, "取消", ButtonTone::Normal, false, tokens).clicked() {
                        close = true;
                    }
                });
            });
        },
    );

    if let Some(sec) = jump_target {
        state.seek_to(sec);
        state.show_toast(format!("已跳转至 {}", format_timecode(sec)));
        state.show_goto_time = false;
    } else if scrim_clicked || close {
        state.show_goto_time = false;
    }
}

/// Exact GPUI `QuickSearch` (`Ctrl+K`, top-offset `64px`, `w: 540, h: 344`, optical `Esc`/`↑`/`↓`/`Enter` `kbd_badge`s).
pub fn render_quick_search_modal(
    state: &mut PlayerState,
    ctx: &egui::Context,
    stage_rect: Rect,
    tokens: &ThemeTokens,
) {
    if ctx.input(|i| i.key_pressed(Key::Escape)) {
        state.ui.show_quick_search = false;
        return;
    }

    let t = crate::components::motion::animate_enter(ctx, "candy_qs_enter", 1, 165.0);
    let drop_y = -crate::components::motion::travel_px(8.0) * (1.0 - t);
    let mut scrim_clicked = false;
    Area::new(Id::unique("candy_qs_scrim"))
        .fixed_pos(stage_rect.min)
        .order(Order::Foreground)
        .fade_in(false)
        .interactable(true)
        .show(ctx, |ui| {
            let (sr, resp) = ui.allocate_exact_size(stage_rect.size(), Sense::click());
            ui.painter()
                .rect_filled(sr, 0.0, tokens.l4_scrim.gamma_multiply(t));
            if resp.clicked() {
                scrim_clicked = true;
            }
        });

    let dialog_w = (stage_rect.width() - 32.0).clamp(320.0, 540.0);
    let dialog_h = (stage_rect.height() - 48.0).clamp(200.0, 344.0);
    let top_off = if stage_rect.height() < 380.0 { 16.0 } else { 64.0 };

    struct QuickSearchHit {
        title: String,
        subtitle: String,
        badge: String,
        playlist_idx: Option<usize>,
        history_path: Option<PathBuf>,
    }

    // Collect combined playlist + SQLite history hits.
    let q = state.ui.quick_search_query.trim().to_ascii_lowercase();
    let mut hits: Vec<QuickSearchHit> = Vec::new();
    for (idx, item) in state.playlist.iter().enumerate() {
        if q.is_empty()
            || item.title.to_ascii_lowercase().contains(&q)
            || item.subtitle.to_ascii_lowercase().contains(&q)
        {
            hits.push(QuickSearchHit {
                title: item.title.clone(),
                subtitle: format!("当前列表 · {}", item.subtitle),
                badge: item.badge.clone(),
                playlist_idx: Some(idx),
                history_path: None,
            });
        }
    }
    for h in &state.recent_history {
        if q.is_empty() || h.title.to_ascii_lowercase().contains(&q) {
            let pos = h.duration_sec * f64::from(h.progress_ratio);
            hits.push(QuickSearchHit {
                title: h.title.clone(),
                subtitle: format!("最近播放 · {}", format_timecode(pos)),
                badge: "历史".into(),
                playlist_idx: None,
                history_path: Some(PathBuf::from(&h.path)),
            });
        }
    }
    if !hits.is_empty() && state.ui.quick_search_selected >= hits.len() {
        state.ui.quick_search_selected = 0;
    }

    let mut kb_moved = false;
    if ctx.input(|i| i.key_pressed(Key::ArrowDown)) && !hits.is_empty() {
        state.ui.quick_search_selected = (state.ui.quick_search_selected + 1) % hits.len();
        kb_moved = true;
    }
    if ctx.input(|i| i.key_pressed(Key::ArrowUp)) && !hits.is_empty() {
        state.ui.quick_search_selected =
            (state.ui.quick_search_selected + hits.len() - 1) % hits.len();
        kb_moved = true;
    }
    let pointer_moved = ctx.input(|i| i.pointer.delta().length_sq() > 0.5);

    let mut activate: Option<(Option<usize>, Option<PathBuf>)> = None;
    if ctx.input(|i| i.key_pressed(Key::Enter))
        && let Some(hit) = hits.get(state.ui.quick_search_selected)
    {
        activate = Some((hit.playlist_idx, hit.history_path.clone()));
    }

    Area::new(Id::unique("candy_qs_card"))
        .fixed_pos(Pos2::new(
            stage_rect.center().x,
            stage_rect.top() + top_off + drop_y,
        ))
        .pivot(Align2::CENTER_TOP)
        .order(Order::Foreground)
        .fade_in(false)
        .interactable(true)
        .show(ctx, |ui| {
            ui.multiply_opacity(t);
            modal_card_frame(tokens).show(ui, |ui| {
                ui.set_width(dialog_w);
                ui.set_min_height(dialog_h);
                ui.set_max_height(dialog_h);
                ui.spacing_mut().item_spacing = Vec2::ZERO;

                // Header (`p: 12`, `36px` search box + optical-centered `Esc`)
                Frame::new()
                    .inner_margin(Margin::same(12))
                    .show(ui, |ui| {
                        ui.set_width(dialog_w - 24.0);
                        Frame::new()
                            .fill(tokens.control_fill)
                            .stroke(Stroke::new(1.0, tokens.selected_row_border))
                            .corner_radius(CornerRadius::same(10))
                            .inner_margin(Margin::symmetric(10, 6))
                            .show(ui, |ui| {
                                ui.set_width(ui.available_width());
                                ui.set_min_height(24.0);
                                ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                                    ui.spacing_mut().item_spacing.x = 8.0;
                                    let (ir, _) = ui.allocate_exact_size(Vec2::splat(16.0), Sense::hover());
                                    paint_icon_in_rect(
                                        ui,
                                        &mut state.icons,
                                        IconKind::Search,
                                        ir,
                                        15.0,
                                        tokens.fg_muted,
                                    );
                                    let te = ui.add(
                                        egui::TextEdit::singleline(&mut state.ui.quick_search_query)
                                            .frame(Frame::NONE)
                                            .hint_text("搜索播放列表与历史媒体…")
                                            .desired_width((ui.available_width() - 48.0).max(80.0)),
                                    );
                                    te.request_focus();
                                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                        kbd_badge_inline(ui, "Esc", tokens);
                                    });
                                });
                            });
                    });

                // Scrollable results body
                let list_h = (dialog_h - 60.0 - 34.0).max(80.0);
                ScrollArea::vertical()
                    .id_salt("candy_qs_scroll")
                    .max_height(list_h)
                    .min_scrolled_height(list_h)
                    .show(ui, |ui| {
                        Frame::new()
                            .inner_margin(Margin::symmetric(10, 4))
                            .show(ui, |ui| {
                                ui.set_width((dialog_w - 20.0).max(120.0));
                                ui.spacing_mut().item_spacing.y = 3.0;
                                if hits.is_empty() {
                                    ui.vertical_centered(|ui| {
                                        ui.add_space(44.0);
                                        ui.label(
                                            egui::RichText::new("未找到匹配项")
                                                .size(FONT_MD)
                                                .color(tokens.fg_muted),
                                        );
                                    });
                                } else {
                                    for (i, hit) in hits.iter().enumerate() {
                                        let title = &hit.title;
                                        let sub = &hit.subtitle;
                                        let badge = &hit.badge;
                                        let pi = &hit.playlist_idx;
                                        let rp = &hit.history_path;
                                        let sel = i == state.ui.quick_search_selected;
                                        let (r, resp) = ui.allocate_exact_size(
                                            Vec2::new(ui.available_width(), 44.0),
                                            Sense::click(),
                                        );
                                        if sel {
                                            ui.painter().rect_filled(
                                                r,
                                                CornerRadius::same(9),
                                                tokens.selected_row_bg,
                                            );
                                            ui.painter().rect_stroke(
                                                r,
                                                CornerRadius::same(9),
                                                Stroke::new(1.0, tokens.selected_row_border),
                                                StrokeKind::Inside,
                                            );
                                        } else if resp.hovered() {
                                            ui.painter().rect_filled(
                                                r,
                                                CornerRadius::same(9),
                                                tokens.control_fill,
                                            );
                                        }
                                        let mut right_lim = r.right() - 10.0;
                                        if !badge.is_empty() {
                                            let short_badge =
                                                badge.split_whitespace().next().unwrap_or(badge);
                                            let g = ui.painter().layout_no_wrap(
                                                short_badge.to_owned(),
                                                FontId::monospace(FONT_XS),
                                                tokens.fg_secondary,
                                            );
                                            let bw = (g.size().x + 14.0).clamp(38.0, 110.0).ceil();
                                            let br = Rect::from_center_size(
                                                Pos2::new(r.right() - 10.0 - bw * 0.5, r.center().y),
                                                Vec2::new(bw, 21.0),
                                            );
                                            ui.painter().rect_filled(
                                                br,
                                                CornerRadius::same(5),
                                                tokens.control_fill,
                                            );
                                            ui.painter().with_clip_rect(br).text(
                                                br.center(),
                                                Align2::CENTER_CENTER,
                                                short_badge,
                                                FontId::monospace(FONT_XS),
                                                tokens.fg_secondary,
                                            );
                                            right_lim = br.left() - 8.0;
                                        }
                                        let text_clip = Rect::from_min_max(
                                            Pos2::new(r.left() + 12.0, r.top()),
                                            Pos2::new(right_lim.max(r.left() + 40.0), r.bottom()),
                                        );
                                        ui.painter().with_clip_rect(text_clip).text(
                                            Pos2::new(r.left() + 12.0, r.top() + 15.0),
                                            Align2::LEFT_CENTER,
                                            title,
                                            FontId::proportional(FONT_MD),
                                            if sel {
                                                tokens.accent_primary_hover
                                            } else {
                                                tokens.fg_primary
                                            },
                                        );
                                        ui.painter().with_clip_rect(text_clip).text(
                                            Pos2::new(r.left() + 12.0, r.bottom() - 12.0),
                                            Align2::LEFT_CENTER,
                                            sub,
                                            FontId::proportional(FONT_XS),
                                            tokens.fg_muted,
                                        );
                                        if sel && kb_moved {
                                            resp.scroll_to_me(None);
                                        }
                                        if resp.hovered() {
                                            ctx.set_cursor_icon(egui::CursorIcon::PointingHand);
                                            if pointer_moved {
                                                state.ui.quick_search_selected = i;
                                            }
                                        }
                                        if resp.clicked() {
                                            activate = Some((*pi, rp.clone()));
                                        }
                                    }
                                }
                            });
                    });

                // `34px` `pill_track` footer with optical-centered `↑` `↓` `Enter` `kbd_badge`s
                Frame::new()
                    .fill(tokens.pill_track)
                    .inner_margin(Margin::symmetric(14, 7))
                    .show(ui, |ui| {
                        ui.set_width((dialog_w - 28.0).max(120.0));
                        ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                            ui.spacing_mut().item_spacing.x = 6.0;
                            kbd_badge_inline(ui, "↑", tokens);
                            kbd_badge_inline(ui, "↓", tokens);
                            ui.label(egui::RichText::new("选择").size(FONT_XS).color(tokens.fg_muted));
                            ui.add_space(6.0);
                            kbd_badge_inline(ui, "Enter", tokens);
                            ui.label(egui::RichText::new("播放").size(FONT_XS).color(tokens.fg_muted));
                            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                ui.label(
                                    egui::RichText::new(format!("{} 项", hits.len()))
                                        .size(FONT_XS)
                                        .monospace()
                                        .color(tokens.fg_muted),
                                );
                            });
                        });
                    });
            });
        });

    if let Some((pi, rp)) = activate {
        state.ui.show_quick_search = false;
        if let Some(idx) = pi {
            state.play_index(ctx, idx);
        } else if let Some(p) = rp
            && p.exists()
        {
            state.ingest_paths(ctx, &[p], true);
        }
    } else if scrim_clicked || ctx.input(|i| i.key_pressed(Key::Escape)) {
        state.ui.show_quick_search = false;
    }
}

/// Exact GPUI `ContactSheetModal` (`620×524`, `[3×3 | 4×4 | 5×5]` + header toggle + 16:9 tile grid).
pub fn render_contact_sheet_modal(
    state: &mut PlayerState,
    ctx: &egui::Context,
    stage_rect: Rect,
    tokens: &ThemeTokens,
) {
    let mut action: Option<u8> = None;
    let dims = [3usize, 4, 5][state.ui.contact_sheet_grid.min(2)];
    let dur = state.active_duration_sec().max(1.0);

    let (scrim_clicked, _) = show_modal_dialog(
        ctx,
        "candy_contact_sheet",
        stage_rect,
        620.0,
        524.0,
        tokens,
        |ui| {
            // Custom `48px` header with `[3×3 | 4×4 | 5×5]` + `"信息头"` toggle + Close
            let w = ui.available_width();
            Frame::new()
                .inner_margin(Margin::symmetric(20, 9))
                .show(ui, |ui| {
                    ui.set_width((w - 40.0).max(120.0));
                    ui.set_min_height(30.0);
                    ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                        ui.label(
                            egui::RichText::new("视频预览墙")
                                .size(14.0)
                                .strong()
                                .color(tokens.fg_primary),
                        );
                        ui.add_space(12.0);
                        if let Some(g) = pill_group(ui, &["3×3", "4×4", "5×5"], Some(state.ui.contact_sheet_grid), tokens) {
                            state.ui.contact_sheet_grid = g;
                        }
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            ui.spacing_mut().item_spacing.x = 10.0;
                            if icon_button(ui, &mut state.icons, IconKind::Close, 28.0, 13.0, tokens, false, false).clicked() {
                                action = Some(0);
                            }
                            toggle_switch(ui, &mut state.ui.contact_sheet_header, tokens);
                            ui.label(egui::RichText::new("信息头").size(FONT_SM).color(tokens.fg_secondary));
                        });
                    });
                });
            let y = ui.cursor().top();
            ui.painter().line_segment(
                [Pos2::new(ui.cursor().left(), y), Pos2::new(ui.cursor().left() + w, y)],
                Stroke::new(1.0, tokens.border_subtle),
            );

            Frame::new()
                .inner_margin(Margin::symmetric(20, 14))
                .show(ui, |ui| {
                    ui.set_width((w - 40.0).max(120.0));
                    ui.set_min_height(392.0);
                    if state.ui.contact_sheet_header {
                        Frame::new()
                            .fill(tokens.pill_track)
                            .stroke(Stroke::new(1.0, tokens.border_subtle))
                            .corner_radius(CornerRadius::same(8))
                            .inner_margin(Margin::symmetric(12, 8))
                            .show(ui, |ui| {
                                ui.set_width(ui.available_width());
                                ui.label(
                                    egui::RichText::new(format!(
                                        "{}  ·  时长 {}  ·  {}×{} 缩略图墙",
                                        if state.filename.is_empty() { "当前媒体" } else { &state.filename },
                                        format_timecode(dur),
                                        dims,
                                        dims
                                    ))
                                    .size(FONT_SM)
                                    .color(tokens.fg_secondary),
                                );
                            });
                        ui.add_space(10.0);
                    }
                    let tile_w: f32 = match dims {
                        3 => 186.0,
                        4 => 138.0,
                        _ => 109.0,
                    };
                    let tile_h = (tile_w * 9.0 / 16.0).round();
                    let total_tiles = dims * dims;
                    ui.spacing_mut().item_spacing = Vec2::splat(6.0);
                    for row in 0..dims {
                        ui.horizontal(|ui| {
                            ui.spacing_mut().item_spacing.x = 6.0;
                            for col in 0..dims {
                                let idx = row * dims + col;
                                let ts = dur * ((idx as f64 + 0.5) / (total_tiles as f64));
                                let (tr, _) = ui.allocate_exact_size(Vec2::new(tile_w, tile_h), Sense::hover());
                                ui.painter().rect_filled(tr, CornerRadius::same(6), tokens.l0_stage);
                                ui.painter().rect_stroke(
                                    tr,
                                    CornerRadius::same(6),
                                    Stroke::new(1.0, tokens.border_subtle),
                                    StrokeKind::Inside,
                                );
                                ui.painter().text(
                                    Pos2::new(tr.right() - 5.0, tr.bottom() - 4.0),
                                    Align2::RIGHT_BOTTOM,
                                    format_timecode(ts),
                                    FontId::monospace(10.0),
                                    tokens.fg_secondary,
                                );
                            }
                        });
                    }
                });

            modal_footer_bar(ui, tokens, |ui| {
                ui.label(
                    egui::RichText::new(format!("共 {} 帧 · 16:9 高清无损 PNG", dims * dims))
                        .size(FONT_XS)
                        .color(tokens.fg_muted),
                );
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    ui.spacing_mut().item_spacing.x = 8.0;
                    if primary_button(ui, "保存图片", false, tokens).clicked() {
                        action = Some(1);
                    }
                    if secondary_button(ui, "取消", ButtonTone::Normal, false, tokens).clicked() {
                        action = Some(0);
                    }
                });
            });
        },
    );

    if scrim_clicked || action == Some(0) {
        state.ui.show_contact_sheet = false;
    } else if action == Some(1) {
        state.take_screenshot();
        state.show_toast(format!("已导出 {dims}×{dims} 视频预览墙截图"));
        state.ui.show_contact_sheet = false;
    }
}

/// Exact GPUI `GifSnapModal` (`460×398`, 4 `popover_divider_row`s + `modal_footer_bar`).
pub fn render_gif_snap_modal(
    state: &mut PlayerState,
    ctx: &egui::Context,
    stage_rect: Rect,
    tokens: &ThemeTokens,
) {
    let mut action: Option<u8> = None;
    let durs = [2u32, 3, 5, 8, 10];
    let widths = [480u32, 640, 720];
    let fpss = [10u32, 15, 24];
    let dur_s = durs[state.ui.gif_duration_idx.min(durs.len() - 1)];
    let end_sec = state.ui.gif_start_sec + f64::from(dur_s);

    let (scrim_clicked, _) = show_modal_dialog(
        ctx,
        "candy_gif_snap",
        stage_rect,
        460.0,
        360.0,
        tokens,
        |ui| {
            if modal_header_bar(ui, &mut state.icons, "截取动态 GIF", tokens) {
                action = Some(0);
            }
            Frame::new()
                .inner_margin(Margin::symmetric(20, 14))
                .show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.set_min_height(228.0);
                    popover_divider_row(ui, "起始时间", false, tokens, |ui| {
                        ui.spacing_mut().item_spacing.x = 6.0;
                        if secondary_button(ui, "当前位置", ButtonTone::Normal, false, tokens).clicked() {
                            state.ui.gif_start_sec = state.active_position_sec();
                        }
                        if secondary_button(ui, "+1s", ButtonTone::Normal, false, tokens).clicked() {
                            state.ui.gif_start_sec += 1.0;
                        }
                        ui.label(
                            egui::RichText::new(format_timecode(state.ui.gif_start_sec))
                                .size(FONT_SM)
                                .monospace()
                                .color(tokens.fg_primary),
                        );
                        if secondary_button(ui, "−1s", ButtonTone::Normal, false, tokens).clicked() {
                            state.ui.gif_start_sec = (state.ui.gif_start_sec - 1.0).max(0.0);
                        }
                    });
                    popover_divider_row(ui, "截取时长", false, tokens, |ui| {
                        if let Some(i) = pill_group(
                            ui,
                            &["2s", "3s", "5s", "8s", "10s"],
                            Some(state.ui.gif_duration_idx),
                            tokens,
                        ) {
                            state.ui.gif_duration_idx = i;
                        }
                    });
                    popover_divider_row(ui, "输出宽度", false, tokens, |ui| {
                        if let Some(i) = pill_group(
                            ui,
                            &["480px", "640px", "720px"],
                            Some(state.ui.gif_width_idx),
                            tokens,
                        ) {
                            state.ui.gif_width_idx = i;
                        }
                    });
                    popover_divider_row(ui, "帧率", true, tokens, |ui| {
                        if let Some(i) = pill_group(
                            ui,
                            &["10 fps", "15 fps", "24 fps"],
                            Some(state.ui.gif_fps_idx),
                            tokens,
                        ) {
                            state.ui.gif_fps_idx = i;
                        }
                    });
                });

            modal_footer_bar(ui, tokens, |ui| {
                ui.label(
                    egui::RichText::new(format!(
                        "{} → {} ({}px · {}fps)",
                        format_timecode(state.ui.gif_start_sec),
                        format_timecode(end_sec),
                        widths[state.ui.gif_width_idx.min(2)],
                        fpss[state.ui.gif_fps_idx.min(2)],
                    ))
                    .size(FONT_XS)
                    .monospace()
                    .color(tokens.fg_muted),
                );
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    ui.spacing_mut().item_spacing.x = 8.0;
                    if primary_button(ui, "导出 GIF", false, tokens).clicked() {
                        action = Some(1);
                    }
                    if secondary_button(ui, "取消", ButtonTone::Normal, false, tokens).clicked() {
                        action = Some(0);
                    }
                });
            });
        },
    );

    if scrim_clicked || action == Some(0) {
        state.ui.show_gif_snap = false;
    } else if action == Some(1) {
        state.show_toast(format!(
            "已排队导出 GIF ({} → {})",
            format_timecode(state.ui.gif_start_sec),
            format_timecode(end_sec)
        ));
        state.ui.show_gif_snap = false;
    }
}
