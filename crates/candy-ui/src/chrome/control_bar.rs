//! 1:1 Floating Bottom Control Capsule (`max-width: 800px, h: 72px, bottom: 12px`) matching
//! `candy-ui/src/chrome/control_bar.rs`, `timeline.rs`, and `volume.rs`:
//! - Hover-expanding timeline rail (`3px -> 5.5px`), A-B loop range painted above progress fill,
//!   chapter tick markers, unclipped Tooltip-layer scrub preview pill (with chapter title),
//!   and `58px`/`64px` monospace timecodes (`0.36` opacity on empty stage)
//! - `34×34` circular Candy Blue play anchor + `32×32` (`16px` icon) clusters + two `1×16px` `border_glass` dividers
//! - Compact `32×32` mute button (with `5×5` amber boost dot & wheel ±5%) + floating `44×148px` vertical volume popover
//! - right-side order: `[Speed] [Video] [Audio] [Sub/Lyrics] | [Playlist] [MoreDots] [Fullscreen]`

use crate::components::icons::{IconKind, icon_button, paint_icon_in_rect, primary_play_button};
use crate::components::widgets::{
    paint_galley_centered_y, paint_text_centered_y, paint_top_specular_line, show_tooltip_pill,
};
use crate::state::{ActivePopover, ContextMenuKind, PlayerState, StageMode};
use crate::theme::tokens::{
    FONT_SM, FONT_XS, RADIUS_PILL, RADIUS_POPOVER, RADIUS_SM, ThemeTokens, font_mono_semibold,
    format_timecode,
};
use egui::{
    Align, Align2, Area, Color32, CornerRadius, FontId, Frame, Id, Layout, Margin, Order, Pos2,
    Rect, RichText, Sense, Stroke, StrokeKind, Ui, Vec2,
};
use std::time::{Duration, Instant};

pub fn render_control_bar(state: &mut PlayerState, ctx: &egui::Context, rect: Rect, hud_t: f32) {
    let tokens = state.tokens();
    let win_w = rect.width();
    let is_empty = state.stage_mode == StageMode::Empty;
    let is_audio = state.is_audio_stage();
    let is_wide = win_w >= 860.0;
    let is_mini = win_w < 640.0;

    let capsule_w = (win_w - 36.0).clamp(320.0, 800.0);
    let capsule_h = 72.0;
    let slide_y = crate::components::motion::travel_px(10.0) * (1.0 - hud_t);
    let pos = Pos2::new(
        rect.center().x - capsule_w * 0.5,
        rect.bottom() - capsule_h - 12.0 + slide_y,
    );

    let mut hover_tip: Option<(Rect, String, Option<&'static str>)> = None;
    let mut vol_btn_rect = Rect::NOTHING;
    let mut vol_btn_hovered = false;
    let mut timeline_preview: Option<(Pos2, f64, String, Option<String>, f32)> = None;

    Area::new(Id::unique("candy_control_capsule"))
        .order(Order::Middle)
        .fade_in(false)
        .fixed_pos(pos)
        .interactable(hud_t > 0.35)
        .show(ctx, |ui| {
            ui.multiply_opacity(hud_t);
            ui.set_min_size(Vec2::new(capsule_w, capsule_h));
            ui.set_max_size(Vec2::new(capsule_w, capsule_h));

            let cap_resp = Frame::new()
                .fill(tokens.l1_chrome)
                .stroke(Stroke::new(1.0, tokens.border_subtle))
                .corner_radius(CornerRadius::same(RADIUS_POPOVER))
                .inner_margin(Margin::symmetric(12, 6))
                .shadow(tokens.shadow_chrome())
                .show(ui, |ui| {
                    ui.spacing_mut().item_spacing.y = 0.0;
                    // Row 1: Timeline rail + 58px/64px monospace timecodes (`20px`)
                    render_timeline_row(
                        state,
                        ui,
                        capsule_w - 24.0,
                        win_w,
                        &tokens,
                        &mut hover_tip,
                        &mut timeline_preview,
                    );

                    ui.add_space(4.0);

                    // Row 2: Left transport | Volume   ||   Right [Speed] [Video] [Audio] [Sub/Lyrics] | [Playlist] [MoreDots] [Fullscreen] (`34px`)
                    ui.allocate_ui_with_layout(
                        Vec2::new(capsule_w - 24.0, 34.0),
                        Layout::left_to_right(Align::Center),
                        |ui| {
                        ui.spacing_mut().item_spacing.x = 4.0;

                        // Prev
                        let prev_r = icon_button(
                            ui,
                            &mut state.icons,
                            IconKind::Prev,
                            32.0,
                            16.0,
                            &tokens,
                            false,
                            is_empty,
                        );
                        if prev_r.hovered() && !is_empty {
                            hover_tip = Some((
                                prev_r.rect,
                                state.i18n.tr("tip_prev").to_string(),
                                Some("PgUp"),
                            ));
                        }
                        if prev_r.clicked() {
                            state.step_playlist(ctx, -1);
                        }

                        // Primary Play/Pause anchor (`34×34` Candy Blue circle)
                        let play_tip = if is_empty {
                            state.i18n.tr("open_file").to_string()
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
                            32.0,
                            16.0,
                            &tokens,
                            false,
                            is_empty,
                        );
                        if next_r.hovered() && !is_empty {
                            hover_tip = Some((
                                next_r.rect,
                                state.i18n.tr("tip_next").to_string(),
                                Some("PgDn"),
                            ));
                        }
                        if next_r.clicked() {
                            state.step_playlist(ctx, 1);
                        }

                        // Stop (`!is_mini`, `12.5px` icon)
                        if !is_mini {
                            let stop_r = icon_button(
                                ui,
                                &mut state.icons,
                                IconKind::Stop,
                                32.0,
                                12.5,
                                &tokens,
                                false,
                                is_empty,
                            );
                            if stop_r.hovered() && !is_empty {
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

                        // 1×16px `border_glass` divider between Transport and Volume
                        paint_ctrl_divider(ui, &tokens);

                        // Compact Volume Mute button (`32×32`) + floating vertical hover popover
                        let (vr, vresp) =
                            ui.allocate_exact_size(Vec2::splat(32.0), Sense::click());
                        vol_btn_rect = vr;
                        vol_btn_hovered = vresp.hovered();
                        let muted_or_zero = state.muted || state.volume == 0;
                        let boosted = !muted_or_zero && state.volume > 100;
                        let v_bg = if vresp.is_pointer_button_down_on() {
                            tokens.row_pressed
                        } else if vresp.hovered() {
                            tokens.icon_hover
                        } else {
                            Color32::TRANSPARENT
                        };
                        if v_bg != Color32::TRANSPARENT {
                            ui.painter().rect_filled(vr, CornerRadius::same(8), v_bg);
                        }
                        if vresp.is_pointer_button_down_on() {
                            ui.painter().rect_stroke(
                                vr,
                                CornerRadius::same(8),
                                Stroke::new(1.0, tokens.border_control_pressed),
                                StrokeKind::Inside,
                            );
                        }
                        let v_icon = if muted_or_zero {
                            IconKind::VolumeMute
                        } else {
                            IconKind::VolumeOn
                        };
                        let v_tint = if muted_or_zero {
                            tokens.fg_muted
                        } else if boosted {
                            tokens.accent_hdr
                        } else if vresp.hovered() {
                            tokens.fg_icon_hover
                        } else {
                            tokens.fg_icon
                        };
                        let shift = if vresp.is_pointer_button_down_on() {
                            Vec2::new(0.0, 1.0)
                        } else {
                            Vec2::ZERO
                        };
                        paint_icon_in_rect(
                            ui,
                            &mut state.icons,
                            v_icon,
                            vr.translate(shift),
                            16.0,
                            v_tint,
                        );
                        // `5×5` amber boost dot at top-right when volume > 100%
                        if boosted {
                            ui.painter().circle_filled(
                                Pos2::new(vr.right() - 5.5, vr.top() + 5.5),
                                2.5,
                                tokens.accent_hdr,
                            );
                        }
                        if vresp.hovered() {
                            ctx.set_cursor_icon(egui::CursorIcon::PointingHand);
                            let scroll_y = crate::components::widgets::raw_wheel_delta_y(ctx);
                            if scroll_y.abs() > 0.01 {
                                let delta = if scroll_y > 0.0 { 5i32 } else { -5i32 };
                                let next = (i32::from(state.volume) + delta).clamp(0, 500) as u16;
                                state.set_volume(next);
                            }
                        }
                        if vresp.clicked() {
                            state.toggle_mute();
                        }

                        // Right-aligned feature cluster in L→R order:
                        // [Speed] [Video] [Audio] [Sub/Lyrics] | [Playlist] [MoreDots] [Fullscreen]
                        // (emitted right-to-left below!)
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            ui.spacing_mut().item_spacing.x = 4.0;

                            // 1. Fullscreen (rightmost)
                            let fs_r = icon_button(
                                ui,
                                &mut state.icons,
                                IconKind::Fullscreen,
                                32.0,
                                16.0,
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

                            // 2. Tools More Dots (left of Fullscreen — exact order!)
                            let tools_r = icon_button(
                                ui,
                                &mut state.icons,
                                IconKind::MoreDots,
                                32.0,
                                16.0,
                                &tokens,
                                state.active_popover == Some(ActivePopover::Tools),
                                is_empty,
                            );
                            if tools_r.hovered() && !is_empty {
                                hover_tip = Some((
                                    tools_r.rect,
                                    state.i18n.tr("tools_more").to_string(),
                                    None,
                                ));
                            }
                            if tools_r.clicked() {
                                state.toggle_popover(ActivePopover::Tools);
                            }

                            // 3. Playlist Drawer toggle (left of MoreDots, hidden on `is_mini`)
                            if !is_mini {
                                let pl_r = icon_button(
                                    ui,
                                    &mut state.icons,
                                    IconKind::Playlist,
                                    32.0,
                                    16.0,
                                    &tokens,
                                    state.show_playlist,
                                    false,
                                );
                                if pl_r.hovered() {
                                    hover_tip = Some((
                                        pl_r.rect,
                                        state.i18n.tr("playlist").to_string(),
                                        Some("L"),
                                    ));
                                }
                                if pl_r.clicked() {
                                    state.show_playlist = !state.show_playlist;
                                }

                                // 1×16px `border_glass` divider between [Sub/Lyrics] and [Playlist]
                                paint_ctrl_divider(ui, &tokens);

                                // 4. Subtitle or Lyrics button (active ONLY when popover open!)
                                let sub_icon = if is_audio {
                                    IconKind::LyricsNote
                                } else {
                                    IconKind::Captions
                                };
                                let sub_active = if is_audio {
                                    state.active_popover == Some(ActivePopover::Lyrics)
                                } else {
                                    state.active_popover == Some(ActivePopover::Subtitle)
                                };
                                let sub_tip = if is_audio {
                                    state.i18n.tr("lyrics_panel")
                                } else {
                                    state.i18n.tr("sub_tracks")
                                };
                                let sub_badge: Option<String> = if !is_empty
                                    && is_wide
                                    && !is_audio
                                    && state.telemetry.sub_tracks.len() >= 2
                                {
                                    match state.telemetry.active_sub_id {
                                        Some(sid) => state
                                            .telemetry
                                            .sub_tracks
                                            .iter()
                                            .find(|t| t.id == sid)
                                            .map(|t| t.short_tag.clone()),
                                        None => Some(state.i18n.tr("opt_off").to_string()),
                                    }
                                } else {
                                    None
                                };
                                let sub_r = tagged_icon_button(
                                    ui,
                                    &mut state.icons,
                                    sub_icon,
                                    sub_badge.as_deref(),
                                    &tokens,
                                    sub_active,
                                    is_empty,
                                );
                                if sub_r.hovered() && !is_empty {
                                    hover_tip =
                                        Some((sub_r.rect, sub_tip.to_string(), Some("Alt+H")));
                                }
                                if sub_r.clicked() {
                                    if is_audio {
                                        state.toggle_popover(ActivePopover::Lyrics);
                                    } else {
                                        state.toggle_popover(ActivePopover::Subtitle);
                                    }
                                }

                                // 5. Audio tracks & boost popover
                                let aud_badge: Option<String> = if !is_empty
                                    && is_wide
                                    && state.telemetry.audio_tracks.len() >= 2
                                {
                                    state
                                        .telemetry
                                        .audio_tracks
                                        .iter()
                                        .find(|t| Some(t.id) == state.telemetry.active_audio_id)
                                        .or_else(|| state.telemetry.audio_tracks.first())
                                        .map(|t| t.short_tag.clone())
                                } else {
                                    None
                                };
                                let aud_r = tagged_icon_button(
                                    ui,
                                    &mut state.icons,
                                    IconKind::Waveform,
                                    aud_badge.as_deref(),
                                    &tokens,
                                    state.active_popover == Some(ActivePopover::Audio),
                                    is_empty,
                                );
                                if aud_r.hovered() && !is_empty {
                                    hover_tip = Some((
                                        aud_r.rect,
                                        state.i18n.tr("audio_tracks").to_string(),
                                        Some("Alt+A"),
                                    ));
                                }
                                if aud_r.clicked() {
                                    state.toggle_popover(ActivePopover::Audio);
                                }

                                // 6. Video tune popover (visible & disabled in Audio mode)
                                let vid_disabled = is_empty || is_audio;
                                let vid_r = icon_button(
                                    ui,
                                    &mut state.icons,
                                    IconKind::Sliders,
                                    32.0,
                                    16.0,
                                    &tokens,
                                    state.active_popover == Some(ActivePopover::Video),
                                    vid_disabled,
                                );
                                if vid_r.hovered() && !vid_disabled {
                                    hover_tip = Some((
                                        vid_r.rect,
                                        state.i18n.tr("video_tune").to_string(),
                                        Some(crate::theme::tokens::platform_chord("Q", "Cmd+E")),
                                    ));
                                }
                                if vid_r.clicked() {
                                    state.toggle_popover(ActivePopover::Video);
                                }
                            }

                            // 7. Speed pill (`h: 32px`, `12px` mono semibold, borderless, shows hold_speed when active)
                            let display_speed = state.ui.hold_speed_active.unwrap_or(state.speed);
                            let speed_open = state.active_popover == Some(ActivePopover::Speed);
                            let speed_modified = (display_speed - 1.0).abs() > 0.02
                                || state.ui.hold_speed_active.is_some();
                            let speed_label =
                                if (display_speed - display_speed.round()).abs() < 0.01 {
                                    format!("{:.1}x", display_speed)
                                } else {
                                    format!("{:.2}x", display_speed)
                                };
                            let speed_font = font_mono_semibold(FONT_SM);
                            let sg = ui.painter().layout_no_wrap(
                                speed_label.clone(),
                                speed_font.clone(),
                                tokens.fg_secondary,
                            );
                            let sp_w = (sg.size().x + 14.0).max(40.0).ceil();
                            let (sp_rect, speed_resp) = ui.allocate_exact_size(
                                Vec2::new(sp_w, 32.0),
                                if is_empty {
                                    Sense::hover()
                                } else {
                                    Sense::click()
                                },
                            );
                            let sp_bg = if is_empty {
                                Color32::TRANSPARENT
                            } else if speed_resp.is_pointer_button_down_on() {
                                tokens.row_pressed
                            } else if speed_open {
                                tokens.pin_active_bg
                            } else if speed_resp.hovered() {
                                tokens.icon_hover
                            } else {
                                Color32::TRANSPARENT
                            };
                            if sp_bg != Color32::TRANSPARENT {
                                ui.painter().rect_filled(
                                    sp_rect,
                                    CornerRadius::same(RADIUS_SM),
                                    sp_bg,
                                );
                            }
                            if !is_empty && speed_resp.is_pointer_button_down_on() {
                                ui.painter().rect_stroke(
                                    sp_rect,
                                    CornerRadius::same(RADIUS_SM),
                                    Stroke::new(1.0, tokens.border_control_pressed),
                                    StrokeKind::Inside,
                                );
                            }
                            let sp_col = if is_empty {
                                tokens.fg_secondary.gamma_multiply(0.32)
                            } else if state.ui.hold_speed_active.is_some() {
                                tokens.accent_hdr
                            } else if speed_open || speed_modified {
                                tokens.accent_primary_hover
                            } else if speed_resp.hovered() {
                                tokens.fg_primary
                            } else {
                                tokens.fg_secondary
                            };
                            paint_text_centered_y(
                                ui,
                                ui.painter(),
                                sp_rect.center().x,
                                sp_rect.center().y,
                                Align::Center,
                                &speed_label,
                                speed_font,
                                sp_col,
                            );
                            if !is_empty && speed_resp.hovered() {
                                ctx.set_cursor_icon(egui::CursorIcon::PointingHand);
                                hover_tip = Some((
                                    sp_rect,
                                    state.i18n.tr("tip_speed").to_string(),
                                    Some("C / X"),
                                ));
                            }
                            if !is_empty && speed_resp.clicked() {
                                state.toggle_popover(ActivePopover::Speed);
                            }
                        });
                    });
                });
            paint_top_specular_line(
                ui.painter(),
                cap_resp.response.rect,
                f32::from(RADIUS_POPOVER),
                hud_t,
                ctx.pixels_per_point(),
            );
        });

    // Floating vertical Volume micro-popover (`44×152px`, `Order::Tooltip`, `140ms` leave grace, 0-FPS idle while hovered)
    let now = Instant::now();
    if vol_btn_hovered
        && hud_t > 0.35
        && state.active_popover.is_none()
        && state.ui.context_menu.is_none()
    {
        state.ui.volume_popover_hover_until = Some(now + Duration::from_millis(140));
    }
    let vol_pop_wanted = state
        .ui
        .volume_popover_hover_until
        .is_some_and(|until| now < until)
        && hud_t > 0.35
        && state.active_popover.is_none()
        && state.ui.context_menu.is_none();
    if !vol_pop_wanted {
        state.ui.volume_popover_hover_until = None;
    }
    let vol_t = crate::components::motion::animate_presence(
        ctx,
        "candy_volume_popover_presence",
        vol_pop_wanted,
        130.0,
        110.0,
    );
    if vol_t > 0.005 && vol_btn_rect != Rect::NOTHING {
        render_vertical_volume_popover(
            state,
            ctx,
            vol_btn_rect,
            vol_btn_hovered,
            vol_t * hud_t,
            vol_pop_wanted,
            &tokens,
        );
    }

    // Unclipped Timeline scrub preview (video-frame glass card when `scrub_thumbnails` enabled,
    // or crisp text timecode/chapter pill otherwise) rendered in its own `Order::Tooltip` Area!
    if state.active_popover.is_none()
        && state.ui.context_menu.is_none()
        && let Some((anchor, preview_sec, tc, ch_title, t)) = timeline_preview
    {
        let mut scrub_tex: Option<egui::TextureHandle> = None;
        if state.settings.playback.scrub_thumbnails
            && state.stage_mode == StageMode::Video
            && !state.audio_only_mode
            && let Some(local_path) = state
                .current_index
                .and_then(|i| state.playlist.get(i))
                .and_then(|e| match &e.source {
                    crate::state::PlaylistSource::LocalFile(p) => Some(p.clone()),
                    crate::state::PlaylistSource::RemoteUri(_) => None,
                })
        {
            let bucket = ((preview_sec.max(0.0) / 2.0).round() as u64) * 2;
            let key = (local_path.clone(), bucket);
            if let Some(tex) = state.ui.scrub_thumb_cache.get(&key) {
                scrub_tex = Some(tex.clone());
            } else {
                state.request_scrub_thumb(ctx, &local_path, bucket);
                // Show nearest already-cached bucket while extracting so hover feels instant.
                if let Some(near) = state
                    .ui
                    .scrub_thumb_cache
                    .iter()
                    .filter(|((p, _), _)| *p == local_path)
                    .min_by_key(|((_, b), _)| b.abs_diff(bucket))
                    .map(|(_, tex)| tex.clone())
                {
                    scrub_tex = Some(near);
                }
            }
        }

        Area::new(Id::unique("candy_timeline_scrub_preview"))
            .fixed_pos(anchor)
            .pivot(Align2::CENTER_BOTTOM)
            .constrain_to(rect.shrink(6.0))
            .order(Order::Tooltip)
            .fade_in(false)
            .interactable(false)
            .show(ctx, |ui| {
                ui.multiply_opacity(t);
                let pad = if scrub_tex.is_some() {
                    Margin::same(4)
                } else {
                    Margin::symmetric(8, 4)
                };
                Frame::new()
                    .fill(tokens.l_osd_badge)
                    .stroke(Stroke::new(1.0, tokens.border_osd))
                    .corner_radius(CornerRadius::same(if scrub_tex.is_some() { 9 } else { 7 }))
                    .inner_margin(pad)
                    .shadow(tokens.shadow_tooltip())
                    .show(ui, |ui| {
                        ui.vertical_centered(|ui| {
                            ui.spacing_mut().item_spacing.y = 3.0;
                            if let Some(tex) = scrub_tex {
                                let (img_rect, _) =
                                    ui.allocate_exact_size(Vec2::new(164.0, 92.0), Sense::hover());
                                ui.painter().image(
                                    tex.id(),
                                    img_rect,
                                    Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
                                    Color32::WHITE,
                                );
                                ui.painter().rect_stroke(
                                    img_rect,
                                    CornerRadius::same(5),
                                    Stroke::new(1.0, Color32::from_white_alpha(20)),
                                    StrokeKind::Inside,
                                );
                            }
                            if let Some(title) = ch_title {
                                ui.set_max_width(172.0);
                                ui.add(
                                    egui::Label::new(
                                        RichText::new(title)
                                            .size(FONT_XS)
                                            .color(tokens.fg_secondary),
                                    )
                                    .truncate(),
                                );
                            }
                            ui.add(
                                egui::Label::new(
                                    RichText::new(tc)
                                        .font(font_mono_semibold(FONT_XS))
                                        .color(tokens.fg_primary),
                                )
                                .wrap_mode(egui::TextWrapMode::Extend),
                            );
                        });
                    });
            });
    }

    // Suppress tooltips while any popover, volume popover, or context menu is open
    if state.active_popover.is_none()
        && state.ui.context_menu.is_none()
        && !vol_pop_wanted
        && let Some((anchor, label, shortcut)) = hover_tip
    {
        show_tooltip_pill(ctx, anchor, &label, shortcut, &tokens);
    }
}

fn paint_ctrl_divider(ui: &mut Ui, tokens: &ThemeTokens) {
    let (r, _) = ui.allocate_exact_size(Vec2::new(7.0, 32.0), Sense::hover());
    ui.painter().line_segment(
        [
            Pos2::new(r.center().x, r.center().y - 8.0),
            Pos2::new(r.center().x, r.center().y + 8.0),
        ],
        Stroke::new(1.0, tokens.border_glass),
    );
}

fn tagged_icon_button(
    ui: &mut Ui,
    atlas: &mut crate::components::icons::IconAtlas,
    kind: IconKind,
    badge: Option<&str>,
    tokens: &ThemeTokens,
    active: bool,
    disabled: bool,
) -> egui::Response {
    let resp = icon_button(ui, atlas, kind, 32.0, 16.0, tokens, active, disabled);
    if let Some(tag) = badge {
        let font = font_mono_semibold(10.0);
        let disp = crate::components::widgets::truncate_text_to_width(ui, tag, font.clone(), 22.0);
        let galley = ui
            .painter()
            .layout_no_wrap(disp.clone(), font.clone(), tokens.accent_primary_hover);
        let pill_w = (galley.size().x + 5.0).clamp(13.0, 26.0).ceil();
        let br = Rect::from_min_size(
            Pos2::new(
                (resp.rect.right() - pill_w - 1.0).max(resp.rect.left() + 1.0),
                resp.rect.top() + 1.0,
            ),
            Vec2::new(pill_w, 12.0),
        );
        ui.painter()
            .rect_filled(br, CornerRadius::same(3), tokens.selected_row_bg);
        let clipped = ui.painter().with_clip_rect(br);
        paint_galley_centered_y(
            ui,
            &clipped,
            br.center().x,
            br.center().y,
            Align::Center,
            &disp,
            &font,
            galley,
            tokens.accent_primary_hover,
        );
    }
    resp
}

fn render_vertical_volume_popover(
    state: &mut PlayerState,
    ctx: &egui::Context,
    anchor_btn: Rect,
    anchor_hovered: bool,
    alpha: f32,
    interactable: bool,
    tokens: &ThemeTokens,
) {
    let pop_w = 44.0;
    let pop_h = 152.0;
    let rise_y = crate::components::motion::travel_px(5.0) * (1.0 - alpha);
    let pop_pos = Pos2::new(anchor_btn.center().x, anchor_btn.top() - 8.0 + rise_y);
    let mut rail_dragging = false;

    let resp = Area::new(Id::unique("candy_vertical_volume_popover"))
        .fixed_pos(pop_pos)
        .pivot(Align2::CENTER_BOTTOM)
        .order(Order::Tooltip)
        .fade_in(false)
        .interactable(interactable)
        .show(ctx, |ui| {
            ui.multiply_opacity(alpha);
            let frame_resp = Frame::new()
                .fill(tokens.l2_popover)
                .stroke(Stroke::new(1.0, tokens.border_glass))
                .corner_radius(CornerRadius::same(12))
                .inner_margin(Margin::symmetric(6, 10))
                .shadow(tokens.shadow_dropdown())
                .show(ui, |ui| {
                    ui.set_min_size(Vec2::new(pop_w - 12.0, pop_h - 20.0));
                    ui.set_max_size(Vec2::new(pop_w - 12.0, pop_h - 20.0));
                    ui.vertical_centered(|ui| {
                        let vol_col = if state.muted || state.volume == 0 {
                            tokens.fg_muted
                        } else if state.volume > 100 {
                            tokens.accent_hdr
                        } else {
                            tokens.fg_primary
                        };
                        let vol_text = if state.muted {
                            state.i18n.tr("opt_mute").to_string()
                        } else {
                            format!("{}%", state.volume)
                        };
                        ui.add(
                            egui::Label::new(
                                RichText::new(vol_text)
                                    .font(font_mono_semibold(FONT_XS))
                                    .color(vol_col),
                            )
                            .wrap_mode(egui::TextWrapMode::Extend),
                        );
                        ui.add_space(6.0);
                        // vertical `6×94px` rail inside `106px` hit rect (`6px` top/bottom inset so
                        // the `11px` knob never protrudes outside its grab area at 0% or 100%).
                        let (hit_rect, rail_resp) =
                            ui.allocate_exact_size(Vec2::new(24.0, 106.0), Sense::click_and_drag());
                        rail_dragging = rail_resp.dragged();
                        let track = Rect::from_center_size(hit_rect.center(), Vec2::new(6.0, 94.0));
                        let ratio = if state.muted {
                            0.0
                        } else {
                            (f32::from(state.volume.min(100)) / 100.0).clamp(0.0, 1.0)
                        };
                        let fill_col = if state.volume > 100 && !state.muted {
                            tokens.accent_hdr
                        } else {
                            tokens.accent_primary
                        };
                        ui.painter().rect_filled(
                            track,
                            CornerRadius::same(RADIUS_PILL),
                            tokens.slider_track,
                        );
                        let fill_h = track.height() * ratio;
                        if fill_h > 0.5 {
                            let fill_rect = Rect::from_min_max(
                                Pos2::new(track.left(), track.bottom() - fill_h),
                                track.max,
                            );
                            ui.painter().rect_filled(
                                fill_rect,
                                CornerRadius::same(RADIUS_PILL),
                                fill_col,
                            );
                        }
                        let knob_y = track.bottom() - fill_h;
                        ui.painter().circle_filled(
                            Pos2::new(track.center().x, knob_y),
                            5.5,
                            tokens.playhead_thumb,
                        );
                        if rail_resp.hovered() || rail_resp.dragged() {
                            ctx.set_cursor_icon(egui::CursorIcon::PointingHand);
                        }
                        if (rail_resp.clicked()
                            || rail_resp.dragged()
                            || rail_resp.is_pointer_button_down_on())
                            && let Some(p) = rail_resp.interact_pointer_pos()
                        {
                            let r = ((track.bottom() - p.y) / track.height()).clamp(0.0, 1.0);
                            let new_vol = (r * 100.0).round() as u16;
                            if new_vol != state.volume || state.muted {
                                state.set_volume(new_vol);
                            }
                        }
                    });
                });
            paint_top_specular_line(
                ui.painter(),
                frame_resp.response.rect,
                12.0,
                alpha,
                ctx.pixels_per_point(),
            );
        });

    let pop_rect = resp.response.rect.expand(6.0);
    let pointer_inside = ctx
        .input(|i| i.pointer.hover_pos())
        .is_some_and(|p| pop_rect.contains(p));
    if pointer_inside || rail_dragging {
        state.ui.volume_popover_hover_until = Some(Instant::now() + Duration::from_millis(140));
        if pointer_inside {
            let scroll_y = crate::components::widgets::raw_wheel_delta_y(ctx);
            if scroll_y.abs() > 0.01 {
                let delta = if scroll_y > 0.0 { 5i32 } else { -5i32 };
                let next = (i32::from(state.volume) + delta).clamp(0, 500) as u16;
                state.set_volume(next);
            }
        }
    } else if !anchor_hovered
        && let Some(until) = state.ui.volume_popover_hover_until
    {
        // Only schedule a single wakeup when the 140ms leave-grace timer expires (strict 0 FPS while hovering!).
        let rem = until.saturating_duration_since(Instant::now());
        if !rem.is_zero() {
            ctx.request_repaint_after(rem);
        }
    }
}

fn render_timeline_row(
    state: &mut PlayerState,
    ui: &mut Ui,
    row_w: f32,
    win_w: f32,
    tokens: &ThemeTokens,
    hover_tip: &mut Option<(Rect, String, Option<&'static str>)>,
    timeline_preview: &mut Option<(Pos2, f64, String, Option<String>, f32)>,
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
    let tc_alpha = if is_empty { 0.36 } else { 1.0 };

    let mut seek_target: Option<(f64, bool)> = None;
    let mut ctx_menu_target: Option<(Pos2, f64)> = None;

    ui.allocate_ui_with_layout(
        Vec2::new(row_w, 20.0),
        Layout::left_to_right(Align::Center),
        |ui| {
            ui.spacing_mut().item_spacing.x = 8.0;
            let (lr, _) = ui.allocate_exact_size(Vec2::new(58.0, 20.0), Sense::hover());
            paint_text_centered_y(
                ui,
                ui.painter(),
                lr.left() + 2.0,
                lr.center().y,
                Align::Min,
                &left_label,
                FontId::monospace(FONT_XS),
                tokens.fg_secondary.gamma_multiply(tc_alpha),
            );

            let reserved = if show_right_time {
                58.0 + 64.0 + 16.0
            } else {
                58.0 + 8.0
            };
            let rail_w = (row_w - reserved).max(60.0);
            let (rail_rect, resp) = ui.allocate_exact_size(
                Vec2::new(rail_w, 20.0),
                if is_empty {
                    Sense::hover()
                } else {
                    Sense::click_and_drag()
                },
            );
            let expanded = !is_empty && (resp.hovered() || resp.dragged());
            let hover_t = crate::components::motion::animate_presence_cubic(
                ui.ctx(),
                "candy_timeline_rail_hover",
                expanded,
                130.0,
                130.0,
            );
            let track_h = 3.0 + 2.5 * hover_t;
            let track_rect =
                Rect::from_center_size(rail_rect.center(), Vec2::new(rail_rect.width(), track_h));
            let ratio = if dur > 0.1 {
                (pos / dur).clamp(0.0, 1.0) as f32
            } else {
                0.0
            };

            let painter = ui.painter();
            painter.rect_filled(
                track_rect,
                CornerRadius::same(RADIUS_PILL),
                tokens.slider_track.gamma_multiply(tc_alpha),
            );

            // Filled progress (painted BEFORE A-B highlight so A-B loop range stays visible on top!)
            let fill_w = track_rect.width() * ratio;
            if fill_w > 0.5 && !is_empty {
                painter.rect_filled(
                    Rect::from_min_size(track_rect.min, Vec2::new(fill_w, track_h)),
                    CornerRadius::same(RADIUS_PILL),
                    tokens.accent_primary,
                );
            }

            // A-B loop highlight range painted AFTER progress fill
            if !is_empty
                && dur > 0.1
                && let Some(a) = state.ab_loop_a
            {
                let ar = (a / dur).clamp(0.0, 1.0) as f32;
                let br = state
                    .ab_loop_b
                    .map(|b| (b / dur).clamp(0.0, 1.0) as f32)
                    .unwrap_or((ar + 0.015).min(1.0));
                let ab_rect = Rect::from_min_max(
                    Pos2::new(track_rect.left() + track_rect.width() * ar, track_rect.top()),
                    Pos2::new(
                        track_rect.left() + track_rect.width() * br.max(ar + 0.008),
                        track_rect.bottom(),
                    ),
                );
                painter.rect_filled(ab_rect, CornerRadius::same(RADIUS_PILL), tokens.accent_hdr);
            }

            // Chapter tick markers
            if !is_empty && dur > 1.0 && !state.telemetry.chapters.is_empty() {
                for ch in &state.telemetry.chapters {
                    let cr = (ch.start_sec / dur).clamp(0.0, 1.0) as f32;
                    if cr > 0.01 && cr < 0.99 {
                        let cx = track_rect.left() + track_rect.width() * cr;
                        painter.rect_filled(
                            Rect::from_center_size(
                                Pos2::new(cx, track_rect.center().y),
                                Vec2::new(1.5, track_h + 2.0),
                            ),
                            0.0,
                            Color32::from_white_alpha(150),
                        );
                    }
                }
            }

            // Smoothly scaling glowing playhead thumb on hover/drag
            if hover_t > 0.01 && !is_empty {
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

            // Export hover scrub preview coordinates to top-level Tooltip Area (zero clipping!)
            if expanded
                && dur > 0.1
                && let Some(pointer) = resp.hover_pos().or_else(|| resp.interact_pointer_pos())
            {
                let hr = ((pointer.x - track_rect.left()) / track_rect.width()).clamp(0.0, 1.0);
                let preview_sec = f64::from(hr) * dur;
                let preview_tc = format_timecode(preview_sec, false);
                let ch_title = state
                    .telemetry
                    .chapters
                    .iter()
                    .rposition(|c| preview_sec + 0.25 >= c.start_sec)
                    .and_then(|i| state.telemetry.chapters.get(i))
                    .map(|c| c.title.clone());
                let anchor = Pos2::new(
                    pointer
                        .x
                        .clamp(track_rect.left() + 26.0, track_rect.right() - 26.0),
                    track_rect.top()
                        - 10.0
                        + crate::components::motion::travel_px(3.0) * (1.0 - hover_t),
                );
                *timeline_preview = Some((anchor, preview_sec, preview_tc, ch_title, hover_t));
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
                    seek_target = Some((f64::from(r) * dur, resp.clicked() && !resp.dragged()));
                }
            }

            if show_right_time {
                let (rr, right_resp) = ui.allocate_exact_size(
                    Vec2::new(64.0, 20.0),
                    if is_empty {
                        Sense::hover()
                    } else {
                        Sense::click()
                    },
                );
                paint_text_centered_y(
                    ui,
                    ui.painter(),
                    rr.right() - 2.0,
                    rr.center().y,
                    Align::Max,
                    &right_label,
                    FontId::monospace(FONT_XS),
                    if !is_empty && right_resp.hovered() {
                        tokens.fg_primary
                    } else {
                        tokens.fg_muted.gamma_multiply(tc_alpha)
                    },
                );
                if !is_empty && right_resp.hovered() {
                    ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                    *hover_tip = Some((
                        rr,
                        state.i18n.tr("tip_toggle_total_remaining").to_string(),
                        None,
                    ));
                }
                if !is_empty && right_resp.clicked() {
                    state.show_remaining_time = !state.show_remaining_time;
                }
            }
        },
    );

    if let Some((pos, sec)) = ctx_menu_target {
        state.ui.context_menu = Some(ContextMenuKind::Timeline { pos, sec });
    }
    if let Some((sec, show_hud)) = seek_target {
        if show_hud {
            state.seek_to_with_hud(sec);
        } else {
            state.seek_to(sec);
        }
    }
}
