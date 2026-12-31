//! 1:1 GPUI Floating Popovers & Top-Left Specs Card:
//! - Speed (`312px`, `offset_right: 271`): big `16px` mono header + `−0.1`/slider/`+0.1` + 4×2 `66×28` 8-preset grid + footer
//! - Video (`376px`, `offset_right: 229`): `[画面 | 色彩]` `pill_tabs_full`, 6-row Picture tab + 5-slider Color tab (with Hue!) + footer
//! - Audio (`376px`, `offset_right: 191`): `[音轨 | 声音调节]` `pill_tabs_full`, track rows + dashed add + 5-row tuning tab + footer
//! - Subtitle (`376px`, `offset_right: 151`): `[字幕 | 字幕调节]` `pill_tabs_full`, tracks + 2nd sub + dashed add + 7-row styling tab + footer
//! - Audio Lyrics (`312px`, `offset_right: 151`): bilingual toggle + offset stepper + font size slider + dashed add + footer
//! - Tools (`312px`, `offset_right: 66`): structured GPUI tool rows (screenshot/contact sheet/GIF, goto, A-B, intro/outro, sleep timer, window scale)
//! - Top-Left Specs Card (`left: 18, top: 56, w: 400`): `[概览 | 详情]` `pill_group` + `pill_track` sheet + tech badges + Win7/D3D11 diagnostics.

use crate::components::icons::{IconKind, icon_button, paint_icon_in_rect, toggle_switch};
use crate::components::widgets::{
    ButtonTone, clickable_slider_bar, compute_control_popover_left, dashed_add_button, pill_group,
    pill_tabs_full, popover_card_frame, popover_divider_row, popover_footer_bar, secondary_button,
    selectable_track_row, tune_slider_row_with_reset,
};
use crate::state::{ActivePopover, PlayerState, SPEED_PRESETS, VideoTuneState};
use crate::theme::tokens::{FONT_MD, FONT_SM, FONT_XS, ThemeTokens, format_timecode};
use candy_core::config::settings::OpenWindowBehavior;
use egui::{
    Align, Align2, Area, Color32, CornerRadius, FontId, Frame, Id, Layout, Margin, Order, Pos2,
    Rect, ScrollArea, Sense, Stroke, StrokeKind, Vec2, ViewportCommand,
};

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
    let (w, offset_right) = match pop {
        ActivePopover::Speed => (312.0, 271.0),
        ActivePopover::Video => (376.0, 229.0),
        ActivePopover::Audio => (376.0, 191.0),
        ActivePopover::Subtitle => (376.0, 151.0),
        ActivePopover::Lyrics => (312.0, 151.0),
        ActivePopover::Tools => (312.0, 66.0),
        ActivePopover::OpenSplitMenu => return,
    };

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
    let content_opacity = if !fresh_open && pop_t > 0.85 {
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

    // Exact GPUI bottom anchor: `bottom: 100px` above the `78px` capsule (`bottom: 14` + `78` + `8` gap).
    let anchor_pos = Pos2::new(left_x, stage_rect.bottom() - 100.0 + travel_y);

    let area_resp = Area::new(Id::unique("candy_bottom_control_popover"))
        .fixed_pos(anchor_pos)
        .pivot(Align2::LEFT_BOTTOM)
        .order(Order::Middle)
        .fade_in(false)
        .interactable(is_open)
        .show(ctx, |ui| {
            ui.multiply_opacity(content_opacity);
            popover_card_frame(tokens).show(ui, |ui| {
                ui.set_width(w - 28.0);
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

    // Click outside popover (and outside bottom control bar) dismisses cleanly.
    if is_open
        && ctx.input(|i| i.pointer.primary_pressed())
        && let Some(ptr) = ctx.input(|i| i.pointer.interact_pos())
        && !area_resp.response.rect.contains(ptr)
        && ptr.y < stage_rect.bottom() - 92.0
    {
        state.active_popover = None;
    }
}

/// 1:1 GPUI Speed Popover (`w: 312px`): header with `16px BOLD mono`, `−0.1` / slider / `+0.1`, 4×2 `66×28` grid, footer.
fn render_speed_popover(state: &mut PlayerState, ui: &mut egui::Ui, tokens: &ThemeTokens) {
    let modified = (state.speed - 1.0).abs() > 0.01;
    let w = ui.available_width();

    // Header bar (`pb: 10, border_b: border_subtle`)
    ui.allocate_ui_with_layout(
        Vec2::new(w, 26.0),
        Layout::left_to_right(Align::Center),
        |ui| {
            ui.label(
                egui::RichText::new("播放倍速")
                    .size(FONT_MD)
                    .strong()
                    .color(tokens.fg_primary),
            );
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ui.label(
                    egui::RichText::new(format!("{:.2}x", state.speed))
                        .size(16.0)
                        .strong()
                        .monospace()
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
        [Pos2::new(ui.cursor().left(), div_y), Pos2::new(ui.cursor().left() + w, div_y)],
        Stroke::new(1.0, tokens.border_subtle),
    );
    ui.add_space(4.0);

    // Fine stepper + custom slider (`−0.1` | slider 0.25..4.0 | `+0.1`)
    ui.allocate_ui_with_layout(
        Vec2::new(w, 30.0),
        Layout::left_to_right(Align::Center),
        |ui| {
            ui.spacing_mut().item_spacing.x = 8.0;
            if secondary_button(ui, "−0.1", ButtonTone::Normal, false, tokens).clicked() {
                state.set_speed(state.speed - 0.1);
            }
            let slider_w = (w - 116.0).max(80.0);
            let mut sp = state.speed as f32;
            if clickable_slider_bar(ui, &mut sp, 0.25, 4.0, 0.05, modified, slider_w, tokens) {
                state.set_speed(f64::from(sp));
            }
            if secondary_button(ui, "+0.1", ButtonTone::Normal, false, tokens).clicked() {
                state.set_speed(state.speed + 0.1);
            }
        },
    );

    // 4×2 Preset Grid (`66×28px`, `gap: 6`, `r: 7`, `12px mono`)
    for row in SPEED_PRESETS.chunks(4) {
        ui.allocate_ui_with_layout(
            Vec2::new(w, 28.0),
            Layout::left_to_right(Align::Center),
            |ui| {
                ui.spacing_mut().item_spacing.x = 6.0;
                let cell_w = ((w - 18.0) / 4.0).floor();
                for &preset in row {
                    let active = (state.speed - preset).abs() < 0.02;
                    let (r, resp) = ui.allocate_exact_size(Vec2::new(cell_w, 28.0), Sense::click());
                    let bg = if active {
                        tokens.accent_primary
                    } else if resp.hovered() {
                        tokens.control_hover
                    } else {
                        tokens.control_fill
                    };
                    ui.painter().rect_filled(r, CornerRadius::same(7), bg);
                    if !active {
                        ui.painter().rect_stroke(
                            r,
                            CornerRadius::same(7),
                            Stroke::new(1.0, tokens.border_subtle),
                            StrokeKind::Inside,
                        );
                    }
                    let txt = if (preset.fract()).abs() < 0.01 {
                        format!("{preset:.1}x")
                    } else {
                        format!("{preset}x")
                    };
                    ui.painter().text(
                        r.center(),
                        Align2::CENTER_CENTER,
                        txt,
                        FontId::monospace(FONT_SM),
                        if active {
                            tokens.fg_inverse
                        } else {
                            tokens.fg_primary
                        },
                    );
                    if resp.hovered() {
                        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                    }
                    if resp.clicked() {
                        state.set_speed(preset);
                    }
                }
            },
        );
    }

    if popover_footer_bar(ui, "长按 → 临时 2.0x 倍速", modified, tokens) {
        state.set_speed(1.0);
    }
}

/// 1:1 GPUI Video Popover (`w: 376px`, `[画面 | 色彩]` 2 tabs + 6 picture rows + 5 color sliders incl. Hue + footer).
fn render_video_popover(
    state: &mut PlayerState,
    ui: &mut egui::Ui,
    ctx: &egui::Context,
    stage_rect: Rect,
    tokens: &ThemeTokens,
) {
    if let Some(tab) = pill_tabs_full(ui, "video_pop_tabs", &["画面", "色彩"], Some(state.ui.video_tab), tokens) {
        state.ui.video_tab = tab;
    }

    let body_h = (stage_rect.height() - 230.0).clamp(210.0, 268.0);
    ScrollArea::vertical()
        .id_salt("video_pop_scroll")
        .max_height(body_h)
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            if state.ui.video_tab == 0 {
                // Tab 1: 画面 (6 divider rows matching GPUI 1:1)
                popover_divider_row(ui, "画面模式", false, tokens, |ui| {
                    if let Some(idx) = pill_group(ui, &["原画", "影院", "Anime4K"], Some(state.ui.video_scene_mode), tokens) {
                        state.ui.video_scene_mode = idx;
                        let name = ["原画", "影院", "Anime4K"][idx];
                        state.show_toast(format!("画面模式: {name}"));
                    }
                });

                let aspects = ["auto", "16:9", "21:9", "4:3"];
                let aspect_labels = ["原始", "16:9", "21:9", "4:3"];
                let cur_aspect = aspects.iter().position(|a| *a == state.video_tune.aspect).unwrap_or(0);
                popover_divider_row(ui, "画面比例", false, tokens, |ui| {
                    if let Some(idx) = pill_group(ui, &aspect_labels, Some(cur_aspect), tokens) {
                        state.video_tune.aspect = aspects[idx].to_string();
                        state.apply_video_tune();
                    }
                });

                popover_divider_row(ui, "填充模式", false, tokens, |ui| {
                    if let Some(idx) = pill_group(ui, &["完整", "裁剪", "拉伸"], Some(state.ui.video_fit_mode), tokens) {
                        state.ui.video_fit_mode = idx;
                        match idx {
                            1 => {
                                let _ = state.engine.set_property_str("keepaspect", "yes");
                                let _ = state.engine.set_property_str("panscan", "1.0");
                            }
                            2 => {
                                let _ = state.engine.set_property_str("panscan", "0.0");
                                let _ = state.engine.set_property_str("keepaspect", "no");
                            }
                            _ => {
                                let _ = state.engine.set_property_str("panscan", "0.0");
                                let _ = state.engine.set_property_str("keepaspect", "yes");
                            }
                        }
                    }
                });

                let win_beh_idx = match state.settings.general.open_window_behavior {
                    OpenWindowBehavior::KeepWindow => 0,
                    OpenWindowBehavior::FitVideo => 1,
                    OpenWindowBehavior::FitAspect => 2,
                };
                popover_divider_row(ui, "窗口适应", false, tokens, |ui| {
                    if let Some(idx) = pill_group(ui, &["保持", "适应视频", "适应比例"], Some(win_beh_idx), tokens) {
                        state.settings.general.open_window_behavior = match idx {
                            0 => OpenWindowBehavior::KeepWindow,
                            1 => OpenWindowBehavior::FitVideo,
                            _ => OpenWindowBehavior::FitAspect,
                        };
                        state.save_settings();
                    }
                });

                popover_divider_row(ui, "窗口缩放", false, tokens, |ui| {
                    if let Some(idx) = pill_group(ui, &["0.5x", "1.0x", "1.5x", "2.0x"], None, tokens) {
                        let mult = [0.5f32, 1.0, 1.5, 2.0][idx];
                        let w = (1120.0 * mult).clamp(480.0, 2240.0);
                        let h = (680.0 * mult).clamp(270.0, 1360.0);
                        ctx.send_viewport_cmd(ViewportCommand::InnerSize(Vec2::new(w, h)));
                    }
                });

                popover_divider_row(ui, "旋转与镜像", true, tokens, |ui| {
                    let bar_w = 216.0;
                    let (bar_rect, _) = ui.allocate_exact_size(Vec2::new(bar_w, 28.0), Sense::hover());
                    ui.painter()
                        .rect_filled(bar_rect, CornerRadius::same(8), tokens.pill_track);
                    ui.painter().rect_stroke(
                        bar_rect,
                        CornerRadius::same(8),
                        Stroke::new(1.0, tokens.border_subtle),
                        StrokeKind::Inside,
                    );
                    let btn_w = (bar_w - 20.0) / 4.0;
                    let items = [
                        (0, IconKind::RotateCcw, false, bar_rect.left() + 2.0),
                        (1, IconKind::RotateCw, state.video_tune.rotate_deg != 0, bar_rect.left() + 4.0 + btn_w),
                        (2, IconKind::FlipH, state.video_tune.flip_h, bar_rect.left() + 14.0 + btn_w * 2.0),
                        (3, IconKind::FlipV, state.video_tune.flip_v, bar_rect.left() + 16.0 + btn_w * 3.0),
                    ];
                    // 1×14px center divider between rotate & flip
                    let div_x = bar_rect.center().x;
                    ui.painter().line_segment(
                        [Pos2::new(div_x, bar_rect.center().y - 7.0), Pos2::new(div_x, bar_rect.center().y + 7.0)],
                        Stroke::new(1.0, tokens.border_subtle),
                    );
                    for (id, kind, active, bx) in items {
                        let r = Rect::from_min_size(Pos2::new(bx, bar_rect.top() + 2.0), Vec2::new(btn_w, 24.0));
                        let resp = ui.interact(r, ui.make_persistent_id(format!("v_xform_{id}")), Sense::click());
                        if active {
                            ui.painter().rect_filled(r, CornerRadius::same(6), tokens.accent_hdr_bg);
                            ui.painter().rect_stroke(
                                r,
                                CornerRadius::same(6),
                                Stroke::new(1.0, tokens.accent_hdr_border),
                                StrokeKind::Inside,
                            );
                        } else if resp.hovered() {
                            ui.painter().rect_filled(r, CornerRadius::same(6), tokens.icon_hover);
                        }
                        paint_icon_in_rect(
                            ui,
                            &mut state.icons,
                            kind,
                            r,
                            14.0,
                            if active { tokens.accent_hdr } else { tokens.fg_icon },
                        );
                        if resp.hovered() {
                            ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                        }
                        if resp.clicked() {
                            match id {
                                0 => state.video_tune.rotate_deg = (state.video_tune.rotate_deg + 270) % 360,
                                1 => state.video_tune.rotate_deg = (state.video_tune.rotate_deg + 90) % 360,
                                2 => state.video_tune.flip_h = !state.video_tune.flip_h,
                                _ => state.video_tune.flip_v = !state.video_tune.flip_v,
                            }
                            state.apply_video_tune();
                        }
                    }
                });
            } else {
                // Tab 2: 色彩 (5 GPUI sliders with clickable amber reset readouts)
                ui.add_space(4.0);
                ui.spacing_mut().item_spacing.y = 8.0;
                let mut changed = false;
                changed |= tune_slider_row_with_reset(ui, "亮度", &mut state.video_tune.brightness, -30, 30, "", tokens);
                changed |= tune_slider_row_with_reset(ui, "对比度", &mut state.video_tune.contrast, -30, 30, "", tokens);
                changed |= tune_slider_row_with_reset(ui, "饱和度", &mut state.video_tune.saturation, -40, 40, "", tokens);
                changed |= tune_slider_row_with_reset(ui, "色调", &mut state.video_tune.hue, -60, 60, "°", tokens);
                changed |= tune_slider_row_with_reset(ui, "伽马", &mut state.video_tune.gamma, -20, 20, "", tokens);
                if changed {
                    state.apply_video_tune();
                }
            }
        });

    let dirty = state.video_tune.brightness != 0
        || state.video_tune.contrast != 0
        || state.video_tune.saturation != 0
        || state.video_tune.hue != 0
        || state.video_tune.gamma != 0
        || state.video_tune.rotate_deg != 0
        || state.video_tune.flip_h
        || state.video_tune.flip_v
        || state.video_tune.aspect != "auto"
        || state.ui.video_scene_mode != 0
        || state.ui.video_fit_mode != 0;

    let hint = if state.video_tune.rotate_deg != 0 {
        format!("旋转 {}° · 点击数值可单项复位", state.video_tune.rotate_deg)
    } else {
        "点击非零数值可单项复位".into()
    };
    if popover_footer_bar(ui, &hint, dirty, tokens) {
        state.video_tune = VideoTuneState::default();
        state.ui.video_scene_mode = 0;
        state.ui.video_fit_mode = 0;
        let _ = state.engine.set_property_str("panscan", "0.0");
        let _ = state.engine.set_property_str("keepaspect", "yes");
        state.apply_video_tune();
    }
}

/// 1:1 GPUI Audio Popover (`w: 376px`, `[音轨 | 声音调节]`, track rows + dashed add + 5 tuning rows + footer).
fn render_audio_popover(
    state: &mut PlayerState,
    ui: &mut egui::Ui,
    ctx: &egui::Context,
    stage_rect: Rect,
    tokens: &ThemeTokens,
) {
    if let Some(tab) = pill_tabs_full(ui, "audio_pop_tabs", &["音轨", "声音调节"], Some(state.ui.audio_tab), tokens) {
        state.ui.audio_tab = tab;
    }

    let body_h = (stage_rect.height() - 230.0).clamp(210.0, 268.0);
    ScrollArea::vertical()
        .id_salt("audio_pop_scroll")
        .max_height(body_h)
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            if state.ui.audio_tab == 0 {
                let tracks = state.telemetry.audio_tracks.clone();
                let active_aid = state.telemetry.active_audio_id;
                if tracks.is_empty() {
                    selectable_track_row(
                        ui,
                        "默认音轨",
                        Some("自动跟随主媒体流"),
                        Some(("内嵌", false)),
                        true,
                        tokens,
                    );
                } else {
                    for tr in &tracks {
                        let title = if tr.title.is_empty() {
                            format!("音轨 #{}", tr.id)
                        } else {
                            tr.title.clone()
                        };
                        let sub = if tr.meta_summary.is_empty() {
                            tr.lang.clone().unwrap_or_else(|| tr.codec.clone())
                        } else {
                            tr.meta_summary.clone()
                        };
                        let selected = active_aid == Some(tr.id);
                        if selectable_track_row(
                            ui,
                            &title,
                            Some(&sub),
                            Some((if tr.is_external { "外挂" } else { "内嵌" }, tr.is_external)),
                            selected,
                            tokens,
                        )
                        .clicked()
                        {
                            let _ = state.engine.select_audio_track(tr.id);
                        }
                    }
                }
                ui.add_space(6.0);
                if dashed_add_button(ui, "+ 加载外挂音轨…", tokens).clicked() {
                    state.open_external_audio_dialog(ctx);
                }
            } else {
                let dev_idx = match state.settings.av.audio_device.as_str() {
                    "hdmi" => 1,
                    "dac" => 2,
                    "headphones" => 3,
                    _ => 0,
                };
                popover_divider_row(ui, "输出设备", false, tokens, |ui| {
                    if let Some(idx) = pill_group(ui, &["默认", "HDMI", "DAC", "耳机"], Some(dev_idx), tokens) {
                        state.settings.av.audio_device = ["auto", "hdmi", "dac", "headphones"][idx].to_string();
                        state.save_settings();
                    }
                });
                popover_divider_row(ui, "音频场景", false, tokens, |ui| {
                    if let Some(idx) = pill_group(ui, &["原声", "清晰人声", "夜间"], Some(state.ui.audio_scene_mode), tokens) {
                        state.ui.audio_scene_mode = idx;
                    }
                });
                popover_divider_row(ui, "音频延迟", false, tokens, |ui| {
                    ui.spacing_mut().item_spacing.x = 6.0;
                    if secondary_button(ui, "+100ms", ButtonTone::Normal, false, tokens).clicked() {
                        state.ui.audio_delay_ms += 100;
                        let _ = state.engine.set_property_str(
                            "audio-delay",
                            &format!("{:.3}", f64::from(state.ui.audio_delay_ms) / 1000.0),
                        );
                    }
                    let modified = state.ui.audio_delay_ms != 0;
                    let (r, resp) = ui.allocate_exact_size(Vec2::new(62.0, 24.0), Sense::click());
                    if modified {
                        ui.painter().rect_filled(r, CornerRadius::same(6), tokens.accent_hdr_bg);
                        ui.painter().rect_stroke(
                            r,
                            CornerRadius::same(6),
                            Stroke::new(1.0, tokens.accent_hdr_border),
                            StrokeKind::Inside,
                        );
                        if resp.clicked() {
                            state.ui.audio_delay_ms = 0;
                            let _ = state.engine.set_property_str("audio-delay", "0");
                        }
                    }
                    ui.painter().text(
                        r.center(),
                        Align2::CENTER_CENTER,
                        format!("{}ms", state.ui.audio_delay_ms),
                        FontId::monospace(FONT_XS),
                        if modified { tokens.accent_hdr } else { tokens.fg_muted },
                    );
                    if secondary_button(ui, "−100ms", ButtonTone::Normal, false, tokens).clicked() {
                        state.ui.audio_delay_ms -= 100;
                        let _ = state.engine.set_property_str(
                            "audio-delay",
                            &format!("{:.3}", f64::from(state.ui.audio_delay_ms) / 1000.0),
                        );
                    }
                });
                popover_divider_row(ui, "声道模式", false, tokens, |ui| {
                    if let Some(idx) = pill_group(ui, &["自动", "立体声", "5.1", "单声道"], Some(state.ui.audio_channel_mode), tokens) {
                        state.ui.audio_channel_mode = idx;
                        let ch = ["auto-safe", "stereo", "5.1", "mono"][idx];
                        let _ = state.engine.set_property_str("audio-channels", ch);
                    }
                });
                popover_divider_row(ui, "仅音频模式", true, tokens, |ui| {
                    let mut checked = state.audio_only_mode;
                    if toggle_switch(ui, &mut checked, tokens).clicked() {
                        state.audio_only_mode = checked;
                    }
                });
            }
        });

    let scene = ["原声", "清晰人声", "夜间"][state.ui.audio_scene_mode];
    let dirty = state.ui.audio_scene_mode != 0 || state.ui.audio_delay_ms != 0 || state.ui.audio_channel_mode != 0;
    if popover_footer_bar(
        ui,
        &format!("{scene} · 延迟 {}ms", state.ui.audio_delay_ms),
        dirty,
        tokens,
    ) {
        state.ui.audio_scene_mode = 0;
        state.ui.audio_delay_ms = 0;
        state.ui.audio_channel_mode = 0;
        let _ = state.engine.set_property_str("audio-delay", "0");
        let _ = state.engine.set_property_str("audio-channels", "auto-safe");
    }
}

/// 1:1 GPUI Subtitle Popover (`w: 376px`, `[字幕 | 字幕调节]` + 7 styling controls + footer).
fn render_subtitle_popover(
    state: &mut PlayerState,
    ui: &mut egui::Ui,
    ctx: &egui::Context,
    stage_rect: Rect,
    tokens: &ThemeTokens,
) {
    if let Some(tab) = pill_tabs_full(ui, "sub_pop_tabs", &["字幕", "字幕调节"], Some(state.ui.sub_tab), tokens) {
        state.ui.sub_tab = tab;
    }

    let body_h = (stage_rect.height() - 230.0).clamp(210.0, 268.0);
    ScrollArea::vertical()
        .id_salt("sub_pop_scroll")
        .max_height(body_h)
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            if state.ui.sub_tab == 0 {
                let subs = state.telemetry.sub_tracks.clone();
                let active_sid = state.telemetry.active_sub_id;
                let sec_sid = state.telemetry.secondary_sub_id;
                let none_selected = active_sid.is_none();
                if selectable_track_row(ui, "关闭字幕", None, None, none_selected, tokens).clicked() {
                    let _ = state.engine.select_subtitles(None, None);
                }
                for tr in &subs {
                    let title = if tr.title.is_empty() {
                        format!("字幕 #{}", tr.id)
                    } else {
                        tr.title.clone()
                    };
                    let sub_lbl = tr.lang.as_deref().unwrap_or(&tr.codec);
                    if selectable_track_row(
                        ui,
                        &title,
                        Some(sub_lbl),
                        Some((if tr.is_external { "外挂" } else { "内嵌" }, tr.is_external)),
                        active_sid == Some(tr.id),
                        tokens,
                    )
                    .clicked()
                    {
                        let _ = state.engine.select_subtitles(Some(tr.id), sec_sid);
                    }
                }
                ui.add_space(6.0);
                if dashed_add_button(ui, "+ 加载外挂字幕…", tokens).clicked() {
                    state.open_external_subtitle_dialog(ctx);
                }
            } else {
                let font_presets = ["default", "sans", "kai", "serif", "mono"];
                let font_labels = ["自动", "黑体", "楷体", "宋体", "等宽"];
                let cur_font = font_presets
                    .iter()
                    .position(|f| *f == state.settings.av.subtitle_font_preset)
                    .unwrap_or(0);
                popover_divider_row(ui, "字体", false, tokens, |ui| {
                    if let Some(idx) = pill_group(ui, &font_labels, Some(cur_font), tokens) {
                        state.settings.av.subtitle_font_preset = font_presets[idx].to_string();
                        state.save_settings();
                    }
                });
                popover_divider_row(ui, "字号", false, tokens, |ui| {
                    ui.spacing_mut().item_spacing.x = 8.0;
                    ui.label(
                        egui::RichText::new(format!("{}px", state.settings.av.subtitle_font_size_px))
                            .size(FONT_XS)
                            .monospace()
                            .color(tokens.fg_secondary),
                    );
                    let mut sz = f32::from(state.settings.av.subtitle_font_size_px);
                    if clickable_slider_bar(ui, &mut sz, 15.0, 30.0, 1.0, false, 120.0, tokens) {
                        state.settings.av.subtitle_font_size_px = sz.round() as u8;
                        state.sub_scale = f64::from(sz) / 20.0;
                        let _ = state
                            .engine
                            .set_property_str("sub-scale", &format!("{:.2}", state.sub_scale));
                        state.save_settings();
                    }
                });
                popover_divider_row(ui, "颜色", false, tokens, |ui| {
                    ui.spacing_mut().item_spacing.x = 8.0;
                    let swatches = [
                        ("#F8FAFC", Color32::from_rgb(0xF8, 0xFA, 0xFC)),
                        ("#F6D578", Color32::from_rgb(0xF6, 0xD5, 0x78)),
                        ("#8BE9FD", Color32::from_rgb(0x8B, 0xE9, 0xFD)),
                    ];
                    for (hex, col) in swatches.into_iter().rev() {
                        let active = state.settings.av.subtitle_color_hex.eq_ignore_ascii_case(hex);
                        let (r, resp) = ui.allocate_exact_size(Vec2::splat(20.0), Sense::click());
                        ui.painter().circle_filled(r.center(), 8.5, col);
                        if active {
                            ui.painter().circle_stroke(r.center(), 9.5, Stroke::new(2.0, tokens.playhead_thumb));
                        }
                        if resp.hovered() {
                            ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                        }
                        if resp.clicked() {
                            state.settings.av.subtitle_color_hex = hex.to_string();
                            let _ = state.engine.set_property_str("sub-color", hex);
                            state.save_settings();
                        }
                    }
                });
                popover_divider_row(ui, "描边", false, tokens, |ui| {
                    if toggle_switch(ui, &mut state.settings.av.subtitle_stroke, tokens).clicked() {
                        let border = if state.settings.av.subtitle_stroke { "2.5" } else { "0" };
                        let _ = state.engine.set_property_str("sub-border-size", border);
                        state.save_settings();
                    }
                });
                popover_divider_row(ui, "覆盖 ASS 样式", false, tokens, |ui| {
                    if toggle_switch(ui, &mut state.settings.av.ass_override_default, tokens).clicked() {
                        let val = if state.settings.av.ass_override_default { "force" } else { "no" };
                        let _ = state.engine.set_property_str("sub-ass-override", val);
                        state.save_settings();
                    }
                });
                popover_divider_row(ui, "位置", false, tokens, |ui| {
                    let pos_idx = usize::from(state.ui.sub_pos_top);
                    if let Some(idx) = pill_group(ui, &["底部", "顶部"], Some(pos_idx), tokens) {
                        state.ui.sub_pos_top = idx == 1;
                        let _ = state
                            .engine
                            .set_property_str("sub-pos", if state.ui.sub_pos_top { "10" } else { "96" });
                    }
                });
                popover_divider_row(ui, "字幕延迟", true, tokens, |ui| {
                    ui.spacing_mut().item_spacing.x = 6.0;
                    if secondary_button(ui, "+0.5s", ButtonTone::Normal, false, tokens).clicked() {
                        state.sub_delay_sec += 0.5;
                        let _ = state.engine.set_property_str("sub-delay", &format!("{:.2}", state.sub_delay_sec));
                    }
                    let modified = state.sub_delay_sec.abs() > 0.01;
                    let (r, resp) = ui.allocate_exact_size(Vec2::new(50.0, 24.0), Sense::click());
                    if modified {
                        ui.painter().rect_filled(r, CornerRadius::same(6), tokens.accent_hdr_bg);
                        ui.painter().rect_stroke(
                            r,
                            CornerRadius::same(6),
                            Stroke::new(1.0, tokens.accent_hdr_border),
                            StrokeKind::Inside,
                        );
                        if resp.clicked() {
                            state.sub_delay_sec = 0.0;
                            let _ = state.engine.set_property_str("sub-delay", "0");
                        }
                    }
                    ui.painter().text(
                        r.center(),
                        Align2::CENTER_CENTER,
                        format!("{:+.1}s", state.sub_delay_sec),
                        FontId::monospace(FONT_XS),
                        if modified { tokens.accent_hdr } else { tokens.fg_muted },
                    );
                    if secondary_button(ui, "−0.5s", ButtonTone::Normal, false, tokens).clicked() {
                        state.sub_delay_sec -= 0.5;
                        let _ = state.engine.set_property_str("sub-delay", &format!("{:.2}", state.sub_delay_sec));
                    }
                });
            }
        });

    let dirty = state.sub_delay_sec.abs() > 0.01
        || state.settings.av.subtitle_font_size_px != 20
        || !state.settings.av.subtitle_color_hex.eq_ignore_ascii_case("#F8FAFC")
        || !state.settings.av.subtitle_stroke
        || state.settings.av.ass_override_default
        || state.ui.sub_pos_top;
    if popover_footer_bar(
        ui,
        &format!(
            "字号 {}px · 延迟 {:+.1}s",
            state.settings.av.subtitle_font_size_px, state.sub_delay_sec
        ),
        dirty,
        tokens,
    ) {
        state.sub_delay_sec = 0.0;
        state.sub_scale = 1.0;
        state.ui.sub_pos_top = false;
        state.settings.av.subtitle_font_size_px = 20;
        state.settings.av.subtitle_color_hex = "#F8FAFC".into();
        state.settings.av.subtitle_stroke = true;
        state.settings.av.ass_override_default = false;
        let _ = state.engine.set_property_str("sub-delay", "0");
        let _ = state.engine.set_property_str("sub-scale", "1.0");
        let _ = state.engine.set_property_str("sub-pos", "96");
        let _ = state.engine.set_property_str("sub-color", "#F8FAFC");
        let _ = state.engine.set_property_str("sub-border-size", "2.5");
        let _ = state.engine.set_property_str("sub-ass-override", "no");
        state.save_settings();
    }
}

/// 1:1 GPUI Audio Synced Lyrics Popover (`w: 312px`, `offset_right: 151`).
fn render_lyrics_popover(
    state: &mut PlayerState,
    ui: &mut egui::Ui,
    ctx: &egui::Context,
    tokens: &ThemeTokens,
) {
    let w = ui.available_width();
    ui.label(
        egui::RichText::new("歌词设置")
            .size(FONT_MD)
            .strong()
            .color(tokens.fg_primary),
    );
    let y = ui.cursor().top() + 2.0;
    ui.painter().line_segment(
        [Pos2::new(ui.cursor().left(), y), Pos2::new(ui.cursor().left() + w, y)],
        Stroke::new(1.0, tokens.border_subtle),
    );
    ui.add_space(4.0);

    popover_divider_row(ui, "显示歌词面板", false, tokens, |ui| {
        toggle_switch(ui, &mut state.show_lyrics_panel, tokens);
    });
    popover_divider_row(ui, "双语翻译", false, tokens, |ui| {
        if toggle_switch(ui, &mut state.settings.av.show_bilingual_lyric_translation, tokens).clicked() {
            state.save_settings();
        }
    });
    popover_divider_row(ui, "歌词偏移", false, tokens, |ui| {
        ui.spacing_mut().item_spacing.x = 6.0;
        if secondary_button(ui, "+0.5s", ButtonTone::Normal, false, tokens).clicked() {
            state.ui.lyrics_offset_sec += 0.5;
        }
        let modified = state.ui.lyrics_offset_sec.abs() > 0.01;
        let (r, resp) = ui.allocate_exact_size(Vec2::new(48.0, 24.0), Sense::click());
        if modified {
            ui.painter().rect_filled(r, CornerRadius::same(6), tokens.accent_hdr_bg);
            if resp.clicked() {
                state.ui.lyrics_offset_sec = 0.0;
            }
        }
        ui.painter().text(
            r.center(),
            Align2::CENTER_CENTER,
            format!("{:+.1}s", state.ui.lyrics_offset_sec),
            FontId::monospace(FONT_XS),
            if modified { tokens.accent_hdr } else { tokens.fg_muted },
        );
        if secondary_button(ui, "−0.5s", ButtonTone::Normal, false, tokens).clicked() {
            state.ui.lyrics_offset_sec -= 0.5;
        }
    });
    popover_divider_row(ui, "歌词字号", true, tokens, |ui| {
        ui.spacing_mut().item_spacing.x = 8.0;
        ui.label(
            egui::RichText::new(format!("{}px", state.settings.av.lyric_font_size_px))
                .size(FONT_XS)
                .monospace()
                .color(tokens.fg_secondary),
        );
        let mut sz = f32::from(state.settings.av.lyric_font_size_px);
        if clickable_slider_bar(ui, &mut sz, 16.0, 30.0, 1.0, false, 110.0, tokens) {
            state.settings.av.lyric_font_size_px = sz.round() as u8;
            state.save_settings();
        }
    });

    ui.add_space(4.0);
    if dashed_add_button(ui, "+ 加载外挂歌词…", tokens).clicked() {
        state.open_external_lyrics_dialog(ctx);
    }

    let dirty = state.ui.lyrics_offset_sec.abs() > 0.01
        || state.settings.av.lyric_font_size_px != 22
        || !state.settings.av.show_bilingual_lyric_translation;
    if popover_footer_bar(
        ui,
        &format!("字号 {}px · 偏移 {:+.1}s", state.settings.av.lyric_font_size_px, state.ui.lyrics_offset_sec),
        dirty,
        tokens,
    ) {
        state.ui.lyrics_offset_sec = 0.0;
        state.settings.av.lyric_font_size_px = 22;
        state.settings.av.show_bilingual_lyric_translation = true;
        state.save_settings();
    }
}

/// 1:1 GPUI Tools Popover (`w: 312px`, `offset_right: 66`, structured divider rows).
fn render_tools_popover(
    state: &mut PlayerState,
    ui: &mut egui::Ui,
    ctx: &egui::Context,
    stage_rect: Rect,
    tokens: &ThemeTokens,
) {
    let w = ui.available_width();
    ui.label(
        egui::RichText::new("更多工具")
            .size(FONT_MD)
            .strong()
            .color(tokens.fg_primary),
    );
    let y = ui.cursor().top() + 2.0;
    ui.painter().line_segment(
        [Pos2::new(ui.cursor().left(), y), Pos2::new(ui.cursor().left() + w, y)],
        Stroke::new(1.0, tokens.border_subtle),
    );
    ui.add_space(4.0);

    let max_body_h = (stage_rect.height() - 172.0).clamp(160.0, 380.0);
    ScrollArea::vertical()
        .id_salt("tools_pop_scroll")
        .max_height(max_body_h)
        .show(ui, |ui| {
            ui.set_width(ui.available_width());

            if stage_rect.width() < 640.0 {
                popover_divider_row(ui, "快捷控制", false, tokens, |ui| {
                    ui.spacing_mut().item_spacing.x = 4.0;
                    if secondary_button(ui, "字幕", ButtonTone::Normal, false, tokens).clicked() {
                        state.active_popover = Some(ActivePopover::Subtitle);
                    }
                    if secondary_button(ui, "音轨", ButtonTone::Normal, false, tokens).clicked() {
                        state.active_popover = Some(ActivePopover::Audio);
                    }
                    if secondary_button(ui, "画面", ButtonTone::Normal, false, tokens).clicked() {
                        state.active_popover = Some(ActivePopover::Video);
                    }
                });
            }

            popover_divider_row(ui, "截屏与导出", false, tokens, |ui| {
                ui.spacing_mut().item_spacing.x = 6.0;
                if secondary_button(ui, "GIF", ButtonTone::Normal, false, tokens).clicked() {
                    state.active_popover = None;
                    state.ui.gif_start_sec = state.active_position_sec();
                    state.ui.show_gif_snap = true;
                }
                if secondary_button(ui, "预览墙", ButtonTone::Normal, false, tokens).clicked() {
                    state.active_popover = None;
                    state.ui.show_contact_sheet = true;
                }
                if secondary_button(ui, "截图", ButtonTone::Normal, false, tokens).clicked() {
                    state.active_popover = None;
                    state.take_screenshot();
                }
            });

            popover_divider_row(ui, "跳转时间", false, tokens, |ui| {
                if secondary_button(ui, "输入时间点…", ButtonTone::Normal, false, tokens).clicked() {
                    state.active_popover = None;
                    state.show_goto_time = true;
                }
            });

            let ab_label = match (state.ab_loop_a, state.ab_loop_b) {
                (None, _) => "设 A",
                (Some(_), None) => "设 B",
                (Some(_), Some(_)) => "循环中",
            };
            let ab_tone = if state.ab_loop_a.is_some() {
                ButtonTone::Amber
            } else {
                ButtonTone::Normal
            };
            popover_divider_row(ui, "A-B 循环", false, tokens, |ui| {
                ui.spacing_mut().item_spacing.x = 6.0;
                if state.ab_loop_a.is_some()
                    && secondary_button(ui, "清除", ButtonTone::Normal, false, tokens).clicked()
                {
                    state.ab_loop_a = None;
                    state.ab_loop_b = None;
                }
                if secondary_button(ui, ab_label, ab_tone, false, tokens).clicked() {
                    state.set_ab_loop_point();
                }
            });

            popover_divider_row(ui, "跳过片头片尾", false, tokens, |ui| {
                ui.spacing_mut().item_spacing.x = 6.0;
                let outro_lbl = state
                    .ui
                    .outro_skip_sec
                    .map(|s| format!("片尾 {}", format_timecode(s, false)))
                    .unwrap_or_else(|| "设片尾".into());
                let intro_lbl = state
                    .ui
                    .intro_skip_sec
                    .map(|s| format!("片头 {}", format_timecode(s, false)))
                    .unwrap_or_else(|| "设片头".into());
                if secondary_button(
                    ui,
                    &outro_lbl,
                    if state.ui.outro_skip_sec.is_some() {
                        ButtonTone::Amber
                    } else {
                        ButtonTone::Normal
                    },
                    false,
                    tokens,
                )
                .clicked()
                {
                    if state.ui.outro_skip_sec.is_some() {
                        state.ui.outro_skip_sec = None;
                    } else {
                        let dur = state.active_duration_sec();
                        let remaining = (dur - state.active_position_sec()).max(0.0);
                        if dur > 1.0 && remaining > 1.0 {
                            state.ui.outro_skip_sec = Some(remaining);
                            state.show_toast(format!(
                                "已设片尾跳过（剩余 {}）",
                                format_timecode(remaining, false)
                            ));
                        }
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
                    false,
                    tokens,
                )
                .clicked()
                {
                    state.ui.intro_skip_sec = if state.ui.intro_skip_sec.is_some() {
                        None
                    } else {
                        Some(state.active_position_sec())
                    };
                }
            });

            // Sleep Timer full-width row (`关 / 15m / 30m / 60m`)
            ui.add_space(4.0);
            ui.allocate_ui_with_layout(
                Vec2::new(ui.available_width(), 20.0),
                Layout::left_to_right(Align::Center),
                |ui| {
                    ui.label(
                        egui::RichText::new("睡眠定时")
                            .size(FONT_SM)
                            .color(tokens.fg_secondary),
                    );
                    if let Some(deadline) = state.ui.sleep_timer_deadline {
                        ctx.request_repaint_after(std::time::Duration::from_secs(1));
                        let rem = deadline
                            .saturating_duration_since(std::time::Instant::now())
                            .as_secs();
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            ui.label(
                                egui::RichText::new(format!("剩余 {}:{:02}", rem / 60, rem % 60))
                                    .size(FONT_XS)
                                    .monospace()
                                    .color(tokens.accent_hdr),
                            );
                        });
                    }
                },
            );
            let cur_sleep = match state.ui.sleep_timer_mins {
                None => 0,
                Some(15) => 1,
                Some(30) => 2,
                _ => 3,
            };
            if let Some(idx) = pill_tabs_full(
                ui,
                "tools_sleep_timer",
                &["关", "15m", "30m", "60m"],
                Some(cur_sleep),
                tokens,
            ) {
                let mins = [None, Some(15), Some(30), Some(60)][idx];
                state.set_sleep_timer(mins);
            }
            ui.add_space(4.0);

            popover_divider_row(ui, "窗口大小", false, tokens, |ui| {
                if let Some(idx) = pill_group(ui, &["0.5x", "1.0x", "1.5x", "2.0x"], None, tokens) {
                    let mult = [0.5f32, 1.0, 1.5, 2.0][idx];
                    ctx.send_viewport_cmd(ViewportCommand::InnerSize(Vec2::new(
                        (1120.0 * mult).clamp(480.0, 2240.0),
                        (680.0 * mult).clamp(270.0, 1360.0),
                    )));
                }
            });

            popover_divider_row(ui, "快速打开", true, tokens, |ui| {
                ui.spacing_mut().item_spacing.x = 6.0;
                if secondary_button(ui, "演示", ButtonTone::Normal, false, tokens).clicked() {
                    state.active_popover = None;
                    state.load_demo_showcase(ctx);
                }
                if secondary_button(ui, "网络", ButtonTone::Normal, false, tokens).clicked() {
                    state.active_popover = None;
                    state.show_open_url = true;
                }
                if secondary_button(ui, "快搜", ButtonTone::Normal, false, tokens).clicked() {
                    state.active_popover = None;
                    state.ui.show_quick_search = true;
                }
            });
        });
}

/// 1:1 GPUI Top-Left Media Specs & Engine Diagnostics Card (`left: 18, top: 56, w: 400`, `[概览 | 详情]`).
pub fn render_specs_card(
    state: &mut PlayerState,
    ctx: &egui::Context,
    stage_rect: Rect,
    tokens: &ThemeTokens,
    specs_t: f32,
) {
    let w = 400.0f32.min((stage_rect.width() - 36.0).max(300.0));
    let drop_y = -crate::components::motion::travel_px(6.0) * (1.0 - specs_t);
    Area::new(Id::unique("candy_specs_card"))
        .fixed_pos(Pos2::new(
            stage_rect.left() + 18.0,
            stage_rect.top() + 56.0 + drop_y,
        ))
        .order(Order::Middle)
        .fade_in(false)
        .interactable(state.show_specs_card && specs_t > 0.35)
        .show(ctx, |ui| {
            ui.multiply_opacity(specs_t);
            popover_card_frame(tokens).show(ui, |ui| {
                ui.set_width(w - 28.0);
                ui.spacing_mut().item_spacing.y = 8.0;

                // Header (`pb: 8, border_b: border_subtle`, left title + right `[概览 | 详情]` + Close)
                ui.allocate_ui_with_layout(
                    Vec2::new(ui.available_width(), 30.0),
                    Layout::left_to_right(Align::Center),
                    |ui| {
                        ui.label(
                            egui::RichText::new("媒体信息")
                                .size(FONT_MD)
                                .strong()
                                .color(tokens.fg_primary),
                        );
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            ui.spacing_mut().item_spacing.x = 6.0;
                            if icon_button(ui, &mut state.icons, IconKind::Close, 28.0, 13.0, tokens, false, false).clicked() {
                                state.show_specs_card = false;
                            }
                            if let Some(tab) = pill_group(ui, &["概览", "详情"], Some(state.ui.specs_tab), tokens) {
                                state.ui.specs_tab = tab;
                            }
                        });
                    },
                );
                let div_y = ui.cursor().top();
                ui.painter().line_segment(
                    [
                        Pos2::new(ui.cursor().left(), div_y),
                        Pos2::new(ui.cursor().left() + ui.available_width(), div_y),
                    ],
                    Stroke::new(1.0, tokens.border_subtle),
                );

                // Fixed `244px` body matching GPUI `tab_specs.rs`
                ScrollArea::vertical()
                    .id_salt("specs_body_scroll")
                    .max_height(244.0)
                    .min_scrolled_height(244.0)
                    .show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        if state.ui.specs_tab == 0 {
                            Frame::new()
                                .fill(tokens.pill_track)
                                .stroke(Stroke::new(1.0, tokens.border_subtle))
                                .corner_radius(CornerRadius::same(10))
                                .inner_margin(Margin::symmetric(12, 4))
                                .show(ui, |ui| {
                                    ui.set_width(ui.available_width());
                                    let file_lbl = if state.filename.is_empty() {
                                        "未加载媒体".to_string()
                                    } else {
                                        state.filename.clone()
                                    };
                                    let dur_lbl = format_timecode(state.active_duration_sec(), false);
                                    let res_lbl = if state.telemetry.video_width > 0 {
                                        format!(
                                            "{}×{} @ {:.2} fps",
                                            state.telemetry.video_width,
                                            state.telemetry.video_height,
                                            state.telemetry.fps.max(0.0)
                                        )
                                    } else if state.is_audio_stage() {
                                        "纯音频舞台".into()
                                    } else {
                                        "—".into()
                                    };
                                    kv_sheet_row(ui, "文件名", &file_lbl, false, tokens);
                                    kv_sheet_row(ui, "分辨率", &res_lbl, false, tokens);
                                    kv_sheet_row(ui, "总时长", &dur_lbl, false, tokens);
                                    kv_sheet_row(ui, "渲染后端", &state.renderer_diag.backend_label, false, tokens);
                                    kv_sheet_row(ui, "GPU 设备", &state.renderer_diag.renderer, false, tokens);
                                    kv_sheet_row(ui, "操作系统", &state.renderer_diag.os_label, true, tokens);
                                });

                            ui.add_space(8.0);
                            // Tech Badges strip (`20px` tall mono badges)
                            ui.horizontal_wrapped(|ui| {
                                ui.spacing_mut().item_spacing = Vec2::new(6.0, 6.0);
                                tech_badge(
                                    ui,
                                    if state.renderer_diag.hdr_passthrough_active {
                                        "D3D11 HDR"
                                    } else {
                                        "OpenGL"
                                    },
                                    if state.renderer_diag.hdr_passthrough_active {
                                        tokens.accent_hdr
                                    } else {
                                        tokens.accent_ok
                                    },
                                    tokens,
                                );
                                if !state.telemetry.video_codec.is_empty() {
                                    tech_badge(ui, &state.telemetry.video_codec.to_uppercase(), tokens.fg_secondary, tokens);
                                }
                                if !state.telemetry.audio_codec.is_empty() {
                                    tech_badge(ui, &state.telemetry.audio_codec.to_uppercase(), tokens.fg_secondary, tokens);
                                }
                                if !state.track_spec_badge.is_empty() {
                                    tech_badge(ui, &state.track_spec_badge, tokens.accent_primary_hover, tokens);
                                }
                            });
                        } else {
                            let report = format!(
                                "OS          : {}\nRenderer    : {}\nGPU         : {} ({})\nAPI Version : {}\nCJK Font    : {}\nlibmpv      : {}\nVideo Codec : {}\nAudio Codec : {}\nFile        : {}\nData Dir    : {}",
                                state.renderer_diag.os_label,
                                state.renderer_diag.backend_label,
                                state.renderer_diag.renderer,
                                state.renderer_diag.vendor,
                                state.renderer_diag.version,
                                state.loaded_cjk_font.as_deref().unwrap_or("Default"),
                                state.mpv_init_error.as_deref().unwrap_or("OK (libmpv active)"),
                                state.telemetry.video_codec,
                                state.telemetry.audio_codec,
                                state.filename,
                                state.data_dir.display(),
                            );
                            Frame::new()
                                .fill(tokens.pill_track)
                                .stroke(Stroke::new(1.0, tokens.border_subtle))
                                .corner_radius(CornerRadius::same(10))
                                .inner_margin(Margin::same(10))
                                .show(ui, |ui| {
                                    ui.set_width(ui.available_width());
                                    ui.label(
                                        egui::RichText::new(&report)
                                            .size(FONT_XS)
                                            .monospace()
                                            .color(tokens.fg_secondary),
                                    );
                                });
                            ui.add_space(6.0);
                            if secondary_button(ui, "复制诊断文本", ButtonTone::Normal, false, tokens).clicked() {
                                ctx.copy_text(report);
                                state.show_toast("已复制媒体与引擎诊断文本");
                            }
                        }
                    });
            });
        });
}

fn kv_sheet_row(
    ui: &mut egui::Ui,
    label: &str,
    val: &str,
    is_last: bool,
    tokens: &ThemeTokens,
) {
    let w = ui.available_width();
    let (rect, _) = ui.allocate_exact_size(Vec2::new(w, 30.0), Sense::hover());
    ui.painter().text(
        Pos2::new(rect.left(), rect.center().y),
        Align2::LEFT_CENTER,
        label,
        FontId::proportional(FONT_SM),
        tokens.fg_muted,
    );
    let val_clip = Rect::from_min_max(Pos2::new(rect.left() + 74.0, rect.top()), rect.max);
    ui.painter().with_clip_rect(val_clip).text(
        Pos2::new(rect.right(), rect.center().y),
        Align2::RIGHT_CENTER,
        val,
        FontId::proportional(FONT_SM),
        tokens.fg_primary,
    );
    if !is_last {
        ui.painter().line_segment(
            [Pos2::new(rect.left(), rect.bottom()), Pos2::new(rect.right(), rect.bottom())],
            Stroke::new(1.0, tokens.row_divider),
        );
    }
}

fn tech_badge(ui: &mut egui::Ui, txt: &str, fg: Color32, tokens: &ThemeTokens) {
    let g = ui
        .painter()
        .layout_no_wrap(txt.to_owned(), FontId::monospace(FONT_XS), fg);
    let (r, _) = ui.allocate_exact_size(Vec2::new((g.size().x + 12.0).ceil(), 20.0), Sense::hover());
    ui.painter()
        .rect_filled(r, CornerRadius::same(5), tokens.control_fill);
    ui.painter().rect_stroke(
        r,
        CornerRadius::same(5),
        Stroke::new(1.0, tokens.border_subtle),
        StrokeKind::Inside,
    );
    ui.painter()
        .text(r.center(), Align2::CENTER_CENTER, txt, FontId::monospace(FONT_XS), fg);
}
