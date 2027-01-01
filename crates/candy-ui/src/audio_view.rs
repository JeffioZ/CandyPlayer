//! 1:1 Pure-Audio Stage (`album_stage` + `lrc_scroller`) and Compact Mini Music Mode (`364px` `mini_bar`):
//! - 320×180 linear-light 4-Cloud Gaussian backdrop with 720ms Sine Ease-In-Out crossfade
//! - Continuous responsive Hero & compact-horizontal scaling down to `480×270` (never blank)
//! - Borderless metadata strip `[● spec · engine]` + `"加载歌词"` / `"恢复视频画面"` ghost actions
//! - Uniform-size zero-jitter bilingual LRC/ELRC/TTML lyrics scroller with focal opacity ladder
//! - `364px` Mini Music Bar: optional `44px` Lyrics Dock + single-row `54px` Main Capsule
//!   (bottom hover-expanding scrubber, `28px` play, wheel ±5% vol, double-click restore) + optional `172px` Playlist Dock.

use crate::backdrop::{BACKDROP_CROSSFADE_SECS, ease_in_out_sine};
use crate::components::icons::{
    IconKind, icon_button, paint_icon_in_rect, primary_play_button_sized,
};
use crate::components::widgets::{
    ButtonTone, ghost_button, secondary_button, show_tooltip_pill,
};
use crate::state::PlayerState;
use crate::theme::tokens::{
    FONT_BASE, FONT_LG, FONT_MD, FONT_SM, FONT_XS, RADIUS_MD, RADIUS_PILL, ThemeTokens,
    format_timecode,
};
use candy_core::state::LoopMode;
use egui::{
    Align, Align2, Area, Color32, CornerRadius, FontId, Frame, Id, Layout, Margin, Order, Pos2,
    Rect, RichText, ScrollArea, Sense, Shadow, Stroke, StrokeKind, Ui, Vec2, ViewportCommand,
};

pub fn paint_audio_backdrop(state: &PlayerState, painter: &egui::Painter, rect: Rect) {
    let uv = Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0));
    let alpha = state
        .backdrop_fade_started
        .map(|t| ease_in_out_sine(t.elapsed().as_secs_f32() / BACKDROP_CROSSFADE_SECS))
        .unwrap_or(1.0);

    if alpha < 1.0
        && let Some(prev) = &state.prev_backdrop_tex
    {
        painter.image(prev.id(), rect, uv, Color32::WHITE);
    }
    if let Some(curr) = &state.backdrop_tex {
        let a = (alpha * 255.0).round().clamp(0.0, 255.0) as u8;
        painter.image(curr.id(), rect, uv, Color32::from_white_alpha(a));
    } else {
        painter.rect_filled(rect, 0.0, state.tokens().l0_stage);
    }
}

pub fn render_audio_stage(state: &mut PlayerState, ui: &mut Ui, rect: Rect) {
    paint_audio_backdrop(state, ui.painter(), rect);
    let tokens = state.tokens();

    let side_pad = (rect.width() * 0.03).clamp(16.0, 36.0);
    let right_pad = if state.show_playlist && rect.width() >= 580.0 {
        368.0
    } else {
        side_pad
    };
    let safe = Rect::from_min_max(
        Pos2::new(rect.left() + side_pad, rect.top() + 50.0),
        Pos2::new(
            (rect.right() - right_pad).max(rect.left() + side_pad + 140.0),
            (rect.bottom() - 96.0).max(rect.top() + 140.0),
        ),
    );

    // rule: only split 2-column lyrics when lyrics actually exist & safe width >= 620px!
    let split_lyrics =
        state.show_lyrics_panel && state.lyrics.is_some() && safe.width() >= 620.0;
    let compact_horizontal = !split_lyrics && safe.height() < 370.0 && safe.width() >= 360.0;
    let show_meta_strip = safe.height() >= 230.0;

    let mut load_lyrics_clicked = false;
    let mut restore_video_clicked = false;

    ui.scope_builder(egui::UiBuilder::new().max_rect(safe), |ui| {
        if split_lyrics {
            let left_w = (safe.width() * 0.44).clamp(220.0, 360.0);
            let left_rect = Rect::from_min_max(
                safe.min,
                Pos2::new(safe.left() + left_w, safe.bottom()),
            );
            let lyric_rect = Rect::from_min_max(
                Pos2::new(left_rect.right() + 18.0, safe.top()),
                safe.max,
            );
            let cover_edge = (left_rect.height() * 0.50)
                .min(left_rect.width() - 32.0)
                .clamp(112.0, 264.0);
            let meta_block_h = if show_meta_strip { 104.0 } else { 72.0 };
            let block_h = cover_edge + 16.0 + meta_block_h;
            let top_off = ((left_rect.height() - block_h) * 0.46).max(6.0);

            ui.scope_builder(egui::UiBuilder::new().max_rect(left_rect), |ui| {
                ui.vertical_centered(|ui| {
                    ui.add_space(top_off);
                    draw_cover_art(state, ui, cover_edge, &tokens);
                    ui.add_space(16.0);
                    draw_track_meta(
                        state,
                        ui,
                        true,
                        left_rect.width() - 24.0,
                        show_meta_strip,
                        false,
                        &tokens,
                        &mut load_lyrics_clicked,
                        &mut restore_video_clicked,
                    );
                });
            });

            draw_lyrics_panel(state, ui, lyric_rect, &tokens);
        } else if compact_horizontal {
            // compact horizontal Hero mode — precisely centered vertically & horizontally!
            let cover_edge = (safe.height() - 24.0).clamp(96.0, 196.0);
            let gap = (safe.width() * 0.04).clamp(16.0, 28.0);
            let meta_w = (safe.width() - cover_edge - gap - 12.0).clamp(160.0, 340.0);
            let total_w = cover_edge + gap + meta_w;
            let hero_rect = Rect::from_center_size(safe.center(), Vec2::new(total_w, cover_edge));

            let cover_rect =
                Rect::from_min_size(hero_rect.min, Vec2::splat(cover_edge));
            ui.scope_builder(egui::UiBuilder::new().max_rect(cover_rect), |ui| {
                draw_cover_art(state, ui, cover_edge, &tokens);
            });

            let meta_rect = Rect::from_min_max(
                Pos2::new(cover_rect.right() + gap, hero_rect.top()),
                hero_rect.max,
            );
            ui.scope_builder(egui::UiBuilder::new().max_rect(meta_rect), |ui| {
                ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                    ui.vertical(|ui| {
                        draw_track_meta(
                            state,
                            ui,
                            false,
                            meta_w,
                            show_meta_strip,
                            state.lyrics.is_none(),
                            &tokens,
                            &mut load_lyrics_clicked,
                            &mut restore_video_clicked,
                        );
                    });
                });
            });
        } else {
            // Standard vertical centered Hero stage (scales continuously down to 480×270)
            let cover_edge = (safe.height() * 0.48)
                .min(safe.width() - 32.0)
                .clamp(92.0, 272.0);
            let meta_h = if show_meta_strip { 116.0 } else { 72.0 };
            let top_pad = ((safe.height() - cover_edge - meta_h) * 0.44).max(6.0);
            ui.vertical_centered(|ui| {
                ui.add_space(top_pad);
                draw_cover_art(state, ui, cover_edge, &tokens);
                ui.add_space(16.0);
                draw_track_meta(
                    state,
                    ui,
                    true,
                    (safe.width() - 24.0).clamp(160.0, 460.0),
                    show_meta_strip,
                    state.lyrics.is_none(),
                    &tokens,
                    &mut load_lyrics_clicked,
                    &mut restore_video_clicked,
                );
            });
        }
    });

    if load_lyrics_clicked {
        state.load_external_lyrics_dialog();
    }
    if restore_video_clicked {
        state.set_audio_only_mode(false);
    }
}

fn draw_cover_art(state: &mut PlayerState, ui: &mut Ui, edge: f32, tokens: &ThemeTokens) {
    let (rect, _) = ui.allocate_exact_size(Vec2::splat(edge), Sense::hover());
    // Unclipped layered ambient drop shadow
    ui.painter().rect_filled(
        rect.expand(8.0).translate(Vec2::new(0.0, 12.0)),
        CornerRadius::same(20),
        Color32::from_black_alpha(110),
    );
    ui.painter().rect_filled(
        rect.expand(2.0).translate(Vec2::new(0.0, 4.0)),
        CornerRadius::same(16),
        Color32::from_black_alpha(70),
    );
    if let Some(tex) = &state.cover_tex {
        ui.painter()
            .rect_filled(rect, CornerRadius::same(14), tokens.l0_stage);
        let uv = crate::backdrop::cover_square_uv(tex.resolution_vec2());
        ui.painter().add(egui::Shape::Rect(
            egui::epaint::RectShape::filled(rect, CornerRadius::same(14), Color32::WHITE)
                .with_texture(tex.id(), uv),
        ));
    } else {
        // Category-aware default cover placeholder with centered music icon
        ui.painter()
            .rect_filled(rect, CornerRadius::same(14), tokens.l2_popover);
        paint_icon_in_rect(
            ui,
            &mut state.icons,
            IconKind::LyricsNote,
            rect,
            (edge * 0.28).clamp(24.0, 56.0),
            tokens.fg_muted,
        );
    }
    ui.painter().rect_stroke(
        rect,
        CornerRadius::same(14),
        Stroke::new(1.0, Color32::from_white_alpha(36)),
        StrokeKind::Inside,
    );
}

#[allow(clippy::too_many_arguments)]
fn draw_track_meta(
    state: &PlayerState,
    ui: &mut Ui,
    centered: bool,
    max_w: f32,
    show_meta_strip: bool,
    show_load_lyrics_btn: bool,
    tokens: &ThemeTokens,
    load_lyrics_clicked: &mut bool,
    restore_video_clicked: &mut bool,
) {
    ui.set_max_width(max_w);
    let title = if state.track_title.is_empty() {
        &state.filename
    } else {
        &state.track_title
    };
    ui.add(
        egui::Label::new(
            RichText::new(title)
                .size(FONT_LG + 3.0)
                .strong()
                .color(tokens.fg_primary),
        )
        .truncate(),
    );
    ui.add_space(4.0);
    let sub = if state.track_album.is_empty() {
        state.track_artist.clone()
    } else if state.track_artist.is_empty() {
        state.track_album.clone()
    } else {
        format!("{} · {}", state.track_artist, state.track_album)
    };
    if !sub.is_empty() {
        ui.add(
            egui::Label::new(RichText::new(sub).size(FONT_BASE).color(tokens.fg_secondary))
                .truncate(),
        );
    }

    // Borderless metadata strip: `[5px green dot] {spec_badge} · {engine_note}`
    if show_meta_strip && !state.track_spec_badge.is_empty() {
        ui.add_space(8.0);
        let engine_note = if state.settings.av.exclusive_bit_perfect {
            state.i18n.tr("specs_chain_bit_perfect")
        } else {
            state.i18n.tr("specs_chain_sox_float")
        };
        let strip_text = format!("{} · {}", state.track_spec_badge, engine_note);
        let paint_strip = |ui: &mut Ui| {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 6.0;
                let (dr, _) = ui.allocate_exact_size(Vec2::splat(6.0), Sense::hover());
                ui.painter()
                    .circle_filled(dr.center(), 2.5, tokens.accent_ok);
                ui.add(
                    egui::Label::new(
                        RichText::new(&strip_text)
                            .font(FontId::monospace(FONT_XS))
                            .color(tokens.fg_muted),
                    )
                    .truncate(),
                );
            });
        };
        if centered {
            ui.vertical_centered(paint_strip);
        } else {
            paint_strip(ui);
        }
    }

    // Actionable ghost buttons: `"恢复视频画面"` (when audio_only_mode) & `"加载歌词"` (when no lyrics)
    let show_restore = state.audio_only_mode;
    if show_restore || show_load_lyrics_btn {
        ui.add_space(10.0);
        let restore_lbl = state.i18n.tr("restore_video").to_string();
        let lyrics_lbl = state.i18n.tr("lyrics_add_ext").to_string();
        let mut draw_actions = |ui: &mut Ui| {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 8.0;
                if show_restore && ghost_button(ui, &restore_lbl, false, tokens).clicked() {
                    *restore_video_clicked = true;
                }
                if show_load_lyrics_btn && ghost_button(ui, &lyrics_lbl, false, tokens).clicked() {
                    *load_lyrics_clicked = true;
                }
            });
        };
        if centered {
            ui.vertical_centered(draw_actions);
        } else {
            draw_actions(ui);
        }
    }
}

fn draw_lyrics_panel(state: &mut PlayerState, ui: &mut Ui, rect: Rect, tokens: &ThemeTokens) {
    if state.lyrics.is_none() {
        state.ui.last_lyric_active_idx = None;
        let empty_lbl = state.i18n.tr("lyrics_empty_title").to_string();
        let load_lbl = state.i18n.tr("lyrics_add_ext").to_string();
        ui.scope_builder(egui::UiBuilder::new().max_rect(rect), |ui| {
            ui.centered_and_justified(|ui| {
                ui.vertical_centered(|ui| {
                    ui.label(
                        RichText::new(&empty_lbl)
                            .size(FONT_MD)
                            .color(tokens.fg_secondary),
                    );
                    ui.add_space(10.0);
                    if secondary_button(ui, &load_lbl, ButtonTone::Normal, false, tokens).clicked()
                    {
                        state.load_external_lyrics_dialog();
                    }
                });
            });
        });
        return;
    }

    // offset convention: positive lyrics_offset_sec delays lyrics -> subtract offset from playback clock!
    let pos_ms = ((state.active_position_sec() - state.ui.lyrics_offset_sec) * 1000.0).max(0.0) as u64;
    let lyrics_offset_sec = state.ui.lyrics_offset_sec;
    // Uniform `main_px` (`16..=30`) across ALL lines eliminates vertical height reflow jitter!
    let main_px = f32::from(state.settings.av.lyric_font_size_px).clamp(16.0, 30.0);
    let trans_px = (main_px * 0.68).clamp(11.5, 20.0);
    let show_bilingual = state.settings.av.show_bilingual_lyric_translation;

    let (active_idx, should_auto_scroll) = {
        let doc = state.lyrics.as_ref().expect("checked is_some above");
        let active_idx = if doc.is_timed {
            doc.lines
                .iter()
                .rposition(|l| l.start_ms <= pos_ms)
                .unwrap_or(0)
        } else {
            0
        };
        let should_auto_scroll = doc.is_timed && state.ui.last_lyric_active_idx != Some(active_idx);
        (active_idx, should_auto_scroll)
    };
    state.ui.last_lyric_active_idx = Some(active_idx);

    let mut seek_target: Option<f64> = None;
    if let Some(doc) = state.lyrics.as_ref() {
        ui.scope_builder(egui::UiBuilder::new().max_rect(rect), |ui| {
            ScrollArea::vertical()
                .id_salt("candy_lrc_scroller")
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    ui.add_space(rect.height() * 0.22);
                    for (idx, line) in doc.lines.iter().enumerate() {
                        let is_active = doc.is_timed && idx == active_idx;
                        let dist = idx.abs_diff(active_idx);
                        // focal depth opacity ladder: 1.0 / 0.48 / 0.31 / 0.20 (untimed = 1.0)
                        let opacity = if !doc.is_timed || is_active {
                            1.0
                        } else {
                            match dist {
                                1 => 0.48,
                                2 => 0.31,
                                _ => 0.20,
                            }
                        };
                        let row_w = (rect.width() - 24.0).max(120.0);
                        // Reserve a background painter slot strictly BEHIND the text so hover fill never tints glyphs.
                        let bg_slot = ui.painter().add(egui::Shape::Noop);
                        let resp_outer = Frame::new()
                            .corner_radius(CornerRadius::same(RADIUS_MD))
                            .inner_margin(Margin::symmetric(12, 7))
                            .show(ui, |ui| {
                                ui.set_min_width(row_w);
                                let main_col = if is_active {
                                    tokens.fg_primary
                                } else {
                                    tokens.fg_primary.gamma_multiply(opacity)
                                };
                                ui.vertical(|ui| {
                                    ui.spacing_mut().item_spacing.y = 3.0;
                                    let mut rt = RichText::new(&line.text).size(main_px).color(main_col);
                                    if is_active {
                                        rt = rt.strong();
                                    }
                                    ui.label(rt);
                                    if show_bilingual
                                        && let Some(trans) = &line.translation
                                    {
                                        let trans_col = if is_active {
                                            tokens.fg_secondary
                                        } else {
                                            tokens.fg_secondary.gamma_multiply(opacity)
                                        };
                                        ui.label(RichText::new(trans).size(trans_px).color(trans_col));
                                    }
                                });
                            })
                            .response
                            .interact(Sense::click());
                        // Borderless hover feedback painted strictly behind the lyrics text.
                        if resp_outer.hovered() && doc.is_timed {
                            ui.painter().set(
                                bg_slot,
                                egui::Shape::rect_filled(
                                    resp_outer.rect,
                                    CornerRadius::same(RADIUS_MD),
                                    tokens.control_fill,
                                ),
                            );
                            ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                        }
                        if is_active && should_auto_scroll {
                            resp_outer.scroll_to_me(Some(Align::Center));
                        }
                        if resp_outer.clicked() && doc.is_timed {
                            seek_target =
                                Some((line.start_ms as f64 / 1000.0 + lyrics_offset_sec).max(0.0));
                        }
                        ui.add_space(4.0);
                    }
                    ui.add_space(rect.height() * 0.28);
                });
        });
    }

    if let Some(sec) = seek_target {
        state.seek_to(sec);
    }
}

/// 1:1 Compact `364px` Mini Music Mode (`candy-ui/src/audio_view/mini_bar.rs`):
/// - Optional `44px` upper Mini Lyrics Dock
/// - Single-row `54px` Main Capsule (`34×34` cover, draggable title/artist, clickable mono clock,
///   `24/28/24` transport, `1px` divider, `[Lyrics | Queue | Restore]`, bottom hover-expanding scrubber,
///   double-click restore, mouse-wheel ±5% volume)
/// - Optional `172px` lower Mini Playlist Dock (`播放列表 · N 项` + Loop Mode popover + audio-only filter).
pub fn render_mini_bar(state: &mut PlayerState, ui: &mut Ui, ctx: &egui::Context, rect: Rect) {
    let tokens = state.tokens();
    let transparent_host =
        state.renderer_diag.kind == crate::renderer::RendererKind::D3d11Dcomp;
    if !transparent_host {
        ui.painter().rect_filled(rect, 0.0, tokens.l0_stage);
    }
    let mut hover_tip: Option<(Rect, String, Option<&'static str>)> = None;
    let mut loop_trigger_rect = Rect::NOTHING;

    let inner = rect.shrink(2.0);
    ui.scope_builder(egui::UiBuilder::new().max_rect(inner), |ui| {
        ui.spacing_mut().item_spacing.y = 6.0;

        // 1. Optional `44px` upper Mini Lyrics Dock
        if state.ui.mini_lyrics_open {
            render_mini_lyrics_dock(state, ui, ctx, inner.width(), &tokens);
        }

        // 2. Single-row `54px` Main Capsule
        let capsule_rect = Rect::from_min_size(ui.cursor().min, Vec2::new(inner.width(), 54.0));
        let mut do_restore = false;
        let mut do_toggle_lyrics = false;
        let mut do_toggle_playlist = false;

        Frame::new()
            .fill(tokens.l2_popover)
            .stroke(Stroke::new(1.0, tokens.border_glass))
            .corner_radius(CornerRadius::same(14))
            .inner_margin(Margin {
                left: 10,
                right: 10,
                top: 6,
                bottom: 8,
            })
            .show(ui, |ui| {
                ui.set_min_size(Vec2::new(inner.width() - 20.0, 40.0));
                ui.set_max_size(Vec2::new(inner.width() - 20.0, 40.0));
                ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                    ui.spacing_mut().item_spacing.x = 6.0;

                    // `34×34` draggable & double-click-to-restore cover thumbnail
                    let (thumb_rect, thumb_resp) =
                        ui.allocate_exact_size(Vec2::splat(34.0), Sense::click_and_drag());
                    if thumb_resp.double_clicked() {
                        do_restore = true;
                    } else if crate::components::widgets::should_start_window_drag(
                        ctx,
                        &thumb_resp,
                        false,
                    ) {
                        ctx.send_viewport_cmd(ViewportCommand::StartDrag);
                    }
                    if let Some(tex) = &state.cover_tex {
                        let uv = crate::backdrop::cover_square_uv(tex.resolution_vec2());
                        ui.painter().add(egui::Shape::Rect(
                            egui::epaint::RectShape::filled(
                                thumb_rect,
                                CornerRadius::same(8),
                                Color32::WHITE,
                            )
                            .with_texture(tex.id(), uv),
                        ));
                    } else {
                        ui.painter().rect_filled(
                            thumb_rect,
                            CornerRadius::same(8),
                            tokens.l2_popover,
                        );
                        paint_icon_in_rect(
                            ui,
                            &mut state.icons,
                            IconKind::LyricsNote,
                            thumb_rect,
                            16.0,
                            tokens.fg_muted,
                        );
                    }
                    ui.painter().rect_stroke(
                        thumb_rect,
                        CornerRadius::same(8),
                        Stroke::new(1.0, tokens.border_subtle),
                        StrokeKind::Inside,
                    );

                    // Compute compact clock text & exact measured width so `-01:23:45` never clips!
                    let pos = state.active_position_sec();
                    let dur = state.active_duration_sec();
                    let clock_text = if state.mini_show_clock && dur > 0.1 {
                        format_timecode((dur - pos).max(0.0), true)
                    } else {
                        format_timecode(pos, false)
                    };
                    let clock_w = ui
                        .painter()
                        .layout_no_wrap(
                            clock_text.clone(),
                            FontId::monospace(10.5),
                            tokens.fg_muted,
                        )
                        .size()
                        .x
                        .ceil()
                        .max(32.0);
                    // Right-side controls reserved width:
                    // clock_w + 24 + 28 + 24 + div(5) + 24 + 24 + 24 + gaps(24)
                    let right_cluster_w = clock_w + 177.0;
                    let title_w = (inner.width() - 20.0 - 34.0 - 6.0 - right_cluster_w).max(40.0);
                    let title = if !state.track_title.is_empty() {
                        state.track_title.as_str()
                    } else if !state.filename.is_empty() {
                        state.filename.as_str()
                    } else {
                        "CandyPlayer"
                    };
                    let artist = if !state.track_artist.is_empty() {
                        state.track_artist.as_str()
                    } else {
                        state.track_album.as_str()
                    };

                    let (title_rect, title_resp) =
                        ui.allocate_exact_size(Vec2::new(title_w, 34.0), Sense::click_and_drag());
                    if title_resp.double_clicked() {
                        do_restore = true;
                    } else if crate::components::widgets::should_start_window_drag(
                        ctx,
                        &title_resp,
                        false,
                    ) {
                        ctx.send_viewport_cmd(ViewportCommand::StartDrag);
                    }
                    ui.painter().with_clip_rect(title_rect).text(
                        Pos2::new(
                            title_rect.left(),
                            if artist.is_empty() {
                                title_rect.center().y
                            } else {
                                title_rect.top() + 10.0
                            },
                        ),
                        Align2::LEFT_CENTER,
                        title,
                        FontId::proportional(FONT_SM),
                        tokens.fg_primary,
                    );
                    if !artist.is_empty() {
                        ui.painter().with_clip_rect(title_rect).text(
                            Pos2::new(title_rect.left(), title_rect.bottom() - 8.0),
                            Align2::LEFT_CENTER,
                            artist,
                            FontId::proportional(10.5),
                            tokens.fg_muted,
                        );
                    }

                    // Right cluster (right-to-left): Restore, Queue, Lyrics | divider | Next, Play(28), Prev, Clock
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        ui.spacing_mut().item_spacing.x = 3.0;

                        let exp_r = icon_button(
                            ui,
                            &mut state.icons,
                            IconKind::ExpandWindow,
                            24.0,
                            13.0,
                            &tokens,
                            false,
                            false,
                        );
                        if exp_r.hovered() {
                            hover_tip = Some((
                                exp_r.rect,
                                state.i18n.tr("ctx_exit_mini").to_string(),
                                Some(crate::theme::tokens::platform_chord("Ctrl+M", "Cmd+M")),
                            ));
                        }
                        if exp_r.clicked() {
                            do_restore = true;
                        }

                        let pl_r = icon_button(
                            ui,
                            &mut state.icons,
                            IconKind::Playlist,
                            24.0,
                            13.0,
                            &tokens,
                            state.mini_show_playlist,
                            false,
                        );
                        if pl_r.hovered() {
                            hover_tip =
                                Some((pl_r.rect, state.i18n.tr("playlist").to_string(), None));
                        }
                        if pl_r.clicked() {
                            do_toggle_playlist = true;
                        }

                        let lrc_r = icon_button(
                            ui,
                            &mut state.icons,
                            IconKind::LyricsNote,
                            24.0,
                            13.0,
                            &tokens,
                            state.ui.mini_lyrics_open,
                            false,
                        );
                        if lrc_r.hovered() {
                            hover_tip = Some((
                                lrc_r.rect,
                                state.i18n.tr("lyrics_panel").to_string(),
                                None,
                            ));
                        }
                        if lrc_r.clicked() {
                            do_toggle_lyrics = true;
                        }

                        // `1×16px` glass divider
                        let (dr, _) = ui.allocate_exact_size(Vec2::new(5.0, 24.0), Sense::hover());
                        ui.painter().line_segment(
                            [
                                Pos2::new(dr.center().x, dr.center().y - 7.0),
                                Pos2::new(dr.center().x, dr.center().y + 7.0),
                            ],
                            Stroke::new(1.0, tokens.border_glass),
                        );

                        let next_r = icon_button(
                            ui,
                            &mut state.icons,
                            IconKind::Next,
                            24.0,
                            13.0,
                            &tokens,
                            false,
                            state.playlist.is_empty(),
                        );
                        if next_r.hovered() && !state.playlist.is_empty() {
                            hover_tip =
                                Some((next_r.rect, state.i18n.tr("tip_next").to_string(), None));
                        }
                        if next_r.clicked() {
                            state.step_playlist(ctx, 1);
                        }

                        let playing = state.is_playing();
                        let play_r = primary_play_button_sized(
                            ui,
                            &mut state.icons,
                            playing,
                            28.0,
                            12.5,
                            &tokens,
                        );
                        if play_r.hovered() {
                            let tip = if playing {
                                state.i18n.tr("tip_pause")
                            } else {
                                state.i18n.tr("tip_play")
                            };
                            hover_tip = Some((play_r.rect, tip.to_string(), Some("Space")));
                        }
                        if play_r.clicked() {
                            if state.current_index.is_none() {
                                state.resume_last_or_open(ctx);
                            } else {
                                state.toggle_play_pause();
                            }
                        }

                        let prev_r = icon_button(
                            ui,
                            &mut state.icons,
                            IconKind::Prev,
                            24.0,
                            13.0,
                            &tokens,
                            false,
                            state.playlist.is_empty(),
                        );
                        if prev_r.hovered() && !state.playlist.is_empty() {
                            hover_tip =
                                Some((prev_r.rect, state.i18n.tr("tip_prev").to_string(), None));
                        }
                        if prev_r.clicked() {
                            state.step_playlist(ctx, -1);
                        }

                        // Compact clickable mono clock (`MM:SS` or `-MM:SS`)
                        let clk = ui.add(
                            egui::Label::new(
                                RichText::new(clock_text)
                                    .font(FontId::monospace(10.5))
                                    .color(tokens.fg_muted),
                            )
                            .sense(Sense::click()),
                        );
                        if clk.hovered() {
                            ctx.set_cursor_icon(egui::CursorIcon::PointingHand);
                            hover_tip = Some((
                                clk.rect,
                                state.i18n.tr("tip_toggle_remaining").to_string(),
                                None,
                            ));
                        }
                        if clk.clicked() {
                            state.mini_show_clock = !state.mini_show_clock;
                        }
                    });
                });
            });

        // Bottom inset `2px -> 4px` hover-expanding scrubber inside Main Capsule
        let scrub_hit = Rect::from_min_max(
            Pos2::new(capsule_rect.left() + 12.0, capsule_rect.bottom() - 8.0),
            Pos2::new(capsule_rect.right() - 12.0, capsule_rect.bottom()),
        );
        let scrub_resp = ui.interact(
            scrub_hit,
            Id::unique("candy_mini_scrubber"),
            Sense::click_and_drag(),
        );
        let pos = state.active_position_sec();
        let dur = state.active_duration_sec();
        let ratio = if dur > 0.1 {
            (pos / dur).clamp(0.0, 1.0) as f32
        } else {
            0.0
        };
        let scrub_hot = scrub_resp.hovered() || scrub_resp.dragged();
        let scrub_h = if scrub_hot { 4.0 } else { 2.0 };
        let track = Rect::from_min_max(
            Pos2::new(scrub_hit.left(), capsule_rect.bottom() - 2.0 - scrub_h),
            Pos2::new(scrub_hit.right(), capsule_rect.bottom() - 2.0),
        );
        ui.painter()
            .rect_filled(track, CornerRadius::same(RADIUS_PILL), tokens.slider_track);
        if track.width() * ratio > 0.5 {
            ui.painter().rect_filled(
                Rect::from_min_size(track.min, Vec2::new(track.width() * ratio, scrub_h)),
                CornerRadius::same(RADIUS_PILL),
                tokens.accent_primary,
            );
        }
        if scrub_hot {
            ctx.set_cursor_icon(egui::CursorIcon::PointingHand);
        }
        if (scrub_resp.clicked() || scrub_resp.dragged())
            && dur > 0.1
            && let Some(p) = scrub_resp.interact_pointer_pos()
        {
            let r = ((p.x - track.left()) / track.width()).clamp(0.0, 1.0);
            state.seek_to(f64::from(r) * dur);
        }

        // Mouse wheel over Main Capsule adjusts volume ±5% (discrete raw notches)
        if ctx
            .input(|i| i.pointer.hover_pos())
            .is_some_and(|p| capsule_rect.contains(p))
        {
            let sy = crate::components::widgets::raw_wheel_delta_y(ctx);
            if sy.abs() > 0.01 {
                let delta = if sy > 0.0 { 5i32 } else { -5i32 };
                let next = (i32::from(state.volume) + delta).clamp(0, 500) as u16;
                state.set_volume(next);
            }
        }

        if do_restore {
            state.toggle_mini_mode(ctx);
            return;
        }
        if do_toggle_lyrics {
            state.ui.mini_lyrics_open = !state.ui.mini_lyrics_open;
            state.sync_mini_window_size(ctx);
        }
        if do_toggle_playlist {
            state.mini_show_playlist = !state.mini_show_playlist;
            if !state.mini_show_playlist {
                state.ui.mini_loop_menu_open = false;
            }
            state.sync_mini_window_size(ctx);
        }

        // 3. Optional `172px` lower Mini Playlist Dock (audio-only filter + Loop Mode button)
        if state.mini_show_playlist && rect.height() > 120.0 {
            loop_trigger_rect =
                render_mini_playlist_dock(state, ui, ctx, inner.width(), &tokens, &mut hover_tip);
        }
    });

    if state.ui.mini_loop_menu_open && loop_trigger_rect != Rect::NOTHING {
        render_mini_loop_popover(state, ctx, loop_trigger_rect, &tokens);
    }

    if let Some((anchor, label, shortcut)) = hover_tip {
        show_tooltip_pill(ctx, anchor, &label, shortcut, &tokens);
    }
}

fn render_mini_lyrics_dock(
    state: &mut PlayerState,
    ui: &mut Ui,
    ctx: &egui::Context,
    w: f32,
    tokens: &ThemeTokens,
) {
    let mut load_clicked = false;
    let show_bilingual = state.settings.av.show_bilingual_lyric_translation;
    let empty_lrc_lbl = state.i18n.tr("lyrics_empty_load").to_string();
    Frame::new()
        .fill(tokens.l2_popover)
        .stroke(Stroke::new(1.0, tokens.border_glass))
        .corner_radius(CornerRadius::same(12))
        .inner_margin(Margin::symmetric(12, 6))
        .show(ui, |ui| {
            ui.set_min_size(Vec2::new(w - 24.0, 32.0));
            ui.set_max_size(Vec2::new(w - 24.0, 32.0));
            if let Some(doc) = &state.lyrics {
                let pos_ms = ((state.active_position_sec() - state.ui.lyrics_offset_sec) * 1000.0)
                    .max(0.0) as u64;
                let idx = if doc.is_timed {
                    doc.lines
                        .iter()
                        .rposition(|l| l.start_ms <= pos_ms)
                        .unwrap_or(0)
                } else {
                    0
                };
                let cur_line = doc.lines.get(idx).map(|l| l.text.as_str()).unwrap_or("");
                let sub_line = if show_bilingual {
                    doc.lines
                        .get(idx)
                        .and_then(|l| l.translation.as_deref())
                        .or_else(|| doc.lines.get(idx + 1).map(|l| l.text.as_str()))
                        .unwrap_or("")
                } else {
                    doc.lines.get(idx + 1).map(|l| l.text.as_str()).unwrap_or("")
                };
                ui.vertical_centered(|ui| {
                    ui.spacing_mut().item_spacing.y = 1.0;
                    ui.add(
                        egui::Label::new(
                            RichText::new(cur_line)
                                .size(FONT_SM)
                                .strong()
                                .color(tokens.fg_primary),
                        )
                        .truncate(),
                    );
                    if !sub_line.is_empty() {
                        ui.add(
                            egui::Label::new(
                                RichText::new(sub_line)
                                    .size(10.5)
                                    .color(tokens.fg_muted),
                            )
                            .truncate(),
                        );
                    }
                });
            } else {
                let (r, resp) =
                    ui.allocate_exact_size(Vec2::new(w - 24.0, 32.0), Sense::click());
                ui.painter().text(
                    r.center(),
                    Align2::CENTER_CENTER,
                    &empty_lrc_lbl,
                    FontId::proportional(FONT_XS),
                    if resp.hovered() {
                        tokens.fg_primary
                    } else {
                        tokens.fg_muted
                    },
                );
                if resp.hovered() {
                    ctx.set_cursor_icon(egui::CursorIcon::PointingHand);
                }
                if resp.clicked() {
                    load_clicked = true;
                }
            }
        });
    if load_clicked {
        state.load_external_lyrics_dialog();
    }
}

fn render_mini_playlist_dock(
    state: &mut PlayerState,
    ui: &mut Ui,
    ctx: &egui::Context,
    w: f32,
    tokens: &ThemeTokens,
    hover_tip: &mut Option<(Rect, String, Option<&'static str>)>,
) -> Rect {
    let audio_indices: Vec<usize> = state
        .playlist
        .iter()
        .enumerate()
        .filter(|(_, e)| e.is_audio)
        .map(|(i, _)| i)
        .collect();
    let pl_title = state.i18n.tr("playlist").to_string();
    let empty_audio_lbl = state.i18n.tr("pl_filter_empty").to_string();
    let count_s = audio_indices.len().to_string();
    let count_lbl = state.i18n.tr_fmt("qs_count_fmt", &[("n", &count_s)]);
    let loop_icon = match state.loop_mode {
        LoopMode::Sequential => IconKind::ListOrdered,
        LoopMode::LoopPlaylist => IconKind::Repeat,
        LoopMode::LoopSingle => IconKind::RepeatOne,
        LoopMode::Shuffle => IconKind::Shuffle,
        LoopMode::PauseAfterCurrent => IconKind::PauseCircle,
    };
    let loop_tip = match state.loop_mode {
        LoopMode::Sequential => state.i18n.tr("loop_sequential"),
        LoopMode::LoopPlaylist => state.i18n.tr("loop_playlist"),
        LoopMode::LoopSingle => state.i18n.tr("loop_single"),
        LoopMode::Shuffle => state.i18n.tr("loop_shuffle"),
        LoopMode::PauseAfterCurrent => state.i18n.tr("loop_pause_after"),
    }
    .to_string();

    let mut loop_rect = Rect::NOTHING;
    let mut clicked_idx: Option<usize> = None;

    Frame::new()
        .fill(tokens.l2_popover)
        .stroke(Stroke::new(1.0, tokens.border_glass))
        .corner_radius(CornerRadius::same(12))
        .inner_margin(Margin::same(8))
        .show(ui, |ui| {
            let inner_w = (w - 16.0).max(100.0);
            ui.set_min_size(Vec2::new(inner_w, 156.0));
            ui.set_max_size(Vec2::new(inner_w, 156.0));

            // `26px` header: `"播放列表 · 共 N 项"` + Loop Mode button
            ui.allocate_ui_with_layout(
                Vec2::new(inner_w, 24.0),
                Layout::right_to_left(Align::Center),
                |ui| {
                    let lr = icon_button(
                        ui,
                        &mut state.icons,
                        loop_icon,
                        24.0,
                        13.0,
                        tokens,
                        state.ui.mini_loop_menu_open,
                        false,
                    );
                    loop_rect = lr.rect;
                    if lr.hovered() {
                        *hover_tip = Some((lr.rect, loop_tip.clone(), None));
                    }
                    if lr.clicked() {
                        state.ui.mini_loop_menu_open = !state.ui.mini_loop_menu_open;
                    }
                    ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                        ui.label(
                            RichText::new(format!("{pl_title} · {count_lbl}"))
                                .size(FONT_XS)
                                .strong()
                                .color(tokens.fg_secondary),
                        );
                    });
                },
            );
            ui.add_space(4.0);

            if audio_indices.is_empty() {
                ui.vertical_centered(|ui| {
                    ui.add_space(42.0);
                    ui.label(
                        RichText::new(&empty_audio_lbl)
                            .size(FONT_SM)
                            .color(tokens.fg_muted),
                    );
                });
            } else {
                ui.scope(|ui| {
                    ui.spacing_mut().item_spacing.y = 2.0;
                    ScrollArea::vertical()
                        .id_salt("candy_mini_virtual_playlist")
                        .max_height(124.0)
                        .auto_shrink([false, false])
                        .show_rows(ui, 28.0, audio_indices.len(), |ui, range| {
                            ui.spacing_mut().item_spacing.y = 2.0;
                            for row_i in range {
                                let orig_idx = audio_indices[row_i];
                                let title = &state.playlist[orig_idx].title;
                                let selected = state.current_index == Some(orig_idx);
                                let (r, resp) = ui.allocate_exact_size(
                                    Vec2::new(ui.available_width(), 28.0),
                                    Sense::click(),
                                );
                                if selected {
                                    ui.painter().rect_filled(
                                        r,
                                        CornerRadius::same(7),
                                        tokens.selected_row_bg,
                                    );
                                } else if resp.is_pointer_button_down_on() {
                                    ui.painter().rect_filled(
                                        r,
                                        CornerRadius::same(7),
                                        tokens.row_pressed,
                                    );
                                } else if resp.hovered() {
                                    ui.painter().rect_filled(
                                        r,
                                        CornerRadius::same(7),
                                        tokens.control_fill,
                                    );
                                }
                                let tx = if selected {
                                    ui.painter().circle_filled(
                                        Pos2::new(r.left() + 10.0, r.center().y),
                                        2.6,
                                        tokens.accent_primary,
                                    );
                                    r.left() + 20.0
                                } else {
                                    r.left() + 10.0
                                };
                                let clip = Rect::from_min_max(
                                    Pos2::new(tx, r.top()),
                                    Pos2::new(r.right() - 8.0, r.bottom()),
                                );
                                ui.painter().with_clip_rect(clip).text(
                                    Pos2::new(tx, r.center().y),
                                    Align2::LEFT_CENTER,
                                    title,
                                    FontId::proportional(FONT_SM),
                                    if selected {
                                        tokens.accent_primary_hover
                                    } else {
                                        tokens.fg_primary
                                    },
                                );
                                if resp.hovered() {
                                    ctx.set_cursor_icon(egui::CursorIcon::PointingHand);
                                }
                                if resp.clicked() {
                                    clicked_idx = Some(orig_idx);
                                }
                            }
                        });
                });
            }
        });

    if let Some(i) = clicked_idx {
        state.play_index(ctx, i);
    }
    loop_rect
}

fn render_mini_loop_popover(
    state: &mut PlayerState,
    ctx: &egui::Context,
    trigger_rect: Rect,
    tokens: &ThemeTokens,
) {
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
    let vp = ctx.input(|i| i.viewport_rect());
    // Anchor UPWARD inside the Mini Mode window so the 5-item menu never clips below the bottom edge!
    let resp = Area::new(Id::unique("candy_mini_loop_menu"))
        .fixed_pos(Pos2::new(trigger_rect.right(), trigger_rect.top() - 4.0))
        .pivot(Align2::RIGHT_BOTTOM)
        .constrain_to(vp.shrink(4.0))
        .order(Order::Tooltip)
        .fade_in(false)
        .interactable(true)
        .show(ctx, |ui| {
            Frame::new()
                .fill(tokens.l3_modal)
                .stroke(Stroke::new(1.0, tokens.border_modal))
                .corner_radius(CornerRadius::same(10))
                .inner_margin(Margin::same(4))
                .shadow(Shadow {
                    offset: [0, 6],
                    blur: 18,
                    spread: 0,
                    color: Color32::from_black_alpha(150),
                })
                .show(ui, |ui| {
                    ui.set_width(168.0);
                    ui.spacing_mut().item_spacing.y = 2.0;
                    for (mode, icon, label) in &modes {
                        let active = state.loop_mode == *mode;
                        let (r, row_resp) =
                            ui.allocate_exact_size(Vec2::new(168.0, 26.0), Sense::click());
                        if active {
                            ui.painter()
                                .rect_filled(r, CornerRadius::same(6), tokens.selected_row_bg);
                        } else if row_resp.hovered() {
                            ui.painter()
                                .rect_filled(r, CornerRadius::same(6), tokens.control_hover);
                        }
                        let ir = Rect::from_center_size(
                            Pos2::new(r.left() + 14.0, r.center().y),
                            Vec2::splat(14.0),
                        );
                        paint_icon_in_rect(
                            ui,
                            &mut state.icons,
                            *icon,
                            ir,
                            12.5,
                            if active {
                                tokens.accent_primary
                            } else {
                                tokens.fg_icon
                            },
                        );
                        ui.painter().text(
                            Pos2::new(r.left() + 28.0, r.center().y),
                            Align2::LEFT_CENTER,
                            label,
                            FontId::proportional(FONT_XS),
                            if active {
                                tokens.accent_primary_hover
                            } else {
                                tokens.fg_primary
                            },
                        );
                        if row_resp.hovered() {
                            ctx.set_cursor_icon(egui::CursorIcon::PointingHand);
                        }
                        if row_resp.clicked() {
                            state.loop_mode = *mode;
                            close = true;
                        }
                    }
                });
        });
    ctx.move_to_top(resp.response.layer_id);
    let outside_click = ctx.input(|i| i.pointer.any_pressed())
        && ctx
            .input(|i| i.pointer.interact_pos())
            .is_some_and(|p| !resp.response.rect.contains(p) && !trigger_rect.contains(p));
    if close || outside_click || ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
        state.ui.mini_loop_menu_open = false;
    }
}
