//! Floating Bottom Popovers & Top-Left Specs Card (`egui 0.38.1`):
//! - Speed (`312px`, `offset_right: 271`): `16px` mono header + `−0.1`/slider/`+0.1` (0.05 snap, quiet drag) + 4×2 grid + i18n footer
//! - Video (`376px`, `offset_right: 229`): `[画面 | 色彩]` fixed-height body, 6 Picture rows + 5 Color sliders + reset footer
//! - Audio (`376px`, `offset_right: 191`): `[音轨 | 声音调节]` pinned external-add + `"auto"/"avr-earc"/"usb-dac"/"headphone"` sync
//! - Subtitle (`376px`, `offset_right: 151`): `[字幕 | 字幕调节]` Second Subtitle + pinned add + `"default"/"hei"/"kai"/"song"/"mono"` sync
//! - Audio Lyrics (`312px`, `offset_right: 151`): bilingual + offset stepper + font slider + pinned add + i18n footer
//! - Tools (`312px`, `offset_right: 66`): contextual disabled states, narrow 4-btn Quick Ctrl, A-B, Intro/Outro, Sleep Timer + divider, Window Size
//! - Top-Left Specs Card (`left: 18, top: 56, w: 400`): Audio/Video context-aware Overview + clickable location + interactive HW/HDR footer + pinned Copy.

use crate::components::icons::{
    IconAtlas, IconKind, icon_button, paint_icon_in_rect, toggle_switch_ex,
};
use crate::components::widgets::{
    ButtonTone, clickable_slider_bar, compute_control_popover_left, dashed_add_button,
    paint_galley_centered_y, paint_text_centered_y, pill_group, pill_group_ex, pill_tabs_full,
    popover_divider_row, popover_divider_row_ex, popover_footer_bar_i18n, secondary_button,
    selectable_track_row, show_popover_card, truncate_text_to_width, tune_slider_row_with_reset,
};
use crate::state::{
    ActivePopover, PlayerState, PlaylistSource, SPEED_PRESETS, StageMode, VideoTuneState,
    format_audio_codec_badge, format_channel_layout_badge, format_video_codec_badge,
    is_hwdec_effectively_active,
};
use crate::theme::tokens::{
    FONT_MD, FONT_SM, FONT_XS, ThemeTokens, font_mono_semibold, font_semibold, format_timecode,
};
use candy_core::config::settings::{DecodeStrategy, OpenWindowBehavior};
use egui::{
    Align, Align2, Area, Color32, CornerRadius, FontId, Frame, Id, Layout, Margin, Order, Pos2,
    Rect, ScrollArea, Sense, Stroke, StrokeKind, Vec2,
};

const AUDIO_DEV_KEYS: &[&str] = &["auto", "avr-earc", "usb-dac", "headphone"];
const SUB_FONT_KEYS: &[&str] = &["default", "hei", "kai", "song", "mono"];

#[derive(Debug, Clone, Copy)]
pub struct PopoverMotion {
    pub t: f32,
    pub fresh_open: bool,
    pub switched: bool,
    pub is_open: bool,
}

pub fn render_control_popover(
    state: &mut PlayerState,
    ctx: &egui::Context,
    stage_rect: Rect,
    pop: ActivePopover,
    tokens: &ThemeTokens,
    motion: PopoverMotion,
) {
    let PopoverMotion {
        t: pop_t,
        fresh_open,
        switched,
        is_open,
    } = motion;
    let is_narrow = stage_rect.width() < 640.0;
    let (raw_w, offset_right): (f32, f32) = match pop {
        ActivePopover::Speed => (312.0, if is_narrow { 104.0 } else { 271.0 }),
        ActivePopover::Video => (376.0, 229.0),
        ActivePopover::Audio => (376.0, 191.0),
        ActivePopover::Subtitle => (376.0, 151.0),
        ActivePopover::Lyrics => (312.0, 151.0),
        ActivePopover::Tools => (312.0, 66.0),
        ActivePopover::OpenSplitMenu => return,
    };
    let w = raw_w.min((stage_rect.width() - 24.0).max(260.0));

    let target_left_x = compute_control_popover_left(stage_rect, w, offset_right);
    let left_x = crate::components::motion::animate_popover_glide_x(
        ctx,
        fresh_open,
        switched,
        target_left_x,
    );
    let travel_y = if is_open {
        crate::components::motion::travel_px(8.0) * (1.0 - pop_t)
    } else {
        crate::components::motion::travel_px(6.0) * (1.0 - pop_t)
    };
    // Only apply sibling cross-fade if the user actually switched between sibling popovers
    // during this open session (eliminates a subtle opacity dip on fresh open past 85%).
    let sib_id = Id::unique("candy_popover_sibling_switched");
    let sibling_active = ctx.data_mut(|d| {
        if fresh_open || pop_t <= 0.005 {
            d.insert_temp(sib_id, false);
            false
        } else if switched {
            d.insert_temp(sib_id, true);
            true
        } else {
            d.get_temp::<bool>(sib_id).unwrap_or(false)
        }
    });
    let content_opacity = if sibling_active && pop_t > 0.85 {
        let sub_t = crate::components::motion::animate_enter(
            ctx,
            "candy_popover_sibling_fade",
            crate::components::motion::hash_key(&format!("{pop:?}")),
            110.0,
        );
        (0.84 + 0.16 * sub_t) * pop_t
    } else {
        pop_t
    };

    // bottom anchor (`target_bottom_px = 88.0`).
    let anchor_pos = Pos2::new(left_x, stage_rect.bottom() - 88.0 + travel_y);

    let area_resp = Area::new(Id::unique("candy_bottom_control_popover"))
        .fixed_pos(anchor_pos)
        .pivot(Align2::LEFT_BOTTOM)
        .constrain_to(stage_rect.shrink(6.0))
        .order(Order::Middle)
        .fade_in(false)
        .interactable(is_open)
        .show(ctx, |ui| {
            ui.multiply_opacity(content_opacity);
            show_popover_card(ui, tokens, |ui| {
                let inner_w = (w - 28.0).max(220.0);
                ui.set_min_width(inner_w);
                ui.set_max_width(inner_w);
                ui.spacing_mut().item_spacing.y = 8.0;
                match pop {
                    ActivePopover::Speed => render_speed_popover(state, ui, tokens),
                    ActivePopover::Video => render_video_popover(state, ui, ctx, stage_rect, tokens),
                    ActivePopover::Audio => render_audio_popover(state, ui, ctx, stage_rect, tokens),
                    ActivePopover::Subtitle => {
                        render_subtitle_popover(state, ui, ctx, stage_rect, tokens)
                    }
                    ActivePopover::Lyrics => render_lyrics_popover(state, ui, ctx, tokens),
                    ActivePopover::Tools => render_tools_popover(state, ui, ctx, stage_rect, tokens),
                    ActivePopover::OpenSplitMenu => {}
                }
            });
        });
    if is_open {
        ctx.move_to_top(area_resp.response.layer_id);
    }

    // Click outside popover AND outside the bottom control capsule dismisses cleanly
    // without leaking the paired release/click onto the video stage underneath.
    let capsule_w = (stage_rect.width() - 36.0).clamp(320.0, 800.0);
    let capsule_rect = Rect::from_min_max(
        Pos2::new(stage_rect.center().x - capsule_w * 0.5, stage_rect.bottom() - 92.0),
        Pos2::new(stage_rect.center().x + capsule_w * 0.5, stage_rect.bottom()),
    );
    if is_open
        && ctx.input(|i| i.pointer.primary_pressed())
        && let Some(ptr) = ctx.input(|i| i.pointer.interact_pos())
        && !area_resp.response.rect.contains(ptr)
        && !capsule_rect.contains(ptr)
    {
        state.active_popover = None;
        state.ui.suppress_next_stage_click = true;
    }
}

/// Speed Popover.
fn render_speed_popover(state: &mut PlayerState, ui: &mut egui::Ui, tokens: &ThemeTokens) {
    let modified = (state.speed - 1.0).abs() > 0.02;
    let w = ui.available_width();
    let title = state.i18n.tr("tip_speed").to_string();
    let hold_hint = state.i18n.tr("speed_hold_hint").to_string();
    let reset_lbl = state.i18n.tr("action_reset_default").to_string();

    ui.allocate_ui_with_layout(
        Vec2::new(w, 26.0),
        Layout::left_to_right(Align::Center),
        |ui| {
            ui.label(
                egui::RichText::new(&title)
                    .font(font_semibold(FONT_SM))
                    .color(tokens.fg_secondary),
            );
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ui.label(
                    egui::RichText::new(format!("{:.2}x", state.speed))
                        .font(font_mono_semibold(16.0))
                        .color(if modified {
                            tokens.accent_hdr
                        } else {
                            tokens.fg_primary
                        }),
                );
            });
        },
    );
    let div_y = ui.cursor().top();
    ui.painter().line_segment(
        [
            Pos2::new(ui.cursor().left(), div_y),
            Pos2::new(ui.cursor().left() + w, div_y),
        ],
        Stroke::new(1.0, tokens.border_subtle),
    );
    ui.add_space(2.0);

    // `−0.1` + Slider + `+0.1` (0.05 grid snap, quiet continuous drag)
    ui.allocate_ui_with_layout(
        Vec2::new(w, 26.0),
        Layout::left_to_right(Align::Center),
        |ui| {
            ui.spacing_mut().item_spacing.x = 8.0;
            if speed_step_btn(ui, "−0.1", tokens).clicked() {
                state.set_speed(state.speed - 0.1);
            }
            let slider_w = (w - 40.0 * 2.0 - 16.0).max(80.0);
            let mut spd = state.speed as f32;
            if clickable_slider_bar(ui, &mut spd, 0.25, 4.0, 0.05, modified, slider_w, tokens) {
                state.set_speed_quiet(f64::from(spd));
            }
            if speed_step_btn(ui, "+0.1", tokens).clicked() {
                state.set_speed(state.speed + 0.1);
            }
        },
    );

    // 4×2 8-preset grid (`66×28`, labels `0.5x / 0.75x / 1x / 1.25x / 1.5x / 2x / 2.5x / 3x`)
    let chip_w = ((w - 6.0 * 3.0) / 4.0).floor().max(52.0);
    for row in SPEED_PRESETS.chunks(4) {
        ui.allocate_ui_with_layout(
            Vec2::new(w, 28.0),
            Layout::left_to_right(Align::Center),
            |ui| {
                ui.spacing_mut().item_spacing.x = 6.0;
                for &rate in row {
                    let active = (state.speed - rate).abs() < 0.02;
                    let (r, resp) = ui.allocate_exact_size(Vec2::new(chip_w, 28.0), Sense::click());
                    let bg = if active {
                        tokens.accent_primary
                    } else if resp.is_pointer_button_down_on() {
                        tokens.row_pressed
                    } else if resp.hovered() {
                        tokens.control_hover
                    } else {
                        tokens.control_fill
                    };
                    let border = if active {
                        tokens.selected_row_border
                    } else if resp.hovered() {
                        tokens.border_control_hover
                    } else {
                        tokens.border_control
                    };
                    ui.painter().rect_filled(r, CornerRadius::same(7), bg);
                    ui.painter().rect_stroke(
                        r,
                        CornerRadius::same(7),
                        Stroke::new(1.0, border),
                        StrokeKind::Inside,
                    );
                    let lbl = if (rate - rate.round()).abs() < 0.001 {
                        format!("{:.0}x", rate)
                    } else {
                        format!("{rate}x")
                    };
                    let chip_font = if active {
                        font_mono_semibold(FONT_SM)
                    } else {
                        FontId::monospace(FONT_SM)
                    };
                    paint_text_centered_y(
                        ui,
                        ui.painter(),
                        r.center().x,
                        r.center().y,
                        Align::Center,
                        &lbl,
                        chip_font,
                        if active {
                            tokens.fg_inverse
                        } else if resp.hovered() {
                            tokens.fg_primary
                        } else {
                            tokens.fg_secondary
                        },
                    );
                    if resp.hovered() {
                        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                    }
                    if resp.clicked() {
                        state.set_speed(rate);
                    }
                }
            },
        );
    }

    if popover_footer_bar_i18n(ui, &hold_hint, &reset_lbl, modified, tokens) {
        state.set_speed_quiet(1.0);
        let msg = state.i18n.tr("hud_speed_reset").to_string();
        state.show_toast(msg);
    }
}

fn speed_step_btn(ui: &mut egui::Ui, label: &str, tokens: &ThemeTokens) -> egui::Response {
    let (r, resp) = ui.allocate_exact_size(Vec2::new(40.0, 24.0), Sense::click());
    let bg = if resp.is_pointer_button_down_on() {
        tokens.control_pressed
    } else if resp.hovered() {
        tokens.control_hover
    } else {
        tokens.control_fill
    };
    ui.painter().rect_filled(r, CornerRadius::same(6), bg);
    ui.painter().rect_stroke(
        r,
        CornerRadius::same(6),
        Stroke::new(
            1.0,
            if resp.hovered() {
                tokens.border_control_hover
            } else {
                tokens.border_control
            },
        ),
        StrokeKind::Inside,
    );
    paint_text_centered_y(
        ui,
        ui.painter(),
        r.center().x,
        r.center().y,
        Align::Center,
        label,
        FontId::monospace(FONT_XS),
        tokens.fg_primary,
    );
    if resp.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    resp
}

/// Video Popover.
fn render_video_popover(
    state: &mut PlayerState,
    ui: &mut egui::Ui,
    ctx: &egui::Context,
    stage_rect: Rect,
    tokens: &ThemeTokens,
) {
    let tab_pic = state.i18n.tr("video_tab_picture").to_string();
    let tab_col = state.i18n.tr("video_tab_color").to_string();
    if let Some(tab) = pill_tabs_full(
        ui,
        "video_pop_tabs",
        &[tab_pic.as_str(), tab_col.as_str()],
        Some(state.ui.video_tab),
        tokens,
    ) {
        state.ui.video_tab = tab;
    }

    let tab_alpha = crate::components::motion::animate_tab_reveal(
        ctx,
        "candy_video_tab_reveal",
        state.ui.video_tab as u64,
        150.0,
    );
    let body_h = 224.0f32.min((stage_rect.height() - 250.0).max(120.0));
    ScrollArea::vertical()
        .id_salt("video_pop_body")
        .min_scrolled_height(body_h)
        .max_height(body_h)
        .auto_shrink([false, false])
        .show(ui, |ui| {
            ui.multiply_opacity(tab_alpha);
            ui.set_width(ui.available_width());
            ui.spacing_mut().item_spacing.y = 0.0;

            if state.ui.video_tab == 0 {
                let lbl_scene = state.i18n.tr("video_scene").to_string();
                let sc_orig = state.i18n.tr("video_scene_original").to_string();
                let sc_cin = state.i18n.tr("video_scene_cinema").to_string();
                let sc_ani = state.i18n.tr("video_scene_anime4k").to_string();
                popover_divider_row(ui, &lbl_scene, false, tokens, |ui| {
                    if let Some(idx) = pill_group(
                        ui,
                        &[sc_orig.as_str(), sc_cin.as_str(), sc_ani.as_str()],
                        Some(state.ui.video_scene_mode),
                        tokens,
                    ) {
                        state.ui.video_scene_mode = idx;
                        state.apply_engine_smart_policy();
                        state.show_toast(format!(
                            "{lbl_scene} · {}",
                            [&sc_orig, &sc_cin, &sc_ani][idx]
                        ));
                    }
                });

                let lbl_aspect = state.i18n.tr("video_aspect").to_string();
                let opt_orig = state.i18n.tr("opt_original").to_string();
                let aspects = ["auto", "16:9", "4:3", "21:9"];
                let aspect_idx = aspects
                    .iter()
                    .position(|a| *a == state.video_tune.aspect)
                    .unwrap_or(0);
                popover_divider_row(ui, &lbl_aspect, false, tokens, |ui| {
                    if let Some(i) = pill_group(
                        ui,
                        &[opt_orig.as_str(), "16:9", "4:3", "21:9"],
                        Some(aspect_idx),
                        tokens,
                    ) {
                        state.video_tune.aspect = aspects[i].to_string();
                        state.apply_video_tune();
                    }
                });

                let lbl_fill = state.i18n.tr("video_fill").to_string();
                let fill_contain = state.i18n.tr("video_fill_contain").to_string();
                let fill_cover = state.i18n.tr("video_fill_cover").to_string();
                let fill_stretch = state.i18n.tr("video_fill_stretch").to_string();
                popover_divider_row(ui, &lbl_fill, false, tokens, |ui| {
                    if let Some(i) = pill_group(
                        ui,
                        &[
                            fill_contain.as_str(),
                            fill_cover.as_str(),
                            fill_stretch.as_str(),
                        ],
                        Some(state.ui.video_fit_mode),
                        tokens,
                    ) {
                        state.ui.video_fit_mode = i;
                        match i {
                            0 => {
                                let _ = state.engine.set_property_str("panscan", "0");
                                let _ = state.engine.set_property_str("keepaspect", "yes");
                            }
                            1 => {
                                let _ = state.engine.set_property_str("panscan", "1");
                                let _ = state.engine.set_property_str("keepaspect", "yes");
                            }
                            _ => {
                                let _ = state.engine.set_property_str("panscan", "0");
                                let _ = state.engine.set_property_str("keepaspect", "no");
                            }
                        }
                    }
                });

                let lbl_win_fit = state.i18n.tr("video_win_fit").to_string();
                let win_keep = state.i18n.tr("video_win_keep").to_string();
                let win_vid = state.i18n.tr("video_win_video").to_string();
                let win_asp = state.i18n.tr("video_win_aspect").to_string();
                let win_fit_idx = match state.settings.general.open_window_behavior {
                    OpenWindowBehavior::KeepWindow => 0,
                    OpenWindowBehavior::FitVideo => 1,
                    OpenWindowBehavior::FitAspect => 2,
                };
                popover_divider_row(ui, &lbl_win_fit, false, tokens, |ui| {
                    if let Some(i) = pill_group(
                        ui,
                        &[win_keep.as_str(), win_vid.as_str(), win_asp.as_str()],
                        Some(win_fit_idx),
                        tokens,
                    ) {
                        state.settings.general.open_window_behavior = match i {
                            0 => OpenWindowBehavior::KeepWindow,
                            1 => OpenWindowBehavior::FitVideo,
                            _ => OpenWindowBehavior::FitAspect,
                        };
                        state.save_settings();
                        state.request_auto_fit_video();
                        let hud_key = match i {
                            0 => "hud_win_keep",
                            1 => "hud_win_video",
                            _ => "hud_win_aspect",
                        };
                        let msg = state.i18n.tr(hud_key).to_string();
                        state.show_toast(msg);
                    }
                });

                let lbl_win_sz = state.i18n.tr("window_size").to_string();
                popover_divider_row(ui, &lbl_win_sz, false, tokens, |ui| {
                    if let Some(i) = pill_group(
                        ui,
                        &["0.5x", "1.0x", "1.5x", "2.0x"],
                        state.ui.window_scale_preset,
                        tokens,
                    ) {
                        state.apply_window_scale_preset(ctx, i);
                    }
                });

                let lbl_transform = state.i18n.tr("video_transform").to_string();
                popover_divider_row(ui, &lbl_transform, true, tokens, |ui| {
                    Frame::new()
                        .fill(tokens.pill_track)
                        .stroke(Stroke::new(1.0, tokens.border_subtle))
                        .corner_radius(CornerRadius::same(8))
                        .inner_margin(Margin::same(2))
                        .show(ui, |ui| {
                            ui.spacing_mut().item_spacing.x = 2.0;
                            let seg_btn = |ui: &mut egui::Ui,
                                           icons: &mut IconAtlas,
                                           kind: IconKind,
                                           active: bool|
                             -> egui::Response {
                                let (r, resp) =
                                    ui.allocate_exact_size(Vec2::new(28.0, 24.0), Sense::click());
                                if active {
                                    ui.painter().rect_filled(
                                        r,
                                        CornerRadius::same(6),
                                        tokens.accent_hdr_bg,
                                    );
                                    ui.painter().rect_stroke(
                                        r,
                                        CornerRadius::same(6),
                                        Stroke::new(1.0, tokens.accent_hdr_border),
                                        StrokeKind::Inside,
                                    );
                                } else if resp.hovered() {
                                    ui.painter().rect_filled(
                                        r,
                                        CornerRadius::same(6),
                                        tokens.icon_hover,
                                    );
                                }
                                let fg = if active {
                                    tokens.accent_hdr
                                } else if resp.hovered() {
                                    tokens.fg_primary
                                } else {
                                    tokens.fg_secondary
                                };
                                paint_icon_in_rect(ui, icons, kind, r, 14.0, fg);
                                if resp.hovered() {
                                    ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                                }
                                resp
                            };

                            // Right-to-left emit order -> visually L->R: [RotateCcw][RotateCw] | [FlipH][FlipV]
                            if seg_btn(ui, &mut state.icons, IconKind::FlipV, state.video_tune.flip_v)
                                .clicked()
                            {
                                state.video_tune.flip_v = !state.video_tune.flip_v;
                                state.apply_video_tune();
                            }
                            if seg_btn(ui, &mut state.icons, IconKind::FlipH, state.video_tune.flip_h)
                                .clicked()
                            {
                                state.video_tune.flip_h = !state.video_tune.flip_h;
                                state.apply_video_tune();
                            }
                            let (dr, _) =
                                ui.allocate_exact_size(Vec2::new(5.0, 14.0), Sense::hover());
                            ui.painter().line_segment(
                                [
                                    Pos2::new(dr.center().x, dr.top()),
                                    Pos2::new(dr.center().x, dr.bottom()),
                                ],
                                Stroke::new(1.0, tokens.border_subtle),
                            );
                            let cw_active = matches!(state.video_tune.rotate_deg, 90 | 180);
                            if seg_btn(ui, &mut state.icons, IconKind::RotateCw, cw_active).clicked()
                            {
                                state.video_tune.rotate_deg =
                                    (state.video_tune.rotate_deg + 90) % 360;
                                state.apply_video_tune();
                                let deg = state.video_tune.rotate_deg.to_string();
                                let msg =
                                    state.i18n.tr_fmt("hud_rotate_cw_fmt", &[("deg", &deg)]);
                                state.show_toast(msg);
                            }
                            let ccw_active = state.video_tune.rotate_deg == 270;
                            if seg_btn(ui, &mut state.icons, IconKind::RotateCcw, ccw_active)
                                .clicked()
                            {
                                state.video_tune.rotate_deg =
                                    (state.video_tune.rotate_deg + 270) % 360;
                                state.apply_video_tune();
                                let deg = state.video_tune.rotate_deg.to_string();
                                let msg =
                                    state.i18n.tr_fmt("hud_rotate_ccw_fmt", &[("deg", &deg)]);
                                state.show_toast(msg);
                            }
                        });
                });
            } else {
                ui.add_space(6.0);
                ui.spacing_mut().item_spacing.y = 12.0;
                let lbl_bri = state.i18n.tr("color_brightness").to_string();
                let lbl_con = state.i18n.tr("color_contrast").to_string();
                let lbl_sat = state.i18n.tr("color_saturation").to_string();
                let lbl_hue = state.i18n.tr("color_hue").to_string();
                let lbl_gam = state.i18n.tr("color_gamma").to_string();
                let mut changed = false;
                changed |= tune_slider_row_with_reset(
                    ui,
                    &lbl_bri,
                    &mut state.video_tune.brightness,
                    -50,
                    50,
                    "",
                    tokens,
                );
                changed |= tune_slider_row_with_reset(
                    ui,
                    &lbl_con,
                    &mut state.video_tune.contrast,
                    -50,
                    50,
                    "",
                    tokens,
                );
                changed |= tune_slider_row_with_reset(
                    ui,
                    &lbl_sat,
                    &mut state.video_tune.saturation,
                    -50,
                    50,
                    "",
                    tokens,
                );
                changed |= tune_slider_row_with_reset(
                    ui,
                    &lbl_hue,
                    &mut state.video_tune.hue,
                    -180,
                    180,
                    "°",
                    tokens,
                );
                changed |= tune_slider_row_with_reset(
                    ui,
                    &lbl_gam,
                    &mut state.video_tune.gamma,
                    -50,
                    50,
                    "",
                    tokens,
                );
                if changed {
                    state.apply_video_tune();
                }
            }
        });

    let color_dirty = state.video_tune.brightness != 0
        || state.video_tune.contrast != 0
        || state.video_tune.saturation != 0
        || state.video_tune.hue != 0
        || state.video_tune.gamma != 0;
    let pic_dirty = state.video_tune.rotate_deg != 0
        || state.video_tune.flip_h
        || state.video_tune.flip_v
        || state.video_tune.aspect != "auto"
        || state.ui.video_scene_mode != 0
        || state.ui.video_fit_mode != 0;
    let dirty = color_dirty || pic_dirty;

    let hint = if state.ui.video_tab == 0 {
        let mut s = if state.video_tune.rotate_deg == 0 {
            state.i18n.tr("video_rot_default").to_string()
        } else {
            format!("{}°", state.video_tune.rotate_deg)
        };
        if state.video_tune.flip_h {
            s.push_str(state.i18n.tr("video_flip_h_tag"));
        }
        if state.video_tune.flip_v {
            s.push_str(state.i18n.tr("video_flip_v_tag"));
        }
        s
    } else if color_dirty {
        state.i18n.tr("video_color_modified").to_string()
    } else {
        state.i18n.tr("video_color_default").to_string()
    };
    let reset_lbl = state.i18n.tr("action_reset_default").to_string();

    if popover_footer_bar_i18n(ui, &hint, &reset_lbl, dirty, tokens) {
        state.video_tune = VideoTuneState::default();
        state.ui.video_scene_mode = 0;
        state.ui.video_fit_mode = 0;
        state.ui.window_scale_preset = None;
        let _ = state.engine.set_property_str("panscan", "0");
        let _ = state.engine.set_property_str("keepaspect", "yes");
        state.apply_video_tune();
        state.apply_engine_smart_policy();
        let msg = state.i18n.tr("hud_video_reset").to_string();
        state.show_toast(msg);
    }
}

/// Audio Popover.
fn render_audio_popover(
    state: &mut PlayerState,
    ui: &mut egui::Ui,
    ctx: &egui::Context,
    stage_rect: Rect,
    tokens: &ThemeTokens,
) {
    let tab_trk = state.i18n.tr("audio_tracks").to_string();
    let tab_tune = state.i18n.tr("audio_tune").to_string();
    if let Some(tab) = pill_tabs_full(
        ui,
        "audio_pop_tabs",
        &[tab_trk.as_str(), tab_tune.as_str()],
        Some(state.ui.audio_tab),
        tokens,
    ) {
        state.ui.audio_tab = tab;
    }

    let tab_alpha = crate::components::motion::animate_tab_reveal(
        ctx,
        "candy_audio_tab_reveal",
        state.ui.audio_tab as u64,
        150.0,
    );
    let body_h = 224.0f32.min((stage_rect.height() - 250.0).max(120.0));
    if state.ui.audio_tab == 0 {
        // Tab 1 renders `body_h` + `8px` gap + `34px` footer (`body_h + 42`);
        // Tab 0 renders `list_h` + `8px` gap + `32px` add button -> `body_h + 2` matches cleanly.
        let list_h = (body_h + 2.0).max(80.0);
        let default_active_msg = state.i18n.tr("audio_default_track_active").to_string();
        let badge_ext = state.i18n.tr("badge_external").to_string();
        let badge_emb = state.i18n.tr("badge_embedded").to_string();
        let add_ext_lbl = state.i18n.tr("audio_add_ext").to_string();

        ScrollArea::vertical()
            .id_salt("audio_tracks_scroll")
            .min_scrolled_height(list_h)
            .max_height(list_h)
            .auto_shrink([false, false])
            .show(ui, |ui| {
                ui.multiply_opacity(tab_alpha);
                ui.set_width(ui.available_width());
                ui.spacing_mut().item_spacing.y = 4.0;
                let tracks = state.telemetry.audio_tracks.clone();
                if tracks.is_empty() {
                    let (r, _) =
                        ui.allocate_exact_size(Vec2::new(ui.available_width(), list_h), Sense::hover());
                    paint_text_centered_y(
                        ui,
                        ui.painter(),
                        r.center().x,
                        r.center().y,
                        Align::Center,
                        &default_active_msg,
                        FontId::proportional(FONT_SM),
                        tokens.fg_muted,
                    );
                } else {
                    let active_aud = state.telemetry.active_audio_id;
                    for t in tracks {
                        let sub = if !t.meta_summary.is_empty() {
                            Some(t.meta_summary.as_str())
                        } else {
                            t.lang.as_deref()
                        };
                        let badge = if t.is_external {
                            badge_ext.as_str()
                        } else {
                            badge_emb.as_str()
                        };
                        if selectable_track_row(
                            ui,
                            &t.title,
                            sub,
                            Some((badge, t.is_external)),
                            active_aud == Some(t.id),
                            tokens,
                        )
                        .clicked()
                        {
                            let _ = state.engine.select_audio_track(t.id);
                        }
                    }
                }
            });

        // Pinned outside ScrollArea (pinned footer)
        if dashed_add_button(ui, &add_ext_lbl, tokens).clicked() {
            state.open_external_audio_dialog(ctx);
        }
    } else {
        ScrollArea::vertical()
            .id_salt("audio_tune_scroll")
            .min_scrolled_height(body_h)
            .max_height(body_h)
            .auto_shrink([false, false])
            .show(ui, |ui| {
                ui.multiply_opacity(tab_alpha);
                ui.set_width(ui.available_width());
                ui.spacing_mut().item_spacing.y = 0.0;

                let lbl_dev = state.i18n.tr("audio_output_device").to_string();
                let opt_def = state.i18n.tr("opt_default").to_string();
                let opt_hp = state.i18n.tr("opt_headphones").to_string();
                let dev_idx = AUDIO_DEV_KEYS
                    .iter()
                    .position(|k| *k == state.settings.av.audio_device.as_str())
                    .unwrap_or(0);
                popover_divider_row(ui, &lbl_dev, false, tokens, |ui| {
                    if let Some(i) = pill_group(
                        ui,
                        &[opt_def.as_str(), "HDMI", "USB DAC", opt_hp.as_str()],
                        Some(dev_idx),
                        tokens,
                    ) {
                        state.settings.av.audio_device = AUDIO_DEV_KEYS[i].to_string();
                        state.apply_engine_smart_policy();
                        state.save_settings();
                    }
                });

                let lbl_scene = state.i18n.tr("audio_scene").to_string();
                let sc_orig = state.i18n.tr("audio_scene_original").to_string();
                let sc_voice = state.i18n.tr("audio_scene_clear_voice").to_string();
                let sc_night = state.i18n.tr("audio_scene_late_night").to_string();
                popover_divider_row(ui, &lbl_scene, false, tokens, |ui| {
                    if let Some(i) = pill_group(
                        ui,
                        &[sc_orig.as_str(), sc_voice.as_str(), sc_night.as_str()],
                        Some(state.ui.audio_scene_mode),
                        tokens,
                    ) {
                        state.ui.audio_scene_mode = i;
                        state.apply_engine_smart_policy();
                    }
                });

                let lbl_delay = state.i18n.tr("audio_delay").to_string();
                popover_divider_row(ui, &lbl_delay, false, tokens, |ui| {
                    ui.spacing_mut().item_spacing.x = 6.0;
                    if speed_step_btn(ui, "+50", tokens).clicked() {
                        state.ui.audio_delay_ms = (state.ui.audio_delay_ms + 50).min(5000);
                        let _ = state.engine.set_property_str(
                            "audio-delay",
                            &format!("{:.3}", f64::from(state.ui.audio_delay_ms) / 1000.0),
                        );
                    }
                    let modified = state.ui.audio_delay_ms != 0;
                    let (vr, vresp) = ui.allocate_exact_size(
                        Vec2::new(56.0, 22.0),
                        if modified {
                            Sense::click()
                        } else {
                            Sense::hover()
                        },
                    );
                    if modified {
                        ui.painter().rect_filled(
                            vr,
                            CornerRadius::same(5),
                            if vresp.hovered() {
                                tokens.accent_hdr_border
                            } else {
                                tokens.accent_hdr_bg
                            },
                        );
                        if vresp.hovered() {
                            ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                        }
                        if vresp.clicked() {
                            state.ui.audio_delay_ms = 0;
                            let _ = state.engine.set_property_str("audio-delay", "0");
                            let msg = state.i18n.tr("hud_audio_delay_reset").to_string();
                            state.show_toast(msg);
                        }
                    }
                    let delay_txt = format!("{:+}ms", state.ui.audio_delay_ms);
                    paint_text_centered_y(
                        ui,
                        ui.painter(),
                        vr.center().x,
                        vr.center().y,
                        Align::Center,
                        &delay_txt,
                        FontId::monospace(FONT_XS),
                        if modified {
                            tokens.accent_hdr
                        } else {
                            tokens.fg_muted
                        },
                    );
                    if speed_step_btn(ui, "−50", tokens).clicked() {
                        state.ui.audio_delay_ms = (state.ui.audio_delay_ms - 50).max(-5000);
                        let _ = state.engine.set_property_str(
                            "audio-delay",
                            &format!("{:.3}", f64::from(state.ui.audio_delay_ms) / 1000.0),
                        );
                    }
                });

                let lbl_ch = state.i18n.tr("audio_channels").to_string();
                let ch_auto = state.i18n.tr("opt_auto").to_string();
                let ch_st = state.i18n.tr("audio_ch_stereo").to_string();
                let ch_mono = state.i18n.tr("audio_ch_mono").to_string();
                const CH_MODES: [usize; 4] = [0, 1, 5, 2];
                let ch_sel = CH_MODES
                    .iter()
                    .position(|&m| m == state.ui.audio_channel_mode)
                    .unwrap_or(0);
                popover_divider_row(ui, &lbl_ch, false, tokens, |ui| {
                    if let Some(i) = pill_group(
                        ui,
                        &[ch_auto.as_str(), ch_st.as_str(), "5.1", ch_mono.as_str()],
                        Some(ch_sel),
                        tokens,
                    ) {
                        state.ui.audio_channel_mode = CH_MODES[i];
                        state.apply_engine_smart_policy();
                    }
                });

                let pure_audio = state.stage_mode == StageMode::Audio;
                let lbl_aonly = state.i18n.tr("audio_only_mode").to_string();
                popover_divider_row_ex(ui, &lbl_aonly, pure_audio, true, tokens, |ui| {
                    let mut on = state.audio_only_mode;
                    if toggle_switch_ex(ui, &mut on, pure_audio, tokens).clicked() {
                        state.set_audio_only_mode(on);
                    }
                });
            });

        let dirty = state.ui.audio_scene_mode != 0
            || state.ui.audio_delay_ms != 0
            || state.ui.audio_channel_mode != 0
            || state.audio_only_mode;
        let scene_name = match state.ui.audio_scene_mode {
            1 => state.i18n.tr("audio_scene_clear_voice"),
            2 => state.i18n.tr("audio_scene_late_night"),
            _ => state.i18n.tr("audio_scene_original"),
        };
        let ms_str = state.ui.audio_delay_ms.to_string();
        let hint = state
            .i18n
            .tr_fmt("audio_summary_fmt", &[("scene", scene_name), ("ms", &ms_str)]);
        let reset_lbl = state.i18n.tr("action_reset_default").to_string();
        if popover_footer_bar_i18n(ui, &hint, &reset_lbl, dirty, tokens) {
            state.ui.audio_scene_mode = 0;
            state.ui.audio_delay_ms = 0;
            state.ui.audio_channel_mode = 0;
            if state.audio_only_mode {
                state.set_audio_only_mode(false);
            }
            let _ = state.engine.set_property_str("audio-delay", "0");
            state.apply_engine_smart_policy();
            let msg = state.i18n.tr("hud_audio_reset").to_string();
            state.show_toast(msg);
        }
    }
}

/// Subtitle Popover.
fn render_subtitle_popover(
    state: &mut PlayerState,
    ui: &mut egui::Ui,
    ctx: &egui::Context,
    stage_rect: Rect,
    tokens: &ThemeTokens,
) {
    let tab_sub = state.i18n.tr("sub_tracks").to_string();
    let tab_tune = state.i18n.tr("sub_tune").to_string();
    if let Some(tab) = pill_tabs_full(
        ui,
        "sub_pop_tabs",
        &[tab_sub.as_str(), tab_tune.as_str()],
        Some(state.ui.sub_tab),
        tokens,
    ) {
        state.ui.sub_tab = tab;
    }

    let tab_alpha = crate::components::motion::animate_tab_reveal(
        ctx,
        "candy_sub_tab_reveal",
        state.ui.sub_tab as u64,
        150.0,
    );
    let body_h = 264.0f32.min((stage_rect.height() - 230.0).max(130.0));
    if state.ui.sub_tab == 0 {
        let tracks = state.telemetry.sub_tracks.clone();
        let active_sub = state.telemetry.active_sub_id;
        let has_secondary = tracks.len() >= 2;
        // Tab 1 height = `body_h + 42`; Tab 0 = `list_h + (44 if secondary) + 40`.
        let footer_reserve = if has_secondary { 44.0 } else { 0.0 };
        let list_h = (body_h + 2.0 - footer_reserve).max(76.0);
        let sub_off_lbl = state.i18n.tr("sub_off").to_string();
        let badge_ext = state.i18n.tr("badge_external").to_string();
        let badge_emb = state.i18n.tr("badge_embedded").to_string();
        let add_ext_lbl = state.i18n.tr("sub_add_ext").to_string();

        ScrollArea::vertical()
            .id_salt("sub_tracks_scroll")
            .min_scrolled_height(list_h)
            .max_height(list_h)
            .auto_shrink([false, false])
            .show(ui, |ui| {
                ui.multiply_opacity(tab_alpha);
                ui.set_width(ui.available_width());
                ui.spacing_mut().item_spacing.y = 4.0;
                if selectable_track_row(ui, &sub_off_lbl, None, None, active_sub.is_none(), tokens)
                    .clicked()
                {
                    state.ui.secondary_sub_id = None;
                    let _ = state.engine.select_subtitles(None, None);
                }
                for t in &tracks {
                    let badge = if t.is_external {
                        badge_ext.as_str()
                    } else if !t.short_tag.is_empty() {
                        t.short_tag.as_str()
                    } else if !t.meta_summary.is_empty() {
                        t.meta_summary.as_str()
                    } else {
                        badge_emb.as_str()
                    };
                    let sub_meta = if !t.meta_summary.is_empty() && t.meta_summary != badge {
                        Some(t.meta_summary.as_str())
                    } else {
                        t.lang.as_deref()
                    };
                    if selectable_track_row(
                        ui,
                        &t.title,
                        sub_meta,
                        Some((badge, t.is_external)),
                        active_sub == Some(t.id),
                        tokens,
                    )
                    .clicked()
                    {
                        if state.ui.secondary_sub_id == Some(t.id) {
                            state.ui.secondary_sub_id = None;
                        }
                        let _ = state
                            .engine
                            .select_subtitles(Some(t.id), state.ui.secondary_sub_id);
                    }
                }
            });

        // Second Subtitle cycle row (`sub_popover.rs:103-155`) when >= 2 tracks
        if has_secondary {
            let lbl_sec = state.i18n.tr("sub_secondary").to_string();
            let opt_none = state.i18n.tr("opt_none").to_string();
            let sec_active = state.ui.secondary_sub_id.is_some();
            let raw_sec_label = state
                .ui
                .secondary_sub_id
                .and_then(|sid| tracks.iter().find(|t| t.id == sid).map(|t| t.title.clone()))
                .unwrap_or(opt_none);
            popover_divider_row(ui, &lbl_sec, true, tokens, |ui| {
                let cur_sec_label = truncate_text_to_width(
                    ui,
                    &raw_sec_label,
                    FontId::proportional(FONT_SM),
                    150.0,
                );
                let tone = if sec_active {
                    ButtonTone::Amber
                } else {
                    ButtonTone::Normal
                };
                if secondary_button(ui, &cur_sec_label, tone, false, tokens).clicked() {
                    let ids: Vec<Option<i64>> = std::iter::once(None)
                        .chain(
                            tracks
                                .iter()
                                .filter(|t| Some(t.id) != active_sub)
                                .map(|t| Some(t.id)),
                        )
                        .collect();
                    let cur_pos = ids
                        .iter()
                        .position(|id| *id == state.ui.secondary_sub_id)
                        .unwrap_or(0);
                    let next = ids[(cur_pos + 1) % ids.len()];
                    state.ui.secondary_sub_id = next;
                    let _ = state.engine.select_subtitles(active_sub, next);
                }
            });
        }

        // Pinned outside ScrollArea (pinned footer)
        if dashed_add_button(ui, &add_ext_lbl, tokens).clicked() {
            state.open_external_subtitle_dialog(ctx);
        }
    } else {
        let active_sub_kind = state
            .telemetry
            .active_sub_id
            .and_then(|sid| {
                state
                    .telemetry
                    .sub_tracks
                    .iter()
                    .find(|t| t.id == sid)
                    .and_then(|t| t.sub_kind)
            })
            .unwrap_or(candy_core::state::SubtitleTrackKind::SrtOrVtt);
        let caps = candy_core::subtitle::font_stack::capabilities_for_track(active_sub_kind);
        let can_style = caps.can_edit_font_and_color;
        let can_scale = caps.can_adjust_position_scale_delay;

        ScrollArea::vertical()
            .id_salt("sub_tune_scroll")
            .min_scrolled_height(body_h)
            .max_height(body_h)
            .auto_shrink([false, false])
            .show(ui, |ui| {
                ui.multiply_opacity(tab_alpha);
                ui.set_width(ui.available_width());
                ui.spacing_mut().item_spacing.y = 0.0;

                if let Some(notice) = caps.notice_zh {
                    let notice_w = (ui.available_width() - 2.0).max(120.0);
                    Frame::new()
                        .fill(tokens.accent_hdr_bg)
                        .stroke(Stroke::new(1.0, tokens.accent_hdr_border))
                        .corner_radius(CornerRadius::same(7))
                        .inner_margin(Margin::same(7))
                        .outer_margin(Margin::symmetric(1, 0))
                        .show(ui, |ui| {
                            ui.set_width((notice_w - 14.0).max(100.0));
                            ui.label(
                                egui::RichText::new(notice)
                                    .size(FONT_XS)
                                    .color(tokens.fg_secondary),
                            );
                        });
                    ui.add_space(6.0);
                }

                let lbl_font = state.i18n.tr("sub_font").to_string();
                let f_auto = state.i18n.tr("sub_font_auto").to_string();
                let f_sans = state.i18n.tr("sub_font_sans").to_string();
                let f_kai = state.i18n.tr("sub_font_kai").to_string();
                let f_serif = state.i18n.tr("sub_font_serif").to_string();
                let f_mono = state.i18n.tr("sub_font_mono").to_string();
                let font_idx = SUB_FONT_KEYS
                    .iter()
                    .position(|k| *k == state.settings.av.subtitle_font_preset.as_str())
                    .unwrap_or(0);
                popover_divider_row_ex(ui, &lbl_font, !can_style, false, tokens, |ui| {
                    if let Some(i) = pill_group_ex(
                        ui,
                        &[
                            f_auto.as_str(),
                            f_sans.as_str(),
                            f_kai.as_str(),
                            f_serif.as_str(),
                            f_mono.as_str(),
                        ],
                        Some(font_idx),
                        !can_style,
                        tokens,
                    ) {
                        state.settings.av.subtitle_font_preset = SUB_FONT_KEYS[i].to_string();
                        state.apply_engine_smart_policy();
                        state.save_settings();
                    }
                });

                let lbl_sz = state.i18n.tr("sub_size").to_string();
                popover_divider_row_ex(ui, &lbl_sz, !can_scale, false, tokens, |ui| {
                    ui.spacing_mut().item_spacing.x = 8.0;
                    let sz_px = (state.sub_scale * 20.0).round() as i32;
                    ui.label(
                        egui::RichText::new(format!("{sz_px}px"))
                            .size(FONT_XS)
                            .monospace()
                            .color(if can_scale {
                                tokens.fg_secondary
                            } else {
                                tokens.fg_secondary.gamma_multiply(0.42)
                            }),
                    );
                    let mut sz = (state.sub_scale * 20.0) as f32;
                    if crate::components::widgets::clickable_slider_bar_ex(
                        ui,
                        &mut sz,
                        14.0,
                        32.0,
                        1.0,
                        false,
                        !can_scale,
                        150.0,
                        tokens,
                    ) {
                        state.sub_scale = f64::from(sz) / 20.0;
                        state.settings.av.subtitle_font_size_px = sz.round() as u8;
                        state.apply_engine_smart_policy();
                        state.save_settings();
                    }
                });

                let lbl_col = state.i18n.tr("sub_color").to_string();
                popover_divider_row_ex(ui, &lbl_col, !can_style, false, tokens, |ui| {
                    ui.spacing_mut().item_spacing.x = 6.0;
                    let swatches: &[(&str, Color32)] = &[
                        ("#F8FAFC", Color32::from_rgb(0xF8, 0xFA, 0xFC)),
                        ("#F5D76E", Color32::from_rgb(0xF5, 0xD7, 0x6E)),
                        ("#89D8FF", Color32::from_rgb(0x89, 0xD8, 0xFF)),
                        ("#A8F0C6", Color32::from_rgb(0xA8, 0xF0, 0xC6)),
                        ("#FFB4C8", Color32::from_rgb(0xFF, 0xB4, 0xC8)),
                    ];
                    let alpha = if can_style { 1.0 } else { 0.38 };
                    for &(hex, col) in swatches.iter().rev() {
                        let active = state
                            .settings
                            .av
                            .subtitle_color_hex
                            .eq_ignore_ascii_case(hex)
                            || (hex == "#F8FAFC"
                                && state
                                    .settings
                                    .av
                                    .subtitle_color_hex
                                    .eq_ignore_ascii_case("#FFFFFF"));
                        let sense = if can_style {
                            Sense::click()
                        } else {
                            Sense::hover()
                        };
                        let (r, resp) = ui.allocate_exact_size(Vec2::splat(20.0), sense);
                        ui.painter()
                            .circle_filled(r.center(), 7.4, col.gamma_multiply(alpha));
                        if active {
                            ui.painter().circle_stroke(
                                r.center(),
                                8.8,
                                Stroke::new(1.5, tokens.accent_primary.gamma_multiply(alpha)),
                            );
                        }
                        if can_style && resp.hovered() {
                            ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                        }
                        if can_style && resp.clicked() {
                            state.settings.av.subtitle_color_hex = hex.to_string();
                            state.apply_engine_smart_policy();
                            state.save_settings();
                        }
                    }
                });

                let lbl_out = state.i18n.tr("sub_outline").to_string();
                popover_divider_row_ex(ui, &lbl_out, !can_style, false, tokens, |ui| {
                    if toggle_switch_ex(
                        ui,
                        &mut state.settings.av.subtitle_stroke,
                        !can_style,
                        tokens,
                    )
                    .clicked()
                    {
                        state.apply_engine_smart_policy();
                        state.save_settings();
                    }
                });

                let lbl_ass = state.i18n.tr("sub_override_ass").to_string();
                let ass_disabled = !caps.can_toggle_ass_override;
                popover_divider_row_ex(ui, &lbl_ass, ass_disabled, false, tokens, |ui| {
                    if toggle_switch_ex(
                        ui,
                        &mut state.settings.av.ass_override_default,
                        ass_disabled,
                        tokens,
                    )
                    .clicked()
                    {
                        state.apply_engine_smart_policy();
                        state.save_settings();
                    }
                });

                let lbl_pos = state.i18n.tr("sub_position").to_string();
                let pos_bot = state.i18n.tr("sub_pos_bottom").to_string();
                let pos_top = state.i18n.tr("sub_pos_top").to_string();
                popover_divider_row(ui, &lbl_pos, false, tokens, |ui| {
                    let pos_idx = usize::from(state.ui.sub_pos_top);
                    if let Some(i) =
                        pill_group(ui, &[pos_bot.as_str(), pos_top.as_str()], Some(pos_idx), tokens)
                    {
                        state.ui.sub_pos_top = i == 1;
                        let _ = state
                            .engine
                            .set_property_str("sub-pos", if i == 1 { "12" } else { "100" });
                    }
                });

                let lbl_delay = state.i18n.tr("sub_delay").to_string();
                popover_divider_row(ui, &lbl_delay, true, tokens, |ui| {
                    ui.spacing_mut().item_spacing.x = 6.0;
                    if speed_step_btn(ui, "+0.5", tokens).clicked() {
                        state.sub_delay_sec += 0.5;
                        let _ = state
                            .engine
                            .set_property_str("sub-delay", &format!("{:.1}", state.sub_delay_sec));
                    }
                    let modified = state.sub_delay_sec.abs() > 0.05;
                    let (vr, vresp) = ui.allocate_exact_size(
                        Vec2::new(50.0, 22.0),
                        if modified {
                            Sense::click()
                        } else {
                            Sense::hover()
                        },
                    );
                    if modified {
                        ui.painter().rect_filled(
                            vr,
                            CornerRadius::same(5),
                            if vresp.hovered() {
                                tokens.accent_hdr_border
                            } else {
                                tokens.accent_hdr_bg
                            },
                        );
                        if vresp.hovered() {
                            ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                        }
                        if vresp.clicked() {
                            state.sub_delay_sec = 0.0;
                            let _ = state.engine.set_property_str("sub-delay", "0");
                            let msg = state.i18n.tr("hud_sub_delay_reset").to_string();
                            state.show_toast(msg);
                        }
                    }
                    let delay_txt = format!("{:+.1}s", state.sub_delay_sec);
                    paint_text_centered_y(
                        ui,
                        ui.painter(),
                        vr.center().x,
                        vr.center().y,
                        Align::Center,
                        &delay_txt,
                        FontId::monospace(FONT_XS),
                        if modified {
                            tokens.accent_hdr
                        } else {
                            tokens.fg_muted
                        },
                    );
                    if speed_step_btn(ui, "−0.5", tokens).clicked() {
                        state.sub_delay_sec -= 0.5;
                        let _ = state
                            .engine
                            .set_property_str("sub-delay", &format!("{:.1}", state.sub_delay_sec));
                    }
                });
            });

        // Style footer ONLY on Tab 1 (`字幕调节`), style footer
        let default_color = state
            .settings
            .av
            .subtitle_color_hex
            .eq_ignore_ascii_case("#F8FAFC")
            || state
                .settings
                .av
                .subtitle_color_hex
                .eq_ignore_ascii_case("#FFFFFF");
        let dirty = (state.sub_scale - 1.0).abs() > 0.02
            || state.sub_delay_sec.abs() > 0.05
            || state.ui.sub_pos_top
            || state.settings.av.subtitle_font_preset != "default"
            || !default_color
            || !state.settings.av.subtitle_stroke
            || state.settings.av.ass_override_default;
        let sz_str = format!("{:.0}", state.sub_scale * 20.0);
        let delay_str = format!("{:+.1}", state.sub_delay_sec);
        let hint = state
            .i18n
            .tr_fmt("sub_summary_fmt", &[("size", &sz_str), ("delay", &delay_str)]);
        let reset_lbl = state.i18n.tr("action_reset_default").to_string();
        if popover_footer_bar_i18n(ui, &hint, &reset_lbl, dirty, tokens) {
            state.sub_scale = 1.0;
            state.sub_delay_sec = 0.0;
            state.ui.sub_pos_top = false;
            state.settings.av.subtitle_font_preset = "default".into();
            state.settings.av.subtitle_font_size_px = 20;
            state.settings.av.subtitle_color_hex = "#F8FAFC".into();
            state.settings.av.subtitle_stroke = true;
            state.settings.av.ass_override_default = false;
            let _ = state.engine.set_property_str("sub-delay", "0");
            let _ = state.engine.set_property_str("sub-pos", "100");
            state.apply_engine_smart_policy();
            state.save_settings();
            let msg = state.i18n.tr("hud_sub_reset").to_string();
            state.show_toast(msg);
        }
    }
}

/// Audio Lyrics Popover.
fn render_lyrics_popover(
    state: &mut PlayerState,
    ui: &mut egui::Ui,
    _ctx: &egui::Context,
    tokens: &ThemeTokens,
) {
    let w = ui.available_width();
    let title = state.i18n.tr("lyrics_panel").to_string();
    ui.allocate_ui_with_layout(
        Vec2::new(w, 24.0),
        Layout::left_to_right(Align::Center),
        |ui| {
            ui.label(
                egui::RichText::new(&title)
                    .font(font_semibold(FONT_MD))
                    .color(tokens.fg_primary),
            );
        },
    );
    let div_y = ui.cursor().top();
    ui.painter().line_segment(
        [
            Pos2::new(ui.cursor().left(), div_y),
            Pos2::new(ui.cursor().left() + w, div_y),
        ],
        Stroke::new(1.0, tokens.border_subtle),
    );

    ui.scope(|ui| {
        ui.spacing_mut().item_spacing.y = 0.0;
        let lbl_bi = state.i18n.tr("lyrics_bilingual").to_string();
        popover_divider_row(ui, &lbl_bi, false, tokens, |ui| {
            if toggle_switch_ex(
                ui,
                &mut state.settings.av.show_bilingual_lyric_translation,
                false,
                tokens,
            )
            .clicked()
            {
                state.save_settings();
            }
        });

        let lbl_off = state.i18n.tr("lyrics_offset").to_string();
        popover_divider_row(ui, &lbl_off, false, tokens, |ui| {
            ui.spacing_mut().item_spacing.x = 6.0;
            if speed_step_btn(ui, "+0.5", tokens).clicked() {
                state.ui.lyrics_offset_sec += 0.5;
            }
            let modified = state.ui.lyrics_offset_sec.abs() > 0.05;
            let (vr, vresp) = ui.allocate_exact_size(
                Vec2::new(50.0, 22.0),
                if modified {
                    Sense::click()
                } else {
                    Sense::hover()
                },
            );
            if modified {
                ui.painter().rect_filled(
                    vr,
                    CornerRadius::same(5),
                    if vresp.hovered() {
                        tokens.accent_hdr_border
                    } else {
                        tokens.accent_hdr_bg
                    },
                );
                if vresp.hovered() {
                    ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                }
                if vresp.clicked() {
                    state.ui.lyrics_offset_sec = 0.0;
                    let msg = state.i18n.tr("hud_lyrics_offset_reset").to_string();
                    state.show_toast(msg);
                }
            }
            let off_txt = format!("{:+.1}s", state.ui.lyrics_offset_sec);
            paint_text_centered_y(
                ui,
                ui.painter(),
                vr.center().x,
                vr.center().y,
                Align::Center,
                &off_txt,
                FontId::monospace(FONT_XS),
                if modified {
                    tokens.accent_hdr
                } else {
                    tokens.fg_muted
                },
            );
            if speed_step_btn(ui, "−0.5", tokens).clicked() {
                state.ui.lyrics_offset_sec -= 0.5;
            }
        });

        let lbl_fs = state.i18n.tr("lyrics_font_size").to_string();
        popover_divider_row(ui, &lbl_fs, true, tokens, |ui| {
            ui.spacing_mut().item_spacing.x = 8.0;
            ui.label(
                egui::RichText::new(format!("{}px", state.settings.av.lyric_font_size_px))
                    .size(FONT_XS)
                    .monospace()
                    .color(tokens.fg_secondary),
            );
            let mut sz = f32::from(state.settings.av.lyric_font_size_px);
            if clickable_slider_bar(ui, &mut sz, 16.0, 30.0, 1.0, false, 118.0, tokens) {
                state.settings.av.lyric_font_size_px = sz.round() as u8;
                state.save_settings();
            }
        });
    });

    let add_lrc = state.i18n.tr("lyrics_add_ext").to_string();
    if dashed_add_button(ui, &add_lrc, tokens).clicked() {
        state.load_external_lyrics_dialog();
    }

    let dirty = state.ui.lyrics_offset_sec.abs() > 0.05
        || state.settings.av.lyric_font_size_px != 22
        || !state.settings.av.show_bilingual_lyric_translation;
    let sz_str = state.settings.av.lyric_font_size_px.to_string();
    let off_str = format!("{:+.1}", state.ui.lyrics_offset_sec);
    let hint = state
        .i18n
        .tr_fmt("lyrics_summary_fmt", &[("size", &sz_str), ("offset", &off_str)]);
    let reset_lbl = state.i18n.tr("action_reset_default").to_string();
    if popover_footer_bar_i18n(ui, &hint, &reset_lbl, dirty, tokens) {
        state.ui.lyrics_offset_sec = 0.0;
        state.settings.av.lyric_font_size_px = 22;
        state.settings.av.show_bilingual_lyric_translation = true;
        state.save_settings();
        let msg = state.i18n.tr("hud_lyrics_reset").to_string();
        state.show_toast(msg);
    }
}

/// Tools Popover.
fn render_tools_popover(
    state: &mut PlayerState,
    ui: &mut egui::Ui,
    ctx: &egui::Context,
    stage_rect: Rect,
    tokens: &ThemeTokens,
) {
    let w = ui.available_width();
    let is_empty = state.stage_mode == StageMode::Empty;
    let is_audio = state.is_audio_stage();
    let is_video = !is_empty && !is_audio;
    let is_mini = stage_rect.width() < 640.0;
    let title = state.i18n.tr("tools_more").to_string();

    ui.allocate_ui_with_layout(
        Vec2::new(w, 24.0),
        Layout::left_to_right(Align::Center),
        |ui| {
            ui.label(
                egui::RichText::new(&title)
                    .font(font_semibold(FONT_MD))
                    .color(tokens.fg_primary),
            );
        },
    );
    let div_y = ui.cursor().top();
    ui.painter().line_segment(
        [
            Pos2::new(ui.cursor().left(), div_y),
            Pos2::new(ui.cursor().left() + w, div_y),
        ],
        Stroke::new(1.0, tokens.border_subtle),
    );

    let max_h = (stage_rect.height() - 180.0).max(160.0);
    ScrollArea::vertical()
        .id_salt("tools_pop_scroll")
        .max_height(max_h)
        .auto_shrink([false, true])
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.spacing_mut().item_spacing.y = 0.0;

            // Narrow-window Quick Controls (stacked label + 4 buttons so EN/JA never overflow 284px)
            if is_mini {
                let lbl_quick = state.i18n.tr("tools_quick_ctrl").to_string();
                let lbl_pic = state.i18n.tr("video_tab_picture").to_string();
                let lbl_aud = state.i18n.tr("audio_tracks").to_string();
                let lbl_sub = if is_audio {
                    state.i18n.tr("lyrics_panel").to_string()
                } else {
                    state.i18n.tr("sub_tracks").to_string()
                };
                let lbl_stop = state.i18n.tr("action_stop").to_string();
                ui.add_space(6.0);
                ui.label(
                    egui::RichText::new(&lbl_quick)
                        .size(FONT_SM)
                        .color(tokens.fg_secondary),
                );
                ui.add_space(6.0);
                ui.horizontal_wrapped(|ui| {
                    ui.spacing_mut().item_spacing = Vec2::new(5.0, 5.0);
                    if secondary_button(ui, &lbl_pic, ButtonTone::Normal, !is_video, tokens)
                        .clicked()
                    {
                        state.active_popover = Some(ActivePopover::Video);
                    }
                    if secondary_button(ui, &lbl_aud, ButtonTone::Normal, is_empty, tokens)
                        .clicked()
                    {
                        state.active_popover = Some(ActivePopover::Audio);
                    }
                    if secondary_button(ui, &lbl_sub, ButtonTone::Normal, is_empty, tokens)
                        .clicked()
                    {
                        state.active_popover = Some(if is_audio {
                            ActivePopover::Lyrics
                        } else {
                            ActivePopover::Subtitle
                        });
                    }
                    if secondary_button(ui, &lbl_stop, ButtonTone::Normal, is_empty, tokens)
                        .clicked()
                    {
                        state.active_popover = None;
                        state.stop_playback();
                    }
                });
                ui.add_space(8.0);
                let qd_y = ui.cursor().top();
                ui.painter().line_segment(
                    [
                        Pos2::new(ui.cursor().left(), qd_y),
                        Pos2::new(ui.cursor().left() + ui.available_width(), qd_y),
                    ],
                    Stroke::new(1.0, tokens.row_divider),
                );
            }

            // Capture & Export (`截图` / `预览墙` / `GIF`) — disabled unless active Video
            let lbl_cap = state.i18n.tr("tools_capture_export").to_string();
            let lbl_shot = state.i18n.tr("tools_screenshot").to_string();
            let lbl_cs = state.i18n.tr("tools_contact_sheet").to_string();
            popover_divider_row_ex(ui, &lbl_cap, !is_video, false, tokens, |ui| {
                ui.spacing_mut().item_spacing.x = 5.0;
                if secondary_button(ui, "GIF", ButtonTone::Normal, !is_video, tokens).clicked() {
                    state.active_popover = None;
                    state.ui.gif_start_sec = state.active_position_sec();
                    state.ui.show_gif_snap = true;
                }
                if secondary_button(ui, &lbl_cs, ButtonTone::Normal, !is_video, tokens).clicked() {
                    state.active_popover = None;
                    state.ui.show_contact_sheet = true;
                }
                if secondary_button(ui, &lbl_shot, ButtonTone::Normal, !is_video, tokens).clicked()
                {
                    state.take_screenshot();
                }
            });

            // Goto Time
            let lbl_goto = state.i18n.tr("modal_goto_time").to_string();
            let lbl_goto_btn = state.i18n.tr("goto_input_trigger").to_string();
            popover_divider_row_ex(ui, &lbl_goto, is_empty, false, tokens, |ui| {
                if secondary_button(ui, &lbl_goto_btn, ButtonTone::Normal, is_empty, tokens)
                    .clicked()
                {
                    state.active_popover = None;
                    state.show_goto_time = true;
                    state.goto_time_input.clear();
                }
            });

            // A-B Loop (disabled Clear button when unset)
            let ab_label = match (state.ab_loop_a, state.ab_loop_b) {
                (None, _) => state.i18n.tr("ab_set_a").to_string(),
                (Some(_), None) => state.i18n.tr("ab_set_b").to_string(),
                (Some(_), Some(_)) => state.i18n.tr("ab_active").to_string(),
            };
            let ab_tone = if state.ab_loop_a.is_some() {
                ButtonTone::Amber
            } else {
                ButtonTone::Normal
            };
            let lbl_ab = state.i18n.tr("ab_loop_label").to_string();
            let lbl_clear = state.i18n.tr("action_clear").to_string();
            popover_divider_row_ex(ui, &lbl_ab, is_empty, false, tokens, |ui| {
                ui.spacing_mut().item_spacing.x = 5.0;
                if secondary_button(
                    ui,
                    &lbl_clear,
                    ButtonTone::Normal,
                    is_empty || state.ab_loop_a.is_none(),
                    tokens,
                )
                .clicked()
                {
                    state.ab_loop_a = None;
                    state.ab_loop_b = None;
                    let msg = state.i18n.tr("hud_ab_cleared").to_string();
                    state.show_toast(msg);
                }
                if secondary_button(ui, &ab_label, ab_tone, is_empty, tokens).clicked() {
                    state.set_ab_loop_point();
                }
            });

            // Intro / Outro Skip (`outro_skip_sec` stores exact timestamp `pos`)
            let lbl_skip = state.i18n.tr("tools_skip_intro_outro").to_string();
            let intro_lbl = state
                .ui
                .intro_skip_sec
                .map(|s| {
                    let tc = format_timecode(s, false);
                    state.i18n.tr_fmt("skip_intro_fmt", &[("tc", &tc)])
                })
                .unwrap_or_else(|| state.i18n.tr("skip_intro_set").to_string());
            let outro_lbl = state
                .ui
                .outro_skip_sec
                .map(|s| {
                    let tc = format_timecode(s, false);
                    state.i18n.tr_fmt("skip_outro_fmt", &[("tc", &tc)])
                })
                .unwrap_or_else(|| state.i18n.tr("skip_outro_set").to_string());
            popover_divider_row_ex(ui, &lbl_skip, is_empty, false, tokens, |ui| {
                ui.spacing_mut().item_spacing.x = 5.0;
                if secondary_button(
                    ui,
                    &outro_lbl,
                    if state.ui.outro_skip_sec.is_some() {
                        ButtonTone::Amber
                    } else {
                        ButtonTone::Normal
                    },
                    is_empty,
                    tokens,
                )
                .clicked()
                {
                    if state.ui.outro_skip_sec.is_some() {
                        state.ui.outro_skip_sec = None;
                        let msg = state.i18n.tr("hud_outro_cleared").to_string();
                        state.show_toast(msg);
                    } else {
                        let pos = state.active_position_sec();
                        state.ui.outro_skip_sec = Some(pos);
                        let tc = format_timecode(pos, false);
                        let msg = state.i18n.tr_fmt("hud_outro_set_fmt", &[("tc", &tc)]);
                        state.show_toast(msg);
                    }
                }
                if secondary_button(
                    ui,
                    &intro_lbl,
                    if state.ui.intro_skip_sec.is_some() {
                        ButtonTone::Amber
                    } else {
                        ButtonTone::Normal
                    },
                    is_empty,
                    tokens,
                )
                .clicked()
                {
                    if state.ui.intro_skip_sec.is_some() {
                        state.ui.intro_skip_sec = None;
                        let msg = state.i18n.tr("hud_intro_cleared").to_string();
                        state.show_toast(msg);
                    } else {
                        let pos = state.active_position_sec();
                        state.ui.intro_skip_sec = Some(pos);
                        let tc = format_timecode(pos, false);
                        let msg = state.i18n.tr_fmt("hud_intro_set_fmt", &[("tc", &tc)]);
                        state.show_toast(msg);
                    }
                }
            });

            // Sleep Timer (`定时关闭` + right status `未开启`/`剩余 N 分钟` + full pill + bottom divider!)
            ui.add_space(6.0);
            let lbl_sleep = state.i18n.tr("sleep_timer").to_string();
            let sleep_status = if let Some(deadline) = state.ui.sleep_timer_deadline {
                let rem_mins = deadline
                    .saturating_duration_since(std::time::Instant::now())
                    .as_secs()
                    .div_ceil(60)
                    .max(1)
                    .to_string();
                (
                    state
                        .i18n
                        .tr_fmt("sleep_remaining_fmt", &[("mins", &rem_mins)]),
                    true,
                )
            } else {
                (state.i18n.tr("sleep_off_status").to_string(), false)
            };
            ui.allocate_ui_with_layout(
                Vec2::new(ui.available_width(), 20.0),
                Layout::left_to_right(Align::Center),
                |ui| {
                    ui.label(
                        egui::RichText::new(&lbl_sleep)
                            .size(FONT_SM)
                            .color(tokens.fg_secondary),
                    );
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        ui.label(
                            egui::RichText::new(&sleep_status.0)
                                .size(FONT_XS)
                                .monospace()
                                .color(if sleep_status.1 {
                                    tokens.accent_hdr
                                } else {
                                    tokens.fg_muted
                                }),
                        );
                    });
                },
            );
            ui.add_space(6.0);
            let opt_off = state.i18n.tr("opt_off").to_string();
            let opt_15 = state.i18n.tr_fmt("mins_fmt", &[("mins", "15")]);
            let opt_30 = state.i18n.tr_fmt("mins_fmt", &[("mins", "30")]);
            let opt_60 = state.i18n.tr_fmt("mins_fmt", &[("mins", "60")]);
            let sleep_idx = match state.ui.sleep_timer_mins {
                Some(15) => 1,
                Some(30) => 2,
                Some(60) => 3,
                _ => 0,
            };
            if let Some(i) = pill_tabs_full(
                ui,
                "tools_sleep_timer",
                &[
                    opt_off.as_str(),
                    opt_15.as_str(),
                    opt_30.as_str(),
                    opt_60.as_str(),
                ],
                Some(sleep_idx),
                tokens,
            ) {
                state.set_sleep_timer(match i {
                    1 => Some(15),
                    2 => Some(30),
                    3 => Some(60),
                    _ => None,
                });
            }
            ui.add_space(8.0);
            let sd_y = ui.cursor().top();
            ui.painter().line_segment(
                [
                    Pos2::new(ui.cursor().left(), sd_y),
                    Pos2::new(ui.cursor().left() + ui.available_width(), sd_y),
                ],
                Stroke::new(1.0, tokens.row_divider),
            );

            // Window Scale (`窗口尺寸`, last row)
            let lbl_ws = state.i18n.tr("window_size").to_string();
            popover_divider_row_ex(ui, &lbl_ws, is_empty, true, tokens, |ui| {
                if let Some(i) = pill_group_ex(
                    ui,
                    &["0.5x", "1.0x", "1.5x", "2.0x"],
                    state.ui.window_scale_preset,
                    is_empty,
                    tokens,
                ) {
                    state.apply_window_scale_preset(ctx, i);
                }
            });
        });
}

/// Top-Left Media Specs Card (`400px` locked width, Overview + Details).
pub fn render_specs_card(
    state: &mut PlayerState,
    ctx: &egui::Context,
    stage_rect: Rect,
    tokens: &ThemeTokens,
    specs_t: f32,
) {
    let w = 400.0f32.min((stage_rect.width() - 36.0).max(300.0)).round();
    let drop_y = -crate::components::motion::travel_px(6.0) * (1.0 - specs_t);
    let title = state.i18n.tr("specs_title").to_string();
    let tab_ov = state.i18n.tr("specs_tab_overview").to_string();
    let tab_det = state.i18n.tr("specs_tab_details").to_string();

    let area_resp = Area::new(Id::unique("candy_specs_card"))
        .default_width(w)
        .fixed_pos(Pos2::new(
            (stage_rect.left() + 18.0).round(),
            (stage_rect.top() + 56.0 + drop_y).round(),
        ))
        .constrain_to(stage_rect.shrink(6.0))
        .order(Order::Middle)
        .fade_in(false)
        .interactable(state.show_specs_card && specs_t > 0.35)
        .show(ctx, |ui| {
            ui.multiply_opacity(specs_t);
            show_popover_card(ui, tokens, |ui| {
                let inner_w = (w - 28.0).max(260.0);
                ui.set_min_width(inner_w);
                ui.set_max_width(inner_w);
                ui.spacing_mut().item_spacing.y = 0.0;

                // Header (`h: 30`, RIGHT controls first so left title truncates cleanly on narrow widths)
                ui.allocate_ui_with_layout(
                    Vec2::new(inner_w, 30.0),
                    Layout::right_to_left(Align::Center),
                    |ui| {
                        ui.spacing_mut().item_spacing.x = 6.0;
                        if icon_button(
                            ui,
                            &mut state.icons,
                            IconKind::Close,
                            28.0,
                            13.0,
                            tokens,
                            false,
                            false,
                        )
                        .clicked()
                        {
                            state.show_specs_card = false;
                        }
                        if let Some(tab) = pill_group(
                            ui,
                            &[tab_ov.as_str(), tab_det.as_str()],
                            Some(state.ui.specs_tab),
                            tokens,
                        ) {
                            state.ui.specs_tab = tab;
                        }
                        ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                            ui.add(
                                egui::Label::new(
                                    egui::RichText::new(&title)
                                        .font(font_semibold(FONT_MD))
                                        .color(tokens.fg_primary),
                                )
                                .truncate(),
                            );
                        });
                    },
                );

                ui.add_space(8.0);
                let div_y = ui.cursor().top();
                ui.painter().line_segment(
                    [
                        Pos2::new(ui.cursor().left(), div_y),
                        Pos2::new(ui.cursor().left() + inner_w, div_y),
                    ],
                    Stroke::new(1.0, tokens.border_subtle),
                );
                ui.add_space(10.0);

                let active_source = state
                    .current_index
                    .and_then(|i| state.playlist.get(i))
                    .map(|e| e.source.clone());
                let is_audio = state.is_audio_stage();
                let tab_alpha = crate::components::motion::animate_tab_reveal(
                    ctx,
                    "candy_specs_tab_reveal",
                    state.ui.specs_tab as u64,
                    150.0,
                );

                if state.ui.specs_tab == 0 {
                    let lbl_name = state.i18n.tr("spec_filename").to_string();
                    let lbl_loc = state.i18n.tr("spec_location").to_string();
                    let lbl_engine = state.i18n.tr("spec_engine").to_string();

                    let file_lbl = if state.filename.is_empty() {
                        "—".to_string()
                    } else {
                        state.filename.clone()
                    };
                    let loc_lbl = match &active_source {
                        Some(PlaylistSource::LocalFile(p)) => p
                            .parent()
                            .map(|d| d.to_string_lossy().into_owned())
                            .unwrap_or_else(|| p.to_string_lossy().into_owned()),
                        Some(PlaylistSource::RemoteUri(u)) => u.clone(),
                        None => "—".into(),
                    };

                    let rows_natural_h = if is_audio { 150.0 } else { 182.0 };
                    let overview_max_h = (stage_rect.height() - 210.0).clamp(110.0, 260.0);
                    let needs_scroll = rows_natural_h > overview_max_h;

                    let box_inner_w = (inner_w - 24.0).max(200.0);
                    let content_w = if needs_scroll {
                        (box_inner_w - 8.0).max(180.0)
                    } else {
                        box_inner_w
                    };
                    ui.vertical(|ui| {
                        ui.multiply_opacity(tab_alpha);
                        Frame::new()
                            .fill(tokens.pill_track)
                            .stroke(Stroke::new(1.0, tokens.border_subtle))
                            .corner_radius(CornerRadius::same(10))
                            .inner_margin(Margin::symmetric(12, 4))
                            .show(ui, |ui| {
                                ui.set_min_width(box_inner_w);
                                ui.set_max_width(box_inner_w);
                                ui.spacing_mut().item_spacing.y = 0.0;

                                let mut paint_rows = |ui: &mut egui::Ui| {
                                    ui.set_min_width(content_w);
                                    ui.set_max_width(content_w);
                                    ui.spacing_mut().item_spacing.y = 0.0;

                                    kv_sheet_row(ui, &lbl_name, &file_lbl, false, false, tokens);

                                    let loc_clickable = matches!(
                                        active_source,
                                        Some(
                                            PlaylistSource::LocalFile(_)
                                                | PlaylistSource::RemoteUri(_)
                                        )
                                    );
                                    if kv_sheet_row(
                                        ui,
                                        &lbl_loc,
                                        &loc_lbl,
                                        loc_clickable,
                                        false,
                                        tokens,
                                    )
                                    .clicked()
                                    {
                                        match &active_source {
                                            Some(PlaylistSource::LocalFile(p)) => {
                                                if state.platform.reveal_in_file_manager(p).is_ok() {
                                                    let msg = state
                                                        .i18n
                                                        .tr("hud_revealed_folder")
                                                        .to_string();
                                                    state.show_toast(msg);
                                                } else {
                                                    let msg = state
                                                        .i18n
                                                        .tr("hud_reveal_failed")
                                                        .to_string();
                                                    state.show_toast_kind(
                                                        msg,
                                                        crate::state::ToastKind::Warning,
                                                        None,
                                                    );
                                                }
                                            }
                                            Some(PlaylistSource::RemoteUri(u)) => {
                                                ctx.copy_text(u.clone());
                                                let msg =
                                                    state.i18n.tr("hud_copied_url").to_string();
                                                state.show_toast(msg);
                                            }
                                            _ => {}
                                        }
                                    }

                                    if is_audio {
                                        let lbl_afmt = state.i18n.tr("spec_audio_fmt").to_string();
                                        let lbl_chain =
                                            state.i18n.tr("spec_output_chain").to_string();
                                        let afmt = if !state.track_spec_badge.is_empty() {
                                            state.track_spec_badge.clone()
                                        } else if let Some(short) =
                                            format_audio_codec_badge(&state.telemetry.audio_codec)
                                        {
                                            short
                                        } else {
                                            "—".into()
                                        };
                                        let chain = if state.settings.av.exclusive_bit_perfect {
                                            state.i18n.tr("specs_chain_bit_perfect").to_string()
                                        } else if state.settings.av.replay_gain {
                                            format!(
                                                "{} · ReplayGain",
                                                state.i18n.tr("specs_chain_sox_float")
                                            )
                                        } else {
                                            state.i18n.tr("specs_chain_sox_float").to_string()
                                        };
                                        kv_sheet_row(ui, &lbl_afmt, &afmt, false, false, tokens);
                                        kv_sheet_row(ui, &lbl_chain, &chain, false, false, tokens);
                                        kv_sheet_row(
                                            ui,
                                            &lbl_engine,
                                            &format!(
                                                "libmpv · {}",
                                                state.renderer_diag.backend_label
                                            ),
                                            false,
                                            true,
                                            tokens,
                                        );
                                    } else {
                                        let lbl_codec = state.i18n.tr("spec_codec").to_string();
                                        let lbl_vfmt = state.i18n.tr("spec_video_fmt").to_string();
                                        let lbl_sync = state.i18n.tr("spec_av_sync").to_string();
                                        let hw_on = is_hwdec_effectively_active(
                                            &state.telemetry.hwdec_current,
                                        );
                                        let v_badge =
                                            format_video_codec_badge(&state.telemetry.video_codec);
                                        let a_badge =
                                            format_audio_codec_badge(&state.telemetry.audio_codec);
                                        let ch_badge = format_channel_layout_badge(
                                            state.telemetry.audio_channels,
                                        );
                                        let hdr_on = state.telemetry.certification.is_hdr_active
                                            && !state.force_sdr_map_override
                                            && state.display_hdr_enabled;

                                        // Inline short codec badge strip (emitted right-to-left ->
                                        // visually L→R: [H/W] [HEVC] [HDR] [AAC] [5.1])
                                        kv_badge_row(ui, &lbl_codec, tokens, |ui| {
                                            if let Some(ch) = ch_badge {
                                                tech_badge(ui, ch, tokens.fg_secondary, tokens);
                                            }
                                            if let Some(ab) = a_badge.as_deref() {
                                                tech_badge(ui, ab, tokens.fg_secondary, tokens);
                                            }
                                            if hdr_on {
                                                tech_badge(ui, "HDR", tokens.accent_hdr, tokens);
                                            }
                                            if let Some(vb) = v_badge.as_deref() {
                                                tech_badge(ui, vb, tokens.fg_secondary, tokens);
                                            }
                                            tech_badge(
                                                ui,
                                                if hw_on { "H/W" } else { "S/W" },
                                                if hw_on {
                                                    tokens.accent_ok
                                                } else {
                                                    tokens.accent_hdr
                                                },
                                                tokens,
                                            );
                                        });

                                        let vfmt = if state.telemetry.video_width > 0 {
                                            format!(
                                                "{}×{} · {:.2} fps",
                                                state.telemetry.video_width,
                                                state.telemetry.video_height,
                                                state.telemetry.fps.max(0.0)
                                            )
                                        } else {
                                            "—".into()
                                        };
                                        let sync_lbl =
                                            format!("{:+.1} ms", state.telemetry.av_sync_ms);
                                        kv_sheet_row(ui, &lbl_vfmt, &vfmt, false, false, tokens);
                                        kv_sheet_row(ui, &lbl_sync, &sync_lbl, false, false, tokens);
                                        kv_sheet_row(
                                            ui,
                                            &lbl_engine,
                                            &format!(
                                                "{} · {}",
                                                state.renderer_diag.backend_label,
                                                state.renderer_diag.renderer
                                            ),
                                            false,
                                            true,
                                            tokens,
                                        );
                                    }
                                };

                                if needs_scroll {
                                    ScrollArea::vertical()
                                        .id_salt("specs_overview_scroll")
                                        .max_width(box_inner_w)
                                        .max_height(overview_max_h)
                                        .auto_shrink([false, true])
                                        .show(ui, paint_rows);
                                } else {
                                    paint_rows(ui);
                                }
                            });
                    });

                    // Interactive Footer (Audio reveal button / Video HW+HDR toggles + drop counter)
                    ui.add_space(10.0);
                    let fy = ui.cursor().top();
                    ui.painter().line_segment(
                        [
                            Pos2::new(ui.cursor().left(), fy),
                            Pos2::new(ui.cursor().left() + inner_w, fy),
                        ],
                        Stroke::new(1.0, tokens.border_subtle),
                    );
                    ui.add_space(8.0);
                    ui.allocate_ui_with_layout(
                        Vec2::new(inner_w, 30.0),
                        Layout::left_to_right(Align::Center),
                        |ui| {
                            if is_audio {
                                let anchor_lbl = state.specs_anchor_label();
                                let reveal_lbl = state.i18n.tr("action_reveal_folder").to_string();
                                let is_local = matches!(
                                    active_source,
                                    Some(PlaylistSource::LocalFile(_))
                                );
                                let reveal_w = ui
                                    .painter()
                                    .layout_no_wrap(
                                        reveal_lbl.clone(),
                                        FontId::proportional(FONT_SM),
                                        tokens.fg_secondary,
                                    )
                                    .size()
                                    .x
                                    + 26.0;
                                let anchor_w = (inner_w - reveal_w - 8.0).max(60.0);
                                let (ar, _) = ui.allocate_exact_size(
                                    Vec2::new(anchor_w, 24.0),
                                    Sense::hover(),
                                );
                                let mono_font = FontId::monospace(FONT_XS);
                                let truncated = truncate_text_to_width(
                                    ui,
                                    &anchor_lbl,
                                    mono_font.clone(),
                                    anchor_w,
                                );
                                let clipped = ui.painter().with_clip_rect(ar);
                                paint_text_centered_y(
                                    ui,
                                    &clipped,
                                    ar.left(),
                                    ar.center().y,
                                    Align::Min,
                                    &truncated,
                                    mono_font,
                                    tokens.fg_muted,
                                );
                                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                    if secondary_button(
                                        ui,
                                        &reveal_lbl,
                                        ButtonTone::Normal,
                                        !is_local,
                                        tokens,
                                    )
                                    .clicked()
                                        && let Some(PlaylistSource::LocalFile(p)) = &active_source
                                    {
                                        if state.platform.reveal_in_file_manager(p).is_ok() {
                                            let msg = state
                                                .i18n
                                                .tr("hud_revealed_folder")
                                                .to_string();
                                            state.show_toast(msg);
                                        } else {
                                            let msg =
                                                state.i18n.tr("hud_reveal_failed").to_string();
                                            state.show_toast_kind(
                                                msg,
                                                crate::state::ToastKind::Warning,
                                                None,
                                            );
                                        }
                                    }
                                });
                            } else {
                                ui.spacing_mut().item_spacing.x = 6.0;
                                let hw_pref = state.settings.advanced.decode_strategy
                                    == DecodeStrategy::AutoHardwareZeroCopy;
                                let hw_lbl = if hw_pref {
                                    state.i18n.tr("specs_hw_decode").to_string()
                                } else {
                                    state.i18n.tr("specs_sw_decode").to_string()
                                };
                                if secondary_button(
                                    ui,
                                    &hw_lbl,
                                    if hw_pref {
                                        ButtonTone::Normal
                                    } else {
                                        ButtonTone::Amber
                                    },
                                    false,
                                    tokens,
                                )
                                .clicked()
                                {
                                    state.settings.advanced.decode_strategy = if hw_pref {
                                        DecodeStrategy::ForceSoftware
                                    } else {
                                        DecodeStrategy::AutoHardwareZeroCopy
                                    };
                                    state.apply_engine_smart_policy();
                                    state.save_settings();
                                    let msg = state
                                        .i18n
                                        .tr(if hw_pref {
                                            "hud_swdec_on"
                                        } else {
                                            "hud_hwdec_on"
                                        })
                                        .to_string();
                                    state.show_toast(msg);
                                }

                                let is_hdr_source = state.telemetry.certification.is_hdr_active;
                                let can_toggle_sdr_fix =
                                    cfg!(target_os = "windows") && state.display_hdr_enabled;
                                let hdr_btn_disabled = !is_hdr_source && !can_toggle_sdr_fix;
                                let hdr_passthrough_on = is_hdr_source
                                    && state.display_hdr_enabled
                                    && !state.force_sdr_map_override;
                                let hdr_lbl = if is_hdr_source {
                                    if hdr_passthrough_on {
                                        state.i18n.tr("specs_hdr_passthrough").to_string()
                                    } else {
                                        state.i18n.tr("specs_sdr_tonemap").to_string()
                                    }
                                } else if can_toggle_sdr_fix
                                    && state.settings.av.sdr_gamma_fix_on_hdr
                                {
                                    state.i18n.tr("specs_sdr_gamma_fix").to_string()
                                } else {
                                    state.i18n.tr("specs_sdr_output").to_string()
                                };
                                let hdr_tone = if hdr_passthrough_on {
                                    ButtonTone::Amber
                                } else {
                                    ButtonTone::Normal
                                };
                                if secondary_button(
                                    ui,
                                    &hdr_lbl,
                                    hdr_tone,
                                    hdr_btn_disabled,
                                    tokens,
                                )
                                .clicked()
                                {
                                    if is_hdr_source {
                                        if !state.display_hdr_enabled {
                                            let msg =
                                                state.i18n.tr("hud_hdr_no_display").to_string();
                                            state.show_toast(msg);
                                        } else {
                                            state.force_sdr_map_override =
                                                !state.force_sdr_map_override;
                                            state.apply_engine_smart_policy();
                                            let msg = state
                                                .i18n
                                                .tr(if state.force_sdr_map_override {
                                                    "hud_sdr_tonemap"
                                                } else {
                                                    "hud_hdr_passthrough"
                                                })
                                                .to_string();
                                            state.show_toast(msg);
                                        }
                                    } else if can_toggle_sdr_fix {
                                        state.settings.av.sdr_gamma_fix_on_hdr =
                                            !state.settings.av.sdr_gamma_fix_on_hdr;
                                        state.apply_engine_smart_policy();
                                        state.save_settings();
                                        let msg = state
                                            .i18n
                                            .tr(if state.settings.av.sdr_gamma_fix_on_hdr {
                                                "hud_sdr_gamma_on"
                                            } else {
                                                "hud_sdr_default"
                                            })
                                            .to_string();
                                        state.show_toast(msg);
                                    }
                                }

                                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                    let n_str = state.telemetry.dropped_frames.to_string();
                                    let drop_txt = state
                                        .i18n
                                        .tr_fmt("specs_dropped_fmt", &[("n", &n_str)]);
                                    let avail_drop = ui.available_width().max(32.0);
                                    let drop_disp = truncate_text_to_width(
                                        ui,
                                        &drop_txt,
                                        FontId::monospace(FONT_XS),
                                        avail_drop,
                                    );
                                    ui.add(
                                        egui::Label::new(
                                            egui::RichText::new(drop_disp)
                                                .size(FONT_XS)
                                                .monospace()
                                                .color(if state.telemetry.dropped_frames > 0 {
                                                    tokens.accent_hdr
                                                } else {
                                                    tokens.fg_muted
                                                }),
                                        )
                                        .wrap_mode(egui::TextWrapMode::Extend),
                                    );
                                });
                            }
                        },
                    );
                } else {
                    // Details tab: trigger async full `libmediainfo` probe on local files + localized runtime diagnostics
                    state.request_mediainfo_if_needed(ctx);
                    let active_local_path = match &active_source {
                        Some(PlaylistSource::LocalFile(p)) => Some(p.as_path()),
                        _ => None,
                    };
                    let mediainfo_text = active_local_path.and_then(|p| {
                        state
                            .ui
                            .mediainfo_cache
                            .as_ref()
                            .filter(|(cached_p, _)| cached_p.as_path() == p)
                            .map(|(_, text)| text.clone())
                    });
                    let mediainfo_loading = active_local_path.is_some_and(|p| {
                        state.ui.mediainfo_loading_for.as_deref() == Some(p)
                    });

                    let non_empty = |s: &str| -> String {
                        if s.trim().is_empty() {
                            "—".into()
                        } else {
                            s.to_owned()
                        }
                    };
                    let mut detail_rows: Vec<(String, String)> = Vec::with_capacity(14);
                    detail_rows.push((
                        state.i18n.tr("spec_filename").to_string(),
                        non_empty(&state.filename),
                    ));
                    detail_rows.push((
                        state.i18n.tr("spec_duration").to_string(),
                        format_timecode(state.active_duration_sec(), false),
                    ));
                    if !is_audio {
                        let v_codec_full = if !state.telemetry.video_codec_desc.is_empty() {
                            state.telemetry.video_codec_desc.as_str()
                        } else {
                            state.telemetry.video_codec.as_str()
                        };
                        let v_str = if state.telemetry.video_width > 0 {
                            format!(
                                "{} ({}×{} @ {:.2} fps)",
                                non_empty(v_codec_full),
                                state.telemetry.video_width,
                                state.telemetry.video_height,
                                state.telemetry.fps.max(0.0)
                            )
                        } else {
                            non_empty(v_codec_full)
                        };
                        detail_rows.push((state.i18n.tr("spec_video_fmt").to_string(), v_str));
                        detail_rows.push((
                            state.i18n.tr("specs_hw_decode").to_string(),
                            non_empty(&state.telemetry.hwdec_current),
                        ));
                        detail_rows.push((
                            state.i18n.tr("spec_av_sync").to_string(),
                            format!("{:+.1} ms", state.telemetry.av_sync_ms),
                        ));
                        detail_rows.push((
                            state.i18n.tr("spec_dropped").to_string(),
                            state.telemetry.dropped_frames.to_string(),
                        ));
                    }
                    let a_codec_full = if !state.telemetry.audio_codec_desc.is_empty() {
                        state.telemetry.audio_codec_desc.as_str()
                    } else {
                        state.telemetry.audio_codec.as_str()
                    };
                    let a_str = if !state.track_spec_badge.is_empty() && is_audio {
                        state.track_spec_badge.clone()
                    } else {
                        non_empty(a_codec_full)
                    };
                    detail_rows.push((state.i18n.tr("spec_audio_fmt").to_string(), a_str));
                    detail_rows.push((
                        state.i18n.tr("spec_renderer").to_string(),
                        format!(
                            "{} ({})",
                            state.renderer_diag.backend_label, state.renderer_diag.version
                        ),
                    ));
                    detail_rows.push((
                        state.i18n.tr("spec_hdr_output").to_string(),
                        if state.renderer_diag.hdr_passthrough_active {
                            state.i18n.tr("specs_hdr_passthrough").to_string()
                        } else {
                            state.i18n.tr("specs_sdr_output").to_string()
                        },
                    ));
                    detail_rows.push((
                        state.i18n.tr("spec_gpu").to_string(),
                        if state.renderer_diag.vendor.is_empty() {
                            non_empty(&state.renderer_diag.renderer)
                        } else {
                            format!(
                                "{} ({})",
                                non_empty(&state.renderer_diag.renderer),
                                state.renderer_diag.vendor
                            )
                        },
                    ));
                    detail_rows.push((
                        state.i18n.tr("spec_os").to_string(),
                        non_empty(&state.renderer_diag.os_label),
                    ));
                    detail_rows.push((
                        state.i18n.tr("spec_ui_font").to_string(),
                        state
                            .loaded_cjk_font
                            .as_deref()
                            .unwrap_or(state.i18n.tr("opt_default"))
                            .to_owned(),
                    ));
                    detail_rows.push((
                        state.i18n.tr("spec_engine").to_string(),
                        state
                            .mpv_init_error
                            .as_deref()
                            .unwrap_or("libmpv Ready")
                            .to_owned(),
                    ));
                    detail_rows.push((
                        state.i18n.tr("spec_data_dir").to_string(),
                        state.data_dir.display().to_string(),
                    ));

                    let diag_report = detail_rows
                        .iter()
                        .map(|(k, v)| format!("{k}: {v}"))
                        .collect::<Vec<_>>()
                        .join("\n");
                    let report = match mediainfo_text.as_deref() {
                        Some(mi) if !mi.trim().is_empty() => {
                            format!("{}\n\n---\n{}", mi.trim(), diag_report)
                        }
                        _ => diag_report,
                    };

                    let target_h = if is_audio { 156.0 } else { 196.0 };
                    let details_body_h = (stage_rect.height() - 220.0).clamp(116.0, target_h);
                    let box_inner_w = (inner_w - 20.0).max(200.0);
                    let loading_lbl = state.i18n.tr("spec_mediainfo_loading").to_string();
                    ui.vertical(|ui| {
                        ui.multiply_opacity(tab_alpha);
                        Frame::new()
                            .fill(tokens.pill_track)
                            .stroke(Stroke::new(1.0, tokens.border_subtle))
                            .corner_radius(CornerRadius::same(10))
                            .inner_margin(Margin::same(10))
                            .show(ui, |ui| {
                                ui.set_min_width(box_inner_w);
                                ui.set_max_width(box_inner_w);
                                ScrollArea::vertical()
                                    .id_salt("specs_details_scroll")
                                    .max_width(box_inner_w)
                                    .min_scrolled_height(details_body_h)
                                    .max_height(details_body_h)
                                    .auto_shrink([false, false])
                                    .show(ui, |ui| {
                                        let content_w = (box_inner_w - 8.0).max(180.0);
                                        let key_w = 78.0;
                                        let val_w = (content_w - key_w - 6.0).max(90.0);
                                        ui.set_min_width(content_w);
                                        ui.set_max_width(content_w);
                                        ui.spacing_mut().item_spacing.y = 4.0;
                                        if let Some(mi) = mediainfo_text.as_deref()
                                            && !mi.trim().is_empty()
                                        {
                                            ui.add(
                                                egui::Label::new(
                                                    egui::RichText::new(mi.trim())
                                                        .size(FONT_XS)
                                                        .monospace()
                                                        .color(tokens.fg_secondary),
                                                )
                                                .wrap_mode(egui::TextWrapMode::Wrap),
                                            );
                                            ui.add_space(6.0);
                                            let sep_y = ui.cursor().top();
                                            ui.painter().line_segment(
                                                [
                                                    Pos2::new(ui.cursor().left(), sep_y),
                                                    Pos2::new(ui.cursor().left() + content_w, sep_y),
                                                ],
                                                Stroke::new(1.0, tokens.border_subtle),
                                            );
                                            ui.add_space(6.0);
                                        } else if mediainfo_loading {
                                            ui.label(
                                                egui::RichText::new(&loading_lbl)
                                                    .size(FONT_XS)
                                                    .color(tokens.fg_muted),
                                            );
                                            ui.add_space(4.0);
                                        }
                                        for (k, v) in &detail_rows {
                                            ui.horizontal_top(|ui| {
                                                ui.spacing_mut().item_spacing.x = 6.0;
                                                ui.allocate_ui_with_layout(
                                                    Vec2::new(key_w, 16.0),
                                                    Layout::left_to_right(Align::Min),
                                                    |ui| {
                                                        ui.add(
                                                            egui::Label::new(
                                                                egui::RichText::new(k)
                                                                    .size(FONT_XS)
                                                                    .color(tokens.fg_muted),
                                                            )
                                                            .wrap_mode(egui::TextWrapMode::Extend),
                                                        );
                                                    },
                                                );
                                                ui.allocate_ui_with_layout(
                                                    Vec2::new(val_w, 16.0),
                                                    Layout::top_down(Align::Min),
                                                    |ui| {
                                                        ui.set_max_width(val_w);
                                                        ui.add(
                                                            egui::Label::new(
                                                                egui::RichText::new(v)
                                                                    .size(FONT_XS)
                                                                    .monospace()
                                                                    .color(tokens.fg_secondary),
                                                            )
                                                            .wrap_mode(egui::TextWrapMode::Wrap),
                                                        );
                                                    },
                                                );
                                            });
                                        }
                                    });
                            });
                    });

                    ui.add_space(10.0);
                    let fy = ui.cursor().top();
                    ui.painter().line_segment(
                        [
                            Pos2::new(ui.cursor().left(), fy),
                            Pos2::new(ui.cursor().left() + inner_w, fy),
                        ],
                        Stroke::new(1.0, tokens.border_subtle),
                    );
                    ui.add_space(8.0);
                    let full_lbl = state.i18n.tr("specs_full_params").to_string();
                    let copy_lbl = state.i18n.tr("action_copy_text").to_string();
                    ui.allocate_ui_with_layout(
                        Vec2::new(inner_w, 30.0),
                        Layout::right_to_left(Align::Center),
                        |ui| {
                            ui.spacing_mut().item_spacing.x = 8.0;
                            if secondary_button(
                                ui,
                                &copy_lbl,
                                ButtonTone::Normal,
                                false,
                                tokens,
                            )
                            .clicked()
                            {
                                ctx.copy_text(report);
                                let msg = state.i18n.tr("hud_copied_specs").to_string();
                                state.show_toast(msg);
                            }
                            ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                                ui.add(
                                    egui::Label::new(
                                        egui::RichText::new(&full_lbl)
                                            .size(FONT_XS)
                                            .color(tokens.fg_muted),
                                    )
                                    .truncate(),
                                );
                            });
                        },
                    );
                }
            });
        });
    if state.show_specs_card {
        ctx.move_to_top(area_resp.response.layer_id);
    }

    // Click outside Specs Card (below titlebar) dismisses cleanly without leaking a stage click.
    if state.show_specs_card
        && ctx.input(|i| i.pointer.primary_pressed())
        && let Some(ptr) = ctx.input(|i| i.pointer.interact_pos())
        && !area_resp.response.rect.contains(ptr)
        && ptr.y > stage_rect.top() + 48.0
    {
        state.show_specs_card = false;
        state.ui.suppress_next_stage_click = true;
    }
}

fn kv_sheet_row(
    ui: &mut egui::Ui,
    label: &str,
    val: &str,
    clickable: bool,
    is_last: bool,
    tokens: &ThemeTokens,
) -> egui::Response {
    let w = ui.available_width();
    let sense = if clickable {
        Sense::click()
    } else {
        Sense::hover()
    };
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(w, 30.0), sense);
    if clickable && resp.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    let font = FontId::proportional(FONT_SM);
    let lbl_clip = Rect::from_min_max(rect.min, Pos2::new(rect.left() + 92.0, rect.bottom()));
    let lbl_clipped = ui.painter().with_clip_rect(lbl_clip);
    paint_text_centered_y(
        ui,
        &lbl_clipped,
        rect.left(),
        rect.center().y,
        Align::Min,
        label,
        font.clone(),
        tokens.fg_muted,
    );
    let val_clip = Rect::from_min_max(Pos2::new(rect.left() + 98.0, rect.top()), rect.max);
    let display_val = truncate_text_to_width(
        ui,
        val,
        font.clone(),
        val_clip.width().max(24.0),
    );
    let was_truncated = display_val != val;
    let val_color = if clickable && resp.hovered() {
        tokens.accent_primary_hover
    } else {
        tokens.fg_primary
    };
    let val_g = ui
        .painter()
        .layout_no_wrap(display_val.clone(), font.clone(), val_color);
    let val_x = if val_g.size().x <= val_clip.width() {
        rect.right() - val_g.size().x
    } else {
        val_clip.left()
    };
    let val_clipped = ui.painter().with_clip_rect(val_clip);
    paint_galley_centered_y(
        ui,
        &val_clipped,
        val_x,
        rect.center().y,
        Align::Min,
        &display_val,
        &font,
        val_g,
        val_color,
    );
    if !is_last {
        ui.painter().line_segment(
            [
                Pos2::new(rect.left(), rect.bottom() - 0.5),
                Pos2::new(rect.right(), rect.bottom() - 0.5),
            ],
            Stroke::new(1.0, tokens.row_divider),
        );
    }
    if was_truncated && resp.hovered() {
        crate::components::widgets::show_tooltip_pill(ui.ctx(), rect, val, None, tokens);
    }
    resp
}

fn kv_badge_row(
    ui: &mut egui::Ui,
    label: &str,
    tokens: &ThemeTokens,
    add_badges: impl FnOnce(&mut egui::Ui),
) {
    let w = ui.available_width();
    let (rect, _) = ui.allocate_exact_size(Vec2::new(w, 32.0), Sense::hover());
    let lbl_clip = Rect::from_min_max(rect.min, Pos2::new(rect.left() + 74.0, rect.bottom()));
    let lbl_clipped = ui.painter().with_clip_rect(lbl_clip);
    paint_text_centered_y(
        ui,
        &lbl_clipped,
        rect.left(),
        rect.center().y,
        Align::Min,
        label,
        FontId::proportional(FONT_SM),
        tokens.fg_muted,
    );
    // Isolate right badge strip in `ui.new_child` (never `scope_builder`!) and `shrink_clip_rect`
    // so outer `ScrollArea` clipping is preserved and horizontal cursor never corrupts parent width.
    let right_rect = Rect::from_min_max(Pos2::new(rect.left() + 78.0, rect.top()), rect.max);
    let mut child_ui = ui.new_child(
        egui::UiBuilder::new()
            .id_salt(("kv_badge_row", label))
            .max_rect(right_rect)
            .layout(Layout::right_to_left(Align::Center)),
    );
    child_ui.shrink_clip_rect(right_rect);
    child_ui.spacing_mut().item_spacing.x = 5.0;
    add_badges(&mut child_ui);
    drop(child_ui);

    ui.painter().line_segment(
        [
            Pos2::new(rect.left(), rect.bottom() - 0.5),
            Pos2::new(rect.right(), rect.bottom() - 0.5),
        ],
        Stroke::new(1.0, tokens.row_divider),
    );
}

fn tech_badge(ui: &mut egui::Ui, txt: &str, fg: Color32, tokens: &ThemeTokens) {
    let font = FontId::monospace(FONT_XS);
    let avail = ui.available_width();
    if avail < 26.0 {
        return;
    }
    let max_text_w = (avail - 12.0).clamp(14.0, 96.0);
    let disp = truncate_text_to_width(ui, txt, font.clone(), max_text_w);
    let g = ui
        .painter()
        .layout_no_wrap(disp.clone(), font.clone(), fg);
    let pill_w = (g.size().x + 12.0).ceil().min(avail);
    let (r, _) = ui.allocate_exact_size(Vec2::new(pill_w, 20.0), Sense::hover());
    ui.painter()
        .rect_filled(r, CornerRadius::same(5), tokens.control_fill);
    ui.painter().rect_stroke(
        r,
        CornerRadius::same(5),
        Stroke::new(1.0, tokens.border_subtle),
        StrokeKind::Inside,
    );
    let clipped = ui.painter().with_clip_rect(r);
    paint_galley_centered_y(
        ui,
        &clipped,
        r.center().x,
        r.center().y,
        Align::Center,
        &disp,
        &font,
        g,
        fg,
    );
}
