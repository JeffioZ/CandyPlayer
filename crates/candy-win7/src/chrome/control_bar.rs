//! 1:1 Floating Bottom Control Capsule (`max-width: 800px`) matching `candy-ui/src/chrome/control_bar.rs`,
//! `timeline.rs`, and `volume.rs`:
//! - Hover-expanding timeline rail (`3px -> 5.5px`), glowing playhead thumb, chapter tick markers,
//!   A-B loop highlight, hover timecode preview pill, and clickable remaining-time toggle (`-MM:SS`)
//! - `34×34` circular Candy Blue primary play anchor + Lucide SVG clusters (Prev/Next, Volume up to 500%,
//!   Speed pill, Video/Audio/Subtitle-or-Lyrics/Tools popovers, Playlist drawer, Fullscreen)

use crate::components::icons::{IconKind, icon_button, primary_play_button};
use crate::components::widgets::show_tooltip_pill;
use crate::state::{ActivePopover, ContextMenuKind, PlayerState, StageMode};
use crate::theme::tokens::{FONT_XS, RADIUS_PILL, RADIUS_POPOVER, RADIUS_SM, ThemeTokens, format_timecode};
use egui::{
    Align, Align2, Area, Color32, CornerRadius, FontId, Frame, Id, Layout, Margin, Order, Pos2,
    Rect, RichText, Sense, Stroke, Ui, Vec2,
};

pub fn render_control_bar(state: &mut PlayerState, ctx: &egui::Context, rect: Rect, hud_t: f32) {
    let tokens = state.tokens();
    let win_w = rect.width();
    let is_empty = state.stage_mode == StageMode::Empty;
    let is_audio = state.is_audio_stage();
    let is_wide = win_w >= 860.0;
    let is_mini = win_w < 640.0;

    let capsule_w = (win_w - 36.0).clamp(320.0, 800.0);
    let capsule_h = 78.0;
    let slide_y = crate::components::motion::travel_px(6.0) * (1.0 - hud_t);
    let pos = Pos2::new(
        rect.center().x - capsule_w * 0.5,
        rect.bottom() - capsule_h - 14.0 + slide_y,
    );

    let mut hover_tip: Option<(Rect, String, Option<&'static str>)> = None;

    Area::new(Id::unique("candy_control_capsule"))
        .order(Order::Middle)
        .fade_in(false)
        .fixed_pos(pos)
        .interactable(hud_t > 0.35)
        .show(ctx, |ui| {
            ui.multiply_opacity(hud_t);
            ui.set_min_size(Vec2::new(capsule_w, capsule_h));
            ui.set_max_size(Vec2::new(capsule_w, capsule_h));

            // Subtle drop shadow behind floating Obsidian Glass capsule
            let shadow_rect = Rect::from_min_size(pos, Vec2::new(capsule_w, capsule_h))
                .expand(1.0)
                .translate(Vec2::new(0.0, 8.0));
            ui.painter().rect_filled(
                shadow_rect,
                CornerRadius::same(RADIUS_POPOVER + 2),
                Color32::from_black_alpha(115),
            );

            Frame::new()
                .fill(tokens.l1_chrome)
                .stroke(Stroke::new(1.0, tokens.border_glass))
                .corner_radius(CornerRadius::same(RADIUS_POPOVER))
                .inner_margin(Margin::symmetric(14, 9))
                .show(ui, |ui| {
                    // Row 1: Timeline rail + left/right monospace timecodes
                    render_timeline_row(state, ui, capsule_w - 28.0, win_w, &tokens, &mut hover_tip);

                    ui.add_space(4.0);

                    // Row 2: Left transport + Volume | Right speed / tune / tracks / playlist / fullscreen
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 4.0;

                        // Prev
                        let prev_r = icon_button(
                            ui,
                            &mut state.icons,
                            IconKind::Prev,
                            30.0,
                            14.5,
                            &tokens,
                            false,
                            is_empty,
                        );
                        if prev_r.hovered() {
                            hover_tip = Some((prev_r.rect, state.i18n.tr("tip_prev").to_string(), Some("PgUp")));
                        }
                        if prev_r.clicked() {
                            state.step_playlist(ctx, -1);
                        }

                        // Primary Play/Pause anchor (`34×34` Candy Blue circle)
                        let play_tip = if is_empty {
                            "续播上次内容 / 打开文件".to_string()
                        } else if state.is_playing() {
                            state.i18n.tr("tip_pause").to_string()
                        } else {
                            state.i18n.tr("tip_play").to_string()
                        };
                        let playing = state.is_playing();
                        let play_r = primary_play_button(ui, &mut state.icons, playing, &tokens);
                        if play_r.hovered() {
                            hover_tip = Some((play_r.rect, play_tip, Some("Space")));
                        }
                        if play_r.clicked() {
                            if state.current_index.is_none() {
                                state.resume_last_or_open(ctx);
                            } else {
                                state.toggle_play_pause();
                            }
                        }

                        // Next
                        let next_r = icon_button(
                            ui,
                            &mut state.icons,
                            IconKind::Next,
                            30.0,
                            14.5,
                            &tokens,
                            false,
                            is_empty,
                        );
                        if next_r.hovered() {
                            hover_tip = Some((next_r.rect, state.i18n.tr("tip_next").to_string(), Some("PgDn")));
                        }
                        if next_r.clicked() {
                            state.step_playlist(ctx, 1);
                        }

                        if is_wide {
                            let stop_r = icon_button(
                                ui,
                                &mut state.icons,
                                IconKind::Stop,
                                30.0,
                                13.5,
                                &tokens,
                                false,
                                is_empty,
                            );
                            if stop_r.hovered() {
                                hover_tip = Some((
                                    stop_r.rect,
                                    state.i18n.tr("ctx_stop_playback").to_string(),
                                    None,
                                ));
                            }
                            if stop_r.clicked() {
                                state.stop_playback();
                            }
                        }

                        ui.add_space(4.0);

                        // Volume mute toggle + inline slider (100% standard, up to 500% boost)
                        let vol_icon = if state.muted || state.volume == 0 {
                            IconKind::VolumeMute
                        } else {
                            IconKind::VolumeOn
                        };
                        let vol_r = icon_button(
                            ui,
                            &mut state.icons,
                            vol_icon,
                            30.0,
                            15.0,
                            &tokens,
                            state.muted,
                            false,
                        );
                        if vol_r.hovered() {
                            hover_tip = Some((vol_r.rect, format!("音量 {}% · 静音", state.volume), Some("M")));
                        }
                        if vol_r.clicked() {
                            state.toggle_mute();
                        }

                        if !is_mini {
                            let slider_w = if is_wide { 74.0 } else { 56.0 };
                            if let Some(new_vol) = draw_volume_rail(ui, state.volume, state.muted, slider_w, &tokens) {
                                state.set_volume(new_vol);
                            }
                            if is_wide {
                                let vol_color = if state.volume > 100 {
                                    tokens.accent_hdr
                                } else {
                                    tokens.fg_muted
                                };
                                ui.label(
                                    RichText::new(format!("{}%", state.volume))
                                        .font(FontId::monospace(FONT_XS))
                                        .color(vol_color),
                                );
                            }
                        }

                        // Right-aligned feature cluster (exact GPUI order right-to-left)
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            ui.spacing_mut().item_spacing.x = 4.0;

                            // Fullscreen
                            let fs_r = icon_button(
                                ui,
                                &mut state.icons,
                                IconKind::Fullscreen,
                                30.0,
                                15.0,
                                &tokens,
                                state.is_fullscreen,
                                false,
                            );
                            if fs_r.hovered() {
                                let lbl = if state.is_fullscreen {
                                    state.i18n.tr("exit_fullscreen")
                                } else {
                                    state.i18n.tr("fullscreen")
                                };
                                hover_tip = Some((fs_r.rect, lbl.to_string(), Some("Enter")));
                            }
                            if fs_r.clicked() {
                                state.toggle_fullscreen(ctx);
                            }

                            // Playlist Drawer toggle
                            let pl_r = icon_button(
                                ui,
                                &mut state.icons,
                                IconKind::Playlist,
                                30.0,
                                15.0,
                                &tokens,
                                state.show_playlist,
                                false,
                            );
                            if pl_r.hovered() {
                                hover_tip = Some((pl_r.rect, state.i18n.tr("playlist").to_string(), Some("L")));
                            }
                            if pl_r.clicked() {
                                state.show_playlist = !state.show_playlist;
                            }

                            // Tools More Dots
                            let tools_r = icon_button(
                                ui,
                                &mut state.icons,
                                IconKind::MoreDots,
                                30.0,
                                15.0,
                                &tokens,
                                state.active_popover == Some(ActivePopover::Tools),
                                false,
                            );
                            if tools_r.hovered() {
                                hover_tip = Some((tools_r.rect, state.i18n.tr("tools_more").to_string(), None));
                            }
                            if tools_r.clicked() {
                                state.toggle_popover(ActivePopover::Tools);
                            }

                            // Subtitle or Lyrics button
                            if !is_mini {
                                let sub_icon = if is_audio {
                                    IconKind::LyricsNote
                                } else {
                                    IconKind::Captions
                                };
                                let sub_active = if is_audio {
                                    state.active_popover == Some(ActivePopover::Lyrics)
                                        || state.show_lyrics_panel
                                } else {
                                    state.active_popover == Some(ActivePopover::Subtitle)
                                };
                                let sub_tip = if is_audio {
                                    state.i18n.tr("lyrics_panel")
                                } else {
                                    state.i18n.tr("sub_tracks")
                                };
                                let sub_r = icon_button(
                                    ui,
                                    &mut state.icons,
                                    sub_icon,
                                    30.0,
                                    15.0,
                                    &tokens,
                                    sub_active,
                                    false,
                                );
                                if sub_r.hovered() {
                                    hover_tip = Some((sub_r.rect, sub_tip.to_string(), Some("Alt+H")));
                                }
                                if sub_r.clicked() {
                                    if is_audio {
                                        state.toggle_popover(ActivePopover::Lyrics);
                                    } else {
                                        state.toggle_popover(ActivePopover::Subtitle);
                                    }
                                }

                                // Audio tracks & boost popover
                                let aud_r = icon_button(
                                    ui,
                                    &mut state.icons,
                                    IconKind::Waveform,
                                    30.0,
                                    15.0,
                                    &tokens,
                                    state.active_popover == Some(ActivePopover::Audio),
                                    false,
                                );
                                if aud_r.hovered() {
                                    hover_tip = Some((
                                        aud_r.rect,
                                        state.i18n.tr("audio_tracks").to_string(),
                                        Some("Alt+A"),
                                    ));
                                }
                                if aud_r.clicked() {
                                    state.toggle_popover(ActivePopover::Audio);
                                }

                                // Video tune popover (hidden in audio stage)
                                if !is_audio {
                                    let vid_r = icon_button(
                                        ui,
                                        &mut state.icons,
                                        IconKind::Sliders,
                                        30.0,
                                        15.0,
                                        &tokens,
                                        state.active_popover == Some(ActivePopover::Video),
                                        false,
                                    );
                                    if vid_r.hovered() {
                                        hover_tip = Some((
                                            vid_r.rect,
                                            state.i18n.tr("video_tune").to_string(),
                                            Some("Q"),
                                        ));
                                    }
                                    if vid_r.clicked() {
                                        state.toggle_popover(ActivePopover::Video);
                                    }
                                }
                            }

                            // Speed pill (`1.0x`)
                            let speed_active = state.active_popover == Some(ActivePopover::Speed)
                                || (state.speed - 1.0).abs() > 0.02;
                            let speed_label = if (state.speed - state.speed.round()).abs() < 0.01 {
                                format!("{:.1}x", state.speed)
                            } else {
                                format!("{:.2}x", state.speed)
                            };
                            let speed_resp = Frame::new()
                                .fill(if speed_active {
                                    tokens.selected_row_bg
                                } else {
                                    Color32::TRANSPARENT
                                })
                                .stroke(if speed_active {
                                    Stroke::new(1.0, tokens.selected_row_border)
                                } else {
                                    Stroke::NONE
                                })
                                .corner_radius(CornerRadius::same(RADIUS_SM))
                                .inner_margin(Margin::symmetric(8, 5))
                                .show(ui, |ui| {
                                    ui.label(
                                        RichText::new(speed_label)
                                            .font(FontId::monospace(FONT_XS))
                                            .color(if speed_active {
                                                tokens.accent_primary_hover
                                            } else {
                                                tokens.fg_secondary
                                            }),
                                    );
                                })
                                .response
                                .interact(Sense::click());
                            if speed_resp.hovered() {
                                ctx.set_cursor_icon(egui::CursorIcon::PointingHand);
                                hover_tip = Some((
                                    speed_resp.rect,
                                    state.i18n.tr("tip_speed").to_string(),
                                    Some("C / X"),
                                ));
                            }
                            if speed_resp.clicked() {
                                state.toggle_popover(ActivePopover::Speed);
                            }
                        });
                    });
                });
        });

    if let Some((anchor, label, shortcut)) = hover_tip {
        show_tooltip_pill(ctx, anchor, &label, shortcut, &tokens);
    }
}

fn render_timeline_row(
    state: &mut PlayerState,
    ui: &mut Ui,
    row_w: f32,
    win_w: f32,
    tokens: &ThemeTokens,
    hover_tip: &mut Option<(Rect, String, Option<&'static str>)>,
) {
    let is_empty = state.stage_mode == StageMode::Empty;
    let pos = state.active_position_sec();
    let dur = state.active_duration_sec();
    let show_right_time = win_w >= 420.0;

    let left_label = format_timecode(pos, false);
    let right_label = if state.show_remaining_time && dur > 0.1 {
        format_timecode((dur - pos).max(0.0), true)
    } else {
        format_timecode(dur, false)
    };

    let mut seek_target: Option<f64> = None;
    let mut ctx_menu_target: Option<(Pos2, f64)> = None;

    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 10.0;
        ui.add_sized(
            Vec2::new(50.0, 18.0),
            egui::Label::new(
                RichText::new(left_label)
                    .font(FontId::monospace(FONT_XS))
                    .color(tokens.fg_secondary),
            ),
        );

        let rail_w = (row_w - if show_right_time { 122.0 } else { 62.0 }).max(80.0);
        let (rail_rect, resp) = ui.allocate_exact_size(
            Vec2::new(rail_w, 18.0),
            if is_empty {
                Sense::hover()
            } else {
                Sense::click_and_drag()
            },
        );
        let expanded = !is_empty && (resp.hovered() || resp.dragged());
        let hover_t = ui.ctx().animate_bool_with_time_and_easing(
            Id::unique("candy_timeline_rail_hover"),
            expanded,
            crate::components::motion::motion_secs(130.0),
            crate::components::motion::ease_out_cubic,
        );
        let track_h = 3.0 + 2.5 * hover_t;
        let track_rect = Rect::from_center_size(rail_rect.center(), Vec2::new(rail_rect.width(), track_h));
        let ratio = if dur > 0.1 {
            (pos / dur).clamp(0.0, 1.0) as f32
        } else {
            0.0
        };

        let painter = ui.painter();
        painter.rect_filled(track_rect, CornerRadius::same(RADIUS_PILL), tokens.slider_track);

        // A-B loop highlight range
        if dur > 0.1
            && let Some(a) = state.ab_loop_a
        {
            let ar = (a / dur).clamp(0.0, 1.0) as f32;
            let br = state
                .ab_loop_b
                .map(|b| (b / dur).clamp(0.0, 1.0) as f32)
                .unwrap_or((ar + 0.015).min(1.0));
            let ab_rect = Rect::from_min_max(
                Pos2::new(track_rect.left() + track_rect.width() * ar, track_rect.top()),
                Pos2::new(track_rect.left() + track_rect.width() * br, track_rect.bottom()),
            );
            painter.rect_filled(ab_rect, CornerRadius::same(RADIUS_PILL), tokens.accent_hdr);
        }

        // Filled progress
        let fill_w = track_rect.width() * ratio;
        if fill_w > 0.5 {
            painter.rect_filled(
                Rect::from_min_size(track_rect.min, Vec2::new(fill_w, track_h)),
                CornerRadius::same(RADIUS_PILL),
                tokens.accent_primary,
            );
        }

        // Chapter tick markers
        if dur > 1.0 && !state.telemetry.chapters.is_empty() {
            for ch in &state.telemetry.chapters {
                let cr = (ch.start_sec / dur).clamp(0.0, 1.0) as f32;
                if cr > 0.01 && cr < 0.99 {
                    let cx = track_rect.left() + track_rect.width() * cr;
                    painter.rect_filled(
                        Rect::from_center_size(Pos2::new(cx, track_rect.center().y), Vec2::new(1.5, track_h + 2.0)),
                        0.0,
                        Color32::from_white_alpha(150),
                    );
                }
            }
        }

        // Smoothly scaling glowing playhead thumb on hover/drag
        if hover_t > 0.01 {
            let tx = track_rect.left() + fill_w;
            let center = Pos2::new(tx, track_rect.center().y);
            painter.circle_filled(
                center,
                8.5 * hover_t,
                tokens.accent_primary.gamma_multiply(0.32 * hover_t),
            );
            painter.circle_filled(
                center,
                5.5 * hover_t,
                tokens.playhead_thumb.gamma_multiply(hover_t),
            );
        }
        if expanded {
            ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
        }

        // Floating scrub timecode preview pill
        if expanded
            && dur > 0.1
            && let Some(pointer) = resp.hover_pos().or_else(|| resp.interact_pointer_pos())
        {
            let hr = ((pointer.x - track_rect.left()) / track_rect.width()).clamp(0.0, 1.0);
            let preview_sec = f64::from(hr) * dur;
            let preview = format_timecode(preview_sec, false);
            let pill_center = Pos2::new(
                pointer.x.clamp(track_rect.left() + 26.0, track_rect.right() - 26.0),
                track_rect.top() - 18.0 + crate::components::motion::travel_px(3.0) * (1.0 - hover_t),
            );
            let pill_rect = Rect::from_center_size(pill_center, Vec2::new(54.0, 20.0));
            painter.rect_filled(
                pill_rect,
                CornerRadius::same(6),
                tokens.l_osd_badge.gamma_multiply(hover_t),
            );
            painter.rect_stroke(
                pill_rect,
                CornerRadius::same(6),
                Stroke::new(1.0, tokens.border_osd.gamma_multiply(hover_t)),
                egui::StrokeKind::Inside,
            );
            painter.text(
                pill_center,
                Align2::CENTER_CENTER,
                preview,
                FontId::monospace(FONT_XS),
                tokens.fg_primary.gamma_multiply(hover_t),
            );
        }

        if !is_empty && dur > 0.1 {
            if resp.secondary_clicked()
                && let Some(pointer) = resp.interact_pointer_pos()
            {
                let r = ((pointer.x - track_rect.left()) / track_rect.width()).clamp(0.0, 1.0);
                ctx_menu_target = Some((pointer, f64::from(r) * dur));
            } else if (resp.clicked() || resp.dragged())
                && let Some(pointer) = resp.interact_pointer_pos()
            {
                let r = ((pointer.x - track_rect.left()) / track_rect.width()).clamp(0.0, 1.0);
                seek_target = Some(f64::from(r) * dur);
            }
        }

        if show_right_time {
            let right_resp = ui.add_sized(
                Vec2::new(52.0, 18.0),
                egui::Label::new(
                    RichText::new(right_label)
                        .font(FontId::monospace(FONT_XS))
                        .color(tokens.fg_muted),
                )
                .sense(Sense::click()),
            );
            if right_resp.hovered() {
                ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                *hover_tip = Some((right_resp.rect, "点击切换总时长 / 剩余时长".to_string(), None));
            }
            if right_resp.clicked() {
                state.show_remaining_time = !state.show_remaining_time;
            }
        }
    });

    if let Some((pos, sec)) = ctx_menu_target {
        state.ui.context_menu = Some(ContextMenuKind::Timeline { pos, sec });
    }
    if let Some(sec) = seek_target {
        state.seek_to(sec);
    }
}

fn draw_volume_rail(
    ui: &mut Ui,
    volume: u16,
    muted: bool,
    width: f32,
    tokens: &ThemeTokens,
) -> Option<u16> {
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(width, 20.0), Sense::click_and_drag());
    let hovered = resp.hovered() || resp.dragged();
    let hover_t = ui.ctx().animate_bool_with_time_and_easing(
        Id::unique("candy_volume_rail_hover"),
        hovered,
        crate::components::motion::motion_secs(120.0),
        crate::components::motion::ease_out_cubic,
    );
    let track_h = 3.0 + 1.5 * hover_t;
    let track = Rect::from_center_size(rect.center(), Vec2::new(rect.width(), track_h));
    let ratio = if muted {
        0.0
    } else {
        (f32::from(volume.min(100)) / 100.0).clamp(0.0, 1.0)
    };
    let fill_color = if volume > 100 && !muted {
        tokens.accent_hdr
    } else {
        tokens.accent_primary
    };

    let painter = ui.painter();
    painter.rect_filled(track, CornerRadius::same(RADIUS_PILL), tokens.slider_track);
    let fill_w = track.width() * ratio;
    if fill_w > 0.5 {
        painter.rect_filled(
            Rect::from_min_size(track.min, Vec2::new(fill_w, track_h)),
            CornerRadius::same(RADIUS_PILL),
            fill_color,
        );
    }
    if hover_t > 0.01 {
        painter.circle_filled(
            Pos2::new(track.left() + fill_w, track.center().y),
            4.5 * hover_t,
            tokens.playhead_thumb.gamma_multiply(hover_t),
        );
    }
    if hovered {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    if (resp.clicked() || resp.dragged())
        && let Some(p) = resp.interact_pointer_pos()
    {
        let r = ((p.x - track.left()) / track.width()).clamp(0.0, 1.0);
        let new_vol = (r * 100.0).round() as u16;
        if new_vol != volume || muted {
            return Some(new_vol);
        }
    }
    None
}
