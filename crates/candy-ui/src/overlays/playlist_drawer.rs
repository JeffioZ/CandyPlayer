//! 1:1 Floating Playlist Drawer (`w: 340px, right: 16, top: 48, bottom: 90, p: 12, r: 16`).
//! Includes `[列表 | 最近 | 章节(dynamic)]`, collapsible search, `28px` filter/sort/select/more toolbar,
//! LoopMode `192px` dropdown popover, empty state (`54×54` icon + 2×`36px` CTAs + `pill_track` source card),
//! virtualized Thumb (`59px`) & Compact (`38px`) queue rows, multi-select batch ops, and date-grouped Recent tab.

use crate::components::icons::{IconKind, icon_button, paint_icon_in_rect};
use crate::components::widgets::{
    ButtonTone, menu_item_row, menu_item_row_ex, menu_separator, paint_candy_checkbox_in,
    paint_galley_centered_y, paint_text_centered_y, paint_top_specular_line, pill_group,
    secondary_button, truncate_text_to_width,
};
use crate::state::{ContextMenuKind, PlayerState, PlaylistEntry, PlaylistSource, PlaylistTab};
use crate::theme::tokens::{
    FONT_LG, FONT_MD, FONT_SM, FONT_XS, RADIUS_MODAL, RADIUS_SM, ThemeTokens, font_medium,
    font_mono_semibold, font_semibold, format_timecode,
};
use candy_core::state::LoopMode;
use egui::{
    Align, Align2, Area, Color32, CornerRadius, FontId, Frame, Id, Layout, Margin, Order, Pos2,
    Rect, ScrollArea, Sense, Stroke, StrokeKind, Vec2,
};
use std::path::PathBuf;
use std::time::{Duration, Instant};

/// Compute aspect-preserving center-crop UV rectangle so album covers never stretch inside
/// either `46×46` square or `80×45` widescreen thumbnail slots.
fn cover_crop_uv(tex_size: Vec2, slot_size: Vec2) -> Rect {
    let tw = tex_size.x.max(1.0);
    let th = tex_size.y.max(1.0);
    let tex_aspect = tw / th;
    let slot_aspect = slot_size.x.max(1.0) / slot_size.y.max(1.0);
    if tex_aspect > slot_aspect {
        let keep_w = (slot_aspect / tex_aspect).clamp(0.05, 1.0);
        let pad = (1.0 - keep_w) * 0.5;
        Rect::from_min_max(Pos2::new(pad, 0.0), Pos2::new(1.0 - pad, 1.0))
    } else {
        let keep_h = (tex_aspect / slot_aspect).clamp(0.05, 1.0);
        let pad = (1.0 - keep_h) * 0.5;
        Rect::from_min_max(Pos2::new(0.0, pad), Pos2::new(1.0, 1.0 - pad))
    }
}

pub fn render_playlist_drawer(
    state: &mut PlayerState,
    ctx: &egui::Context,
    stage_rect: Rect,
    tokens: &ThemeTokens,
    drawer_t: f32,
) {
    if !state.show_playlist || state.playlist_tab != PlaylistTab::Current {
        state.ui.playlist_loop_menu_open = false;
        state.ui.playlist_sort_menu_open = false;
        state.ui.playlist_more_menu_open = false;
    }

    let drawer_w = 340.0f32.min((stage_rect.width() - 32.0).max(260.0));
    let avail_h = (stage_rect.height() - 56.0).max(160.0);
    let preferred_top = stage_rect.top() + 48.0;
    let preferred_h = (stage_rect.bottom() - 90.0 - preferred_top).clamp(160.0, avail_h);
    let top_y = if preferred_top + preferred_h > stage_rect.bottom() - 12.0 {
        (stage_rect.bottom() - 12.0 - preferred_h).max(stage_rect.top() + 8.0)
    } else {
        preferred_top
    };
    let drawer_h = preferred_h.min((stage_rect.bottom() - 8.0 - top_y).max(160.0));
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
            let card_resp = Frame::new()
                .fill(tokens.l2_popover)
                .stroke(Stroke::new(1.0, tokens.border_glass))
                .corner_radius(CornerRadius::same(RADIUS_MODAL))
                .inner_margin(Margin::same(12))
                .shadow(tokens.shadow_popover())
                .show(ui, |ui| {
                    let inner_w = drawer_w - 24.0;
                    let inner_h = drawer_h - 24.0;
                    ui.set_width(inner_w);
                    ui.set_min_height(inner_h);
                    ui.set_max_height(inner_h);
                    ui.spacing_mut().item_spacing.y = 10.0;

                    loop_btn_rect = render_drawer_header(state, ui, ctx, tokens);

                    let tab_key = (state.playlist_tab as u64) * 2
                        + u64::from(state.settings.general.playlist_thumbnail_view);
                    let tab_alpha = crate::components::motion::animate_tab_reveal(
                        ctx,
                        "candy_playlist_tab_reveal",
                        tab_key,
                        150.0,
                    );
                    ui.vertical(|ui| {
                        ui.multiply_opacity(tab_alpha);
                        ui.spacing_mut().item_spacing.y = 10.0;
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
            paint_top_specular_line(
                ui.painter(),
                card_resp.response.rect,
                f32::from(RADIUS_MODAL),
                drawer_t,
                ctx.pixels_per_point(),
            );
        });

    // Floating LoopMode / Sort / More sub-popovers anchored directly to their trigger buttons
    // and constrained cleanly inside `stage_rect`.
    let pop_top_fallback = if state.ui.playlist_search_open && !state.playlist.is_empty() {
        top_y + 120.0
    } else {
        top_y + 82.0
    };
    if state.show_playlist
        && state.playlist_tab == PlaylistTab::Current
        && state.ui.playlist_loop_menu_open
    {
        let anchor = if loop_btn_rect.is_positive() {
            Pos2::new(loop_btn_rect.right(), loop_btn_rect.bottom() + 4.0)
        } else {
            Pos2::new(drawer_pos.x + drawer_w - 14.0, top_y + 44.0)
        };
        render_loop_mode_popover(state, ctx, stage_rect, anchor, loop_btn_rect, tokens);
    } else {
        crate::components::motion::reset_enter(ctx, "candy_pl_loop_menu_enter");
    }
    if state.show_playlist
        && state.playlist_tab == PlaylistTab::Current
        && state.ui.playlist_sort_menu_open
    {
        let anchor = if sort_btn_rect.is_positive() {
            Pos2::new(sort_btn_rect.right(), sort_btn_rect.bottom() + 4.0)
        } else {
            Pos2::new(drawer_pos.x + drawer_w - 50.0, pop_top_fallback)
        };
        render_sort_popover(state, ctx, stage_rect, anchor, sort_btn_rect, tokens);
    } else {
        crate::components::motion::reset_enter(ctx, "candy_pl_sort_menu_enter");
    }
    if state.show_playlist
        && state.playlist_tab == PlaylistTab::Current
        && state.ui.playlist_more_menu_open
    {
        let anchor = if more_btn_rect.is_positive() {
            Pos2::new(more_btn_rect.right(), more_btn_rect.bottom() + 4.0)
        } else {
            Pos2::new(drawer_pos.x + drawer_w - 14.0, pop_top_fallback)
        };
        render_more_popover(state, ctx, stage_rect, anchor, more_btn_rect, tokens);
    } else {
        crate::components::motion::reset_enter(ctx, "candy_pl_more_menu_enter");
    }
}

fn render_drawer_header(
    state: &mut PlayerState,
    ui: &mut egui::Ui,
    ctx: &egui::Context,
    tokens: &ThemeTokens,
) -> Rect {
    let has_chapters = !state.telemetry.chapters.is_empty();
    if !has_chapters && state.playlist_tab == PlaylistTab::Chapters {
        state.playlist_tab = PlaylistTab::Current;
    }

    let mut loop_btn_rect = Rect::NOTHING;
    let mut tip: Option<(Rect, String)> = None;
    let w = ui.available_width();
    let tab_queue = state.i18n.tr("playlist_queue_tab").to_string();
    let tab_recent = state.i18n.tr("recent").to_string();
    let tab_chap = state.i18n.tr("chapters").to_string();

    ui.allocate_ui_with_layout(
        Vec2::new(w, 30.0),
        Layout::left_to_right(Align::Center),
        |ui| {
            // tab order: `[列表 | 最近]` + dynamic `章节` only when chapters exist!
            if has_chapters {
                let active = match state.playlist_tab {
                    PlaylistTab::Current => 0,
                    PlaylistTab::Recent => 1,
                    PlaylistTab::Chapters => 2,
                };
                if let Some(idx) = pill_group(
                    ui,
                    &[tab_queue.as_str(), tab_recent.as_str(), tab_chap.as_str()],
                    Some(active),
                    tokens,
                ) {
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
                if let Some(idx) =
                    pill_group(ui, &[tab_queue.as_str(), tab_recent.as_str()], Some(active), tokens)
                {
                    state.playlist_tab = if idx == 0 {
                        PlaylistTab::Current
                    } else {
                        state.refresh_recent_history();
                        PlaylistTab::Recent
                    };
                }
            }

            let is_queue = state.playlist_tab == PlaylistTab::Current;
            let btn_sz = if w < 296.0 {
                22.0
            } else if has_chapters && w < 330.0 {
                24.0
            } else {
                26.0
            };
            let btn_gap = if w < 330.0 { 1.0 } else { 2.0 };
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ui.spacing_mut().item_spacing.x = btn_gap;
                let close_r = icon_button(
                    ui,
                    &mut state.icons,
                    IconKind::Close,
                    btn_sz,
                    12.5,
                    tokens,
                    false,
                    false,
                );
                if close_r.hovered() {
                    tip = Some((close_r.rect, state.i18n.tr("pl_tip_close").to_string()));
                }
                if close_r.clicked() {
                    state.show_playlist = false;
                }

                // Loop Mode & View Toggle ONLY on Queue tab (1:1 drawer.rs:1059, 1097!)
                if is_queue {
                    let loop_icon = match state.loop_mode {
                        LoopMode::Sequential => IconKind::ListOrdered,
                        LoopMode::LoopPlaylist => IconKind::Repeat,
                        LoopMode::LoopSingle => IconKind::RepeatOne,
                        LoopMode::Shuffle => IconKind::Shuffle,
                        LoopMode::PauseAfterCurrent => IconKind::PauseCircle,
                    };
                    let loop_r = icon_button(
                        ui,
                        &mut state.icons,
                        loop_icon,
                        btn_sz,
                        13.0,
                        tokens,
                        state.ui.playlist_loop_menu_open
                            || state.loop_mode != LoopMode::Sequential,
                        false,
                    );
                    loop_btn_rect = loop_r.rect;
                    if loop_r.hovered() {
                        let mode_lbl = match state.loop_mode {
                            LoopMode::Sequential => state.i18n.tr("loop_sequential"),
                            LoopMode::LoopPlaylist => state.i18n.tr("loop_playlist"),
                            LoopMode::LoopSingle => state.i18n.tr("loop_single"),
                            LoopMode::Shuffle => state.i18n.tr("loop_shuffle"),
                            LoopMode::PauseAfterCurrent => state.i18n.tr("loop_pause_after"),
                        };
                        tip = Some((loop_r.rect, mode_lbl.to_string()));
                    }
                    if loop_r.clicked() {
                        state.ui.playlist_loop_menu_open = !state.ui.playlist_loop_menu_open;
                        state.ui.playlist_sort_menu_open = false;
                        state.ui.playlist_more_menu_open = false;
                    }

                    let thumb_on = state.settings.general.playlist_thumbnail_view;
                    let view_icon = if thumb_on {
                        IconKind::ViewThumb
                    } else {
                        IconKind::ViewCompact
                    };
                    let view_r = icon_button(
                        ui,
                        &mut state.icons,
                        view_icon,
                        btn_sz,
                        13.0,
                        tokens,
                        thumb_on,
                        false,
                    );
                    if view_r.hovered() {
                        let k = if thumb_on { "pl_tip_compact" } else { "pl_tip_thumbs" };
                        tip = Some((view_r.rect, state.i18n.tr(k).to_string()));
                    }
                    if view_r.clicked() {
                        state.settings.general.playlist_thumbnail_view = !thumb_on;
                        state.save_settings();
                    }

                    if !state.playlist.is_empty() {
                        let sr = icon_button(
                            ui,
                            &mut state.icons,
                            IconKind::Search,
                            btn_sz,
                            13.0,
                            tokens,
                            state.ui.playlist_search_open,
                            false,
                        );
                        if sr.hovered() {
                            tip = Some((sr.rect, state.i18n.tr("pl_tip_search").to_string()));
                        }
                        if sr.clicked() {
                            state.ui.playlist_search_open = !state.ui.playlist_search_open;
                            if state.ui.playlist_search_open {
                                ctx.data_mut(|d| {
                                    d.insert_temp(Id::unique("candy_pl_search_autofocus"), true);
                                });
                            } else {
                                state.playlist_filter.clear();
                            }
                        }
                    }
                }
            });
        },
    );
    if let Some((anchor, lbl)) = tip {
        crate::components::widgets::show_tooltip_pill(ctx, anchor, &lbl, None, tokens);
    }
    loop_btn_rect
}

fn render_drawer_search_bar(state: &mut PlayerState, ui: &mut egui::Ui, tokens: &ThemeTokens) {
    let w = ui.available_width();
    let placeholder = state.i18n.tr("pl_search_placeholder").to_string();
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
            let inner_w = (w - 18.0).max(60.0);
            ui.set_min_width(inner_w);
            ui.set_max_width(inner_w);
            ui.set_min_height(22.0);
            ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                ui.spacing_mut().item_spacing.x = 6.0;
                let (ir, _) = ui.allocate_exact_size(Vec2::splat(14.0), Sense::hover());
                paint_icon_in_rect(ui, &mut state.icons, IconKind::Search, ir, 12.5, tokens.fg_muted);
                let te = ui.add(
                    egui::TextEdit::singleline(&mut state.playlist_filter)
                        .frame(Frame::NONE)
                        .hint_text(&placeholder)
                        .desired_width((inner_w - 46.0).max(40.0)),
                );
                let need_focus = ui.ctx().data_mut(|d| {
                    let id = Id::unique("candy_pl_search_autofocus");
                    let v = d.get_temp::<bool>(id).unwrap_or(false);
                    if v {
                        d.insert_temp(id, false);
                    }
                    v
                });
                if need_focus {
                    te.request_focus();
                }
                if (te.has_focus() || te.lost_focus()) && ui.input(|i| i.key_pressed(egui::Key::Escape)) {
                    if !state.playlist_filter.is_empty() {
                        state.playlist_filter.clear();
                    } else {
                        state.ui.playlist_search_open = false;
                        te.surrender_focus();
                    }
                }
                // Always visible Close button: clears query if non-empty, else collapses search bar
                if icon_button(ui, &mut state.icons, IconKind::Close, 20.0, 10.0, tokens, false, false)
                    .clicked()
                {
                    if !state.playlist_filter.is_empty() {
                        state.playlist_filter.clear();
                    } else {
                        state.ui.playlist_search_open = false;
                    }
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
        // Batch Multi-Select Bar (`全选/取消全选 | ↑ ↓ ... 移除(n) | 完成`)
        let visible = state.visible_playlist_indices();
        let sel_count = state.ui.playlist_selected.len();
        let all_sel = !visible.is_empty()
            && visible
                .iter()
                .all(|i| state.ui.playlist_selected.contains(i));
        let sel_lbl = state
            .i18n
            .tr(if all_sel {
                "pl_deselect_all"
            } else {
                "pl_select_all"
            })
            .to_string();
        let done_lbl = state.i18n.tr("pl_done").to_string();
        let rm_lbl = if sel_count == 0 {
            state.i18n.tr("pl_remove_btn").to_string()
        } else {
            let n_s = sel_count.to_string();
            state.i18n.tr_fmt("pl_remove_n_fmt", &[("n", &n_s)])
        };
        if w < 310.0 {
            ui.allocate_ui_with_layout(
                Vec2::new(w, 28.0),
                Layout::left_to_right(Align::Center),
                |ui| {
                    ui.spacing_mut().item_spacing.x = 3.0;
                    if secondary_button(ui, &sel_lbl, ButtonTone::Normal, false, tokens).clicked() {
                        if all_sel {
                            for idx in &visible {
                                state.ui.playlist_selected.remove(idx);
                            }
                        } else {
                            state.ui.playlist_selected.extend(visible.iter().copied());
                        }
                    }
                    if icon_button(
                        ui,
                        &mut state.icons,
                        IconKind::ChevronUp,
                        24.0,
                        12.0,
                        tokens,
                        false,
                        sel_count == 0,
                    )
                    .clicked()
                    {
                        state.move_selected_playlist_items(-1);
                    }
                    if icon_button(
                        ui,
                        &mut state.icons,
                        IconKind::ChevronDown,
                        24.0,
                        12.0,
                        tokens,
                        false,
                        sel_count == 0,
                    )
                    .clicked()
                    {
                        state.move_selected_playlist_items(1);
                    }
                },
            );
            ui.add_space(2.0);
            ui.allocate_ui_with_layout(
                Vec2::new(w, 28.0),
                Layout::right_to_left(Align::Center),
                |ui| {
                    ui.spacing_mut().item_spacing.x = 3.0;
                    if secondary_button(ui, &done_lbl, ButtonTone::Normal, false, tokens).clicked()
                    {
                        state.ui.playlist_select_mode = false;
                        state.ui.playlist_selected.clear();
                    }
                    if secondary_button(
                        ui,
                        &rm_lbl,
                        if sel_count > 0 {
                            ButtonTone::Amber
                        } else {
                            ButtonTone::Normal
                        },
                        sel_count == 0,
                        tokens,
                    )
                    .clicked()
                    {
                        state.remove_selected_playlist_items();
                    }
                },
            );
        } else {
            ui.allocate_ui_with_layout(
                Vec2::new(w, 30.0),
                Layout::left_to_right(Align::Center),
                |ui| {
                    ui.spacing_mut().item_spacing.x = 3.0;
                    if secondary_button(ui, &sel_lbl, ButtonTone::Normal, false, tokens).clicked() {
                        if all_sel {
                            for idx in &visible {
                                state.ui.playlist_selected.remove(idx);
                            }
                        } else {
                            state.ui.playlist_selected.extend(visible.iter().copied());
                        }
                    }
                    if icon_button(
                        ui,
                        &mut state.icons,
                        IconKind::ChevronUp,
                        26.0,
                        12.5,
                        tokens,
                        false,
                        sel_count == 0,
                    )
                    .clicked()
                    {
                        state.move_selected_playlist_items(-1);
                    }
                    if icon_button(
                        ui,
                        &mut state.icons,
                        IconKind::ChevronDown,
                        26.0,
                        12.5,
                        tokens,
                        false,
                        sel_count == 0,
                    )
                    .clicked()
                    {
                        state.move_selected_playlist_items(1);
                    }
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        ui.spacing_mut().item_spacing.x = 3.0;
                        if secondary_button(ui, &done_lbl, ButtonTone::Normal, false, tokens)
                            .clicked()
                        {
                            state.ui.playlist_select_mode = false;
                            state.ui.playlist_selected.clear();
                        }
                        if secondary_button(
                            ui,
                            &rm_lbl,
                            if sel_count > 0 {
                                ButtonTone::Amber
                            } else {
                                ButtonTone::Normal
                            },
                            sel_count == 0,
                            tokens,
                        )
                        .clicked()
                        {
                            state.remove_selected_playlist_items();
                        }
                    });
                },
            );
        }
        return (Rect::NOTHING, Rect::NOTHING);
    }

    let mut sort_btn_rect = Rect::NOTHING;
    let mut more_btn_rect = Rect::NOTHING;
    let f_all = state.i18n.tr("pl_filter_all").to_string();
    let f_vid = state.i18n.tr("pl_filter_video").to_string();
    let f_aud = state.i18n.tr("pl_filter_audio").to_string();
    let n_s = state.playlist.len().to_string();
    let count_lbl = state.i18n.tr_fmt("pl_items_count_fmt", &[("n", &n_s)]);
    let compact_toolbar = w < 300.0;
    let tb_btn_sz = if compact_toolbar { 24.0 } else { 26.0 };

    // Standard `28px` Toolbar: Left `[All | Video | Audio]` + Right count & 3 icon buttons
    ui.allocate_ui_with_layout(
        Vec2::new(w, 28.0),
        Layout::left_to_right(Align::Center),
        |ui| {
            if let Some(idx) = pill_group(
                ui,
                &[f_all.as_str(), f_vid.as_str(), f_aud.as_str()],
                Some(state.ui.playlist_media_filter),
                tokens,
            ) {
                state.ui.playlist_media_filter = idx;
            }
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ui.spacing_mut().item_spacing.x = if compact_toolbar { 1.0 } else { 2.0 };
                let more_r = icon_button(
                    ui,
                    &mut state.icons,
                    IconKind::MoreDots,
                    tb_btn_sz,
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
                    tb_btn_sz,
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
                    tb_btn_sz,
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
                if !compact_toolbar {
                    ui.add_space(4.0);
                    ui.add(
                        egui::Label::new(
                            egui::RichText::new(&count_lbl)
                                .size(FONT_XS)
                                .color(tokens.fg_muted),
                        )
                        .truncate(),
                    );
                }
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
        render_playlist_empty_state(state, ui, ctx, tokens);
        return;
    }

    let query = state.playlist_filter.trim().to_ascii_lowercase();
    let media_filter = state.ui.playlist_media_filter;
    let watch_filter = state.ui.playlist_watch_filter;
    let filtered: Vec<(usize, PlaylistEntry)> = state
        .playlist
        .iter()
        .enumerate()
        .filter(|(_, e)| match media_filter {
            1 => !e.is_audio,
            2 => e.is_audio,
            _ => true,
        })
        .filter(|(_, e)| match watch_filter {
            1 => !state.is_playlist_entry_watched(e),
            2 => state.is_playlist_entry_watched(e),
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
        let no_match = state.i18n.tr("playlist_no_match").to_string();
        let reset_lbl = state.i18n.tr("playlist_reset_filter").to_string();
        ui.vertical_centered(|ui| {
            ui.add_space(48.0);
            ui.label(
                egui::RichText::new(&no_match)
                    .size(FONT_MD)
                    .color(tokens.fg_muted),
            );
            ui.add_space(10.0);
            if secondary_button(ui, &reset_lbl, ButtonTone::Normal, false, tokens).clicked() {
                state.playlist_filter.clear();
                state.ui.playlist_media_filter = 0;
                state.ui.playlist_watch_filter = 0;
            }
        });
        return;
    }

    let thumb_mode = state.settings.general.playlist_thumbnail_view;
    let all_audio = media_filter == 2 || filtered.iter().all(|(_, e)| e.is_audio);
    let row_h = if thumb_mode { 59.0 } else { 38.0 };
    let mut play_idx: Option<usize> = None;
    let mut toggle_sel: Option<usize> = None;
    let mut range_sel: Option<usize> = None;
    let mut open_ctx_menu: Option<(Pos2, usize)> = None;
    let mut thumb_requests: Vec<(PathBuf, bool)> = Vec::new();
    let mut reorder_op: Option<(usize, usize)> = None;

    let drag_id = Id::unique("candy_pl_drag_src");
    let mut drag_src: Option<usize> = ctx.data(|d| d.get_temp::<usize>(drag_id));
    let pointer_down = ctx.input(|i| i.pointer.primary_down());
    let pointer_pos = ctx.input(|i| i.pointer.interact_pos());
    if !pointer_down && drag_src.is_some() {
        // Released outside or after loop — cleared below once drop target is resolved.
    }
    let mut hovered_drop_target: Option<usize> = None;

    // CRITICAL: set `item_spacing.y = 4.0` BEFORE `ScrollArea::show_rows` so `show_rows`
    // computes total scroll height & viewport spacers with the exact same `4.0` row stride!
    ui.scope(|ui| {
        ui.spacing_mut().item_spacing.y = 4.0;
        ScrollArea::vertical()
            .id_salt("candy_playlist_queue_scroll")
            .auto_shrink([false, false])
            .show_rows(ui, row_h, filtered.len(), |ui, range| {
                ui.spacing_mut().item_spacing.y = 4.0;
                for row_i in range {
                    let (orig_idx, entry) = &filtered[row_i];
                    let is_active = state.current_index == Some(*orig_idx);
                    let is_checked = state.ui.playlist_selected.contains(orig_idx);
                    let is_dragging_self = drag_src == Some(*orig_idx);
                    let w = (ui.available_width() - 6.0).max(120.0);
                    let row_sense = if state.ui.playlist_select_mode {
                        Sense::click()
                    } else {
                        Sense::click_and_drag()
                    };
                    let (rect, resp) = ui.allocate_exact_size(Vec2::new(w, row_h), row_sense);

                    if !state.ui.playlist_select_mode && resp.drag_started() {
                        drag_src = Some(*orig_idx);
                        ctx.data_mut(|d| d.insert_temp(drag_id, *orig_idx));
                    }
                    if let Some(src_idx) = drag_src
                        && let Some(ptr) = pointer_pos
                        && rect.contains(ptr)
                    {
                        hovered_drop_target = Some(*orig_idx);
                        if src_idx != *orig_idx {
                            let line_y = if src_idx < *orig_idx {
                                rect.bottom() + 1.5
                            } else {
                                rect.top() - 1.5
                            };
                            ui.painter().line_segment(
                                [
                                    Pos2::new(rect.left() + 6.0, line_y),
                                    Pos2::new(rect.right() - 6.0, line_y),
                                ],
                                Stroke::new(2.0, tokens.accent_primary),
                            );
                        }
                    }

                    let bg = if is_dragging_self {
                        tokens.row_pressed
                    } else if is_active {
                        tokens.selected_row_bg
                    } else if is_checked {
                        tokens.control_hover
                    } else if resp.is_pointer_button_down_on() {
                        tokens.row_pressed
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
                        // Thumb Row (`59px`): uniform `80×45` in mixed lists, `46×46` in pure-audio lists!
                        let (tw, th) = if all_audio { (46.0, 46.0) } else { (80.0, 45.0) };
                        let thumb_rect = Rect::from_min_size(
                            Pos2::new(x, rect.center().y - th * 0.5),
                            Vec2::new(tw, th),
                        );
                        ui.painter()
                            .rect_filled(thumb_rect, CornerRadius::same(7), tokens.l0_stage);

                        let local_path = match &entry.source {
                            PlaylistSource::LocalFile(p) => Some(p),
                            PlaylistSource::RemoteUri(_) => None,
                        };
                        let cached_tex = local_path
                            .and_then(|p| state.ui.playlist_thumbs.get(p))
                            .or(if is_active && entry.is_audio {
                                state.cover_tex.as_ref()
                            } else {
                                None
                            });
                        if let Some(cov) = cached_tex {
                            let uv = cover_crop_uv(cov.resolution_vec2(), thumb_rect.size());
                            ui.painter().add(
                                egui::epaint::RectShape::filled(
                                    thumb_rect,
                                    CornerRadius::same(7),
                                    Color32::WHITE,
                                )
                                .with_texture(cov.id(), uv),
                            );
                        } else {
                            if let Some(p) = local_path {
                                thumb_requests.push((p.clone(), entry.is_audio));
                            }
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
                        // Paint 1px rounded border AFTER cover art so corners stay crisp & intact.
                        ui.painter().rect_stroke(
                            thumb_rect,
                            CornerRadius::same(7),
                            Stroke::new(1.0, tokens.border_subtle),
                            StrokeKind::Inside,
                        );
                        // Subtle bottom-right short badge pill (`#090B0FD9`), strictly clipped inside thumb_rect
                        if !entry.badge.is_empty() {
                            let short_badge = entry
                                .badge
                                .split_whitespace()
                                .next()
                                .unwrap_or(&entry.badge);
                            let badge_font = font_mono_semibold(10.0);
                            let g = ui.painter().layout_no_wrap(
                                short_badge.to_owned(),
                                badge_font.clone(),
                                tokens.fg_secondary,
                            );
                            let pill_w = (g.size().x + 8.0)
                                .clamp(22.0, (thumb_rect.width() - 6.0).max(22.0));
                            let bg_pill = Rect::from_min_max(
                                Pos2::new(
                                    thumb_rect.right() - 3.0 - pill_w,
                                    thumb_rect.bottom() - 16.0,
                                ),
                                Pos2::new(thumb_rect.right() - 3.0, thumb_rect.bottom() - 3.0),
                            );
                            ui.painter().rect_filled(
                                bg_pill,
                                CornerRadius::same(3),
                                Color32::from_rgba_unmultiplied(9, 11, 15, 217),
                            );
                            let clipped = ui.painter().with_clip_rect(bg_pill);
                            paint_galley_centered_y(
                                ui,
                                &clipped,
                                bg_pill.center().x,
                                bg_pill.center().y,
                                Align::Center,
                                short_badge,
                                &badge_font,
                                g,
                                tokens.fg_secondary,
                            );
                        }
                        let tx = thumb_rect.right() + 8.0;
                        let text_w = (rect.right() - 6.0 - tx).max(32.0);
                        let clip = Rect::from_min_max(
                            Pos2::new(tx, rect.top()),
                            Pos2::new(tx + text_w, rect.bottom()),
                        );
                        let title_font = FontId::proportional(FONT_SM);
                        let title_txt = truncate_text_to_width(
                            ui,
                            &entry.title,
                            title_font.clone(),
                            text_w,
                        );
                        let title_y = if entry.subtitle.is_empty() {
                            rect.center().y
                        } else {
                            rect.top() + 18.0
                        };
                        let clipped = ui.painter().with_clip_rect(clip);
                        paint_text_centered_y(
                            ui,
                            &clipped,
                            tx,
                            title_y,
                            Align::Min,
                            &title_txt,
                            title_font,
                            if is_active {
                                tokens.accent_primary_hover
                            } else {
                                tokens.fg_primary
                            },
                        );
                        if !entry.subtitle.is_empty() {
                            let sub_font = FontId::proportional(FONT_XS);
                            let sub_txt = truncate_text_to_width(
                                ui,
                                &entry.subtitle,
                                sub_font.clone(),
                                text_w,
                            );
                            paint_text_centered_y(
                                ui,
                                &clipped,
                                tx,
                                rect.bottom() - 15.0,
                                Align::Min,
                                &sub_txt,
                                sub_font,
                                tokens.fg_muted,
                            );
                        }
                    } else {
                        // Compact Row (`38px`): `22px` mono index + `12px` title + right badge
                        let idx_txt = format!("{:02}", orig_idx + 1);
                        paint_text_centered_y(
                            ui,
                            ui.painter(),
                            x + 10.0,
                            rect.center().y,
                            Align::Center,
                            &idx_txt,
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
                        let badge_font = FontId::monospace(FONT_XS);
                        let badge_w = if short_badge.is_empty() {
                            0.0
                        } else {
                            let g = ui.painter().layout_no_wrap(
                                short_badge.to_owned(),
                                badge_font.clone(),
                                tokens.fg_muted,
                            );
                            (g.size().x + 12.0).min(88.0)
                        };
                        let right_lim = (rect.right() - 10.0 - badge_w).max(tx + 24.0);
                        let text_w = (right_lim - tx).max(24.0);
                        let clip = Rect::from_min_max(
                            Pos2::new(tx, rect.top()),
                            Pos2::new(right_lim, rect.bottom()),
                        );
                        let title_font = FontId::proportional(FONT_SM);
                        let title_txt = truncate_text_to_width(
                            ui,
                            &entry.title,
                            title_font.clone(),
                            text_w,
                        );
                        let clipped = ui.painter().with_clip_rect(clip);
                        paint_text_centered_y(
                            ui,
                            &clipped,
                            tx,
                            rect.center().y,
                            Align::Min,
                            &title_txt,
                            title_font,
                            if is_active {
                                tokens.accent_primary_hover
                            } else {
                                tokens.fg_primary
                            },
                        );
                        if !short_badge.is_empty() {
                            let badge_clip = Rect::from_min_max(
                                Pos2::new(right_lim, rect.top()),
                                Pos2::new(rect.right() - 8.0, rect.bottom()),
                            );
                            let clipped_b = ui.painter().with_clip_rect(badge_clip);
                            paint_text_centered_y(
                                ui,
                                &clipped_b,
                                rect.right() - 10.0,
                                rect.center().y,
                                Align::Max,
                                short_badge,
                                badge_font,
                                tokens.fg_muted,
                            );
                        }
                    }

                    if resp.hovered() {
                        ui.ctx().set_cursor_icon(if drag_src.is_some() {
                            egui::CursorIcon::Grabbing
                        } else {
                            egui::CursorIcon::PointingHand
                        });
                    }
                    if resp.secondary_clicked()
                        && let Some(ptr) = resp.interact_pointer_pos()
                    {
                        open_ctx_menu = Some((ptr, *orig_idx));
                    } else if resp.clicked() {
                        let mods = ui.input(|i| i.modifiers);
                        if mods.shift {
                            range_sel = Some(*orig_idx);
                        } else if mods.command || mods.ctrl || state.ui.playlist_select_mode {
                            toggle_sel = Some(*orig_idx);
                        } else {
                            play_idx = Some(*orig_idx);
                        }
                    }
                }
            });
    });

    if !pointer_down && let Some(src_idx) = drag_src {
        if let Some(dst_idx) = hovered_drop_target
            && dst_idx != src_idx
        {
            reorder_op = Some((src_idx, dst_idx));
        }
        ctx.data_mut(|d| d.remove_temp::<usize>(drag_id));
    }

    for (path, is_audio) in thumb_requests {
        state.request_playlist_thumb(ctx, &path, is_audio);
    }

    if let Some((from, to)) = reorder_op {
        state.move_playlist_item(from, to);
    }
    if let Some(idx) = play_idx {
        state.ui.playlist_last_selected_idx = Some(idx);
        state.play_index(ctx, idx);
    }
    if let Some(target_idx) = range_sel {
        state.ui.playlist_select_mode = true;
        let anchor_idx = state
            .ui
            .playlist_last_selected_idx
            .or(state.current_index)
            .unwrap_or(target_idx);
        let vis_anchor = filtered.iter().position(|(i, _)| *i == anchor_idx);
        let vis_target = filtered.iter().position(|(i, _)| *i == target_idx);
        if let (Some(a), Some(b)) = (vis_anchor, vis_target) {
            let (lo, hi) = if a <= b { (a, b) } else { (b, a) };
            for (orig_i, _) in &filtered[lo..=hi] {
                state.ui.playlist_selected.insert(*orig_i);
            }
        } else {
            state.ui.playlist_selected.insert(target_idx);
        }
        state.ui.playlist_last_selected_idx = Some(target_idx);
    }
    if let Some(idx) = toggle_sel {
        state.ui.playlist_select_mode = true;
        if !state.ui.playlist_selected.remove(&idx) {
            state.ui.playlist_selected.insert(idx);
        }
        state.ui.playlist_last_selected_idx = Some(idx);
    }
    if let Some((pos, idx)) = open_ctx_menu {
        state.ui.context_menu = Some(ContextMenuKind::PlaylistRow { pos, index: idx });
    }
}

/// Playlist Empty State (`54×54` icon box + `14px` title + `12px` hint + 2×`36px` icon CTAs + `pill_track` source rows).
fn render_playlist_empty_state(
    state: &mut PlayerState,
    ui: &mut egui::Ui,
    ctx: &egui::Context,
    tokens: &ThemeTokens,
) {
    let empty_msg = state.i18n.tr("playlist_empty_msg").to_string();
    let empty_hint = state.i18n.tr("playlist_empty_hint").to_string();
    let add_files_lbl = state.i18n.tr("playlist_add_files").to_string();
    let add_folder_lbl = state.i18n.tr("playlist_add_folder").to_string();
    let open_url_lbl = state.i18n.tr("open_url_nas").to_string();
    let import_list_lbl = state.i18n.tr("playlist_import_list").to_string();

    let mut act: Option<u8> = None;

    ScrollArea::vertical()
        .id_salt("candy_playlist_empty_scroll")
        .auto_shrink([false, false])
        .show(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 0.0;
            let w = ui.available_width();
            let avail_h = ui.available_height();
            let top_pad = ((avail_h - 246.0) * 0.40).max(16.0);
            ui.add_space(top_pad);

            ui.vertical_centered(|ui| {
                ui.spacing_mut().item_spacing.y = 0.0;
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
                    egui::RichText::new(&empty_msg)
                        .font(font_semibold(FONT_LG))
                        .color(tokens.fg_primary),
                );
                ui.add_space(4.0);
                ui.label(
                    egui::RichText::new(&empty_hint)
                        .size(FONT_SM)
                        .color(tokens.fg_muted),
                );
            });

            ui.add_space(16.0);
            // Two equal `h: 36px, r: 10` CTA buttons with exact `8px` gap (no double-spacing overflow!)
            ui.allocate_ui_with_layout(
                Vec2::new(w, 36.0),
                Layout::left_to_right(Align::Center),
                |ui| {
                    ui.spacing_mut().item_spacing.x = 8.0;
                    let half = ((w - 8.0) * 0.5).floor().max(64.0);

                    // Primary: [+ 添加文件]
                    let (r1, resp1) = ui.allocate_exact_size(Vec2::new(half, 36.0), Sense::click());
                    let bg1 = if resp1.is_pointer_button_down_on() {
                        tokens.accent_primary.gamma_multiply(0.86)
                    } else if resp1.hovered() {
                        tokens.accent_primary_hover
                    } else {
                        tokens.accent_primary
                    };
                    ui.painter().rect_filled(r1, CornerRadius::same(10), bg1);
                    let font1 = font_medium(FONT_SM);
                    let g1 = ui.painter().layout_no_wrap(
                        add_files_lbl.clone(),
                        font1.clone(),
                        tokens.fg_inverse,
                    );
                    let total_w1 = 14.0 + 5.0 + g1.size().x;
                    let sx1 = (r1.center().x - total_w1 * 0.5).max(r1.left() + 8.0);
                    let ir1 = Rect::from_center_size(
                        Pos2::new(sx1 + 7.0, r1.center().y),
                        Vec2::splat(14.0),
                    );
                    paint_icon_in_rect(
                        ui,
                        &mut state.icons,
                        IconKind::Plus,
                        ir1,
                        13.0,
                        tokens.fg_inverse,
                    );
                    let clipped1 = ui.painter().with_clip_rect(r1.shrink(4.0));
                    paint_galley_centered_y(
                        ui,
                        &clipped1,
                        sx1 + 19.0,
                        r1.center().y,
                        Align::Min,
                        &add_files_lbl,
                        &font1,
                        g1,
                        tokens.fg_inverse,
                    );
                    if resp1.hovered() {
                        ctx.set_cursor_icon(egui::CursorIcon::PointingHand);
                    }
                    if resp1.clicked() {
                        act = Some(1);
                    }

                    // Secondary: [📁 添加文件夹]
                    let (r2, resp2) = ui.allocate_exact_size(Vec2::new(half, 36.0), Sense::click());
                    let bg2 = if resp2.is_pointer_button_down_on() {
                        tokens.row_pressed
                    } else if resp2.hovered() {
                        tokens.control_hover
                    } else {
                        tokens.control_fill
                    };
                    ui.painter().rect_filled(r2, CornerRadius::same(10), bg2);
                    ui.painter().rect_stroke(
                        r2,
                        CornerRadius::same(10),
                        Stroke::new(1.0, tokens.border_control),
                        StrokeKind::Inside,
                    );
                    let font2 = FontId::proportional(FONT_SM);
                    let g2 = ui.painter().layout_no_wrap(
                        add_folder_lbl.clone(),
                        font2.clone(),
                        tokens.fg_primary,
                    );
                    let total_w2 = 14.0 + 5.0 + g2.size().x;
                    let sx2 = (r2.center().x - total_w2 * 0.5).max(r2.left() + 8.0);
                    let ir2 = Rect::from_center_size(
                        Pos2::new(sx2 + 7.0, r2.center().y),
                        Vec2::splat(14.0),
                    );
                    paint_icon_in_rect(
                        ui,
                        &mut state.icons,
                        IconKind::Folder,
                        ir2,
                        13.0,
                        tokens.fg_icon,
                    );
                    let clipped2 = ui.painter().with_clip_rect(r2.shrink(4.0));
                    paint_galley_centered_y(
                        ui,
                        &clipped2,
                        sx2 + 19.0,
                        r2.center().y,
                        Align::Min,
                        &add_folder_lbl,
                        &font2,
                        g2,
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
            // `pill_track` source card (`p: 4, r: 11`) with `1px` outer inset so stroke never clips
            Frame::new()
                .fill(tokens.pill_track)
                .stroke(Stroke::new(1.0, tokens.border_subtle))
                .corner_radius(CornerRadius::same(11))
                .inner_margin(Margin::same(4))
                .outer_margin(Margin::symmetric(1, 0))
                .show(ui, |ui| {
                    ui.set_width((w - 10.0).max(60.0));
                    ui.spacing_mut().item_spacing.y = 2.0;
                    if empty_source_row(
                        ui,
                        &mut state.icons,
                        IconKind::TabLink,
                        &open_url_lbl,
                        crate::theme::tokens::platform_chord("Ctrl+U", "Cmd+U"),
                        tokens,
                    )
                    .clicked()
                    {
                        act = Some(3);
                    }
                    if empty_source_row(
                        ui,
                        &mut state.icons,
                        IconKind::ListOrdered,
                        &import_list_lbl,
                        ".m3u8",
                        tokens,
                    )
                    .clicked()
                    {
                        act = Some(4);
                    }
                });
        });

    match act {
        Some(1) => state.open_files_dialog(ctx),
        Some(2) => state.open_folder_dialog(ctx),
        Some(3) => state.show_open_url = true,
        Some(4) => state.import_m3u8_dialog(ctx),
        _ => {}
    }
}

fn empty_source_row(
    ui: &mut egui::Ui,
    atlas: &mut crate::components::icons::IconAtlas,
    icon: IconKind,
    label: &str,
    hint: &str,
    tokens: &ThemeTokens,
) -> egui::Response {
    let w = ui.available_width();
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(w, 32.0), Sense::click());
    if resp.is_pointer_button_down_on() {
        ui.painter()
            .rect_filled(rect, CornerRadius::same(8), tokens.row_pressed);
    } else if resp.hovered() {
        ui.painter()
            .rect_filled(rect, CornerRadius::same(8), tokens.control_fill);
    }
    if resp.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    let ir =
        Rect::from_center_size(Pos2::new(rect.left() + 16.0, rect.center().y), Vec2::splat(16.0));
    paint_icon_in_rect(ui, atlas, icon, ir, 13.5, tokens.fg_icon);
    let hint_font = FontId::monospace(FONT_XS);
    let hint_g = ui
        .painter()
        .layout_no_wrap(hint.to_owned(), hint_font.clone(), tokens.fg_muted);
    let right_lim = (rect.right() - 10.0 - hint_g.size().x - 8.0).max(rect.left() + 48.0);
    paint_galley_centered_y(
        ui,
        ui.painter(),
        rect.right() - 10.0,
        rect.center().y,
        Align::Max,
        hint,
        &hint_font,
        hint_g,
        tokens.fg_muted,
    );
    let clip = Rect::from_min_max(
        Pos2::new(rect.left() + 32.0, rect.top()),
        Pos2::new(right_lim, rect.bottom()),
    );
    let lbl_font = FontId::proportional(FONT_SM);
    let lbl_txt = truncate_text_to_width(
        ui,
        label,
        lbl_font.clone(),
        (right_lim - (rect.left() + 32.0)).max(24.0),
    );
    let clipped = ui.painter().with_clip_rect(clip);
    paint_text_centered_y(
        ui,
        &clipped,
        rect.left() + 32.0,
        rect.center().y,
        Align::Min,
        &lbl_txt,
        lbl_font,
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
                let w = (ui.available_width() - 6.0).max(120.0);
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
                } else if resp.is_pointer_button_down_on() {
                    ui.painter()
                        .rect_filled(rect, CornerRadius::same(8), tokens.row_pressed);
                } else if resp.hovered() {
                    ui.painter()
                        .rect_filled(rect, CornerRadius::same(8), tokens.control_fill);
                }
                let tc = format_timecode(ch.start_sec, false);
                let tc_font = FontId::monospace(FONT_XS);
                let tc_col = if active {
                    tokens.accent_primary
                } else {
                    tokens.fg_muted
                };
                let tc_g = ui
                    .painter()
                    .layout_no_wrap(tc.clone(), tc_font.clone(), tc_col);
                let tc_w = tc_g.size().x;
                paint_galley_centered_y(
                    ui,
                    ui.painter(),
                    rect.right() - 10.0,
                    rect.center().y,
                    Align::Max,
                    &tc,
                    &tc_font,
                    tc_g,
                    tc_col,
                );
                let right_lim = (rect.right() - 18.0 - tc_w).max(rect.left() + 40.0);
                let clip = Rect::from_min_max(
                    Pos2::new(rect.left() + 10.0, rect.top()),
                    Pos2::new(right_lim, rect.bottom()),
                );
                let title_font = FontId::proportional(FONT_SM);
                let title_txt = truncate_text_to_width(
                    ui,
                    &ch.title,
                    title_font.clone(),
                    (right_lim - (rect.left() + 10.0)).max(24.0),
                );
                let clipped = ui.painter().with_clip_rect(clip);
                paint_text_centered_y(
                    ui,
                    &clipped,
                    rect.left() + 10.0,
                    rect.center().y,
                    Align::Min,
                    &title_txt,
                    title_font,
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
        let empty_t = state.i18n.tr("recent_empty_title").to_string();
        let empty_h = state.i18n.tr("recent_empty_hint").to_string();
        ui.vertical_centered(|ui| {
            ui.add_space(64.0);
            ui.label(
                egui::RichText::new(&empty_t)
                    .size(FONT_MD)
                    .color(tokens.fg_secondary),
            );
            ui.add_space(4.0);
            ui.label(
                egui::RichText::new(&empty_h)
                    .size(FONT_SM)
                    .color(tokens.fg_muted),
            );
        });
        return;
    }

    let today_start = candy_platform::local_day_start_unix_secs();
    let yesterday_start = today_start - 86_400;
    let week_start = today_start - 86_400 * 6;
    let items = state.recent_history.clone();
    let d_today = state.i18n.tr("date_today").to_string();
    let d_yest = state.i18n.tr("date_yesterday").to_string();
    let d_week = state.i18n.tr("date_this_week").to_string();
    let d_early = state.i18n.tr("date_earlier").to_string();
    let mut open_raw: Option<String> = None;

    ScrollArea::vertical()
        .id_salt("candy_recent_grouped_scroll")
        .auto_shrink([false, false])
        .show(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 2.0;
            let mut last_bucket: Option<u8> = None;
            for item in &items {
                let (bucket_id, bucket_lbl) = if item.last_played_at >= today_start {
                    (0u8, d_today.as_str())
                } else if item.last_played_at >= yesterday_start {
                    (1u8, d_yest.as_str())
                } else if item.last_played_at >= week_start {
                    (2u8, d_week.as_str())
                } else {
                    (3u8, d_early.as_str())
                };
                if last_bucket != Some(bucket_id) {
                    last_bucket = Some(bucket_id);
                    ui.add_space(6.0);
                    ui.label(
                        egui::RichText::new(format!("  {bucket_lbl}"))
                            .font(font_semibold(FONT_XS))
                            .color(tokens.fg_muted),
                    );
                    ui.add_space(2.0);
                }

                let w = (ui.available_width() - 6.0).max(120.0);
                let (rect, resp) = ui.allocate_exact_size(Vec2::new(w, 34.0), Sense::click());
                if resp.is_pointer_button_down_on() {
                    ui.painter()
                        .rect_filled(rect, CornerRadius::same(8), tokens.row_pressed);
                } else if resp.hovered() {
                    ui.painter()
                        .rect_filled(rect, CornerRadius::same(8), tokens.control_fill);
                }
                if resp.hovered() {
                    ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                }
                let tc = format_timecode(item.duration_sec * f64::from(item.progress_ratio), false);
                let tc_font = FontId::monospace(FONT_XS);
                let tc_g = ui
                    .painter()
                    .layout_no_wrap(tc.clone(), tc_font.clone(), tokens.fg_muted);
                let tc_w = tc_g.size().x;
                paint_galley_centered_y(
                    ui,
                    ui.painter(),
                    rect.right() - 10.0,
                    rect.center().y,
                    Align::Max,
                    &tc,
                    &tc_font,
                    tc_g,
                    tokens.fg_muted,
                );
                let right_lim = (rect.right() - 18.0 - tc_w).max(rect.left() + 40.0);
                let clip = Rect::from_min_max(
                    Pos2::new(rect.left() + 10.0, rect.top()),
                    Pos2::new(right_lim, rect.bottom()),
                );
                let title_font = FontId::proportional(FONT_SM);
                let title_txt = truncate_text_to_width(
                    ui,
                    &item.title,
                    title_font.clone(),
                    (right_lim - (rect.left() + 10.0)).max(24.0),
                );
                let clipped = ui.painter().with_clip_rect(clip);
                paint_text_centered_y(
                    ui,
                    &clipped,
                    rect.left() + 10.0,
                    rect.center().y,
                    Align::Min,
                    &title_txt,
                    title_font,
                    if resp.hovered() {
                        tokens.fg_primary
                    } else {
                        tokens.fg_secondary
                    },
                );
                if resp.clicked() {
                    open_raw = Some(item.path.clone());
                }
            }
        });

    if let Some(raw) = open_raw {
        if candy_network::is_remote_uri(&raw) || raw.contains("://") {
            state.open_remote_uri(ctx, raw);
        } else {
            let p = PathBuf::from(&raw);
            if p.exists() {
                state.ingest_paths(ctx, &[p], true);
            } else {
                state.ui.error_card_is_danger = false;
                state.ui.error_card = Some((
                    state.i18n.tr("err_file_missing_title").to_string(),
                    state.i18n.tr("err_file_missing_body").to_string(),
                    Some(raw),
                ));
            }
        }
    }
}

fn render_loop_mode_popover(
    state: &mut PlayerState,
    ctx: &egui::Context,
    stage_rect: Rect,
    anchor_right_top: Pos2,
    trigger_rect: Rect,
    tokens: &ThemeTokens,
) {
    let t = crate::components::motion::animate_enter(ctx, "candy_pl_loop_menu_enter", 1, 130.0);
    let drop_y = -crate::components::motion::travel_px(4.0) * (1.0 - t);
    let modes: [(LoopMode, IconKind, String); 5] = [
        (
            LoopMode::Sequential,
            IconKind::ListOrdered,
            state.i18n.tr("loop_sequential").to_string(),
        ),
        (
            LoopMode::LoopPlaylist,
            IconKind::Repeat,
            state.i18n.tr("loop_playlist").to_string(),
        ),
        (
            LoopMode::LoopSingle,
            IconKind::RepeatOne,
            state.i18n.tr("loop_single").to_string(),
        ),
        (
            LoopMode::Shuffle,
            IconKind::Shuffle,
            state.i18n.tr("loop_shuffle").to_string(),
        ),
        (
            LoopMode::PauseAfterCurrent,
            IconKind::PauseCircle,
            state.i18n.tr("loop_pause_after").to_string(),
        ),
    ];
    let mut close = false;
    let resp = Area::new(Id::unique("candy_pl_loop_menu"))
        .fixed_pos(Pos2::new(anchor_right_top.x, anchor_right_top.y + drop_y))
        .pivot(Align2::RIGHT_TOP)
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
                .inner_margin(Margin::same(5))
                .shadow(tokens.shadow_dropdown())
                .show(ui, |ui| {
                    ui.set_width(196.0);
                    ui.spacing_mut().item_spacing.y = 2.0;
                    for (mode, icon, label) in &modes {
                        let active = state.loop_mode == *mode;
                        let (r, row_resp) =
                            ui.allocate_exact_size(Vec2::new(196.0, 30.0), Sense::click());
                        if active {
                            ui.painter()
                                .rect_filled(r, CornerRadius::same(7), tokens.selected_row_bg);
                        } else if row_resp.is_pointer_button_down_on() {
                            ui.painter()
                                .rect_filled(r, CornerRadius::same(7), tokens.row_pressed);
                        } else if row_resp.hovered() {
                            ui.painter()
                                .rect_filled(r, CornerRadius::same(7), tokens.control_hover);
                        }
                        let ir = Rect::from_center_size(
                            Pos2::new(r.left() + 15.0, r.center().y),
                            Vec2::splat(16.0),
                        );
                        paint_icon_in_rect(
                            ui,
                            &mut state.icons,
                            *icon,
                            ir,
                            13.5,
                            if active {
                                tokens.accent_primary
                            } else {
                                tokens.fg_icon
                            },
                        );
                        let lbl_w = (r.right() - 28.0 - (r.left() + 30.0)).max(40.0);
                        let lbl_font = FontId::proportional(FONT_SM);
                        let lbl_txt =
                            truncate_text_to_width(ui, label, lbl_font.clone(), lbl_w);
                        paint_text_centered_y(
                            ui,
                            ui.painter(),
                            r.left() + 30.0,
                            r.center().y,
                            Align::Min,
                            &lbl_txt,
                            lbl_font,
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
                            paint_icon_in_rect(
                                ui,
                                &mut state.icons,
                                IconKind::Check,
                                ck,
                                12.0,
                                tokens.accent_primary,
                            );
                        }
                        if row_resp.hovered() {
                            ctx.set_cursor_icon(egui::CursorIcon::PointingHand);
                        }
                        if row_resp.clicked() {
                            state.loop_mode = *mode;
                            let msg = state.i18n.tr_fmt("hud_loop_mode_fmt", &[("mode", label)]);
                            state.show_toast(msg);
                            close = true;
                        }
                    }
                });
            paint_top_specular_line(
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
            .is_some_and(|p| !resp.response.rect.contains(p) && !trigger_rect.contains(p));
    if close || outside_click {
        state.ui.playlist_loop_menu_open = false;
        if outside_click {
            state.ui.suppress_next_stage_click = true;
        }
    }
}

fn render_sort_popover(
    state: &mut PlayerState,
    ctx: &egui::Context,
    stage_rect: Rect,
    anchor_right_top: Pos2,
    trigger_rect: Rect,
    tokens: &ThemeTokens,
) {
    let t = crate::components::motion::animate_enter(ctx, "candy_pl_sort_menu_enter", 1, 130.0);
    let drop_y = -crate::components::motion::travel_px(4.0) * (1.0 - t);
    let sort_hdr = state.i18n.tr("pl_sort_by").to_string();
    let watch_hdr = state.i18n.tr("pl_watch_state").to_string();
    let sort_modes = [
        state.i18n.tr("pl_sort_name_asc").to_string(),
        state.i18n.tr("pl_sort_name_desc").to_string(),
        state.i18n.tr("pl_sort_duration_desc").to_string(),
        state.i18n.tr("pl_sort_added").to_string(),
    ];
    let watch_modes = [
        state.i18n.tr("pl_watch_all").to_string(),
        state.i18n.tr("pl_watch_unwatched").to_string(),
        state.i18n.tr("pl_watch_watched").to_string(),
    ];
    let mut close = false;
    let resp = Area::new(Id::unique("candy_pl_sort_menu"))
        .fixed_pos(Pos2::new(anchor_right_top.x, anchor_right_top.y + drop_y))
        .pivot(Align2::RIGHT_TOP)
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
                .inner_margin(Margin::same(5))
                .shadow(tokens.shadow_dropdown())
                .show(ui, |ui| {
                    ui.set_width(184.0);
                    ui.spacing_mut().item_spacing.y = 2.0;

                    ui.label(
                        egui::RichText::new(format!("  {sort_hdr}"))
                            .font(font_semibold(FONT_XS))
                            .color(tokens.fg_muted),
                    );
                    for (idx, label) in sort_modes.iter().enumerate() {
                        let active = state.ui.playlist_sort_mode == idx;
                        let (r, row_resp) =
                            ui.allocate_exact_size(Vec2::new(184.0, 28.0), Sense::click());
                        if active {
                            ui.painter()
                                .rect_filled(r, CornerRadius::same(7), tokens.selected_row_bg);
                        } else if row_resp.is_pointer_button_down_on() {
                            ui.painter()
                                .rect_filled(r, CornerRadius::same(7), tokens.row_pressed);
                        } else if row_resp.hovered() {
                            ui.painter()
                                .rect_filled(r, CornerRadius::same(7), tokens.control_hover);
                        }
                        let lbl_font = FontId::proportional(FONT_SM);
                        let lbl_txt = truncate_text_to_width(
                            ui,
                            label,
                            lbl_font.clone(),
                            (r.width() - 38.0).max(40.0),
                        );
                        paint_text_centered_y(
                            ui,
                            ui.painter(),
                            r.left() + 10.0,
                            r.center().y,
                            Align::Min,
                            &lbl_txt,
                            lbl_font,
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
                            paint_icon_in_rect(
                                ui,
                                &mut state.icons,
                                IconKind::Check,
                                ck,
                                12.0,
                                tokens.accent_primary,
                            );
                        }
                        if row_resp.hovered() {
                            ctx.set_cursor_icon(egui::CursorIcon::PointingHand);
                        }
                        if row_resp.clicked() {
                            state.ui.playlist_sort_mode = idx;
                            state.sort_playlist(idx);
                            close = true;
                        }
                    }

                    menu_separator(ui, tokens);

                    ui.label(
                        egui::RichText::new(format!("  {watch_hdr}"))
                            .font(font_semibold(FONT_XS))
                            .color(tokens.fg_muted),
                    );
                    for (idx, label) in watch_modes.iter().enumerate() {
                        let active = state.ui.playlist_watch_filter == idx;
                        let (r, row_resp) =
                            ui.allocate_exact_size(Vec2::new(184.0, 28.0), Sense::click());
                        if active {
                            ui.painter()
                                .rect_filled(r, CornerRadius::same(7), tokens.selected_row_bg);
                        } else if row_resp.is_pointer_button_down_on() {
                            ui.painter()
                                .rect_filled(r, CornerRadius::same(7), tokens.row_pressed);
                        } else if row_resp.hovered() {
                            ui.painter()
                                .rect_filled(r, CornerRadius::same(7), tokens.control_hover);
                        }
                        let lbl_font = FontId::proportional(FONT_SM);
                        let lbl_txt = truncate_text_to_width(
                            ui,
                            label,
                            lbl_font.clone(),
                            (r.width() - 38.0).max(40.0),
                        );
                        paint_text_centered_y(
                            ui,
                            ui.painter(),
                            r.left() + 10.0,
                            r.center().y,
                            Align::Min,
                            &lbl_txt,
                            lbl_font,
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
                            paint_icon_in_rect(
                                ui,
                                &mut state.icons,
                                IconKind::Check,
                                ck,
                                12.0,
                                tokens.accent_primary,
                            );
                        }
                        if row_resp.hovered() {
                            ctx.set_cursor_icon(egui::CursorIcon::PointingHand);
                        }
                        if row_resp.clicked() {
                            state.ui.playlist_watch_filter = idx;
                            close = true;
                        }
                    }
                });
            paint_top_specular_line(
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
            .is_some_and(|p| !resp.response.rect.contains(p) && !trigger_rect.contains(p));
    if close || outside_click {
        state.ui.playlist_sort_menu_open = false;
        if outside_click {
            state.ui.suppress_next_stage_click = true;
        }
    }
}

fn render_more_popover(
    state: &mut PlayerState,
    ctx: &egui::Context,
    stage_rect: Rect,
    anchor_right_top: Pos2,
    trigger_rect: Rect,
    tokens: &ThemeTokens,
) {
    let t = crate::components::motion::animate_enter(ctx, "candy_pl_more_menu_enter", 1, 130.0);
    let drop_y = -crate::components::motion::travel_px(4.0) * (1.0 - t);
    let confirm_active = state
        .ui
        .playlist_clear_confirm_until
        .is_some_and(|until| Instant::now() < until);
    if let Some(until) = state.ui.playlist_clear_confirm_until
        && confirm_active
    {
        let wait = until.saturating_duration_since(Instant::now());
        ctx.request_repaint_after(wait.max(Duration::from_millis(50)));
    }
    let add_files_lbl = state.i18n.tr("playlist_add_files").to_string();
    let add_folder_lbl = state.i18n.tr("playlist_add_folder").to_string();
    let import_lbl = state.i18n.tr("pl_import_m3u8").to_string();
    let export_lbl = state.i18n.tr("pl_export_m3u8").to_string();
    let prune_lbl = state.i18n.tr("pl_prune_missing").to_string();
    let clear_lbl = if confirm_active {
        state.i18n.tr("pl_clear_confirm").to_string()
    } else {
        state.i18n.tr("pl_clear_all").to_string()
    };
    let is_empty = state.playlist.is_empty();

    let mut close = false;
    let resp = Area::new(Id::unique("candy_pl_more_menu"))
        .fixed_pos(Pos2::new(anchor_right_top.x, anchor_right_top.y + drop_y))
        .pivot(Align2::RIGHT_TOP)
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
                .inner_margin(Margin::same(5))
                .shadow(tokens.shadow_dropdown())
                .show(ui, |ui| {
                    ui.set_width(236.0);
                    ui.spacing_mut().item_spacing.y = 2.0;
                    if menu_item_row(
                        ui,
                        &mut state.icons,
                        Some(IconKind::Plus),
                        &add_files_lbl,
                        Some(crate::theme::tokens::platform_chord("Ctrl+O", "Cmd+O")),
                        false,
                        tokens,
                    )
                    .clicked()
                    {
                        state.open_files_dialog(ctx);
                        close = true;
                    }
                    if menu_item_row(
                        ui,
                        &mut state.icons,
                        Some(IconKind::Folder),
                        &add_folder_lbl,
                        None,
                        false,
                        tokens,
                    )
                    .clicked()
                    {
                        state.open_folder_dialog(ctx);
                        close = true;
                    }
                    menu_separator(ui, tokens);
                    if menu_item_row(
                        ui,
                        &mut state.icons,
                        Some(IconKind::ListOrdered),
                        &import_lbl,
                        None,
                        false,
                        tokens,
                    )
                    .clicked()
                    {
                        state.import_m3u8_dialog(ctx);
                        close = true;
                    }
                    if menu_item_row_ex(
                        ui,
                        &mut state.icons,
                        Some(IconKind::Folder),
                        &export_lbl,
                        None,
                        false,
                        is_empty,
                        tokens,
                    )
                    .clicked()
                    {
                        state.export_m3u8_dialog();
                        close = true;
                    }
                    if menu_item_row_ex(
                        ui,
                        &mut state.icons,
                        Some(IconKind::RotateCcw),
                        &prune_lbl,
                        None,
                        false,
                        is_empty,
                        tokens,
                    )
                    .clicked()
                    {
                        state.prune_missing_playlist_items();
                        close = true;
                    }
                    menu_separator(ui, tokens);
                    // two-stage clear: normal styling first, amber/danger highlight on confirm stage
                    if menu_item_row_ex(
                        ui,
                        &mut state.icons,
                        Some(IconKind::Trash),
                        &clear_lbl,
                        None,
                        confirm_active,
                        is_empty,
                        tokens,
                    )
                    .clicked()
                    {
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
            paint_top_specular_line(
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
            .is_some_and(|p| !resp.response.rect.contains(p) && !trigger_rect.contains(p));
    if close || outside_click {
        state.ui.playlist_more_menu_open = false;
        if outside_click {
            state.ui.suppress_next_stage_click = true;
        }
    }
}
