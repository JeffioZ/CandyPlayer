//! Dedicated Obsidian-Glass Missing / Failed `libmpv` Decoder Setup Stage.
//! Shown immediately on startup (no playback attempt needed) whenever `libmpv-2.dll`,
//! `libmpv.2.dylib`, or `libmpv.so.2` is missing or fails to initialize, with live
//! hot-reload, folder open, native library picker, drag-and-drop install, and OS-specific
//! recovery guidance across Windows, macOS, and Linux.

use crate::components::icons::{IconKind, paint_icon_in_rect};
use crate::components::widgets::{
    paint_galley_centered_y, paint_text_centered_y, paint_top_specular_line, truncate_text_to_width,
};
use crate::state::PlayerState;
use crate::theme::tokens::{
    FONT_BASE, FONT_LG, FONT_SM, FONT_XS, RADIUS_PILL, ThemeTokens, font_medium, font_semibold,
};
use candy_engine::mpv::ffi::{expected_libmpv_filename, preferred_libmpv_install_dir};
use egui::{
    Align, Color32, CornerRadius, FontId, Frame, Id, Layout, Margin, Pos2, Rect, RichText,
    ScrollArea, Sense, Shadow, Stroke, StrokeKind, Vec2,
};

fn pill_action_button(
    ui: &mut egui::Ui,
    icons: &mut crate::components::icons::IconAtlas,
    icon: IconKind,
    label: &str,
    primary: bool,
    tokens: &ThemeTokens,
) -> egui::Response {
    let font = if primary {
        font_medium(FONT_SM)
    } else {
        FontId::proportional(FONT_SM)
    };
    let fg_preview = if primary {
        tokens.fg_inverse
    } else {
        tokens.fg_primary
    };
    let galley = ui
        .painter()
        .layout_no_wrap(label.to_string(), font.clone(), fg_preview);
    let h = 34.0;
    let pad_x = 14.0;
    let icon_sz = 14.0;
    let gap = 6.0;
    let w = (pad_x * 2.0 + icon_sz + gap + galley.size().x).ceil();

    let (rect, resp) = ui.allocate_exact_size(Vec2::new(w, h), Sense::click());
    if resp.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }

    let (bg, border, fg) = if primary {
        let fill = if resp.is_pointer_button_down_on() {
            tokens.accent_primary_active
        } else if resp.hovered() {
            tokens.accent_primary_hover
        } else {
            tokens.accent_primary
        };
        (fill, Color32::TRANSPARENT, tokens.fg_inverse)
    } else {
        let fill = if resp.is_pointer_button_down_on() {
            tokens.control_pressed
        } else if resp.hovered() {
            tokens.control_hover
        } else {
            tokens.control_fill
        };
        let stroke_col = if resp.hovered() {
            tokens.border_control_hover
        } else {
            tokens.border_control
        };
        (fill, stroke_col, tokens.fg_primary)
    };

    if primary {
        let shadow = Shadow {
            offset: [0, 3],
            blur: 10,
            spread: 0,
            color: Color32::from_rgba_unmultiplied(
                tokens.accent_primary.r(),
                tokens.accent_primary.g(),
                tokens.accent_primary.b(),
                48,
            ),
        };
        ui.painter()
            .add(shadow.as_shape(rect, CornerRadius::same(RADIUS_PILL)));
    }

    ui.painter()
        .rect_filled(rect, CornerRadius::same(RADIUS_PILL), bg);
    if border != Color32::TRANSPARENT {
        ui.painter().rect_stroke(
            rect,
            CornerRadius::same(RADIUS_PILL),
            Stroke::new(1.0, border),
            StrokeKind::Inside,
        );
    }

    let content_w = icon_sz + gap + galley.size().x;
    let start_x = rect.center().x - content_w * 0.5;
    let icon_rect = Rect::from_center_size(
        Pos2::new(start_x + icon_sz * 0.5, rect.center().y),
        Vec2::splat(icon_sz),
    );
    paint_icon_in_rect(ui, icons, icon, icon_rect, icon_sz, fg);
    paint_galley_centered_y(
        ui,
        ui.painter(),
        start_x + icon_sz + gap,
        rect.center().y,
        Align::Min,
        label,
        &font,
        galley,
        fg,
    );
    resp
}

fn copyable_mono_bar(
    ui: &mut egui::Ui,
    icons: &mut crate::components::icons::IconAtlas,
    prefix: Option<&str>,
    text: &str,
    copy_tip: &str,
    width: f32,
    tokens: &ThemeTokens,
) -> bool {
    let h = 30.0;
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(width, h), Sense::click());
    if resp.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }

    let bg = if resp.is_pointer_button_down_on() {
        tokens.control_pressed
    } else if resp.hovered() {
        tokens.control_fill
    } else {
        tokens.l0_stage
    };
    let border = if resp.hovered() {
        tokens.border_control_hover
    } else {
        tokens.border_subtle
    };
    ui.painter().rect_filled(rect, CornerRadius::same(8), bg);
    ui.painter().rect_stroke(
        rect,
        CornerRadius::same(8),
        Stroke::new(1.0, border),
        StrokeKind::Inside,
    );

    let mut x = rect.left() + 10.0;
    let right_limit = rect.right() - 32.0;
    let mono = FontId::monospace(FONT_SM);
    if let Some(pfx) = prefix {
        let g = ui
            .painter()
            .layout_no_wrap(pfx.to_string(), mono.clone(), tokens.accent_primary);
        let pfx_w = g.size().x;
        paint_galley_centered_y(
            ui,
            ui.painter(),
            x,
            rect.center().y,
            Align::Min,
            pfx,
            &mono,
            g,
            tokens.accent_primary,
        );
        x += pfx_w + 6.0;
    }

    let avail_w = (right_limit - x).max(24.0);
    let shown = truncate_text_to_width(ui, text, mono.clone(), avail_w);
    paint_text_centered_y(
        ui,
        ui.painter(),
        x,
        rect.center().y,
        Align::Min,
        &shown,
        mono,
        tokens.fg_primary,
    );

    let copy_rect = Rect::from_center_size(
        Pos2::new(rect.right() - 16.0, rect.center().y),
        Vec2::splat(22.0),
    );
    paint_icon_in_rect(
        ui,
        icons,
        IconKind::Copy,
        copy_rect,
        13.0,
        if resp.hovered() {
            tokens.fg_primary
        } else {
            tokens.fg_muted
        },
    );
    if resp.hovered() {
        crate::components::widgets::show_tooltip_pill(ui.ctx(), rect, copy_tip, None, tokens);
    }
    resp.clicked()
}

pub fn render_decoder_missing_stage(
    state: &mut PlayerState,
    ui: &mut egui::Ui,
    ctx: &egui::Context,
    rect: Rect,
) {
    let tokens = state.tokens();
    let painter = ui.painter();
    painter.rect_filled(rect, 0.0, tokens.l0_stage);

    // Subtle warm amber ambient glow centered behind the setup card (0-FPS static rest)
    let safe_top = rect.top() + 44.0;
    let safe_bottom = rect.bottom() - 16.0;
    let safe_rect = Rect::from_min_max(
        Pos2::new(rect.left() + 16.0, safe_top),
        Pos2::new(rect.right() - 16.0, safe_bottom.max(safe_top + 120.0)),
    );
    let glow_center = safe_rect.center();
    let max_r = safe_rect.width().min(safe_rect.height()) * 0.65;
    for &(r_frac, alpha) in &[(1.0, 4u8), (0.72, 7u8), (0.46, 10u8), (0.24, 12u8)] {
        painter.circle_filled(
            glow_center,
            (max_r * r_frac).max(40.0),
            Color32::from_rgba_unmultiplied(
                tokens.accent_hdr.r(),
                tokens.accent_hdr.g(),
                tokens.accent_hdr.b(),
                alpha,
            ),
        );
    }

    let err_text = state
        .mpv_init_error
        .clone()
        .unwrap_or_else(|| "libmpv shared library not found".to_string());
    let is_load_failure = err_text.contains("but failed to load")
        || err_text.contains("OpenGL")
        || err_text.contains("mpv_");
    let lib_name = expected_libmpv_filename();
    let install_dir = preferred_libmpv_install_dir();
    let install_dir_str = install_dir
        .as_ref()
        .map(|p| p.to_string_lossy().into_owned())
        .unwrap_or_else(|| ".".to_string());

    let title = if is_load_failure {
        state.i18n.tr("decoder_init_failed_title").to_string()
    } else {
        state.i18n.tr("decoder_missing_title").to_string()
    };
    let subtitle = if is_load_failure {
        state
            .i18n
            .tr_fmt("decoder_load_failed_sub", &[("lib", lib_name)])
    } else if cfg!(target_os = "macos") {
        state
            .i18n
            .tr_fmt("decoder_missing_sub_mac", &[("lib", lib_name)])
    } else if cfg!(target_os = "windows") {
        state
            .i18n
            .tr_fmt("decoder_missing_sub_win", &[("lib", lib_name)])
    } else {
        state
            .i18n
            .tr_fmt("decoder_missing_sub_linux", &[("lib", lib_name)])
    };

    let target_dir_lbl = state.i18n.tr("decoder_target_dir").to_string();
    let drop_hint = if cfg!(target_os = "macos") {
        state
            .i18n
            .tr_fmt("decoder_drop_hint_mac", &[("lib", lib_name)])
    } else {
        state
            .i18n
            .tr_fmt("decoder_drop_hint_win", &[("lib", lib_name)])
    };
    let copy_path_tip = state.i18n.tr("decoder_copy_path").to_string();
    let copy_cmd_tip = state.i18n.tr("decoder_copy_cmd").to_string();
    let copied_toast = state.i18n.tr("decoder_copied_toast").to_string();
    let btn_retry = state.i18n.tr("decoder_btn_retry").to_string();
    let btn_open_dir = state.i18n.tr("action_open_dir").to_string();
    let btn_pick = state.i18n.tr("decoder_btn_pick").to_string();
    let detail_toggle_lbl = if state.ui.mpv_error_details_open {
        state.i18n.tr("decoder_hide_detail").to_string()
    } else {
        state.i18n.tr("decoder_show_detail").to_string()
    };
    let copy_detail_lbl = state.i18n.tr("decoder_btn_copy").to_string();
    let queued_file = (!state.filename.is_empty()).then(|| {
        state
            .i18n
            .tr_fmt("decoder_queued_media_fmt", &[("name", &state.filename)])
    });

    let os_install_cmd: Option<&'static str> = if cfg!(target_os = "macos") {
        Some("brew install mpv")
    } else if cfg!(target_os = "linux") {
        Some("sudo apt install libmpv2")
    } else {
        None
    };

    let card_w = (safe_rect.width() - 8.0).clamp(320.0, 492.0).round();
    let compact_h = safe_rect.height() < 360.0;
    let pad_x: i8 = if compact_h { 18 } else { 24 };
    let pad_y: i8 = if compact_h { 14 } else { 22 };
    let inner_w = (card_w - f32::from(pad_x) * 2.0).max(240.0);

    // Estimate card height so normal windows sit optically centered without unnecessary scrollbars.
    let est_h = (if compact_h { 286.0 } else { 324.0 })
        + if queued_file.is_some() { 30.0 } else { 0.0 }
        + if os_install_cmd.is_some() { 42.0 } else { 0.0 }
        + if state.ui.mpv_error_details_open {
            92.0
        } else {
            0.0
        };
    let needs_scroll = est_h > safe_rect.height();

    let mut do_retry = false;
    let mut do_open_dir = false;
    let mut do_pick = false;
    let mut copied_text: Option<String> = None;

    ui.scope_builder(egui::UiBuilder::new().max_rect(safe_rect), |ui| {
        let mut render_card = |ui: &mut egui::Ui| {
            let top_pad = if needs_scroll {
                4.0
            } else {
                ((safe_rect.height() - est_h) * 0.48).max(4.0)
            };
            ui.add_space(top_pad);
            ui.horizontal(|ui| {
                let left_pad = ((ui.available_width() - card_w) * 0.5).max(0.0);
                ui.add_space(left_pad);

                let card_resp = Frame::new()
                    .fill(tokens.l2_popover)
                    .stroke(Stroke::new(1.0, tokens.border_glass))
                    .corner_radius(CornerRadius::same(16))
                    .inner_margin(Margin::symmetric(pad_x, pad_y))
                    .shadow(tokens.shadow_popover())
                    .show(ui, |ui| {
                        ui.set_width(inner_w);
                        ui.vertical_centered(|ui| {
                            // 1. Amber glass squircle emblem
                            let emblem_sz = if compact_h { 40.0 } else { 46.0 };
                            let (emblem_rect, _) =
                                ui.allocate_exact_size(Vec2::splat(emblem_sz), Sense::hover());
                            ui.painter().rect_filled(
                                emblem_rect,
                                CornerRadius::same(13),
                                Color32::from_rgba_unmultiplied(
                                    tokens.accent_hdr.r(),
                                    tokens.accent_hdr.g(),
                                    tokens.accent_hdr.b(),
                                    30,
                                ),
                            );
                            ui.painter().rect_stroke(
                                emblem_rect,
                                CornerRadius::same(13),
                                Stroke::new(
                                    1.0,
                                    Color32::from_rgba_unmultiplied(
                                        tokens.accent_hdr.r(),
                                        tokens.accent_hdr.g(),
                                        tokens.accent_hdr.b(),
                                        96,
                                    ),
                                ),
                                StrokeKind::Inside,
                            );
                            paint_icon_in_rect(
                                ui,
                                &mut state.icons,
                                IconKind::WarningTriangle,
                                emblem_rect,
                                if compact_h { 19.0 } else { 22.0 },
                                tokens.accent_hdr,
                            );

                            ui.add_space(if compact_h { 8.0 } else { 12.0 });
                            ui.label(
                                RichText::new(&title)
                                    .font(font_semibold(FONT_LG))
                                    .color(tokens.fg_primary),
                            );
                            ui.add_space(5.0);
                            ui.label(
                                RichText::new(&subtitle)
                                    .size(FONT_BASE)
                                    .color(tokens.fg_secondary),
                            );

                            if let Some(q) = &queued_file {
                                ui.add_space(8.0);
                                let font = FontId::proportional(FONT_XS);
                                let trunc = truncate_text_to_width(
                                    ui,
                                    q,
                                    font.clone(),
                                    (inner_w - 28.0).max(120.0),
                                );
                                let g = ui.painter().layout_no_wrap(
                                    trunc.clone(),
                                    font.clone(),
                                    tokens.fg_secondary,
                                );
                                let (pr, _) = ui.allocate_exact_size(
                                    Vec2::new(g.size().x + 20.0, 22.0),
                                    Sense::hover(),
                                );
                                ui.painter().rect_filled(
                                    pr,
                                    CornerRadius::same(RADIUS_PILL),
                                    tokens.pill_track,
                                );
                                ui.painter().rect_stroke(
                                    pr,
                                    CornerRadius::same(RADIUS_PILL),
                                    Stroke::new(1.0, tokens.border_subtle),
                                    StrokeKind::Inside,
                                );
                                paint_galley_centered_y(
                                    ui,
                                    ui.painter(),
                                    pr.center().x,
                                    pr.center().y,
                                    Align::Center,
                                    &trunc,
                                    &font,
                                    g,
                                    tokens.fg_secondary,
                                );
                            }
                        });

                        ui.add_space(if compact_h { 12.0 } else { 16.0 });

                        // 2. Inset guidance box (path + OS quick command + drag-drop tip)
                        let box_inner_w = (inner_w - 28.0).max(200.0);
                        Frame::new()
                            .fill(tokens.l1_chrome)
                            .stroke(Stroke::new(1.0, tokens.border_subtle))
                            .corner_radius(CornerRadius::same(11))
                            .inner_margin(Margin::symmetric(14, 11))
                            .show(ui, |ui| {
                                ui.set_width(box_inner_w);
                                // Header row: "建议放置目录" + mono lib badge
                                ui.horizontal(|ui| {
                                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                        let badge_font = FontId::monospace(FONT_XS);
                                        let bg = ui.painter().layout_no_wrap(
                                            lib_name.to_string(),
                                            badge_font.clone(),
                                            tokens.accent_hdr,
                                        );
                                        let (br, _) = ui.allocate_exact_size(
                                            Vec2::new(bg.size().x + 14.0, 20.0),
                                            Sense::hover(),
                                        );
                                        ui.painter().rect_filled(
                                            br,
                                            CornerRadius::same(6),
                                            Color32::from_rgba_unmultiplied(
                                                tokens.accent_hdr.r(),
                                                tokens.accent_hdr.g(),
                                                tokens.accent_hdr.b(),
                                                26,
                                            ),
                                        );
                                        ui.painter().rect_stroke(
                                            br,
                                            CornerRadius::same(6),
                                            Stroke::new(
                                                1.0,
                                                Color32::from_rgba_unmultiplied(
                                                    tokens.accent_hdr.r(),
                                                    tokens.accent_hdr.g(),
                                                    tokens.accent_hdr.b(),
                                                    82,
                                                ),
                                            ),
                                            StrokeKind::Inside,
                                        );
                                        paint_galley_centered_y(
                                            ui,
                                            ui.painter(),
                                            br.center().x,
                                            br.center().y,
                                            Align::Center,
                                            lib_name,
                                            &badge_font,
                                            bg,
                                            tokens.accent_hdr,
                                        );
                                        ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                                            ui.label(
                                                RichText::new(&target_dir_lbl)
                                                    .font(font_semibold(FONT_XS))
                                                    .color(tokens.fg_secondary),
                                            );
                                        });
                                    });
                                });

                                ui.add_space(7.0);
                                if copyable_mono_bar(
                                    ui,
                                    &mut state.icons,
                                    None,
                                    &install_dir_str,
                                    &copy_path_tip,
                                    box_inner_w,
                                    &tokens,
                                ) {
                                    copied_text = Some(install_dir_str.clone());
                                }

                                if let Some(cmd) = os_install_cmd {
                                    ui.add_space(8.0);
                                    if copyable_mono_bar(
                                        ui,
                                        &mut state.icons,
                                        Some("$"),
                                        cmd,
                                        &copy_cmd_tip,
                                        box_inner_w,
                                        &tokens,
                                    ) {
                                        copied_text = Some(cmd.to_string());
                                    }
                                }

                                ui.add_space(8.0);
                                ui.label(
                                    RichText::new(&drop_hint)
                                        .size(FONT_XS)
                                        .color(tokens.fg_muted),
                                );
                            });

                        ui.add_space(if compact_h { 12.0 } else { 16.0 });

                        // 3. Action buttons (centered, dynamically sized, wraps cleanly on narrow widths)
                        let font = FontId::proportional(FONT_SM);
                        let primary_font = font_medium(FONT_SM);
                        let w1 = (28.0
                            + 20.0
                            + ui.painter()
                                .layout_no_wrap(
                                    btn_retry.clone(),
                                    primary_font,
                                    tokens.fg_inverse,
                                )
                                .size()
                                .x)
                            .ceil();
                        let w2 = (28.0
                            + 20.0
                            + ui.painter()
                                .layout_no_wrap(
                                    btn_open_dir.clone(),
                                    font.clone(),
                                    tokens.fg_primary,
                                )
                                .size()
                                .x)
                            .ceil();
                        let w3 = (28.0
                            + 20.0
                            + ui.painter()
                                .layout_no_wrap(btn_pick.clone(), font, tokens.fg_primary)
                                .size()
                                .x)
                            .ceil();
                        let total_row_w = w1 + 8.0 + w2 + 8.0 + w3;

                        if total_row_w <= inner_w {
                            ui.horizontal(|ui| {
                                ui.spacing_mut().item_spacing.x = 8.0;
                                let pad = ((inner_w - total_row_w) * 0.5).max(0.0);
                                ui.add_space(pad);
                                if pill_action_button(
                                    ui,
                                    &mut state.icons,
                                    IconKind::RotateCw,
                                    &btn_retry,
                                    true,
                                    &tokens,
                                )
                                .clicked()
                                {
                                    do_retry = true;
                                }
                                if pill_action_button(
                                    ui,
                                    &mut state.icons,
                                    IconKind::Folder,
                                    &btn_open_dir,
                                    false,
                                    &tokens,
                                )
                                .clicked()
                                {
                                    do_open_dir = true;
                                }
                                if pill_action_button(
                                    ui,
                                    &mut state.icons,
                                    IconKind::Plus,
                                    &btn_pick,
                                    false,
                                    &tokens,
                                )
                                .clicked()
                                {
                                    do_pick = true;
                                }
                            });
                        } else {
                            ui.vertical_centered(|ui| {
                                if pill_action_button(
                                    ui,
                                    &mut state.icons,
                                    IconKind::RotateCw,
                                    &btn_retry,
                                    true,
                                    &tokens,
                                )
                                .clicked()
                                {
                                    do_retry = true;
                                }
                                ui.add_space(8.0);
                                let sub_w = w2 + 8.0 + w3;
                                ui.horizontal(|ui| {
                                    ui.spacing_mut().item_spacing.x = 8.0;
                                    let pad = ((inner_w - sub_w) * 0.5).max(0.0);
                                    ui.add_space(pad);
                                    if pill_action_button(
                                        ui,
                                        &mut state.icons,
                                        IconKind::Folder,
                                        &btn_open_dir,
                                        false,
                                        &tokens,
                                    )
                                    .clicked()
                                    {
                                        do_open_dir = true;
                                    }
                                    if pill_action_button(
                                        ui,
                                        &mut state.icons,
                                        IconKind::Plus,
                                        &btn_pick,
                                        false,
                                        &tokens,
                                    )
                                    .clicked()
                                    {
                                        do_pick = true;
                                    }
                                });
                            });
                        }

                        // 4. Collapsible technical diagnostics footer
                        ui.add_space(if compact_h { 8.0 } else { 12.0 });
                        ui.vertical_centered(|ui| {
                            let toggle_font = FontId::proportional(FONT_XS);
                            let tg = ui.painter().layout_no_wrap(
                                detail_toggle_lbl.clone(),
                                toggle_font.clone(),
                                tokens.fg_muted,
                            );
                            let (tr, tre) = ui.allocate_exact_size(
                                Vec2::new(tg.size().x + 22.0, 22.0),
                                Sense::click(),
                            );
                            if tre.hovered() {
                                ctx.set_cursor_icon(egui::CursorIcon::PointingHand);
                            }
                            let col = if tre.hovered() {
                                tokens.fg_secondary
                            } else {
                                tokens.fg_muted
                            };
                            paint_text_centered_y(
                                ui,
                                ui.painter(),
                                tr.left() + 4.0,
                                tr.center().y,
                                Align::Min,
                                &detail_toggle_lbl,
                                toggle_font,
                                col,
                            );
                            paint_icon_in_rect(
                                ui,
                                &mut state.icons,
                                if state.ui.mpv_error_details_open {
                                    IconKind::ChevronUp
                                } else {
                                    IconKind::ChevronDown
                                },
                                Rect::from_center_size(
                                    Pos2::new(tr.right() - 8.0, tr.center().y),
                                    Vec2::splat(12.0),
                                ),
                                11.0,
                                col,
                            );
                            if tre.clicked() {
                                state.ui.mpv_error_details_open = !state.ui.mpv_error_details_open;
                            }
                        });

                        if state.ui.mpv_error_details_open {
                            ui.add_space(6.0);
                            Frame::new()
                                .fill(tokens.l0_stage)
                                .stroke(Stroke::new(1.0, tokens.border_subtle))
                                .corner_radius(CornerRadius::same(8))
                                .inner_margin(Margin::symmetric(10, 8))
                                .show(ui, |ui| {
                                    ui.set_width((inner_w - 20.0).max(180.0));
                                    ScrollArea::vertical()
                                        .id_salt("candy_decoder_err_scroll")
                                        .max_height(72.0)
                                        .auto_shrink([false, true])
                                        .show(ui, |ui| {
                                            ui.label(
                                                RichText::new(&err_text)
                                                    .monospace()
                                                    .size(FONT_XS)
                                                    .color(tokens.fg_secondary),
                                            );
                                        });
                                    ui.add_space(4.0);
                                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                        let copy_font = FontId::proportional(FONT_XS);
                                        let cg = ui.painter().layout_no_wrap(
                                            copy_detail_lbl.clone(),
                                            copy_font.clone(),
                                            tokens.fg_secondary,
                                        );
                                        let (cr, cre) = ui.allocate_exact_size(
                                            Vec2::new((cg.size().x + 18.0).max(52.0), 20.0),
                                            Sense::click(),
                                        );
                                        if cre.hovered() {
                                            ctx.set_cursor_icon(egui::CursorIcon::PointingHand);
                                        }
                                        ui.painter().rect_filled(
                                            cr,
                                            CornerRadius::same(5),
                                            if cre.hovered() {
                                                tokens.control_hover
                                            } else {
                                                tokens.control_fill
                                            },
                                        );
                                        paint_galley_centered_y(
                                            ui,
                                            ui.painter(),
                                            cr.center().x,
                                            cr.center().y,
                                            Align::Center,
                                            &copy_detail_lbl,
                                            &copy_font,
                                            cg,
                                            tokens.fg_secondary,
                                        );
                                        if cre.clicked() {
                                            copied_text = Some(err_text.clone());
                                        }
                                    });
                                });
                        }
                    });
                paint_top_specular_line(
                    ui.painter(),
                    card_resp.response.rect,
                    16.0,
                    1.0,
                    ctx.pixels_per_point(),
                );
            });
            ui.add_space(8.0);
        };

        if needs_scroll {
            ScrollArea::vertical()
                .id_salt(Id::unique("candy_decoder_missing_scroll"))
                .auto_shrink([false, false])
                .show(ui, render_card);
        } else {
            render_card(ui);
        }
    });

    if let Some(txt) = copied_text {
        ctx.copy_text(txt);
        state.show_toast(copied_toast);
    }
    if do_retry {
        state.request_mpv_reload(None);
    }
    if do_open_dir && let Some(dir) = install_dir {
        let _ = std::fs::create_dir_all(&dir);
        let _ = state.platform.open_directory(&dir);
    }
    if do_pick {
        state.pick_libmpv_dialog(ctx);
    }
}
