//! 1:1 GPUI Floating Playlist Drawer (`w: 340px, right: 16, top: 48, bottom: 90, p: 12, r: 16`).
//! Includes `[列表 | 最近 | 章节(dynamic)]`, collapsible search, `28px` filter/sort/select/more toolbar,
//! LoopMode `192px` dropdown popover, GPUI empty state (`54×54` icon + 2×`36px` CTAs + `pill_track` source card),
//! virtualized Thumb (`59px`) & Compact (`38px`) queue rows, multi-select batch ops, and date-grouped Recent tab.

use crate::components::icons::{IconKind, icon_button, paint_icon_in_rect};
use crate::components::widgets::{
    ButtonTone, menu_item_row, menu_separator, paint_candy_checkbox_in, paint_kbd_badge_right,
    pill_group, primary_button, secondary_button,
};
use crate::state::{ContextMenuKind, PlayerState, PlaylistEntry, PlaylistTab};
use crate::theme::tokens::{
    FONT_LG, FONT_MD, FONT_SM, FONT_XS, RADIUS_MODAL, RADIUS_SM, ThemeTokens, format_timecode,
};
use candy_core::state::LoopMode;
use egui::{
    Align, Align2, Area, Color32, CornerRadius, FontId, Frame, Id, Layout, Margin, Order, Pos2,
    Rect, ScrollArea, Sense, Shadow, Stroke, StrokeKind, Vec2,
};
use std::path::PathBuf;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

pub fn render_playlist_drawer(
    state: &mut PlayerState,
    ctx: &egui::Context,
    stage_rect: Rect,
    tokens: &ThemeTokens,
    drawer_t: f32,
) {
    if !state.show_playlist {
        state.ui.playlist_loop_menu_open = false;
        state.ui.playlist_sort_menu_open = false;
        state.ui.playlist_more_menu_open = false;
    }

    let drawer_w = 340.0f32.min((stage_rect.width() - 32.0).max(260.0));
    let top_y = stage_rect.top() + 48.0;
    let bottom_y = (stage_rect.bottom() - 90.0).max(top_y + 200.0);
    let drawer_h = bottom_y - top_y;
    let slide_x = crate::components::motion::travel_px(18.0) * (1.0 - drawer_t);
    let drawer_pos = Pos2::new(stage_rect.right() - drawer_w - 16.0 + slide_x, top_y);
    let mut loop_btn_rect = Rect::NOTHING;
    let mut sort_btn_rect = Rect::NOTHING;
    let mut more_btn_rect = Rect::NOTHING;

    Area::new(Id::unique("candy_playlist_drawer"))
        .fixed_pos(drawer_pos)
        .order(Order::Middle)
        .fade_in(false)
        .interactable(state.show_playlist && drawer_t > 0.35)
        .show(ctx, |ui| {
            ui.multiply_opacity(drawer_t);
            Frame::new()
                .fill(tokens.l2_popover)
                .stroke(Stroke::new(1.0, tokens.border_glass))
                .corner_radius(CornerRadius::same(RADIUS_MODAL))
                .inner_margin(Margin::same(12))
                .shadow(Shadow {
                    offset: [0, 12],
                    blur: 32,
                    spread: 0,
                    color: Color32::from_black_alpha(150),
                })
                .show(ui, |ui| {
                    let inner_w = drawer_w - 24.0;
                    let inner_h = drawer_h - 24.0;
                    ui.set_width(inner_w);
                    ui.set_min_height(inner_h);
                    ui.set_max_height(inner_h);
                    ui.spacing_mut().item_spacing.y = 8.0;

                    loop_btn_rect = render_drawer_header(state, ui, ctx, tokens);

                    if state.playlist_tab == PlaylistTab::Current {
                        if state.ui.playlist_search_open && !state.playlist.is_empty() {
                            render_drawer_search_bar(state, ui, tokens);
                        }
                        if !state.playlist.is_empty() {
                            (sort_btn_rect, more_btn_rect) =
                                render_drawer_toolbar(state, ui, ctx, tokens);
                        }
                        render_current_queue(state, ui, ctx, tokens);
                    } else if state.playlist_tab == PlaylistTab::Chapters {
                        render_chapters_tab(state, ui, tokens);
                    } else {
                        render_recent_tab(state, ui, ctx, tokens);
                    }
                });
        });

    // Floating LoopMode / Sort / More sub-popovers anchored cleanly near the drawer top-right.
    if state.show_playlist && state.ui.playlist_loop_menu_open {
        render_loop_mode_popover(
            state,
            ctx,
            Pos2::new(drawer_pos.x + drawer_w - 14.0, top_y + 44.0),
            loop_btn_rect,
            tokens,
        );
    }
    if state.show_playlist && state.ui.playlist_sort_menu_open {
        render_sort_popover(
            state,
            ctx,
            Pos2::new(drawer_pos.x + drawer_w - 50.0, top_y + 82.0),
            sort_btn_rect,
            tokens,
        );
    }
    if state.show_playlist && state.ui.playlist_more_menu_open {
        render_more_popover(
            state,
            ctx,
            Pos2::new(drawer_pos.x + drawer_w - 14.0, top_y + 82.0),
            more_btn_rect,
            tokens,
        );
    }
}

fn render_drawer_header(
    state: &mut PlayerState,
    ui: &mut egui::Ui,
    _ctx: &egui::Context,
    tokens: &ThemeTokens,
) -> Rect {
    let has_chapters = !state.telemetry.chapters.is_empty();
    if !has_chapters && state.playlist_tab == PlaylistTab::Chapters {
        state.playlist_tab = PlaylistTab::Current;
    }

    let mut loop_btn_rect = Rect::NOTHING;
    let w = ui.available_width();
    ui.allocate_ui_with_layout(
        Vec2::new(w, 30.0),
        Layout::left_to_right(Align::Center),
        |ui| {
            // Exact GPUI tab order: `[列表 | 最近]` + dynamic `章节` only when chapters exist!
            if has_chapters {
                let active = match state.playlist_tab {
                    PlaylistTab::Current => 0,
                    PlaylistTab::Recent => 1,
                    PlaylistTab::Chapters => 2,
                };
                if let Some(idx) = pill_group(ui, &["列表", "最近", "章节"], Some(active), tokens) {
                    state.playlist_tab = match idx {
                        0 => PlaylistTab::Current,
                        1 => PlaylistTab::Recent,
                        _ => PlaylistTab::Chapters,
                    };
                    if state.playlist_tab == PlaylistTab::Recent {
                        state.refresh_recent_history();
                    }
                }
            } else {
                let active = usize::from(state.playlist_tab == PlaylistTab::Recent);
                if let Some(idx) = pill_group(ui, &["列表", "最近"], Some(active), tokens) {
                    state.playlist_tab = if idx == 0 {
                        PlaylistTab::Current
                    } else {
                        state.refresh_recent_history();
                        PlaylistTab::Recent
                    };
                }
            }

            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ui.spacing_mut().item_spacing.x = 2.0;
                if icon_button(ui, &mut state.icons, IconKind::Close, 26.0, 12.5, tokens, false, false).clicked() {
                    state.show_playlist = false;
                }
                let loop_icon = match state.loop_mode {
                    LoopMode::LoopSingle => IconKind::RepeatOne,
                    LoopMode::Shuffle => IconKind::Shuffle,
                    _ => IconKind::Repeat,
                };
                let loop_r = icon_button(
                    ui,
                    &mut state.icons,
                    loop_icon,
                    26.0,
                    13.0,
                    tokens,
                    state.ui.playlist_loop_menu_open || state.loop_mode != LoopMode::LoopPlaylist,
                    false,
                );
                loop_btn_rect = loop_r.rect;
                if loop_r.clicked() {
                    state.ui.playlist_loop_menu_open = !state.ui.playlist_loop_menu_open;
                    state.ui.playlist_sort_menu_open = false;
                    state.ui.playlist_more_menu_open = false;
                }
                let view_icon = if state.settings.general.playlist_thumbnail_view {
                    IconKind::ViewThumb
                } else {
                    IconKind::ViewCompact
                };
                if icon_button(ui, &mut state.icons, view_icon, 26.0, 13.0, tokens, false, false).clicked() {
                    state.settings.general.playlist_thumbnail_view =
                        !state.settings.general.playlist_thumbnail_view;
                    state.save_settings();
                }
                if !state.playlist.is_empty()
                    && state.playlist_tab == PlaylistTab::Current
                    && icon_button(
                        ui,
                        &mut state.icons,
                        IconKind::Search,
                        26.0,
                        13.0,
                        tokens,
                        state.ui.playlist_search_open,
                        false,
                    )
                    .clicked()
                {
                    state.ui.playlist_search_open = !state.ui.playlist_search_open;
                    if !state.ui.playlist_search_open {
                        state.playlist_filter.clear();
                    }
                }
            });
        },
    );
    loop_btn_rect
}

fn render_drawer_search_bar(state: &mut PlayerState, ui: &mut egui::Ui, tokens: &ThemeTokens) {
    let w = ui.available_width();
    Frame::new()
        .fill(tokens.control_fill)
        .stroke(Stroke::new(
            1.0,
            if !state.playlist_filter.is_empty() {
                tokens.selected_row_border
            } else {
                tokens.border_control
            },
        ))
        .corner_radius(CornerRadius::same(RADIUS_SM))
        .inner_margin(Margin::symmetric(9, 4))
        .show(ui, |ui| {
            ui.set_width((w - 18.0).max(60.0));
            ui.set_min_height(22.0);
            ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                ui.spacing_mut().item_spacing.x = 6.0;
                let (ir, _) = ui.allocate_exact_size(Vec2::splat(14.0), Sense::hover());
                paint_icon_in_rect(ui, &mut state.icons, IconKind::Search, ir, 12.5, tokens.fg_muted);
                ui.add(
                    egui::TextEdit::singleline(&mut state.playlist_filter)
                        .frame(Frame::NONE)
                        .hint_text("筛选播放列表…")
                        .desired_width((ui.available_width() - 24.0).max(40.0)),
                );
                if !state.playlist_filter.is_empty()
                    && icon_button(ui, &mut state.icons, IconKind::Close, 20.0, 10.0, tokens, false, false).clicked()
                {
                    state.playlist_filter.clear();
                }
            });
        });
}

fn render_drawer_toolbar(
    state: &mut PlayerState,
    ui: &mut egui::Ui,
    _ctx: &egui::Context,
    tokens: &ThemeTokens,
) -> (Rect, Rect) {
    let w = ui.available_width();
    if state.ui.playlist_select_mode {
        // GPUI Batch Multi-Select Bar (`全选 / ↑ / ↓ / 移除(n) / 完成`)
        ui.allocate_ui_with_layout(
            Vec2::new(w, 28.0),
            Layout::left_to_right(Align::Center),
            |ui| {
                ui.spacing_mut().item_spacing.x = 4.0;
                let all_sel = !state.playlist.is_empty()
                    && state.ui.playlist_selected.len() == state.playlist.len();
                if secondary_button(
                    ui,
                    if all_sel { "取消" } else { "全选" },
                    ButtonTone::Normal,
                    false,
                    tokens,
                )
                .clicked()
                {
                    if all_sel {
                        state.ui.playlist_selected.clear();
                    } else {
                        state.ui.playlist_selected = (0..state.playlist.len()).collect();
                    }
                }
                let sel_count = state.ui.playlist_selected.len();
                if secondary_button(
                    ui,
                    &format!("移除({sel_count})"),
                    ButtonTone::Danger,
                    sel_count == 0,
                    tokens,
                )
                .clicked()
                {
                    state.remove_selected_playlist_items();
                }
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if primary_button(ui, "完成", false, tokens).clicked() {
                        state.ui.playlist_select_mode = false;
                        state.ui.playlist_selected.clear();
                    }
                });
            },
        );
        return (Rect::NOTHING, Rect::NOTHING);
    }

    let mut sort_btn_rect = Rect::NOTHING;
    let mut more_btn_rect = Rect::NOTHING;

    // Standard GPUI `28px` Toolbar: Left `[全部 | 视频 | 音频]` + Right count & 3 `26×26` icons
    ui.allocate_ui_with_layout(
        Vec2::new(w, 28.0),
        Layout::left_to_right(Align::Center),
        |ui| {
            if let Some(idx) = pill_group(ui, &["全部", "视频", "音频"], Some(state.ui.playlist_media_filter), tokens) {
                state.ui.playlist_media_filter = idx;
            }
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ui.spacing_mut().item_spacing.x = 2.0;
                let more_r = icon_button(
                    ui,
                    &mut state.icons,
                    IconKind::MoreDots,
                    26.0,
                    13.0,
                    tokens,
                    state.ui.playlist_more_menu_open,
                    false,
                );
                more_btn_rect = more_r.rect;
                if more_r.clicked() {
                    state.ui.playlist_more_menu_open = !state.ui.playlist_more_menu_open;
                    state.ui.playlist_sort_menu_open = false;
                    state.ui.playlist_loop_menu_open = false;
                }
                if icon_button(
                    ui,
                    &mut state.icons,
                    IconKind::CheckSquare,
                    26.0,
                    13.0,
                    tokens,
                    state.ui.playlist_select_mode,
                    false,
                )
                .clicked()
                {
                    state.ui.playlist_select_mode = true;
                    state.ui.playlist_selected.clear();
                }
                let sort_r = icon_button(
                    ui,
                    &mut state.icons,
                    IconKind::FilterSort,
                    26.0,
                    13.0,
                    tokens,
                    state.ui.playlist_sort_menu_open,
                    false,
                );
                sort_btn_rect = sort_r.rect;
                if sort_r.clicked() {
                    state.ui.playlist_sort_menu_open = !state.ui.playlist_sort_menu_open;
                    state.ui.playlist_more_menu_open = false;
                    state.ui.playlist_loop_menu_open = false;
                }
                ui.add_space(4.0);
                ui.label(
                    egui::RichText::new(format!("{} 项", state.playlist.len()))
                        .size(FONT_XS)
                        .color(tokens.fg_muted),
                );
            });
        },
    );
    (sort_btn_rect, more_btn_rect)
}

fn render_current_queue(
    state: &mut PlayerState,
    ui: &mut egui::Ui,
    ctx: &egui::Context,
    tokens: &ThemeTokens,
) {
    if state.playlist.is_empty() {
        render_gpui_playlist_empty_state(state, ui, ctx, tokens);
        return;
    }

    let query = state.playlist_filter.trim().to_ascii_lowercase();
    let media_filter = state.ui.playlist_media_filter;
    let filtered: Vec<(usize, PlaylistEntry)> = state
        .playlist
        .iter()
        .enumerate()
        .filter(|(_, e)| match media_filter {
            1 => !e.is_audio,
            2 => e.is_audio,
            _ => true,
        })
        .filter(|(_, e)| {
            query.is_empty()
                || e.title.to_ascii_lowercase().contains(&query)
                || e.subtitle.to_ascii_lowercase().contains(&query)
        })
        .map(|(i, e)| (i, e.clone()))
        .collect();

    if filtered.is_empty() {
        ui.vertical_centered(|ui| {
            ui.add_space(48.0);
            ui.label(
                egui::RichText::new("没有匹配的媒体项")
                    .size(FONT_MD)
                    .color(tokens.fg_muted),
            );
        });
        return;
    }

    let thumb_mode = state.settings.general.playlist_thumbnail_view;
    let row_h = if thumb_mode { 59.0 } else { 38.0 };
    let mut play_idx: Option<usize> = None;
    let mut toggle_sel: Option<usize> = None;
    let mut open_ctx_menu: Option<(Pos2, usize)> = None;

    ScrollArea::vertical()
        .id_salt("candy_playlist_queue_scroll")
        .auto_shrink([false, false])
        .show_rows(ui, row_h, filtered.len(), |ui, range| {
            ui.spacing_mut().item_spacing.y = 4.0;
            for row_i in range {
                let (orig_idx, entry) = &filtered[row_i];
                let is_active = state.current_index == Some(*orig_idx);
                let is_checked = state.ui.playlist_selected.contains(orig_idx);
                let w = ui.available_width();
                let (rect, resp) = ui.allocate_exact_size(Vec2::new(w, row_h), Sense::click());

                let bg = if is_active {
                    tokens.selected_row_bg
                } else if resp.hovered() {
                    tokens.control_fill
                } else {
                    Color32::TRANSPARENT
                };
                let radius = if thumb_mode { 10 } else { 8 };
                if bg != Color32::TRANSPARENT {
                    ui.painter().rect_filled(rect, CornerRadius::same(radius), bg);
                }
                if is_active {
                    ui.painter().rect_stroke(
                        rect,
                        CornerRadius::same(radius),
                        Stroke::new(1.0, tokens.selected_row_border),
                        StrokeKind::Inside,
                    );
                }

                let mut x = rect.left() + if thumb_mode { 6.0 } else { 10.0 };
                if state.ui.playlist_select_mode {
                    let cb_rect = Rect::from_center_size(
                        Pos2::new(x + 8.0, rect.center().y),
                        Vec2::splat(15.0),
                    );
                    paint_candy_checkbox_in(ui, &mut state.icons, cb_rect, is_checked, tokens);
                    x += 22.0;
                }

                if thumb_mode {
                    // GPUI Thumb Row (`59px`): `80×45` video / `46×46` audio cover tile + title `12px` + sub `11px`
                    let (tw, th) = if entry.is_audio { (46.0, 46.0) } else { (80.0, 45.0) };
                    let thumb_rect = Rect::from_min_size(
                        Pos2::new(x, rect.center().y - th * 0.5),
                        Vec2::new(tw, th),
                    );
                    ui.painter()
                        .rect_filled(thumb_rect, CornerRadius::same(7), tokens.l0_stage);
                    ui.painter().rect_stroke(
                        thumb_rect,
                        CornerRadius::same(7),
                        Stroke::new(1.0, tokens.border_subtle),
                        StrokeKind::Inside,
                    );
                    if is_active && entry.is_audio && let Some(cov) = &state.cover_tex {
                        ui.painter().image(
                            cov.id(),
                            thumb_rect,
                            Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
                            Color32::WHITE,
                        );
                    } else {
                        paint_icon_in_rect(
                            ui,
                            &mut state.icons,
                            if entry.is_audio {
                                IconKind::LyricsNote
                            } else {
                                IconKind::TabPlayCircle
                            },
                            thumb_rect,
                            18.0,
                            if is_active {
                                tokens.accent_primary
                            } else {
                                tokens.fg_muted
                            },
                        );
                    }
                    // Subtle bottom-right short badge pill (`#090B0FD9`), strictly clipped inside thumb_rect
                    if !entry.badge.is_empty() {
                        let short_badge = entry
                            .badge
                            .split_whitespace()
                            .next()
                            .unwrap_or(&entry.badge);
                        let g = ui.painter().layout_no_wrap(
                            short_badge.to_owned(),
                            FontId::monospace(9.0),
                            tokens.fg_secondary,
                        );
                        let pill_w = (g.size().x + 8.0).clamp(22.0, (thumb_rect.width() - 6.0).max(22.0));
                        let bg_pill = Rect::from_min_max(
                            Pos2::new(thumb_rect.right() - 3.0 - pill_w, thumb_rect.bottom() - 15.0),
                            Pos2::new(thumb_rect.right() - 3.0, thumb_rect.bottom() - 3.0),
                        );
                        ui.painter().rect_filled(
                            bg_pill,
                            CornerRadius::same(3),
                            Color32::from_rgba_unmultiplied(9, 11, 15, 217),
                        );
                        ui.painter().with_clip_rect(bg_pill).text(
                            bg_pill.center(),
                            Align2::CENTER_CENTER,
                            short_badge,
                            FontId::monospace(9.0),
                            tokens.fg_secondary,
                        );
                    }
                    let tx = thumb_rect.right() + 8.0;
                    let clip = Rect::from_min_max(
                        Pos2::new(tx, rect.top()),
                        Pos2::new(rect.right() - 6.0, rect.bottom()),
                    );
                    ui.painter().with_clip_rect(clip).text(
                        Pos2::new(tx, rect.top() + 18.0),
                        Align2::LEFT_CENTER,
                        &entry.title,
                        FontId::proportional(FONT_SM),
                        if is_active {
                            tokens.accent_primary_hover
                        } else {
                            tokens.fg_primary
                        },
                    );
                    if !entry.subtitle.is_empty() {
                        ui.painter().with_clip_rect(clip).text(
                            Pos2::new(tx, rect.bottom() - 15.0),
                            Align2::LEFT_CENTER,
                            &entry.subtitle,
                            FontId::proportional(FONT_XS),
                            tokens.fg_muted,
                        );
                    }
                } else {
                    // GPUI Compact Row (`38px`): `22px` mono index + `12px` title + right badge
                    ui.painter().text(
                        Pos2::new(x + 10.0, rect.center().y),
                        Align2::CENTER_CENTER,
                        format!("{:02}", orig_idx + 1),
                        FontId::monospace(FONT_XS),
                        if is_active {
                            tokens.accent_primary
                        } else {
                            tokens.fg_muted
                        },
                    );
                    let tx = x + 28.0;
                    let short_badge = entry
                        .badge
                        .split_whitespace()
                        .next()
                        .unwrap_or(&entry.badge);
                    let badge_w = if short_badge.is_empty() {
                        0.0
                    } else {
                        let g = ui.painter().layout_no_wrap(
                            short_badge.to_owned(),
                            FontId::monospace(FONT_XS),
                            tokens.fg_muted,
                        );
                        (g.size().x + 12.0).min(88.0)
                    };
                    let right_lim = rect.right() - 10.0 - badge_w;
                    let clip = Rect::from_min_max(
                        Pos2::new(tx, rect.top()),
                        Pos2::new(right_lim.max(tx + 20.0), rect.bottom()),
                    );
                    ui.painter().with_clip_rect(clip).text(
                        Pos2::new(tx, rect.center().y),
                        Align2::LEFT_CENTER,
                        &entry.title,
                        FontId::proportional(FONT_SM),
                        if is_active {
                            tokens.accent_primary_hover
                        } else {
                            tokens.fg_primary
                        },
                    );
                    if !short_badge.is_empty() {
                        let badge_clip = Rect::from_min_max(
                            Pos2::new(right_lim.max(tx + 20.0), rect.top()),
                            Pos2::new(rect.right() - 8.0, rect.bottom()),
                        );
                        ui.painter().with_clip_rect(badge_clip).text(
                            Pos2::new(rect.right() - 10.0, rect.center().y),
                            Align2::RIGHT_CENTER,
                            short_badge,
                            FontId::monospace(FONT_XS),
                            tokens.fg_muted,
                        );
                    }
                }

                if resp.hovered() {
                    ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                }
                if resp.secondary_clicked()
                    && let Some(ptr) = resp.interact_pointer_pos()
                {
                    open_ctx_menu = Some((ptr, *orig_idx));
                } else if resp.clicked() {
                    if state.ui.playlist_select_mode {
                        toggle_sel = Some(*orig_idx);
                    } else {
                        play_idx = Some(*orig_idx);
                    }
                }
            }
        });

    if let Some(idx) = play_idx {
        state.play_index(ctx, idx);
    }
    if let Some(idx) = toggle_sel
        && !state.ui.playlist_selected.remove(&idx)
    {
        state.ui.playlist_selected.insert(idx);
    }
    if let Some((pos, idx)) = open_ctx_menu {
        state.ui.context_menu = Some(ContextMenuKind::PlaylistRow { pos, index: idx });
    }
}

/// Exact GPUI Playlist Empty State (`54×54` icon box + `14px` title + `11.5px` hint + 2×`36px` CTAs + `pill_track` source rows).
fn render_gpui_playlist_empty_state(
    state: &mut PlayerState,
    ui: &mut egui::Ui,
    ctx: &egui::Context,
    tokens: &ThemeTokens,
) {
    let w = ui.available_width();
    let avail_h = ui.available_height();
    let top_pad = ((avail_h - 268.0) * 0.42).max(18.0);
    ui.add_space(top_pad);

    ui.vertical_centered(|ui| {
        let (icon_box, _) = ui.allocate_exact_size(Vec2::splat(54.0), Sense::hover());
        ui.painter()
            .rect_filled(icon_box, CornerRadius::same(16), tokens.pill_track);
        ui.painter().rect_stroke(
            icon_box,
            CornerRadius::same(16),
            Stroke::new(1.0, tokens.border_subtle),
            StrokeKind::Inside,
        );
        paint_icon_in_rect(
            ui,
            &mut state.icons,
            IconKind::Playlist,
            icon_box,
            22.0,
            tokens.accent_primary,
        );
        ui.add_space(12.0);
        ui.label(
            egui::RichText::new("播放列表为空")
                .size(FONT_LG)
                .strong()
                .color(tokens.fg_primary),
        );
        ui.add_space(4.0);
        ui.label(
            egui::RichText::new("拖放视频、音频或文件夹到窗口，或从下方添加")
                .size(11.5)
                .color(tokens.fg_muted),
        );
    });

    ui.add_space(16.0);
    // Two equal `h: 36px, r: 10` CTA buttons (`+ 添加文件` primary + `添加文件夹` secondary)
    let mut act: Option<u8> = None;
    ui.allocate_ui_with_layout(
        Vec2::new(w, 36.0),
        Layout::left_to_right(Align::Center),
        |ui| {
            let half = ((w - 8.0) * 0.5).floor();
            let (r1, resp1) = ui.allocate_exact_size(Vec2::new(half, 36.0), Sense::click());
            ui.painter().rect_filled(
                r1,
                CornerRadius::same(10),
                if resp1.hovered() {
                    tokens.accent_primary_hover
                } else {
                    tokens.accent_primary
                },
            );
            ui.painter().text(
                r1.center(),
                Align2::CENTER_CENTER,
                "+ 添加文件",
                FontId::proportional(FONT_SM),
                tokens.fg_inverse,
            );
            if resp1.hovered() {
                ctx.set_cursor_icon(egui::CursorIcon::PointingHand);
            }
            if resp1.clicked() {
                act = Some(1);
            }

            ui.add_space(8.0);
            let (r2, resp2) = ui.allocate_exact_size(Vec2::new(half, 36.0), Sense::click());
            ui.painter().rect_filled(
                r2,
                CornerRadius::same(10),
                if resp2.hovered() {
                    tokens.control_hover
                } else {
                    tokens.control_fill
                },
            );
            ui.painter().rect_stroke(
                r2,
                CornerRadius::same(10),
                Stroke::new(1.0, tokens.border_control),
                StrokeKind::Inside,
            );
            ui.painter().text(
                r2.center(),
                Align2::CENTER_CENTER,
                "添加文件夹",
                FontId::proportional(FONT_SM),
                tokens.fg_primary,
            );
            if resp2.hovered() {
                ctx.set_cursor_icon(egui::CursorIcon::PointingHand);
            }
            if resp2.clicked() {
                act = Some(2);
            }
        },
    );

    ui.add_space(10.0);
    // `pill_track` source card (`p: 4, r: 11`) with `h: 32px` source rows + optical-centered `kbd_badge`
    Frame::new()
        .fill(tokens.pill_track)
        .stroke(Stroke::new(1.0, tokens.border_subtle))
        .corner_radius(CornerRadius::same(11))
        .inner_margin(Margin::same(4))
        .show(ui, |ui| {
            ui.set_width((w - 8.0).max(60.0));
            ui.spacing_mut().item_spacing.y = 2.0;
            if empty_source_row(ui, &mut state.icons, IconKind::TabLink, "打开网络地址 / NAS", "Ctrl+U", tokens).clicked() {
                act = Some(3);
            }
            if empty_source_row(ui, &mut state.icons, IconKind::LyricsNote, "体验音频 / 歌词演示", "Demo", tokens).clicked() {
                act = Some(4);
            }
        });

    match act {
        Some(1) => state.open_files_dialog(ctx),
        Some(2) => state.open_folder_dialog(ctx),
        Some(3) => state.show_open_url = true,
        Some(4) => state.load_demo_showcase(ctx),
        _ => {}
    }
}

fn empty_source_row(
    ui: &mut egui::Ui,
    atlas: &mut crate::components::icons::IconAtlas,
    icon: IconKind,
    label: &str,
    badge: &str,
    tokens: &ThemeTokens,
) -> egui::Response {
    let w = ui.available_width();
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(w, 32.0), Sense::click());
    if resp.hovered() {
        ui.painter()
            .rect_filled(rect, CornerRadius::same(8), tokens.control_fill);
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    let ir = Rect::from_center_size(Pos2::new(rect.left() + 16.0, rect.center().y), Vec2::splat(16.0));
    paint_icon_in_rect(ui, atlas, icon, ir, 13.5, tokens.fg_icon);
    let _ = paint_kbd_badge_right(ui, rect, 8.0, badge, tokens);
    ui.painter().text(
        Pos2::new(rect.left() + 32.0, rect.center().y),
        Align2::LEFT_CENTER,
        label,
        FontId::proportional(FONT_SM),
        if resp.hovered() {
            tokens.fg_primary
        } else {
            tokens.fg_secondary
        },
    );
    resp
}

fn render_chapters_tab(state: &mut PlayerState, ui: &mut egui::Ui, tokens: &ThemeTokens) {
    let chapters = state.telemetry.chapters.clone();
    let pos_sec = state.active_position_sec();
    let active_idx = chapters
        .iter()
        .rposition(|c| pos_sec + 0.25 >= c.start_sec);

    ScrollArea::vertical()
        .id_salt("candy_chapters_scroll")
        .auto_shrink([false, false])
        .show(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 2.0;
            for (idx, ch) in chapters.iter().enumerate() {
                let active = active_idx == Some(idx);
                let w = ui.available_width();
                let (rect, resp) = ui.allocate_exact_size(Vec2::new(w, 34.0), Sense::click());
                if active {
                    ui.painter()
                        .rect_filled(rect, CornerRadius::same(8), tokens.selected_row_bg);
                    ui.painter().rect_stroke(
                        rect,
                        CornerRadius::same(8),
                        Stroke::new(1.0, tokens.selected_row_border),
                        StrokeKind::Inside,
                    );
                } else if resp.hovered() {
                    ui.painter()
                        .rect_filled(rect, CornerRadius::same(8), tokens.control_fill);
                }
                let tc = format_timecode(ch.start_sec, false);
                ui.painter().text(
                    Pos2::new(rect.right() - 10.0, rect.center().y),
                    Align2::RIGHT_CENTER,
                    &tc,
                    FontId::monospace(FONT_XS),
                    if active {
                        tokens.accent_primary
                    } else {
                        tokens.fg_muted
                    },
                );
                let clip = Rect::from_min_max(
                    Pos2::new(rect.left() + 10.0, rect.top()),
                    Pos2::new(rect.right() - 64.0, rect.bottom()),
                );
                ui.painter().with_clip_rect(clip).text(
                    Pos2::new(rect.left() + 10.0, rect.center().y),
                    Align2::LEFT_CENTER,
                    &ch.title,
                    FontId::proportional(FONT_SM),
                    if active {
                        tokens.accent_primary_hover
                    } else {
                        tokens.fg_primary
                    },
                );
                if resp.hovered() {
                    ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                }
                if resp.clicked() {
                    state.seek_to(ch.start_sec);
                }
            }
        });
}

fn render_recent_tab(
    state: &mut PlayerState,
    ui: &mut egui::Ui,
    ctx: &egui::Context,
    tokens: &ThemeTokens,
) {
    if state.recent_history.is_empty() {
        ui.vertical_centered(|ui| {
            ui.add_space(64.0);
            ui.label(
                egui::RichText::new("暂无最近播放记录")
                    .size(FONT_MD)
                    .color(tokens.fg_secondary),
            );
            ui.add_space(4.0);
            ui.label(
                egui::RichText::new("播放过的文件会自动保存在本地历史中")
                    .size(FONT_SM)
                    .color(tokens.fg_muted),
            );
        });
        return;
    }

    let now_sec = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs() as i64;
    let items = state.recent_history.clone();
    let mut open_path: Option<PathBuf> = None;

    ScrollArea::vertical()
        .id_salt("candy_recent_grouped_scroll")
        .auto_shrink([false, false])
        .show(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 2.0;
            let mut last_bucket: Option<&'static str> = None;
            for item in &items {
                let age = (now_sec - item.last_played_at).max(0);
                let bucket = if age < 86_400 {
                    "今天"
                } else if age < 86_400 * 2 {
                    "昨天"
                } else if age < 86_400 * 7 {
                    "本周"
                } else {
                    "更早"
                };
                if last_bucket != Some(bucket) {
                    last_bucket = Some(bucket);
                    ui.add_space(6.0);
                    ui.label(
                        egui::RichText::new(format!("  {bucket}"))
                            .size(FONT_XS)
                            .strong()
                            .color(tokens.fg_muted),
                    );
                    ui.add_space(2.0);
                }

                let w = ui.available_width();
                let (rect, resp) = ui.allocate_exact_size(Vec2::new(w, 34.0), Sense::click());
                if resp.hovered() {
                    ui.painter()
                        .rect_filled(rect, CornerRadius::same(8), tokens.control_fill);
                    ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                }
                let tc = format_timecode(item.duration_sec * f64::from(item.progress_ratio), false);
                ui.painter().text(
                    Pos2::new(rect.right() - 10.0, rect.center().y),
                    Align2::RIGHT_CENTER,
                    &tc,
                    FontId::monospace(FONT_XS),
                    tokens.fg_muted,
                );
                let clip = Rect::from_min_max(
                    Pos2::new(rect.left() + 10.0, rect.top()),
                    Pos2::new(rect.right() - 62.0, rect.bottom()),
                );
                ui.painter().with_clip_rect(clip).text(
                    Pos2::new(rect.left() + 10.0, rect.center().y),
                    Align2::LEFT_CENTER,
                    &item.title,
                    FontId::proportional(FONT_SM),
                    if resp.hovered() {
                        tokens.fg_primary
                    } else {
                        tokens.fg_secondary
                    },
                );
                if resp.clicked() {
                    open_path = Some(PathBuf::from(&item.path));
                }
            }
        });

    if let Some(p) = open_path {
        if p.exists() {
            state.ingest_paths(ctx, &[p], true);
        } else {
            state.ui.error_card = Some((
                "文件不存在或已移动".into(),
                "该历史记录指向的媒体文件在磁盘上已找不到，您可以重新定位或移除记录。".into(),
                Some(p.to_string_lossy().into_owned()),
            ));
        }
    }
}

fn render_loop_mode_popover(
    state: &mut PlayerState,
    ctx: &egui::Context,
    anchor_right_top: Pos2,
    trigger_rect: Rect,
    tokens: &ThemeTokens,
) {
    let modes = [
        (LoopMode::LoopPlaylist, "列表循环"),
        (LoopMode::LoopSingle, "单曲循环"),
        (LoopMode::Shuffle, "随机播放"),
        (LoopMode::Sequential, "顺序播放"),
        (LoopMode::PauseAfterCurrent, "播完当前暂停"),
    ];
    let mut close = false;
    let resp = Area::new(Id::unique("candy_pl_loop_menu"))
        .fixed_pos(anchor_right_top)
        .pivot(Align2::RIGHT_TOP)
        .order(Order::Tooltip)
        .fade_in(false)
        .interactable(true)
        .show(ctx, |ui| {
            Frame::new()
                .fill(tokens.l3_modal)
                .stroke(Stroke::new(1.0, tokens.border_modal))
                .corner_radius(CornerRadius::same(12))
                .inner_margin(Margin::same(5))
                .shadow(Shadow {
                    offset: [0, 8],
                    blur: 20,
                    spread: 0,
                    color: Color32::from_black_alpha(140),
                })
                .show(ui, |ui| {
                    ui.set_width(182.0);
                    ui.spacing_mut().item_spacing.y = 2.0;
                    for (mode, label) in modes {
                        let active = state.loop_mode == mode;
                        let (r, row_resp) = ui.allocate_exact_size(Vec2::new(182.0, 30.0), Sense::click());
                        if active {
                            ui.painter()
                                .rect_filled(r, CornerRadius::same(7), tokens.selected_row_bg);
                        } else if row_resp.hovered() {
                            ui.painter()
                                .rect_filled(r, CornerRadius::same(7), tokens.control_fill);
                        }
                        ui.painter().text(
                            Pos2::new(r.left() + 10.0, r.center().y),
                            Align2::LEFT_CENTER,
                            label,
                            FontId::proportional(FONT_SM),
                            if active {
                                tokens.accent_primary_hover
                            } else {
                                tokens.fg_primary
                            },
                        );
                        if active {
                            let ck = Rect::from_center_size(
                                Pos2::new(r.right() - 14.0, r.center().y),
                                Vec2::splat(16.0),
                            );
                            paint_icon_in_rect(ui, &mut state.icons, IconKind::Check, ck, 12.0, tokens.accent_primary);
                        }
                        if row_resp.hovered() {
                            ctx.set_cursor_icon(egui::CursorIcon::PointingHand);
                        }
                        if row_resp.clicked() {
                            state.loop_mode = mode;
                            state.show_toast(format!("循环模式: {label}"));
                            close = true;
                        }
                    }
                });
        });
    let outside_click = ctx.input(|i| i.pointer.any_pressed())
        && ctx
            .input(|i| i.pointer.interact_pos())
            .is_some_and(|p| !resp.response.rect.contains(p) && !trigger_rect.contains(p));
    if close || outside_click {
        state.ui.playlist_loop_menu_open = false;
    }
}

fn render_sort_popover(
    state: &mut PlayerState,
    ctx: &egui::Context,
    anchor_right_top: Pos2,
    trigger_rect: Rect,
    tokens: &ThemeTokens,
) {
    let modes = ["自然排序 (默认)", "按名称 A→Z", "按名称 Z→A"];
    let mut close = false;
    let resp = Area::new(Id::unique("candy_pl_sort_menu"))
        .fixed_pos(anchor_right_top)
        .pivot(Align2::RIGHT_TOP)
        .order(Order::Tooltip)
        .fade_in(false)
        .interactable(true)
        .show(ctx, |ui| {
            Frame::new()
                .fill(tokens.l3_modal)
                .stroke(Stroke::new(1.0, tokens.border_modal))
                .corner_radius(CornerRadius::same(12))
                .inner_margin(Margin::same(5))
                .show(ui, |ui| {
                    ui.set_width(154.0);
                    ui.spacing_mut().item_spacing.y = 2.0;
                    for (idx, label) in modes.iter().enumerate() {
                        if menu_item_row(ui, &mut state.icons, None, label, None, false, tokens).clicked() {
                            state.ui.playlist_sort_mode = idx;
                            state.sort_playlist(idx);
                            close = true;
                        }
                    }
                });
        });
    let outside_click = ctx.input(|i| i.pointer.any_pressed())
        && ctx
            .input(|i| i.pointer.interact_pos())
            .is_some_and(|p| !resp.response.rect.contains(p) && !trigger_rect.contains(p));
    if close || outside_click {
        state.ui.playlist_sort_menu_open = false;
    }
}

fn render_more_popover(
    state: &mut PlayerState,
    ctx: &egui::Context,
    anchor_right_top: Pos2,
    trigger_rect: Rect,
    tokens: &ThemeTokens,
) {
    let confirm_active = state
        .ui
        .playlist_clear_confirm_until
        .is_some_and(|t| Instant::now() < t);
    if confirm_active {
        ctx.request_repaint_after(Duration::from_millis(250));
    }
    let mut close = false;
    let resp = Area::new(Id::unique("candy_pl_more_menu"))
        .fixed_pos(anchor_right_top)
        .pivot(Align2::RIGHT_TOP)
        .order(Order::Tooltip)
        .fade_in(false)
        .interactable(true)
        .show(ctx, |ui| {
            Frame::new()
                .fill(tokens.l3_modal)
                .stroke(Stroke::new(1.0, tokens.border_modal))
                .corner_radius(CornerRadius::same(12))
                .inner_margin(Margin::same(5))
                .show(ui, |ui| {
                    ui.set_width(206.0);
                    ui.spacing_mut().item_spacing.y = 2.0;
                    if menu_item_row(ui, &mut state.icons, Some(IconKind::Plus), "添加文件…", Some("Ctrl+O"), false, tokens).clicked() {
                        state.open_files_dialog(ctx);
                        close = true;
                    }
                    if menu_item_row(ui, &mut state.icons, Some(IconKind::Folder), "添加文件夹…", None, false, tokens).clicked() {
                        state.open_folder_dialog(ctx);
                        close = true;
                    }
                    if menu_item_row(ui, &mut state.icons, Some(IconKind::TabLink), "打开网络地址…", Some("Ctrl+U"), false, tokens).clicked() {
                        state.show_open_url = true;
                        close = true;
                    }
                    menu_separator(ui, tokens);
                    let clear_lbl = if confirm_active {
                        "再次点击确认清空列表"
                    } else {
                        "清空播放列表"
                    };
                    if menu_item_row(ui, &mut state.icons, Some(IconKind::Trash), clear_lbl, None, true, tokens).clicked() {
                        if confirm_active {
                            state.clear_playlist_with_undo();
                            state.ui.playlist_clear_confirm_until = None;
                            close = true;
                        } else {
                            state.ui.playlist_clear_confirm_until =
                                Some(Instant::now() + Duration::from_secs(3));
                        }
                    }
                });
        });
    let outside_click = ctx.input(|i| i.pointer.any_pressed())
        && ctx
            .input(|i| i.pointer.interact_pos())
            .is_some_and(|p| !resp.response.rect.contains(p) && !trigger_rect.contains(p));
    if close || outside_click {
        state.ui.playlist_more_menu_open = false;
    }
}
