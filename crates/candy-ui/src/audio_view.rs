//! 1:1 Pure-Audio Stage (`album_stage` + `lrc_scroller`) and Compact Mini Music Mode (`364px` `mini_bar`):
//! - 320×180 linear-light 4-Cloud Gaussian backdrop with 720ms Sine Ease-In-Out crossfade
//! - Continuous responsive Hero & compact-horizontal scaling down to `480×270` (never blank)
//! - Borderless metadata strip `[● spec · engine]` + `"加载歌词"` / `"恢复视频画面"` ghost actions
//! - Uniform-size zero-jitter bilingual LRC/ELRC/TTML lyrics scroller with focal opacity ladder
//! - `364px` Mini Music Bar: optional `44px` Lyrics Dock + single-row `54px` Main Capsule
//!   (bottom hover-expanding scrubber, `28px` play, wheel ±5% vol, double-click restore) + optional `172px` Playlist Dock.

use crate::backdrop::ease_in_out_sine;
use crate::components::icons::{
    IconKind, icon_button, paint_icon_in_rect, primary_play_button_sized,
};
use crate::components::widgets::{
    ButtonTone, ghost_button, paint_galley_centered_y, paint_text_centered_y,
    paint_top_specular_line, secondary_button, show_tooltip_pill,
};
use crate::state::PlayerState;
use crate::theme::tokens::{
    FONT_BASE, FONT_LG, FONT_MD, FONT_SM, FONT_XS, RADIUS_MD, RADIUS_PILL, ThemeTokens,
    font_medium, font_semibold, format_timecode,
};
use candy_core::state::LoopMode;
use egui::{
    Align, Align2, Area, Color32, CornerRadius, FontId, Frame, Id, Layout, Margin, Order, Pos2,
    Rect, RichText, ScrollArea, Sense, Stroke, StrokeKind, Ui, Vec2, ViewportCommand,
};
use std::time::{Duration, Instant};

pub fn paint_audio_backdrop(state: &PlayerState, painter: &egui::Painter, rect: Rect) {
    let uv = Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0));
    let fade_secs = crate::components::motion::backdrop_fade_secs();
    let alpha = state
        .backdrop_fade_started
        .map(|t| ease_in_out_sine(t.elapsed().as_secs_f32() / fade_secs))
        .unwrap_or(1.0);

    // Always paint the Obsidian `#090B0F` stage base beneath whenever there is no previous backdrop
    // or mid-fade, so entering Audio Mode fades in smoothly from dark instead of popping abruptly!
    if state.prev_backdrop_tex.is_none() || state.backdrop_tex.is_none() || alpha < 1.0 {
        painter.rect_filled(rect, 0.0, state.tokens().l0_stage);
    }
    if alpha < 1.0
        && let Some(prev) = &state.prev_backdrop_tex
    {
        painter.image(prev.id(), rect, uv, Color32::WHITE);
    }
    if let Some(curr) = &state.backdrop_tex {
        let a = (alpha * 255.0).round().clamp(0.0, 255.0) as u8;
        painter.image(curr.id(), rect, uv, Color32::from_white_alpha(a));
    }
}

pub fn render_audio_stage(state: &mut PlayerState, ui: &mut Ui, rect: Rect) {
    paint_audio_backdrop(state, ui.painter(), rect);
    let tokens = state.tokens();
    let enter_t =
        crate::components::motion::animate_enter(ui.ctx(), "candy_audio_stage_enter", 1, 220.0);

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

    // rule: only split 2-column lyrics when non-empty lyrics actually exist & safe width >= 620px!
    let has_lyrics = state.lyrics.as_ref().is_some_and(|d| !d.lines.is_empty());
    let split_lyrics = state.show_lyrics_panel && has_lyrics && safe.width() >= 620.0;
    let compact_horizontal = !split_lyrics && safe.height() < 370.0 && safe.width() >= 360.0;
    let show_meta_strip = safe.height() >= 230.0;

    let has_sub = !state.track_artist.is_empty() || !state.track_album.is_empty();
    let has_spec = show_meta_strip && !state.track_spec_badge.is_empty();
    let is_audio_only = state.audio_only_mode;
    let no_lyrics = !has_lyrics;
    let est_meta_height = |include_lyrics_btn: bool| -> f32 {
        let has_actions = is_audio_only || (include_lyrics_btn && no_lyrics);
        24.0 + if has_sub { 24.0 } else { 0.0 }
            + if has_spec { 34.0 } else { 0.0 }
            + if has_actions { 38.0 } else { 0.0 }
    };

    let mut load_lyrics_clicked = false;
    let mut restore_video_clicked = false;
    state.ui.lyrics_panel_rect = None;

    let rise_y = crate::components::motion::travel_px(8.0) * (1.0 - enter_t);
    let animated_safe = safe.translate(Vec2::new(0.0, rise_y));

    ui.scope_builder(egui::UiBuilder::new().max_rect(animated_safe), |ui| {
        ui.multiply_opacity(enter_t);
        if split_lyrics {
            let left_w = (animated_safe.width() * 0.44).clamp(220.0, 360.0);
            let left_rect = Rect::from_min_max(
                animated_safe.min,
                Pos2::new(animated_safe.left() + left_w, animated_safe.bottom()),
            );
            let lyric_rect = Rect::from_min_max(
                Pos2::new(left_rect.right() + 18.0, animated_safe.top()),
                animated_safe.max,
            );
            state.ui.lyrics_panel_rect = Some(lyric_rect);
            let cover_edge = (left_rect.height() * 0.50)
                .min(left_rect.width() - 32.0)
                .clamp(112.0, 264.0);
            let meta_block_h = est_meta_height(false);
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
            let gap = (animated_safe.width() * 0.04).clamp(14.0, 28.0);
            let cover_edge = (animated_safe.height() - 24.0)
                .min((animated_safe.width() - gap - 160.0).max(88.0))
                .clamp(88.0, 196.0);
            let meta_w = (animated_safe.width() - cover_edge - gap - 12.0).clamp(140.0, 340.0);
            let total_w = cover_edge + gap + meta_w;
            let hero_rect =
                Rect::from_center_size(animated_safe.center(), Vec2::new(total_w, cover_edge));

            let cover_rect = Rect::from_min_size(hero_rect.min, Vec2::splat(cover_edge));
            ui.scope_builder(egui::UiBuilder::new().max_rect(cover_rect), |ui| {
                draw_cover_art(state, ui, cover_edge, &tokens);
            });

            let est_meta_h = est_meta_height(true);
            let meta_top = (hero_rect.center().y - est_meta_h * 0.5).max(animated_safe.top());
            let meta_bottom = (meta_top + est_meta_h + 6.0).min(animated_safe.bottom());
            let meta_rect = Rect::from_min_max(
                Pos2::new(cover_rect.right() + gap, meta_top),
                Pos2::new(hero_rect.right(), meta_bottom.max(meta_top + 40.0)),
            );
            ui.scope_builder(egui::UiBuilder::new().max_rect(meta_rect), |ui| {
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
        } else {
            // Standard vertical centered Hero stage (scales continuously down to 480×270)
            let cover_edge = (animated_safe.height() * 0.48)
                .min(animated_safe.width() - 32.0)
                .clamp(92.0, 272.0);
            let meta_h = est_meta_height(true);
            let top_pad = ((animated_safe.height() - cover_edge - 16.0 - meta_h) * 0.44).max(6.0);
            ui.vertical_centered(|ui| {
                ui.add_space(top_pad);
                draw_cover_art(state, ui, cover_edge, &tokens);
                ui.add_space(16.0);
                draw_track_meta(
                    state,
                    ui,
                    true,
                    (animated_safe.width() - 24.0).clamp(160.0, 460.0),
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

fn cover_fade_alpha(state: &PlayerState, ctx: &egui::Context) -> f32 {
    let Some(started) = state.cover_fade_started else {
        return 1.0;
    };
    let dur = crate::components::motion::motion_secs(260.0);
    let raw = (started.elapsed().as_secs_f32() / dur).clamp(0.0, 1.0);
    if raw < 1.0 {
        ctx.request_repaint();
    }
    crate::components::motion::ease_out_quint(raw)
}

#[allow(clippy::too_many_arguments)]
fn paint_cover_texture_or_placeholder(
    icons: &mut crate::components::icons::IconAtlas,
    ui: &Ui,
    rect: Rect,
    radius: u8,
    tex: Option<&egui::TextureHandle>,
    alpha: f32,
    icon_sz: f32,
    tokens: &ThemeTokens,
) {
    if alpha <= 0.004 {
        return;
    }
    let a = (alpha * 255.0).round().clamp(0.0, 255.0) as u8;
    if let Some(t) = tex {
        let uv = crate::backdrop::cover_square_uv(t.resolution_vec2());
        ui.painter().add(egui::Shape::Rect(
            egui::epaint::RectShape::filled(
                rect,
                CornerRadius::same(radius),
                Color32::from_white_alpha(a),
            )
            .with_texture(t.id(), uv),
        ));
    } else {
        ui.painter().rect_filled(
            rect,
            CornerRadius::same(radius),
            tokens.l2_popover.gamma_multiply(alpha),
        );
        paint_icon_in_rect(
            ui,
            icons,
            IconKind::LyricsNote,
            rect,
            icon_sz,
            tokens.fg_muted.gamma_multiply(alpha),
        );
    }
}

fn draw_cover_art(state: &mut PlayerState, ui: &mut Ui, edge: f32, tokens: &ThemeTokens) {
    let (rect, _) = ui.allocate_exact_size(Vec2::splat(edge), Sense::hover());
    ui.painter()
        .add(tokens.shadow_cover().as_shape(rect, CornerRadius::same(14)));
    ui.painter()
        .rect_filled(rect, CornerRadius::same(14), tokens.l0_stage);

    let alpha = cover_fade_alpha(state, ui.ctx());
    let icon_sz = (edge * 0.28).clamp(24.0, 56.0);
    if alpha < 0.999 {
        let prev = state.prev_cover_tex.clone();
        paint_cover_texture_or_placeholder(
            &mut state.icons,
            ui,
            rect,
            14,
            prev.as_ref(),
            1.0,
            icon_sz,
            tokens,
        );
    }
    let curr = state.cover_tex.clone();
    paint_cover_texture_or_placeholder(
        &mut state.icons,
        ui,
        rect,
        14,
        curr.as_ref(),
        alpha,
        icon_sz,
        tokens,
    );

    ui.painter().rect_stroke(
        rect,
        CornerRadius::same(14),
        Stroke::new(1.0, Color32::from_white_alpha(36)),
        StrokeKind::Inside,
    );
}

#[allow(clippy::too_many_arguments)]
fn draw_track_meta(
    state: &mut PlayerState,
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
                .font(font_semibold(FONT_LG + 3.0))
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

    // Sleek centered translucent glass decoder/spec pill: `[● {spec_badge} · {engine_note}]`
    // Clicking opens the detailed Media Info / Specs card.
    if show_meta_strip && !state.track_spec_badge.is_empty() {
        ui.add_space(10.0);
        let engine_note = if state.settings.av.exclusive_bit_perfect {
            state.i18n.tr("specs_chain_bit_perfect").to_string()
        } else if state.settings.av.replay_gain {
            format!("{} · ReplayGain", state.i18n.tr("specs_chain_sox_float"))
        } else {
            state.i18n.tr("specs_chain_sox_float").to_string()
        };
        let strip_text = format!("{} · {}", state.track_spec_badge, engine_note);
        let font = font_medium(FONT_XS);
        // Symmetric `10px` outer padding: `left + 10.0` (dot left) -> `dot_cx = left + 12.6`,
        // `5.8px` dot-to-text gap -> `text_x = left + 21.0`, right pad `10.0` -> `pill_w = 21 + text_w + 10`.
        let max_text_w = (max_w - 31.0).max(60.0);
        let disp_text = crate::components::widgets::truncate_text_to_width(
            ui,
            &strip_text,
            font.clone(),
            max_text_w,
        );
        let txt_color_preview = tokens.fg_secondary;
        let galley = ui
            .painter()
            .layout_no_wrap(disp_text.clone(), font.clone(), txt_color_preview);
        let pill_w = (21.0 + galley.size().x + 10.0).ceil().min(max_w);
        let (pill_rect, pill_resp) =
            ui.allocate_exact_size(Vec2::new(pill_w, 24.0), Sense::click());
        let pill_fill = if pill_resp.is_pointer_button_down_on() {
            tokens.row_pressed
        } else if pill_resp.hovered() {
            tokens.control_hover
        } else {
            tokens.pill_track
        };
        let pill_border = if state.show_specs_card {
            tokens.selected_row_border
        } else if pill_resp.hovered() {
            tokens.border_glass
        } else {
            tokens.border_subtle
        };
        ui.painter()
            .rect_filled(pill_rect, CornerRadius::same(RADIUS_PILL), pill_fill);
        ui.painter().rect_stroke(
            pill_rect,
            CornerRadius::same(RADIUS_PILL),
            Stroke::new(1.0, pill_border),
            StrokeKind::Inside,
        );
        let cy = pill_rect.center().y;
        ui.painter()
            .circle_filled(Pos2::new(pill_rect.left() + 12.6, cy), 2.6, tokens.accent_ok);
        let txt_col = if pill_resp.hovered() {
            tokens.fg_primary
        } else {
            tokens.fg_secondary
        };
        let text_clip = Rect::from_min_max(
            Pos2::new(pill_rect.left() + 21.0, pill_rect.top()),
            Pos2::new((pill_rect.right() - 10.0).max(pill_rect.left() + 25.0), pill_rect.bottom()),
        );
        let clipped = ui.painter().with_clip_rect(text_clip);
        paint_galley_centered_y(
            ui,
            &clipped,
            pill_rect.left() + 21.0,
            cy,
            Align::Min,
            &disp_text,
            &font,
            galley,
            txt_col,
        );
        if pill_resp.hovered() {
            ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
        }
        if pill_resp.clicked() {
            state.show_specs_card = !state.show_specs_card;
        }
    }

    // Actionable ghost buttons: `"恢复视频画面"` (when audio_only_mode) & `"加载歌词"` (when no lyrics)
    // Measured & placed in an exact-width strip so `ui.vertical_centered` centers them identically to cover & title!
    let show_restore = state.audio_only_mode;
    if show_restore || show_load_lyrics_btn {
        ui.add_space(10.0);
        let restore_lbl = state.i18n.tr("restore_video").to_string();
        let lyrics_lbl = state.i18n.tr("lyrics_add_ext").to_string();
        let measure_ghost_w = |lbl: &str| -> f32 {
            let g = ui.painter().layout_no_wrap(
                lbl.to_owned(),
                FontId::proportional(FONT_SM),
                tokens.fg_primary,
            );
            (g.size().x + 20.0).ceil()
        };
        let mut strip_w = 0.0f32;
        if show_restore {
            strip_w += measure_ghost_w(&restore_lbl);
        }
        if show_load_lyrics_btn {
            if strip_w > 0.0 {
                strip_w += 8.0;
            }
            strip_w += measure_ghost_w(&lyrics_lbl);
        }
        let alloc_w = strip_w.min(max_w);
        if centered {
            let (row_rect, _) = ui.allocate_exact_size(Vec2::new(alloc_w, 28.0), Sense::hover());
            let mut child_ui = ui.new_child(
                egui::UiBuilder::new()
                    .id_salt("candy_audio_meta_actions")
                    .max_rect(row_rect)
                    .layout(Layout::left_to_right(Align::Center)),
            );
            child_ui.shrink_clip_rect(row_rect);
            child_ui.spacing_mut().item_spacing.x = 8.0;
            if show_restore && ghost_button(&mut child_ui, &restore_lbl, false, tokens).clicked() {
                *restore_video_clicked = true;
            }
            if show_load_lyrics_btn
                && ghost_button(&mut child_ui, &lyrics_lbl, false, tokens).clicked()
            {
                *load_lyrics_clicked = true;
            }
        } else {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 8.0;
                if show_restore && ghost_button(ui, &restore_lbl, false, tokens).clicked() {
                    *restore_video_clicked = true;
                }
                if show_load_lyrics_btn && ghost_button(ui, &lyrics_lbl, false, tokens).clicked() {
                    *load_lyrics_clicked = true;
                }
            });
        }
    }
}

fn draw_lyrics_panel(state: &mut PlayerState, ui: &mut Ui, rect: Rect, tokens: &ThemeTokens) {
    if state.lyrics.is_none() {
        state.ui.last_lyric_active_idx = None;
        let empty_lbl = state.i18n.tr("lyrics_empty_title").to_string();
        let load_lbl = state.i18n.tr("lyrics_add_ext").to_string();
        ui.scope_builder(egui::UiBuilder::new().max_rect(rect), |ui| {
            let top_pad = ((rect.height() - 62.0) * 0.46).max(8.0);
            ui.vertical_centered(|ui| {
                ui.add_space(top_pad);
                ui.label(
                    RichText::new(&empty_lbl)
                        .size(FONT_MD)
                        .color(tokens.fg_secondary),
                );
                ui.add_space(10.0);
                if secondary_button(ui, &load_lbl, ButtonTone::Normal, false, tokens).clicked() {
                    state.load_external_lyrics_dialog();
                }
            });
        });
        return;
    }

    // offset convention: positive lyrics_offset_sec delays lyrics -> subtract offset from playback clock!
    let pos_ms =
        ((state.active_position_sec() - state.ui.lyrics_offset_sec) * 1000.0).max(0.0) as u64;
    let lyrics_offset_sec = state.ui.lyrics_offset_sec;
    // Uniform `main_px` (`16..=30`) across ALL lines eliminates vertical height reflow jitter!
    let main_px = f32::from(state.settings.av.lyric_font_size_px)
        .clamp(16.0, 30.0)
        .round();
    let trans_px = (main_px * 0.68).clamp(12.0, 20.0).round();
    let show_bilingual = state.settings.av.show_bilingual_lyric_translation;

    // Pause auto-scroll for `3.5s` when the user manually scrolls the lyrics list.
    let manual_pause_id = Id::unique("candy_lrc_manual_scroll_until");
    let now = Instant::now();
    let pointer_in_lyrics = ui
        .ctx()
        .input(|i| i.pointer.hover_pos())
        .is_some_and(|p| rect.contains(p));
    if pointer_in_lyrics {
        let scrolled = ui.ctx().input(|i| i.smooth_scroll_delta.y.abs() > 0.5)
            || crate::components::widgets::raw_wheel_delta_y(ui.ctx()).abs() > 0.01;
        if scrolled {
            ui.ctx().data_mut(|d| {
                d.insert_temp(manual_pause_id, Some(now + Duration::from_millis(3500)));
            });
        }
    }
    let manual_paused = ui
        .ctx()
        .data(|d| d.get_temp::<Option<Instant>>(manual_pause_id))
        .flatten()
        .is_some_and(|until| now < until);

    let active_idx = {
        let doc = state.lyrics.as_ref().expect("checked is_some above");
        if doc.is_timed {
            doc.lines
                .partition_point(|l| l.start_ms <= pos_ms)
                .saturating_sub(1)
        } else {
            0
        }
    };
    let track_gen = state.track_gen;
    let cur_idx = state.current_index;
    let target_offset_id = Id::unique(("candy_lrc_target_y", cur_idx, track_gen));
    let cur_offset_id = Id::unique(("candy_lrc_cur_y", cur_idx, track_gen));
    let last_tick_id = Id::unique(("candy_lrc_last_tick", cur_idx, track_gen));
    let hover_line_id = Id::unique(("candy_lrc_hovered_idx", cur_idx, track_gen));
    let prev_hovered_idx: Option<usize> = ui.ctx().data(|d| d.get_temp(hover_line_id)).flatten();

    let mut applied_scroll_y: Option<f32> = None;
    if !manual_paused {
        let target_y: Option<f32> = ui.ctx().data(|d| d.get_temp(target_offset_id)).flatten();
        let cur_y: Option<f32> = ui.ctx().data(|d| d.get_temp(cur_offset_id)).flatten();
        if let (Some(ty), Some(cy)) = (target_y, cur_y) {
            let diff = ty - cy;
            if diff.abs() > 0.5 {
                let last_t: Instant = ui
                    .ctx()
                    .data(|d| d.get_temp(last_tick_id))
                    .unwrap_or(now);
                let dt = now.saturating_duration_since(last_t).as_secs_f32().clamp(0.001, 0.05);
                let next_y = if crate::components::motion::is_reduced_motion() {
                    ty
                } else {
                    let alpha = 1.0 - (-10.5 * dt).exp();
                    cy + diff * alpha
                };
                applied_scroll_y = Some(next_y);
                ui.ctx().data_mut(|d| {
                    d.insert_temp(cur_offset_id, Some(next_y));
                    d.insert_temp(last_tick_id, now);
                });
                if (ty - next_y).abs() > 0.5 {
                    ui.ctx().request_repaint();
                }
            }
        }
    } else {
        // Keep last_lyric_active_idx un-updated while manually paused so once the 3.5s pause
        // ends, the scroller smoothly re-centers on the current active line!
        if let Some(until) = ui
            .ctx()
            .data(|d| d.get_temp::<Option<Instant>>(manual_pause_id))
            .flatten()
        {
            let rem = until.saturating_duration_since(now).max(Duration::from_millis(40));
            ui.ctx().request_repaint_after(rem);
        }
    }

    // Shrink row width by `32px` (16px padding + 8px scrollbar clearance) so lines never clip scrollbar.
    let row_w = (rect.width() - 32.0).max(120.0);
    let line_count = state.lyrics.as_ref().map_or(0, |d| d.lines.len());
    let cache_valid = state.ui.lyrics_layout_cache.as_ref().is_some_and(|c| {
        c.track_gen == track_gen
            && c.line_count == line_count
            && c.width_bits == row_w.to_bits()
            && c.main_px_bits == main_px.to_bits()
            && c.show_bilingual == show_bilingual
    });
    if !cache_valid && let Some(doc) = state.lyrics.as_ref() {
        let est_chars_per_line = ((row_w - 24.0) / (main_px * 0.62)).max(10.0);
        let est_trans_chars = ((row_w - 24.0) / (trans_px * 0.62)).max(12.0);
        let mut row_heights = Vec::with_capacity(doc.lines.len());
        let mut prefix_y = Vec::with_capacity(doc.lines.len() + 1);
        let mut y = 0.0f32;
        for line in &doc.lines {
            prefix_y.push(y);
            let main_lines = (line.text.chars().count().max(1) as f32 / est_chars_per_line)
                .ceil()
                .max(1.0);
            let mut h = 14.0 + main_lines * (main_px * 1.32);
            if show_bilingual && let Some(trans) = &line.translation {
                let trans_lines = (trans.chars().count().max(1) as f32 / est_trans_chars)
                    .ceil()
                    .max(1.0);
                h += 3.0 + trans_lines * (trans_px * 1.32);
            }
            let stride = h + 4.0;
            row_heights.push(stride);
            y += stride;
        }
        prefix_y.push(y);
        state.ui.lyrics_layout_cache = Some(crate::state::LyricsLayoutCache {
            track_gen,
            line_count: doc.lines.len(),
            width_bits: row_w.to_bits(),
            main_px_bits: main_px.to_bits(),
            show_bilingual,
            row_heights,
            prefix_y,
            total_height: y,
        });
    }

    let mut seek_target: Option<f64> = None;
    let mut new_hovered_idx: Option<usize> = None;
    let mut active_row_center_in_content: Option<f32> = None;
    let mut measured_updates: Vec<(usize, f32)> = Vec::new();
    if let Some(doc) = state.lyrics.as_ref() {
        let top_pad = rect.height() * 0.22;
        let bot_pad = rect.height() * 0.28;
        let cache = state
            .ui
            .lyrics_layout_cache
            .as_ref()
            .expect("lyrics layout cache populated");
        ui.scope_builder(egui::UiBuilder::new().max_rect(rect), |ui| {
            let mut sa = ScrollArea::vertical()
                .id_salt(("candy_lrc_scroller", cur_idx, track_gen))
                .auto_shrink([false, false]);
            if let Some(y) = applied_scroll_y {
                sa = sa.vertical_scroll_offset(y);
            }
            let out = sa.show_viewport(ui, |ui, viewport| {
                let content_top = ui.cursor().top();
                let edge_zone = 36.0f32;
                let vis_top = (viewport.top() - top_pad - 80.0).max(0.0);
                let vis_bot = (viewport.bottom() - top_pad + 80.0).max(0.0);
                let first_vis = cache
                    .prefix_y
                    .partition_point(|&y| y < vis_top)
                    .saturating_sub(1)
                    .min(doc.lines.len());
                let last_vis = cache
                    .prefix_y
                    .partition_point(|&y| y <= vis_bot)
                    .min(doc.lines.len());

                let lead_space = top_pad + cache.prefix_y.get(first_vis).copied().unwrap_or(0.0);
                ui.add_space(lead_space);

                for idx in first_vis..last_vis {
                    let line = &doc.lines[idx];
                    let is_active = doc.is_timed && idx == active_idx;
                    let is_hovered_line = doc.is_timed && prev_hovered_idx == Some(idx);
                    let dist = idx.abs_diff(active_idx);
                    // focal depth opacity ladder: 1.0 / 0.48 / 0.31 / 0.20 (hovered dimmed -> 0.92!)
                    let base_opacity = if !doc.is_timed || is_active {
                        1.0
                    } else if is_hovered_line {
                        0.92
                    } else {
                        match dist {
                            1 => 0.48,
                            2 => 0.31,
                            _ => 0.20,
                        }
                    };
                    // Per-line smoothstep alpha attenuation near top/bottom edges replaces
                    // opaque scroll-fade rectangles (eliminates muddy dark bars over audio backdrop!).
                    let approx_cy = ui.cursor().top() + main_px * 0.85;
                    let edge_d = (approx_cy - rect.top())
                        .min(rect.bottom() - approx_cy)
                        .max(0.0);
                    let t_edge = (edge_d / edge_zone).clamp(0.0, 1.0);
                    let edge_fade = t_edge * t_edge * (3.0 - 2.0 * t_edge);
                    let opacity = (base_opacity * (0.06 + 0.94 * edge_fade)).clamp(0.04, 1.0);

                    // Reserve a background painter slot strictly BEHIND the text so hover fill never tints glyphs.
                    let bg_slot = ui.painter().add(egui::Shape::Noop);
                    let resp_outer = Frame::new()
                        .corner_radius(CornerRadius::same(RADIUS_MD))
                        .inner_margin(Margin::symmetric(12, 7))
                        .show(ui, |ui| {
                            ui.set_min_width(row_w);
                            ui.set_max_width(row_w);
                            let main_col = tokens.fg_primary.gamma_multiply(opacity);
                            ui.vertical(|ui| {
                                ui.spacing_mut().item_spacing.y = 3.0;
                                let main_font = if is_active {
                                    font_semibold(main_px)
                                } else {
                                    FontId::proportional(main_px)
                                };
                                ui.label(
                                    RichText::new(&line.text).font(main_font).color(main_col),
                                );
                                if show_bilingual
                                    && let Some(trans) = &line.translation
                                {
                                    let trans_col =
                                        tokens.fg_secondary.gamma_multiply(opacity);
                                    ui.label(
                                        RichText::new(trans).size(trans_px).color(trans_col),
                                    );
                                }
                            });
                        })
                        .response
                        .interact(Sense::click());
                    let actual_stride = resp_outer.rect.height() + 4.0;
                    if (actual_stride - cache.row_heights[idx]).abs() > 1.5 {
                        measured_updates.push((idx, actual_stride));
                    }
                    // Borderless hover feedback painted strictly behind the lyrics text.
                    if resp_outer.hovered() && doc.is_timed {
                        new_hovered_idx = Some(idx);
                        ui.painter().set(
                            bg_slot,
                            egui::Shape::rect_filled(
                                resp_outer.rect,
                                CornerRadius::same(RADIUS_MD),
                                tokens.control_fill.gamma_multiply(edge_fade),
                            ),
                        );
                        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                    }
                    if is_active {
                        active_row_center_in_content =
                            Some(resp_outer.rect.center().y - content_top);
                    }
                    if resp_outer.clicked() && doc.is_timed {
                        ui.ctx()
                            .data_mut(|d| d.insert_temp(manual_pause_id, None::<Instant>));
                        seek_target =
                            Some((line.start_ms as f64 / 1000.0 + lyrics_offset_sec).max(0.0));
                    }
                    ui.add_space(4.0);
                }
                let trail_y = cache
                    .prefix_y
                    .get(last_vis)
                    .copied()
                    .unwrap_or(cache.total_height);
                ui.add_space((cache.total_height - trail_y).max(0.0) + bot_pad);
            });
            if active_row_center_in_content.is_none()
                && doc.is_timed
                && active_idx < cache.row_heights.len()
            {
                active_row_center_in_content = Some(
                    top_pad + cache.prefix_y[active_idx] + cache.row_heights[active_idx] * 0.5,
                );
            }
            let actual_y = out.state.clamped_offset().y;
            let max_scroll = (out.content_size.y - rect.height()).max(0.0);
            if doc.is_timed
                && !manual_paused
                && let Some(center_y) = active_row_center_in_content
            {
                let desired_y = (center_y - rect.height() * 0.44).clamp(0.0, max_scroll);
                ui.ctx().data_mut(|d| {
                    d.insert_temp(target_offset_id, Some(desired_y));
                    d.insert_temp(cur_offset_id, Some(actual_y));
                    d.insert_temp(last_tick_id, now);
                });
                if (desired_y - actual_y).abs() > 0.5 {
                    ui.ctx().request_repaint();
                } else {
                    // Applied immediately after releasing `cache` borrow below.
                    active_row_center_in_content = Some(f32::NEG_INFINITY);
                }
            } else {
                ui.ctx().data_mut(|d| {
                    d.insert_temp(cur_offset_id, Some(actual_y));
                    d.insert_temp(last_tick_id, now);
                });
            }
        });
    }
    if active_row_center_in_content == Some(f32::NEG_INFINITY) {
        state.ui.last_lyric_active_idx = Some(active_idx);
    }
    if !measured_updates.is_empty()
        && let Some(cache) = state.ui.lyrics_layout_cache.as_mut()
    {
        for (idx, h) in measured_updates {
            if idx < cache.row_heights.len() {
                cache.row_heights[idx] = h;
            }
        }
        let mut y = 0.0f32;
        for (i, &h) in cache.row_heights.iter().enumerate() {
            cache.prefix_y[i] = y;
            y += h;
        }
        if let Some(last) = cache.prefix_y.last_mut() {
            *last = y;
        }
        cache.total_height = y;
    }
    ui.ctx()
        .data_mut(|d| d.insert_temp(hover_line_id, new_hovered_idx));
    if new_hovered_idx != prev_hovered_idx {
        ui.ctx().request_repaint();
    }

    if let Some(sec) = seek_target {
        state.ui.last_lyric_active_idx = None;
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
    let transparent_host = matches!(
        state.renderer_diag.kind,
        crate::renderer::RendererKind::D3d11Dcomp | crate::renderer::RendererKind::MacosMetal
    );
    if !transparent_host {
        ui.painter().rect_filled(rect, 0.0, tokens.l0_stage);
    }
    let mut hover_tip: Option<(Rect, String, Option<&'static str>)> = None;
    let mut loop_trigger_rect = Rect::NOTHING;

    let inner = rect.shrink(2.0);
    ui.scope_builder(egui::UiBuilder::new().max_rect(inner), |ui| {
        ui.spacing_mut().item_spacing.y = 6.0;

        // 1. Optional `44px` upper Mini Lyrics Dock
        let mut do_restore = false;
        if state.ui.mini_lyrics_open
            && render_mini_lyrics_dock(state, ui, ctx, inner.width(), &tokens)
        {
            do_restore = true;
        }

        // 2. Single-row `54px` Main Capsule (entire background/padding supports drag & double-click restore)
        let capsule_rect = Rect::from_min_size(ui.cursor().min, Vec2::new(inner.width(), 54.0));
        let cap_bg_resp = ui.interact(
            capsule_rect,
            Id::unique("candy_mini_capsule_bg_drag"),
            Sense::click_and_drag(),
        );
        if cap_bg_resp.double_clicked() {
            do_restore = true;
        } else if crate::components::widgets::should_start_window_drag(ctx, &cap_bg_resp, false) {
            ctx.send_viewport_cmd(egui::ViewportCommand::StartDrag);
        }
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

                    // `34×34` draggable & double-click-to-restore cover thumbnail with `260ms` crossfade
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
                    ui.painter()
                        .rect_filled(thumb_rect, CornerRadius::same(8), tokens.l0_stage);
                    let cov_alpha = cover_fade_alpha(state, ctx);
                    if cov_alpha < 0.999 {
                        let prev = state.prev_cover_tex.clone();
                        paint_cover_texture_or_placeholder(
                            &mut state.icons,
                            ui,
                            thumb_rect,
                            8,
                            prev.as_ref(),
                            1.0,
                            16.0,
                            &tokens,
                        );
                    }
                    let curr = state.cover_tex.clone();
                    paint_cover_texture_or_placeholder(
                        &mut state.icons,
                        ui,
                        thumb_rect,
                        8,
                        curr.as_ref(),
                        cov_alpha,
                        16.0,
                        &tokens,
                    );
                    ui.painter().rect_stroke(
                        thumb_rect,
                        CornerRadius::same(8),
                        Stroke::new(1.0, tokens.border_subtle),
                        StrokeKind::Inside,
                    );

                    // Compute compact clock text & exact measured width so `-01:23:45` NEVER wraps onto 2 lines!
                    let pos = state.active_position_sec();
                    let dur = state.active_duration_sec();
                    let clock_text = if state.mini_show_clock && dur > 0.1 {
                        format_timecode((dur - pos).max(0.0), true)
                    } else {
                        format_timecode(pos, false)
                    };
                    let clock_font = FontId::monospace(FONT_XS);
                    let clock_w = ui
                        .painter()
                        .layout_no_wrap(clock_text.clone(), clock_font.clone(), tokens.fg_muted)
                        .size()
                        .x
                        .ceil()
                        .max(32.0);
                    // Right-side controls exact reserved width:
                    // 7 controls (24+24+24+5+24+28+24 = 153) + 7×3px RTL gaps (21) + 6px gap after title + clock_w + 4px safety
                    let right_cluster_w = clock_w + 184.0;
                    let title_w = (inner.width() - 20.0 - 34.0 - 6.0 - right_cluster_w).max(36.0);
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
                    let title_font = FontId::proportional(FONT_SM);
                    let disp_title = crate::components::widgets::truncate_text_to_width(
                        ui,
                        title,
                        title_font.clone(),
                        title_rect.width(),
                    );
                    let clipped_title = ui.painter().with_clip_rect(title_rect);
                    paint_text_centered_y(
                        ui,
                        &clipped_title,
                        title_rect.left(),
                        if artist.is_empty() {
                            title_rect.center().y
                        } else {
                            title_rect.top() + 10.0
                        },
                        Align::Min,
                        &disp_title,
                        title_font,
                        tokens.fg_primary,
                    );
                    if !artist.is_empty() {
                        let artist_font = FontId::proportional(FONT_XS);
                        let disp_artist = crate::components::widgets::truncate_text_to_width(
                            ui,
                            artist,
                            artist_font.clone(),
                            title_rect.width(),
                        );
                        paint_text_centered_y(
                            ui,
                            &clipped_title,
                            title_rect.left(),
                            title_rect.bottom() - 8.0,
                            Align::Min,
                            &disp_artist,
                            artist_font,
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
                                Some(crate::theme::tokens::platform_chord(
                                    "Ctrl+M",
                                    "Cmd+Shift+M",
                                )),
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
                            let tip = if state.mini_show_playlist {
                                "收起播放列表"
                            } else {
                                "展开播放列表"
                            };
                            hover_tip = Some((pl_r.rect, tip.to_string(), None));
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
                            let tip = if state.ui.mini_lyrics_open {
                                "收起歌词"
                            } else {
                                "展开歌词"
                            };
                            hover_tip = Some((lrc_r.rect, tip.to_string(), None));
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

                        // Compact clickable mono clock (`MM:SS` or `-MM:SS`), single-line guaranteed!
                        let (clk_rect, clk) =
                            ui.allocate_exact_size(Vec2::new(clock_w, 24.0), Sense::click());
                        paint_text_centered_y(
                            ui,
                            ui.painter(),
                            clk_rect.center().x,
                            clk_rect.center().y,
                            Align::Center,
                            &clock_text,
                            clock_font,
                            if clk.hovered() {
                                tokens.fg_primary
                            } else {
                                tokens.fg_muted
                            },
                        );
                        if clk.hovered() {
                            ctx.set_cursor_icon(egui::CursorIcon::PointingHand);
                            hover_tip = Some((
                                clk_rect,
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

        // Bottom inset `2px -> 4px` smoothly hover-expanding scrubber inside Main Capsule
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
        let scrub_t = crate::components::motion::animate_presence_cubic(
            ctx,
            "candy_mini_scrubber_hover",
            scrub_hot,
            120.0,
            120.0,
        );
        let scrub_h = 2.0 + 2.0 * scrub_t;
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
        if (scrub_resp.clicked() || scrub_resp.dragged() || scrub_resp.is_pointer_button_down_on())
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
    } else {
        crate::components::motion::reset_enter(ctx, "candy_mini_loop_menu_enter");
    }

    // Suppress hover tooltips only while Loop menu is open
    if !state.ui.mini_loop_menu_open
        && let Some((anchor, label, shortcut)) = hover_tip
    {
        show_tooltip_pill(ctx, anchor, &label, shortcut, &tokens);
    }
}

fn render_mini_lyrics_dock(
    state: &mut PlayerState,
    ui: &mut Ui,
    ctx: &egui::Context,
    w: f32,
    tokens: &ThemeTokens,
) -> bool {
    let mut load_clicked = false;
    let mut double_clicked_restore = false;
    let show_bilingual = state.settings.av.show_bilingual_lyric_translation;
    let empty_lrc_lbl = state.i18n.tr("lyrics_empty_load").to_string();
    let has_lyrics = state.lyrics.as_ref().is_some_and(|d| !d.lines.is_empty());
    let dock_resp = Frame::new()
        .fill(tokens.l2_popover)
        .stroke(Stroke::new(1.0, tokens.border_glass))
        .corner_radius(CornerRadius::same(12))
        .inner_margin(Margin::symmetric(12, 6))
        .show(ui, |ui| {
            let box_size = Vec2::new((w - 24.0).max(80.0), 32.0);
            let (box_rect, box_resp) = ui.allocate_exact_size(
                box_size,
                Sense::click_and_drag(),
            );
            if has_lyrics {
                if box_resp.double_clicked() {
                    double_clicked_restore = true;
                } else if crate::components::widgets::should_start_window_drag(ctx, &box_resp, false)
                {
                    ctx.send_viewport_cmd(egui::ViewportCommand::StartDrag);
                }
            }
            if let Some(doc) = state.lyrics.as_ref().filter(|d| !d.lines.is_empty()) {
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
                let cur_font = FontId::proportional(FONT_SM);
                let disp_cur = crate::components::widgets::truncate_text_to_width(
                    ui,
                    cur_line,
                    cur_font.clone(),
                    box_rect.width(),
                );
                let painter = ui.painter().with_clip_rect(box_rect);
                if sub_line.is_empty() {
                    paint_text_centered_y(
                        ui,
                        &painter,
                        box_rect.center().x,
                        box_rect.center().y,
                        Align::Center,
                        &disp_cur,
                        cur_font,
                        tokens.fg_primary,
                    );
                } else {
                    let sub_font = FontId::proportional(FONT_XS);
                    let disp_sub = crate::components::widgets::truncate_text_to_width(
                        ui,
                        sub_line,
                        sub_font.clone(),
                        box_rect.width(),
                    );
                    paint_text_centered_y(
                        ui,
                        &painter,
                        box_rect.center().x,
                        box_rect.top() + 9.0,
                        Align::Center,
                        &disp_cur,
                        cur_font,
                        tokens.fg_primary,
                    );
                    paint_text_centered_y(
                        ui,
                        &painter,
                        box_rect.center().x,
                        box_rect.bottom() - 7.0,
                        Align::Center,
                        &disp_sub,
                        sub_font,
                        tokens.fg_muted,
                    );
                }
            } else {
                paint_text_centered_y(
                    ui,
                    ui.painter(),
                    box_rect.center().x,
                    box_rect.center().y,
                    Align::Center,
                    &empty_lrc_lbl,
                    FontId::proportional(FONT_XS),
                    if box_resp.hovered() {
                        tokens.fg_primary
                    } else {
                        tokens.fg_muted
                    },
                );
                if box_resp.hovered() {
                    ctx.set_cursor_icon(egui::CursorIcon::PointingHand);
                }
                if box_resp.clicked() {
                    load_clicked = true;
                } else if crate::components::widgets::should_start_window_drag(
                    ctx, &box_resp, false,
                ) {
                    ctx.send_viewport_cmd(egui::ViewportCommand::StartDrag);
                }
            }
        })
        .response
        .interact(Sense::click_and_drag());
    if dock_resp.double_clicked() {
        double_clicked_restore = true;
    } else if crate::components::widgets::should_start_window_drag(ctx, &dock_resp, false) {
        ctx.send_viewport_cmd(egui::ViewportCommand::StartDrag);
    }
    if load_clicked {
        state.load_external_lyrics_dialog();
    }
    double_clicked_restore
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
            ui.spacing_mut().item_spacing.y = 0.0;
            ui.set_min_size(Vec2::new(inner_w, 156.0));
            ui.set_max_size(Vec2::new(inner_w, 156.0));

            // `24px` header + `1px` subtle divider + `5px` space + `126px` list = exact `156px`
            let hdr_resp = ui.allocate_ui_with_layout(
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
                        ui.add(
                            egui::Label::new(
                                RichText::new(format!("{pl_title} · {count_lbl}"))
                                    .font(font_semibold(FONT_XS))
                                    .color(tokens.fg_secondary),
                            )
                            .truncate(),
                        );
                    });
                },
            );
            let div_y = hdr_resp.response.rect.bottom() + 2.0;
            ui.painter().line_segment(
                [
                    Pos2::new(hdr_resp.response.rect.left(), div_y),
                    Pos2::new(hdr_resp.response.rect.right(), div_y),
                ],
                Stroke::new(1.0, tokens.border_subtle),
            );
            ui.add_space(6.0);

            if audio_indices.is_empty() {
                ui.vertical_centered(|ui| {
                    ui.add_space(44.0);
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
                        .max_width(inner_w)
                        .max_height(126.0)
                        .auto_shrink([false, false])
                        .show_rows(ui, 28.0, audio_indices.len(), |ui, range| {
                            ui.spacing_mut().item_spacing.y = 2.0;
                            let row_w = (ui.available_width() - 6.0).max(80.0);
                            for row_i in range {
                                let orig_idx = audio_indices[row_i];
                                let entry = &state.playlist[orig_idx];
                                let title = &entry.title;
                                let selected = state.current_index == Some(orig_idx);
                                let dur_sec = if selected && state.active_duration_sec() > 0.5 {
                                    state.active_duration_sec()
                                } else {
                                    let key = crate::state::playlist_source_key(&entry.source);
                                    state
                                        .recent_history
                                        .iter()
                                        .find(|h| h.path == key)
                                        .map(|h| h.duration_sec)
                                        .unwrap_or(0.0)
                                };
                                let dur_str = (dur_sec > 0.5)
                                    .then(|| crate::theme::tokens::format_timecode(dur_sec, false));
                                let (r, resp) = ui.allocate_exact_size(
                                    Vec2::new(row_w, 28.0),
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
                                let right_reserve = if dur_str.is_some() { 48.0 } else { 8.0 };
                                let clip = Rect::from_min_max(
                                    Pos2::new(tx, r.top()),
                                    Pos2::new(r.right() - right_reserve, r.bottom()),
                                );
                                let row_font = FontId::proportional(FONT_SM);
                                let disp_title = crate::components::widgets::truncate_text_to_width(
                                    ui,
                                    title,
                                    row_font.clone(),
                                    clip.width().max(12.0),
                                );
                                let clipped = ui.painter().with_clip_rect(clip);
                                paint_text_centered_y(
                                    ui,
                                    &clipped,
                                    tx,
                                    r.center().y,
                                    Align::Min,
                                    &disp_title,
                                    row_font,
                                    if selected {
                                        tokens.accent_primary_hover
                                    } else {
                                        tokens.fg_primary
                                    },
                                );
                                if let Some(ds) = dur_str {
                                    paint_text_centered_y(
                                        ui,
                                        ui.painter(),
                                        r.right() - 8.0,
                                        r.center().y,
                                        Align::Max,
                                        &ds,
                                        FontId::monospace(FONT_XS),
                                        tokens.fg_muted,
                                    );
                                }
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
    let t = crate::components::motion::animate_enter(ctx, "candy_mini_loop_menu_enter", 1, 130.0);
    let drop_y = -crate::components::motion::travel_px(4.0) * (1.0 - t);
    let mut close = false;
    let vp = ctx.input(|i| i.viewport_rect());
    // Anchor DOWNWARD inside the `172px` Playlist Dock (which has `142px` of room below the header),
    // keeping both the Main Capsule and the Loop trigger button completely unobstructed!
    let resp = Area::new(Id::unique("candy_mini_loop_menu"))
        .fixed_pos(Pos2::new(
            trigger_rect.right(),
            trigger_rect.bottom() + 4.0 + drop_y,
        ))
        .pivot(Align2::RIGHT_TOP)
        .constrain_to(vp.shrink(4.0))
        .order(Order::Tooltip)
        .fade_in(false)
        .interactable(true)
        .show(ctx, |ui| {
            ui.multiply_opacity(t);
            let frame_resp = Frame::new()
                .fill(tokens.l3_modal)
                .stroke(Stroke::new(1.0, tokens.border_modal))
                .corner_radius(CornerRadius::same(10))
                .inner_margin(Margin::same(4))
                .shadow(tokens.shadow_dropdown())
                .show(ui, |ui| {
                    ui.set_min_width(168.0);
                    ui.set_max_width(168.0);
                    ui.spacing_mut().item_spacing.y = 1.0;
                    for (mode, icon, label) in &modes {
                        let active = state.loop_mode == *mode;
                        let (r, row_resp) =
                            ui.allocate_exact_size(Vec2::new(168.0, 24.0), Sense::click());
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
                        paint_text_centered_y(
                            ui,
                            ui.painter(),
                            r.left() + 28.0,
                            r.center().y,
                            Align::Min,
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
            paint_top_specular_line(
                ui.painter(),
                frame_resp.response.rect,
                10.0,
                t,
                ctx.pixels_per_point(),
            );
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
