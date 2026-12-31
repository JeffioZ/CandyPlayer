//! 1:1 Pure-Audio Stage (`album_stage` + `lrc_scroller`) and Compact Mini Music Mode (`364px` `mini_bar`):
//! - 640×360 linear-light 4-Cloud Gaussian backdrop with 720ms Sine Ease-In-Out crossfade
//! - Responsive compact horizontal Hero mode on short/wide windows with unclipped cover shadow
//! - Bilingual synced LRC/ELRC/TTML lyrics scroller with click-to-seek + actionable empty-lyrics loader
//! - 364px Mini Music Bar with Lucide SVG icons, toggleable monospace clock, and expandable O(1) tracklist

use crate::backdrop::{BACKDROP_CROSSFADE_SECS, ease_in_out_sine};
use crate::components::icons::{IconKind, icon_button, primary_play_button, window_caption_button};
use crate::state::PlayerState;
use crate::theme::tokens::{
    FONT_BASE, FONT_LG, FONT_MD, FONT_SM, FONT_XS, RADIUS_MD, RADIUS_PILL, RADIUS_SM, format_timecode,
};
use egui::{
    Align, Color32, CornerRadius, FontId, Frame, Layout, Margin, Pos2, Rect, RichText,
    ScrollArea, Sense, Stroke, Ui, Vec2, ViewportCommand,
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

    let right_pad = if state.show_playlist { 372.0 } else { 36.0 };
    let safe = Rect::from_min_max(
        Pos2::new(rect.left() + 36.0, rect.top() + 56.0),
        Pos2::new(rect.right() - right_pad, rect.bottom() - 104.0),
    );
    if safe.width() < 220.0 || safe.height() < 150.0 {
        return;
    }

    let split_lyrics = state.show_lyrics_panel && safe.width() >= 620.0;
    let compact_horizontal = !split_lyrics && safe.height() < 370.0 && safe.width() >= 460.0;

    ui.scope_builder(egui::UiBuilder::new().max_rect(safe), |ui| {
        if split_lyrics {
            ui.columns(2, |cols| {
                let left_h = safe.height();
                let cover_edge = (left_h * 0.54).clamp(150.0, 272.0);
                cols[0].vertical_centered(|ui| {
                    ui.add_space(((left_h - cover_edge - 94.0) * 0.46).max(8.0));
                    draw_cover_art(state, ui, cover_edge, &tokens);
                    ui.add_space(18.0);
                    draw_track_meta(state, ui, true, &tokens);
                });

                let lyric_rect = cols[1].available_rect_before_wrap();
                draw_lyrics_panel(state, &mut cols[1], lyric_rect, &tokens);
            });
        } else if compact_horizontal {
            // Compact horizontal Hero mode on short windows (1:1 with GPUI PR #6/#7!)
            let cover_edge = (safe.height() - 32.0).clamp(112.0, 196.0);
            let row_h = cover_edge;
            ui.add_space(((safe.height() - row_h) * 0.5).max(4.0));
            ui.horizontal_centered(|ui| {
                let content_w = (cover_edge + 24.0 + 300.0).min(safe.width());
                ui.add_space(((safe.width() - content_w) * 0.5).max(0.0));
                draw_cover_art(state, ui, cover_edge, &tokens);
                ui.add_space(24.0);
                ui.vertical(|ui| {
                    ui.add_space((cover_edge * 0.24).max(8.0));
                    draw_track_meta(state, ui, false, &tokens);
                });
            });
        } else {
            let cover_edge = (safe.height() * 0.50).clamp(140.0, 280.0);
            ui.vertical_centered(|ui| {
                ui.add_space(((safe.height() - cover_edge - 104.0) * 0.44).max(10.0));
                draw_cover_art(state, ui, cover_edge, &tokens);
                ui.add_space(18.0);
                draw_track_meta(state, ui, true, &tokens);
            });
        }
    });
}

fn draw_cover_art(
    state: &PlayerState,
    ui: &mut Ui,
    edge: f32,
    tokens: &crate::theme::tokens::ThemeTokens,
) {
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
        ui.painter().image(
            tex.id(),
            rect,
            Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
            Color32::WHITE,
        );
    } else {
        ui.painter()
            .rect_filled(rect, CornerRadius::same(14), tokens.l2_popover);
    }
    ui.painter().rect_stroke(
        rect,
        CornerRadius::same(14),
        Stroke::new(1.0, Color32::from_white_alpha(36)),
        egui::StrokeKind::Inside,
    );
}

fn draw_track_meta(
    state: &PlayerState,
    ui: &mut Ui,
    centered: bool,
    tokens: &crate::theme::tokens::ThemeTokens,
) {
    let title = if state.track_title.is_empty() {
        &state.filename
    } else {
        &state.track_title
    };
    ui.label(
        RichText::new(title)
            .size(FONT_LG + 3.0)
            .strong()
            .color(tokens.fg_primary),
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
        ui.label(RichText::new(sub).size(FONT_BASE).color(tokens.fg_secondary));
    }
    if !state.track_spec_badge.is_empty() {
        ui.add_space(8.0);
        let badge = |ui: &mut Ui| {
            Frame::new()
                .fill(tokens.selected_row_bg)
                .stroke(Stroke::new(1.0, tokens.selected_row_border))
                .corner_radius(CornerRadius::same(RADIUS_PILL))
                .inner_margin(Margin::symmetric(10, 3))
                .show(ui, |ui| {
                    ui.label(
                        RichText::new(&state.track_spec_badge)
                            .font(FontId::monospace(FONT_XS))
                            .color(tokens.accent_primary_hover),
                    );
                });
        };
        if centered {
            ui.vertical_centered(badge);
        } else {
            badge(ui);
        }
    }
}

fn draw_lyrics_panel(
    state: &mut PlayerState,
    ui: &mut Ui,
    rect: Rect,
    tokens: &crate::theme::tokens::ThemeTokens,
) {
    let Some(doc) = state.lyrics.clone() else {
        state.ui.last_lyric_active_idx = None;
        // Actionable empty lyrics state (1:1 with GPUI PR #11!)
        ui.scope_builder(egui::UiBuilder::new().max_rect(rect), |ui| {
            ui.centered_and_justified(|ui| {
                ui.vertical_centered(|ui| {
                    ui.label(
                        RichText::new("暂无同步歌词")
                            .size(FONT_MD)
                            .color(tokens.fg_secondary),
                    );
                    ui.add_space(6.0);
                    ui.label(
                        RichText::new("支持 LRC / ELRC / TTML / YRC / QRC / SRT / ASS")
                            .size(FONT_XS)
                            .color(tokens.fg_muted),
                    );
                    ui.add_space(12.0);
                    let btn = ui.add(
                        egui::Button::new(
                            RichText::new("加载本地歌词文件…")
                                .size(FONT_SM)
                                .color(tokens.fg_primary),
                        )
                        .fill(tokens.control_fill)
                        .stroke(Stroke::new(1.0, tokens.border_control))
                        .corner_radius(CornerRadius::same(RADIUS_SM))
                        .min_size(Vec2::new(148.0, 30.0)),
                    );
                    if btn.clicked() {
                        state.load_external_lyrics_dialog();
                    }
                });
            });
        });
        return;
    };

    let pos_ms = ((state.active_position_sec() + state.ui.lyrics_offset_sec) * 1000.0).max(0.0) as u64;
    let active_idx = if doc.is_timed {
        doc.lines
            .iter()
            .rposition(|l| l.start_ms <= pos_ms)
            .unwrap_or(0)
    } else {
        0
    };
    let should_auto_scroll = doc.is_timed && state.ui.last_lyric_active_idx != Some(active_idx);
    state.ui.last_lyric_active_idx = Some(active_idx);

    let active_font_px = f32::from(state.settings.av.lyric_font_size_px).clamp(14.0, 34.0);
    let inactive_font_px = (active_font_px * 0.78).clamp(12.0, 26.0);
    let show_bilingual = state.settings.av.show_bilingual_lyric_translation;

    let mut seek_target: Option<f64> = None;
    ui.scope_builder(egui::UiBuilder::new().max_rect(rect), |ui| {
        ScrollArea::vertical()
            .id_salt("candy_lrc_scroller")
            .auto_shrink([false, false])
            .show(ui, |ui| {
                ui.add_space(28.0);
                for (idx, line) in doc.lines.iter().enumerate() {
                    let is_active = doc.is_timed && idx == active_idx;
                    let text_color = if is_active {
                        Color32::WHITE
                    } else {
                        Color32::from_rgba_unmultiplied(0xEE, 0xF1, 0xF6, 0x72)
                    };
                    let bg = if is_active {
                        tokens.selected_row_bg
                    } else {
                        Color32::TRANSPARENT
                    };
                    let resp = Frame::new()
                        .fill(bg)
                        .corner_radius(CornerRadius::same(RADIUS_MD))
                        .inner_margin(Margin::symmetric(14, 8))
                        .show(ui, |ui| {
                            ui.set_min_width((rect.width() - 32.0).max(120.0));
                            ui.vertical(|ui| {
                                ui.label(
                                    RichText::new(&line.text)
                                        .size(if is_active { active_font_px } else { inactive_font_px })
                                        .strong()
                                        .color(text_color),
                                );
                                if show_bilingual
                                    && let Some(trans) = &line.translation
                                {
                                    ui.add_space(2.0);
                                    ui.label(
                                        RichText::new(trans)
                                            .size(if is_active {
                                                (active_font_px * 0.68).clamp(11.5, 20.0)
                                            } else {
                                                (inactive_font_px * 0.76).clamp(10.5, 17.0)
                                            })
                                            .color(if is_active {
                                                tokens.accent_primary_hover
                                            } else {
                                                tokens.fg_muted
                                            }),
                                    );
                                }
                            });
                        })
                        .response
                        .interact(Sense::click());
                    if resp.hovered() && doc.is_timed {
                        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                    }
                    if is_active && should_auto_scroll {
                        resp.scroll_to_me(Some(Align::Center));
                    }
                    if resp.clicked() && doc.is_timed {
                        seek_target = Some((line.start_ms as f64 / 1000.0 - state.ui.lyrics_offset_sec).max(0.0));
                    }
                    ui.add_space(4.0);
                }
                ui.add_space(36.0);
            });
    });

    if let Some(sec) = seek_target {
        state.seek_to(sec);
    }
}

/// 1:1 Compact `364px` Mini Music Mode (`candy-ui/src/audio_view/mini_bar.rs`).
pub fn render_mini_bar(state: &mut PlayerState, ui: &mut Ui, ctx: &egui::Context, rect: Rect) {
    paint_audio_backdrop(state, ui.painter(), rect);
    let tokens = state.tokens();
    ui.painter().rect_filled(
        rect,
        0.0,
        Color32::from_rgba_unmultiplied(0x0E, 0x11, 0x18, 0xC8),
    );
    ui.painter().rect_stroke(
        rect,
        0.0,
        Stroke::new(1.0, tokens.border_glass),
        egui::StrokeKind::Inside,
    );

    let inner = rect.shrink2(Vec2::new(10.0, 6.0));
    ui.scope_builder(egui::UiBuilder::new().max_rect(inner), |ui| {
        ui.horizontal(|ui| {
            // Draggable square cover thumbnail (`52×52`)
            let (thumb_rect, thumb_resp) =
                ui.allocate_exact_size(Vec2::splat(52.0), Sense::click_and_drag());
            if thumb_resp.drag_started_by(egui::PointerButton::Primary) {
                ctx.send_viewport_cmd(ViewportCommand::StartDrag);
            }
            if let Some(tex) = &state.cover_tex {
                ui.painter().image(
                    tex.id(),
                    thumb_rect,
                    Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
                    Color32::WHITE,
                );
            } else {
                let logo = state.icons.brand_logo(ctx);
                ui.painter().image(
                    logo.id(),
                    thumb_rect,
                    Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
                    Color32::WHITE,
                );
            }
            ui.painter().rect_stroke(
                thumb_rect,
                CornerRadius::same(8),
                Stroke::new(1.0, tokens.border_subtle),
                egui::StrokeKind::Inside,
            );

            ui.add_space(6.0);

            let right_col_w = (inner.width() - 52.0 - 6.0).max(120.0);
            ui.vertical(|ui| {
                // Row 1: Draggable title (strictly bounded) + Mini window controls
                ui.horizontal(|ui| {
                    let title = if state.track_title.is_empty() {
                        "CandyPlayer"
                    } else {
                        &state.track_title
                    };
                    let max_title_w = (right_col_w - 94.0).max(48.0);
                    ui.allocate_ui_with_layout(
                        Vec2::new(max_title_w, 26.0),
                        Layout::left_to_right(Align::Center),
                        |ui| {
                            ui.set_max_width(max_title_w);
                            let lbl = ui.add(
                                egui::Label::new(
                                    RichText::new(title)
                                        .size(FONT_SM)
                                        .strong()
                                        .color(tokens.fg_primary),
                                )
                                .truncate()
                                .sense(Sense::drag()),
                            );
                            if lbl.drag_started_by(egui::PointerButton::Primary) {
                                ctx.send_viewport_cmd(ViewportCommand::StartDrag);
                            }
                        },
                    );

                    let mut mini_tip: Option<(Rect, &'static str, Option<&'static str>)> = None;
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        ui.spacing_mut().item_spacing.x = 2.0;
                        let close_r = window_caption_button(
                            ui,
                            &mut state.icons,
                            IconKind::Close,
                            true,
                            &tokens,
                        );
                        if close_r.hovered() {
                            mini_tip = Some((close_r.rect, "关闭", Some("Alt+F4")));
                        }
                        if close_r.clicked() {
                            ctx.send_viewport_cmd(ViewportCommand::Close);
                        }
                        let exp_r = icon_button(
                            ui,
                            &mut state.icons,
                            IconKind::ExpandWindow,
                            26.0,
                            13.0,
                            &tokens,
                            false,
                            false,
                        );
                        if exp_r.hovered() {
                            mini_tip = Some((exp_r.rect, "还原主窗口", Some("Ctrl+M")));
                        }
                        if exp_r.clicked() {
                            state.toggle_mini_mode(ctx);
                        }
                        let pl_r = icon_button(
                            ui,
                            &mut state.icons,
                            IconKind::Playlist,
                            26.0,
                            13.0,
                            &tokens,
                            state.mini_show_playlist,
                            false,
                        );
                        if pl_r.hovered() {
                            mini_tip = Some((pl_r.rect, "展开 / 收起播放列表", None));
                        }
                        if pl_r.clicked() {
                            state.mini_show_playlist = !state.mini_show_playlist;
                            let h = if state.mini_show_playlist { 318.0 } else { 96.0 };
                            ctx.send_viewport_cmd(ViewportCommand::InnerSize(Vec2::new(364.0, h)));
                        }
                    });
                    if let Some((anchor, lbl, sc)) = mini_tip {
                        crate::components::widgets::show_tooltip_pill(ctx, anchor, lbl, sc, &tokens);
                    }
                });

                ui.add_space(2.0);

                // Row 2: Transport icons + toggleable zero-jitter monospace clock
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 4.0;
                    if icon_button(
                        ui,
                        &mut state.icons,
                        IconKind::Prev,
                        26.0,
                        13.0,
                        &tokens,
                        false,
                        state.playlist.is_empty(),
                    )
                    .clicked()
                    {
                        state.step_playlist(ctx, -1);
                    }
                    let playing = state.is_playing();
                    if primary_play_button(ui, &mut state.icons, playing, &tokens).clicked() {
                        if state.current_index.is_none() {
                            state.resume_last_or_open(ctx);
                        } else {
                            state.toggle_play_pause();
                        }
                    }
                    if icon_button(
                        ui,
                        &mut state.icons,
                        IconKind::Next,
                        26.0,
                        13.0,
                        &tokens,
                        false,
                        state.playlist.is_empty(),
                    )
                    .clicked()
                    {
                        state.step_playlist(ctx, 1);
                    }

                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        let pos = state.active_position_sec();
                        let dur = state.active_duration_sec();
                        let clock_text = if state.mini_show_clock && dur > 0.1 {
                            format!(
                                "{} / {}",
                                format_timecode(pos, false),
                                format_timecode((dur - pos).max(0.0), true)
                            )
                        } else {
                            format!(
                                "{} / {}",
                                format_timecode(pos, false),
                                format_timecode(dur, false)
                            )
                        };
                        let clk = ui.add(
                            egui::Label::new(
                                RichText::new(clock_text)
                                    .font(FontId::monospace(FONT_XS))
                                    .color(tokens.fg_secondary),
                            )
                            .sense(Sense::click()),
                        );
                        if clk.hovered() {
                            crate::components::widgets::show_tooltip_pill(
                                ctx,
                                clk.rect,
                                "点击切换剩余时间显示",
                                None,
                                &tokens,
                            );
                        }
                        if clk.clicked() {
                            state.mini_show_clock = !state.mini_show_clock;
                        }
                    });
                });
            });
        });

        // Mini progress bar
        ui.add_space(5.0);
        let pos = state.active_position_sec();
        let dur = state.active_duration_sec();
        let (bar_rect, bar_resp) =
            ui.allocate_exact_size(Vec2::new(inner.width(), 10.0), Sense::click_and_drag());
        let track = Rect::from_center_size(bar_rect.center(), Vec2::new(bar_rect.width(), 3.5));
        let ratio = if dur > 0.1 {
            (pos / dur).clamp(0.0, 1.0) as f32
        } else {
            0.0
        };
        ui.painter()
            .rect_filled(track, CornerRadius::same(RADIUS_PILL), tokens.slider_track);
        if track.width() * ratio > 0.5 {
            ui.painter().rect_filled(
                Rect::from_min_size(track.min, Vec2::new(track.width() * ratio, 3.5)),
                CornerRadius::same(RADIUS_PILL),
                tokens.accent_primary,
            );
        }
        if (bar_resp.clicked() || bar_resp.dragged())
            && dur > 0.1
            && let Some(p) = bar_resp.interact_pointer_pos()
        {
            let r = ((p.x - track.left()) / track.width()).clamp(0.0, 1.0);
            state.seek_to(f64::from(r) * dur);
        }

        // Expandable O(1) virtualized mini tracklist (`show_rows`)
        if state.mini_show_playlist && rect.height() > 150.0 {
            ui.add_space(6.0);
            let total_rows = state.playlist.len();
            let mut clicked = None;
            ScrollArea::vertical()
                .id_salt("candy_mini_virtual_playlist")
                .auto_shrink([false, false])
                .show_rows(ui, 30.0, total_rows, |ui, range| {
                    for idx in range {
                        let item = &state.playlist[idx];
                        let selected = state.current_index == Some(idx);
                        let resp = Frame::new()
                            .fill(if selected {
                                tokens.selected_row_bg
                            } else {
                                Color32::TRANSPARENT
                            })
                            .corner_radius(CornerRadius::same(6))
                            .inner_margin(Margin::symmetric(8, 5))
                            .show(ui, |ui| {
                                ui.set_min_width(inner.width() - 24.0);
                                ui.horizontal(|ui| {
                                    ui.label(
                                        RichText::new(format!("{:02}", idx + 1))
                                            .font(FontId::monospace(FONT_XS))
                                            .color(if selected {
                                                tokens.accent_primary_hover
                                            } else {
                                                tokens.fg_muted
                                            }),
                                    );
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
                                });
                            })
                            .response
                            .interact(Sense::click());
                        if resp.clicked() {
                            clicked = Some(idx);
                        }
                    }
                });
            if let Some(i) = clicked {
                state.play_index(ctx, i);
            }
        }
    });
}
