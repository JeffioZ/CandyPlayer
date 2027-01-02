//! L4 Scrim + L3 Centered Modal Dialogs (`r = 16, 48px header, modal_footer_bar`):
//! - `FolderImportModal` (`496×284` — `pill_track` summary card + `"记住本次选择"` toggle + 3 actions)
//! - `OpenUrlModal` (`520×236` — live URL/UNC validation + Paste Clipboard + Clear)
//! - `GotoTimeModal` (`420×244` — `/ duration` suffix + `25% / 50% / 75%` populate + validation)
//! - `QuickSearchModal` (`Ctrl+K`, top-offset `64px`, `540×344`, deduplicated playlist + history search)
//! - `ContactSheetModal` (`620×524` — right header `[3×3 | 4×4 | 5×5]` + info toggle + scrollable 16:9 tile grid)
//! - `GifSnapModal` (`460×398` — clamped start time steppers + duration/width/fps segmented pills + local check).

use crate::components::icons::{
    IconKind, icon_button, paint_icon_in_rect, toggle_switch, toggle_switch_ex,
};
use crate::components::widgets::{
    ButtonTone, ghost_button, kbd_badge_inline, modal_footer_bar, modal_header_bar,
    paint_text_centered_y, paint_top_specular_line, pill_group_ex, popover_divider_row,
    primary_button, secondary_button, show_modal_dialog, truncate_text_to_width,
};
use crate::state::{PlayerState, PlaylistSource, parse_time_input};
use crate::theme::tokens::{FONT_MD, FONT_SM, FONT_XS, RADIUS_MODAL, ThemeTokens, font_semibold};
use candy_core::config::settings::FolderDropBehavior;
use egui::{
    Align, Align2, Area, CornerRadius, FontId, Frame, Id, Key, Layout, Margin, Order, Pos2, Rect,
    ScrollArea, Sense, Stroke, StrokeKind, TextWrapMode, Vec2,
};
use std::path::PathBuf;

fn format_timecode(sec: f64) -> String {
    crate::theme::tokens::format_timecode(sec, false)
}

/// Read UTF-8 text from the OS clipboard (Win32 native on Windows, safe fallback elsewhere).
fn read_clipboard_text() -> Option<String> {
    #[cfg(target_os = "windows")]
    {
        use std::ffi::c_void;
        const CF_UNICODETEXT: u32 = 13;
        #[link(name = "user32")]
        unsafe extern "system" {
            fn OpenClipboard(hwnd: *mut c_void) -> i32;
            fn CloseClipboard() -> i32;
            fn GetClipboardData(format: u32) -> *mut c_void;
        }
        #[link(name = "kernel32")]
        unsafe extern "system" {
            fn GlobalLock(hmem: *mut c_void) -> *const u16;
            fn GlobalUnlock(hmem: *mut c_void) -> i32;
        }
        // SAFETY: Standard Win32 clipboard read lifecycle with matching unlock/close.
        unsafe {
            if OpenClipboard(std::ptr::null_mut()) == 0 {
                return None;
            }
            let mut result = None;
            let handle = GetClipboardData(CF_UNICODETEXT);
            if !handle.is_null() {
                let ptr = GlobalLock(handle);
                if !ptr.is_null() {
                    let mut len = 0usize;
                    while len < 65_536 && *ptr.add(len) != 0 {
                        len += 1;
                    }
                    let slice = std::slice::from_raw_parts(ptr, len);
                    let text = String::from_utf16_lossy(slice);
                    if !text.trim().is_empty() {
                        result = Some(text);
                    }
                    let _ = GlobalUnlock(handle);
                }
            }
            let _ = CloseClipboard();
            result
        }
    }
    #[cfg(not(target_os = "windows"))]
    {
        #[cfg(target_os = "macos")]
        let candidates: &[(&str, &[&str])] = &[("pbpaste", &[])];
        #[cfg(not(target_os = "macos"))]
        let candidates: &[(&str, &[&str])] = &[
            ("wl-paste", &["--no-newline"]),
            ("xclip", &["-o", "-selection", "clipboard"]),
            ("xsel", &["--clipboard", "--output"]),
        ];
        for &(cmd, args) in candidates {
            if let Ok(out) = std::process::Command::new(cmd).args(args).output()
                && out.status.success()
            {
                let text = String::from_utf8_lossy(&out.stdout).into_owned();
                if !text.trim().is_empty() {
                    return Some(text);
                }
            }
        }
        None
    }
}

fn is_valid_network_or_unc(trimmed: &str) -> bool {
    if trimmed.is_empty() {
        return false;
    }
    if candy_network::is_remote_uri(trimmed) {
        return true;
    }
    let lower = trimmed.to_ascii_lowercase();
    if lower.starts_with("rtsp://")
        || lower.starts_with("rtmp://")
        || lower.starts_with("rtmps://")
        || lower.starts_with("ftp://")
        || lower.starts_with("sftp://")
        || lower.starts_with("mms://")
    {
        return trimmed.len() > lower.find("://").unwrap_or(0) + 3;
    }
    // Windows UNC share path: `\\server\share`
    if let Some(rest) = trimmed.strip_prefix("\\\\") {
        let mut parts = rest.split('\\').filter(|s| !s.is_empty());
        return parts.next().is_some() && parts.next().is_some();
    }
    false
}

/// `FolderImportModal` (`496×284`, `pill_track` info card + `"记住本次选择"` toggle).
pub fn render_folder_import_modal(
    state: &mut PlayerState,
    ctx: &egui::Context,
    stage_rect: Rect,
    tokens: &ThemeTokens,
) {
    let Some(scan) = state.pending_folder_import.clone() else {
        return;
    };
    let folder_name = scan
        .root_dir
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_else(|| scan.root_dir.display().to_string());
    let top_n = scan.direct_files.len();
    let sub_n = scan.subdir_files.len();
    let total_n = top_n + sub_n;
    let dirs_s = scan.subdir_count.to_string();
    let top_s = top_n.to_string();
    let sub_s = sub_n.to_string();
    let total_s = total_n.to_string();

    let title = state.i18n.tr("modal_folder_import").to_string();
    let body_msg = if top_n == 0 {
        state
            .i18n
            .tr_fmt("folder_import_sub_only_fmt", &[("dirs", &dirs_s), ("sub", &sub_s)])
    } else {
        state.i18n.tr_fmt(
            "folder_import_both_fmt",
            &[("direct", &top_s), ("dirs", &dirs_s), ("sub", &sub_s)],
        )
    };
    let remember_lbl = state.i18n.tr("folder_import_remember").to_string();
    let remember_hint = state.i18n.tr("folder_import_remember_hint").to_string();
    let cancel_lbl = state.i18n.tr("action_cancel").to_string();
    let direct_lbl = state
        .i18n
        .tr_fmt("folder_import_direct_fmt", &[("n", &top_s)]);
    let all_lbl = state
        .i18n
        .tr_fmt("folder_import_all_fmt", &[("n", &total_s)]);

    let mut choice: Option<u8> = None;

    let clamped_h = 284.0f32.min((stage_rect.height() - 32.0).max(180.0));
    let body_h = (clamped_h - 48.0 - 54.0).max(60.0);

    let (scrim_clicked, _) = show_modal_dialog(
        ctx,
        "candy_folder_import",
        stage_rect,
        496.0,
        clamped_h,
        tokens,
        |ui| {
            if modal_header_bar(ui, &mut state.icons, &title, tokens) {
                choice = Some(0);
            }
            ScrollArea::vertical()
                .id_salt("candy_folder_import_scroll")
                .max_height(body_h)
                .min_scrolled_height(body_h)
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    Frame::new()
                        .inner_margin(Margin::symmetric(20, 16))
                        .show(ui, |ui| {
                            ui.set_width(ui.available_width());
                            Frame::new()
                                .fill(tokens.pill_track)
                                .stroke(Stroke::new(1.0, tokens.border_subtle))
                                .corner_radius(CornerRadius::same(10))
                                .inner_margin(Margin::same(12))
                                .show(ui, |ui| {
                                    ui.set_width(ui.available_width());
                                    ui.add(
                                        egui::Label::new(
                                            egui::RichText::new(&folder_name)
                                                .font(font_semibold(FONT_MD))
                                                .color(tokens.fg_primary),
                                        )
                                        .truncate(),
                                    );
                                    ui.add_space(4.0);
                                    ui.label(
                                        egui::RichText::new(&body_msg)
                                            .size(FONT_SM)
                                            .color(tokens.fg_secondary),
                                    );
                                });
                            ui.add_space(14.0);
                            let row_w = ui.available_width();
                            let row_rect = Rect::from_min_size(
                                ui.cursor().min,
                                Vec2::new(row_w, 46.0),
                            );
                            let mut switch_clicked = false;
                            ui.allocate_ui_with_layout(
                                Vec2::new(row_w, 46.0),
                                Layout::right_to_left(Align::Center),
                                |ui| {
                                    if toggle_switch(
                                        ui,
                                        &mut state.ui.folder_import_remember,
                                        tokens,
                                    )
                                    .clicked()
                                    {
                                        switch_clicked = true;
                                    }
                                    ui.add_space(12.0);
                                    ui.with_layout(Layout::top_down(Align::LEFT), |ui| {
                                        ui.spacing_mut().item_spacing.y = 2.0;
                                        ui.label(
                                            egui::RichText::new(&remember_lbl)
                                                .size(FONT_SM)
                                                .color(tokens.fg_primary),
                                        );
                                        ui.label(
                                            egui::RichText::new(&remember_hint)
                                                .size(FONT_XS)
                                                .color(tokens.fg_muted),
                                        );
                                    });
                                },
                            );
                            let row_resp = ui.interact(
                                row_rect,
                                Id::unique("candy_folder_remember_row"),
                                Sense::click(),
                            );
                            if row_resp.hovered() {
                                ctx.set_cursor_icon(egui::CursorIcon::PointingHand);
                            }
                            if row_resp.clicked() && !switch_clicked {
                                state.ui.folder_import_remember =
                                    !state.ui.folder_import_remember;
                            }
                        });
                });

            modal_footer_bar(ui, tokens, |ui| {
                if ghost_button(ui, &cancel_lbl, false, tokens).clicked() {
                    choice = Some(0);
                }
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    ui.spacing_mut().item_spacing.x = 8.0;
                    if primary_button(ui, &all_lbl, false, tokens).clicked() {
                        choice = Some(2);
                    }
                    if top_n > 0
                        && secondary_button(ui, &direct_lbl, ButtonTone::Normal, false, tokens)
                            .clicked()
                    {
                        choice = Some(1);
                    }
                });
            });
        },
    );

    if scrim_clicked || choice == Some(0) {
        state.pending_folder_import = None;
        state.ui.folder_import_remember = false;
        state.advance_pending_folder_queue(ctx);
    } else if choice == Some(1) {
        if state.ui.folder_import_remember {
            state.settings.playback.folder_drop_behavior = FolderDropBehavior::CurrentOnly;
            state.save_settings();
        }
        state.ui.folder_import_remember = false;
        state.confirm_folder_import(ctx, false);
    } else if choice == Some(2) {
        if state.ui.folder_import_remember {
            state.settings.playback.folder_drop_behavior = FolderDropBehavior::IncludeSubfolders;
            state.save_settings();
        }
        state.ui.folder_import_remember = false;
        state.confirm_folder_import(ctx, true);
    }
}

/// `OpenUrlModal` (`520×220`, live URL/UNC validation + Paste Clipboard + Clear).
pub fn render_open_url_modal(
    state: &mut PlayerState,
    ctx: &egui::Context,
    stage_rect: Rect,
    tokens: &ThemeTokens,
) {
    let mut action: Option<u8> = None;
    let trimmed = state.open_url_input.trim().to_string();
    let valid = is_valid_network_or_unc(&trimmed);

    let title = state.i18n.tr("open_url_nas").to_string();
    let placeholder = state.i18n.tr("open_url_placeholder").to_string();
    let hint_ok = state.i18n.tr("open_url_hint").to_string();
    let hint_err = state.i18n.tr("open_url_invalid").to_string();
    let clear_lbl = state.i18n.tr("action_clear").to_string();
    let paste_lbl = state.i18n.tr("action_paste_clipboard").to_string();
    let play_lbl = state.i18n.tr("action_play").to_string();
    let cancel_lbl = state.i18n.tr("action_cancel").to_string();

    let focus_id = Id::unique("candy_open_url_autofocused");
    let needs_focus = !ctx.data(|d| d.get_temp::<bool>(focus_id).unwrap_or(false));
    let dialog_h = 220.0f32.min((stage_rect.height() - 32.0).max(180.0)).round();
    let body_h = (dialog_h - 48.0 - 54.0).max(60.0);

    let (scrim_clicked, _) = show_modal_dialog(
        ctx,
        "candy_open_url",
        stage_rect,
        520.0,
        dialog_h,
        tokens,
        |ui| {
            if modal_header_bar(ui, &mut state.icons, &title, tokens) {
                action = Some(0);
            }
            ScrollArea::vertical()
                .id_salt("candy_open_url_scroll")
                .max_height(body_h)
                .min_scrolled_height(body_h)
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    Frame::new()
                        .inner_margin(Margin::symmetric(20, 16))
                        .show(ui, |ui| {
                            ui.set_width(ui.available_width());
                            let border_col = if trimmed.is_empty() {
                                tokens.border_control
                            } else if valid {
                                tokens.selected_row_border
                            } else {
                                tokens.accent_hdr
                            };
                            Frame::new()
                                .fill(tokens.control_fill)
                                .stroke(Stroke::new(1.0, border_col))
                                .corner_radius(CornerRadius::same(10))
                                .inner_margin(Margin::symmetric(12, 5))
                                .show(ui, |ui| {
                                    let row_w = ui.available_width();
                                    let has_text = !state.open_url_input.is_empty();
                                    let clear_reserve = if has_text { 62.0 } else { 4.0 };
                                    ui.allocate_ui_with_layout(
                                        Vec2::new(row_w, 28.0),
                                        Layout::left_to_right(Align::Center),
                                        |ui| {
                                            let te = ui.add(
                                                egui::TextEdit::singleline(
                                                    &mut state.open_url_input,
                                                )
                                                .frame(Frame::NONE)
                                                .hint_text(&placeholder)
                                                .desired_width((row_w - clear_reserve).max(120.0)),
                                            );
                                            if needs_focus {
                                                te.request_focus();
                                                ctx.data_mut(|d| d.insert_temp(focus_id, true));
                                            }
                                            if ui.input(|i| i.key_pressed(Key::Escape)) {
                                                action = Some(0);
                                            } else if ui.input(|i| i.key_pressed(Key::Enter))
                                                && valid
                                            {
                                                action = Some(1);
                                            }
                                            if has_text {
                                                ui.with_layout(
                                                    Layout::right_to_left(Align::Center),
                                                    |ui| {
                                                        if ghost_button(
                                                            ui,
                                                            &clear_lbl,
                                                            false,
                                                            tokens,
                                                        )
                                                        .clicked()
                                                        {
                                                            state.open_url_input.clear();
                                                            te.request_focus();
                                                        }
                                                    },
                                                );
                                            }
                                        },
                                    );
                                });
                            ui.add_space(10.0);
                            let (status_txt, status_col) = if trimmed.is_empty() {
                                (hint_ok.as_str(), tokens.fg_muted)
                            } else if valid {
                                (hint_ok.as_str(), tokens.accent_ok)
                            } else {
                                (hint_err.as_str(), tokens.accent_hdr)
                            };
                            ui.label(
                                egui::RichText::new(status_txt)
                                    .size(FONT_XS)
                                    .color(status_col),
                            );
                        });
                });

            modal_footer_bar(ui, tokens, |ui| {
                if ghost_button(ui, &paste_lbl, false, tokens).clicked()
                    && let Some(text) = read_clipboard_text()
                {
                    state.open_url_input = text.trim().to_string();
                }
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    ui.spacing_mut().item_spacing.x = 8.0;
                    if primary_button(ui, &play_lbl, !valid, tokens).clicked() {
                        action = Some(1);
                    }
                    if secondary_button(ui, &cancel_lbl, ButtonTone::Normal, false, tokens)
                        .clicked()
                    {
                        action = Some(0);
                    }
                });
            });
        },
    );

    if scrim_clicked || action == Some(0) {
        state.show_open_url = false;
        ctx.data_mut(|d| d.insert_temp(focus_id, false));
    } else if action == Some(1) {
        state.open_remote_uri(ctx, trimmed);
        state.show_open_url = false;
        ctx.data_mut(|d| d.insert_temp(focus_id, false));
    }
}

/// `GotoTimeModal` (`420×244`, `/ duration` suffix + `25% / 50% / 75%` populate + validation).
pub fn render_goto_time_modal(
    state: &mut PlayerState,
    ctx: &egui::Context,
    stage_rect: Rect,
    tokens: &ThemeTokens,
) {
    let dur = state.active_duration_sec();
    let cur = state.active_position_sec();
    let trimmed = state.goto_time_input.trim().to_string();
    let parsed = parse_time_input(&trimmed);
    let exceeds = parsed.is_some_and(|s| dur > 0.1 && s > dur + 0.5);
    let valid_sec = parsed.filter(|_| !exceeds);

    let title = state.i18n.tr("modal_goto_time").to_string();
    let placeholder = state.i18n.tr("goto_placeholder").to_string();
    let enter_hint = state.i18n.tr("goto_enter_hint").to_string();
    let invalid_hint = state.i18n.tr("goto_invalid_hint").to_string();
    let dur_tc = format_timecode(dur);
    let cur_tc = format_timecode(cur);
    let exceeds_hint = state
        .i18n
        .tr_fmt("goto_exceeds_fmt", &[("dur", &dur_tc)]);
    let cur_lbl = state
        .i18n
        .tr_fmt("goto_current_fmt", &[("tc", &cur_tc)]);
    let jump_lbl = state.i18n.tr("action_jump").to_string();
    let cancel_lbl = state.i18n.tr("action_cancel").to_string();

    let focus_id = Id::unique("candy_goto_time_autofocused");
    let needs_focus = !ctx.data(|d| d.get_temp::<bool>(focus_id).unwrap_or(false));

    let mut jump_target: Option<f64> = None;
    let mut close = false;

    let dialog_h = 224.0f32.min((stage_rect.height() - 32.0).max(180.0)).round();
    let body_h = (dialog_h - 48.0 - 54.0).max(60.0);

    let (scrim_clicked, _) = show_modal_dialog(
        ctx,
        "candy_goto_time",
        stage_rect,
        420.0,
        dialog_h,
        tokens,
        |ui| {
            if modal_header_bar(ui, &mut state.icons, &title, tokens) {
                close = true;
            }
            ScrollArea::vertical()
                .id_salt("candy_goto_time_scroll")
                .max_height(body_h)
                .min_scrolled_height(body_h)
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    Frame::new()
                        .inner_margin(Margin::symmetric(20, 16))
                        .show(ui, |ui| {
                            ui.set_width(ui.available_width());
                            let border_col = if trimmed.is_empty() {
                                tokens.border_control
                            } else if valid_sec.is_some() {
                                tokens.selected_row_border
                            } else {
                                tokens.accent_hdr
                            };
                            Frame::new()
                                .fill(tokens.control_fill)
                                .stroke(Stroke::new(1.0, border_col))
                                .corner_radius(CornerRadius::same(10))
                                .inner_margin(Margin::symmetric(12, 8))
                                .show(ui, |ui| {
                                    ui.set_width(ui.available_width());
                                    ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                                        let te = ui.add(
                                            egui::TextEdit::singleline(&mut state.goto_time_input)
                                                .frame(Frame::NONE)
                                                .hint_text(&placeholder)
                                                .desired_width(
                                                    (ui.available_width() - 88.0).max(120.0),
                                                ),
                                        );
                                        if needs_focus {
                                            te.request_focus();
                                            ctx.data_mut(|d| d.insert_temp(focus_id, true));
                                        }
                                        if ui.input(|i| i.key_pressed(Key::Escape)) {
                                            close = true;
                                        } else if ui.input(|i| i.key_pressed(Key::Enter)) {
                                            if let Some(sec) = valid_sec {
                                                jump_target = Some(sec);
                                            } else if !trimmed.is_empty() {
                                                let msg = state
                                                    .i18n
                                                    .tr("hud_invalid_time")
                                                    .to_string();
                                                state.show_toast_kind(
                                                    msg,
                                                    crate::state::ToastKind::Warning,
                                                    None,
                                                );
                                            }
                                        }
                                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                            ui.add(
                                                egui::Label::new(
                                                    egui::RichText::new(format!("/ {dur_tc}"))
                                                        .size(FONT_SM)
                                                        .monospace()
                                                        .color(tokens.fg_muted),
                                                )
                                                .wrap_mode(egui::TextWrapMode::Extend),
                                            );
                                        });
                                    });
                                });
                            ui.add_space(12.0);
                            ui.allocate_ui_with_layout(
                                Vec2::new(ui.available_width(), 30.0),
                                Layout::left_to_right(Align::Center),
                                |ui| {
                                    ui.spacing_mut().item_spacing.x = 6.0;
                                    for (pct_lbl, ratio) in
                                        [("25%", 0.25), ("50%", 0.50), ("75%", 0.75)]
                                    {
                                        if secondary_button(
                                            ui,
                                            pct_lbl,
                                            ButtonTone::Normal,
                                            dur <= 1.0,
                                            tokens,
                                        )
                                        .clicked()
                                        {
                                            state.goto_time_input = format_timecode(dur * ratio);
                                        }
                                    }
                                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                        let (hint, col) = if trimmed.is_empty() {
                                            (enter_hint.clone(), tokens.fg_muted)
                                        } else if exceeds {
                                            (exceeds_hint.clone(), tokens.accent_hdr)
                                        } else if let Some(s) = valid_sec {
                                            (format!("→ {}", format_timecode(s)), tokens.accent_ok)
                                        } else {
                                            (invalid_hint.clone(), tokens.accent_hdr)
                                        };
                                        ui.add(
                                            egui::Label::new(
                                                egui::RichText::new(hint).size(FONT_XS).color(col),
                                            )
                                            .truncate(),
                                        );
                                    });
                                },
                            );
                        });
                });

            modal_footer_bar(ui, tokens, |ui| {
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    ui.spacing_mut().item_spacing.x = 8.0;
                    if primary_button(ui, &jump_lbl, valid_sec.is_none(), tokens).clicked()
                        && let Some(s) = valid_sec
                    {
                        jump_target = Some(s);
                    }
                    if secondary_button(ui, &cancel_lbl, ButtonTone::Normal, false, tokens)
                        .clicked()
                    {
                        close = true;
                    }
                    ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                        ui.add(
                            egui::Label::new(
                                egui::RichText::new(&cur_lbl)
                                    .size(FONT_XS)
                                    .monospace()
                                    .color(tokens.fg_muted),
                            )
                            .truncate(),
                        );
                    });
                });
            });
        },
    );

    if let Some(sec) = jump_target {
        let clamped = if dur > 0.1 { sec.clamp(0.0, dur) } else { sec.max(0.0) };
        state.seek_to(clamped);
        let tc = format_timecode(clamped);
        let msg = state.i18n.tr_fmt("hud_jumped_fmt", &[("tc", &tc)]);
        state.show_toast(msg);
        state.show_goto_time = false;
        ctx.data_mut(|d| d.insert_temp(focus_id, false));
    } else if scrim_clicked || close {
        state.show_goto_time = false;
        ctx.data_mut(|d| d.insert_temp(focus_id, false));
    }
}

/// `QuickSearch` (`Ctrl+K`, top-offset `64px`, `w: 540, h: 344`, deduplicated hits + `kbd_badge`s).
pub fn render_quick_search_modal(
    state: &mut PlayerState,
    ctx: &egui::Context,
    stage_rect: Rect,
    tokens: &ThemeTokens,
) {
    if ctx.input(|i| {
        i.key_pressed(Key::Escape)
            || (i.key_pressed(Key::K) && (i.modifiers.ctrl || i.modifiers.command))
    }) {
        state.ui.show_quick_search = false;
        return;
    }
    state.ensure_startup_library_loaded();

    let t = crate::components::motion::animate_enter(ctx, "candy_qs_enter", 1, 165.0);
    let drop_y = -crate::components::motion::travel_px(8.0) * (1.0 - t);
    let mut scrim_clicked = false;
    Area::new(Id::unique("candy_qs_scrim"))
        .fixed_pos(stage_rect.min)
        .order(Order::Foreground)
        .fade_in(false)
        .interactable(true)
        .show(ctx, |ui| {
            let (sr, resp) = ui.allocate_exact_size(stage_rect.size(), Sense::click());
            ui.painter()
                .rect_filled(sr, 0.0, tokens.l4_scrim.gamma_multiply(t));
            if resp.clicked() {
                scrim_clicked = true;
            }
        });

    let dialog_w = (stage_rect.width() - 32.0).clamp(280.0, 540.0).round();
    let dialog_h = (stage_rect.height() - 48.0).clamp(200.0, 344.0).round();
    let top_off = (if stage_rect.height() < 420.0 {
        16.0_f32
    } else {
        64.0_f32
    })
    .min((stage_rect.height() - dialog_h - 16.0).max(8.0));

    let placeholder = state.i18n.tr("quick_search_placeholder").to_string();
    let empty_msg = state.i18n.tr("quick_search_empty").to_string();
    let queue_tag = state.i18n.tr("playlist").to_string();
    let recent_tag = state.i18n.tr("recent").to_string();
    let hint_select = state.i18n.tr("qs_hint_select").to_string();
    let hint_play = state.i18n.tr("action_play").to_string();

    struct AsciiCi<'a>(&'a str);
    impl PartialEq for AsciiCi<'_> {
        #[inline]
        fn eq(&self, other: &Self) -> bool {
            self.0.eq_ignore_ascii_case(other.0)
        }
    }
    impl Eq for AsciiCi<'_> {}
    impl std::hash::Hash for AsciiCi<'_> {
        #[inline]
        fn hash<H: std::hash::Hasher>(&self, state: &mut H) {
            for b in self.0.as_bytes() {
                state.write_u8(b.to_ascii_lowercase());
            }
        }
    }

    let playlist_rev = state
        .ui
        .playlist_cache_rev
        .load(std::sync::atomic::Ordering::Relaxed);
    let playlist_len = state.playlist.len();
    let history_len = state.recent_history.len();
    let qs_cache_valid = state.ui.quick_search_cache.as_ref().is_some_and(|c| {
        c.playlist_gen == state.playlist_gen
            && c.playlist_rev == playlist_rev
            && c.playlist_len == playlist_len
            && c.history_rev == state.ui.history_cache_rev
            && c.history_len == history_len
            && c.query == state.ui.quick_search_query
            && c.queue_tag == queue_tag
            && c.recent_tag == recent_tag
    });

    if !qs_cache_valid {
        let q = state.ui.quick_search_query.trim().to_ascii_lowercase();
        let tokens_q: Vec<&str> = q.split_whitespace().collect();
        let mut hist_in_playlist = vec![false; history_len];
        let hist_map: std::collections::HashMap<AsciiCi<'_>, usize> = if history_len > 0 {
            state
                .recent_history
                .iter()
                .enumerate()
                .map(|(i, h)| (AsciiCi(h.path.as_str()), i))
                .collect()
        } else {
            std::collections::HashMap::new()
        };

        let mut hits: Vec<crate::state::QuickSearchCachedHit> =
            Vec::with_capacity(if tokens_q.is_empty() {
                playlist_len + history_len
            } else {
                playlist_len.min(128)
            });

        for (idx, item) in state.playlist.iter().enumerate() {
            let key_cow = PlayerState::source_path_cow(&item.source);
            let key_s = key_cow.as_ref();
            if let Some(&hi) = hist_map.get(&AsciiCi(key_s)) {
                hist_in_playlist[hi] = true;
            }
            let matched = tokens_q.is_empty()
                || tokens_q.iter().all(|tok| {
                    candy_core::util::contains_case_insensitive(&item.title, tok)
                        || candy_core::util::contains_case_insensitive(&item.subtitle, tok)
                        || candy_core::util::contains_case_insensitive(&item.badge, tok)
                        || candy_core::util::contains_case_insensitive(key_s, tok)
                });
            if matched {
                hits.push(crate::state::QuickSearchCachedHit {
                    title: item.title.clone(),
                    subtitle: if item.subtitle.is_empty() {
                        queue_tag.clone()
                    } else {
                        format!("{queue_tag} · {}", item.subtitle)
                    },
                    badge: item.badge.clone(),
                    playlist_idx: Some(idx),
                    history_raw: None,
                });
            }
        }
        for (hi, h) in state.recent_history.iter().enumerate() {
            if hist_in_playlist[hi] {
                continue;
            }
            let matched = tokens_q.is_empty()
                || tokens_q.iter().all(|tok| {
                    candy_core::util::contains_case_insensitive(&h.title, tok)
                        || candy_core::util::contains_case_insensitive(&h.path, tok)
                });
            if matched {
                let pos = h.duration_sec * f64::from(h.progress_ratio);
                hits.push(crate::state::QuickSearchCachedHit {
                    title: h.title.clone(),
                    subtitle: format!("{recent_tag} · {}", format_timecode(pos)),
                    badge: recent_tag.clone(),
                    playlist_idx: None,
                    history_raw: Some(h.path.clone()),
                });
            }
        }
        state.ui.quick_search_cache = Some(crate::state::QuickSearchCache {
            playlist_gen: state.playlist_gen,
            playlist_rev,
            playlist_len,
            history_rev: state.ui.history_cache_rev,
            history_len,
            query: state.ui.quick_search_query.clone(),
            queue_tag: queue_tag.clone(),
            recent_tag: recent_tag.clone(),
            hits,
        });
    }

    let hits_len = state
        .ui
        .quick_search_cache
        .as_ref()
        .map_or(0, |c| c.hits.len());
    if hits_len > 0 && state.ui.quick_search_selected >= hits_len {
        state.ui.quick_search_selected = 0;
    }

    let count_s = hits_len.to_string();
    let count_lbl = state.i18n.tr_fmt("qs_count_fmt", &[("n", &count_s)]);

    let mut kb_moved = false;
    if ctx.input(|i| i.key_pressed(Key::ArrowDown)) && hits_len > 0 {
        state.ui.quick_search_selected = (state.ui.quick_search_selected + 1) % hits_len;
        kb_moved = true;
    }
    if ctx.input(|i| i.key_pressed(Key::ArrowUp)) && hits_len > 0 {
        state.ui.quick_search_selected = (state.ui.quick_search_selected + hits_len - 1) % hits_len;
        kb_moved = true;
    }
    let pointer_moved = ctx.input(|i| i.pointer.delta().length_sq() > 0.5);

    let mut activate: Option<(Option<usize>, Option<String>)> = None;
    if ctx.input(|i| i.key_pressed(Key::Enter))
        && let Some(hit) = state
            .ui
            .quick_search_cache
            .as_ref()
            .and_then(|c| c.hits.get(state.ui.quick_search_selected))
    {
        activate = Some((hit.playlist_idx, hit.history_raw.clone()));
    }

    let card_pos = Pos2::new(
        (stage_rect.center().x - dialog_w * 0.5).round(),
        (stage_rect.top() + top_off + drop_y).round(),
    );
    let card_rect = Rect::from_min_size(card_pos, Vec2::new(dialog_w, dialog_h));

    let qs_card_resp = Area::new(Id::unique("candy_qs_card"))
        .fixed_pos(card_pos)
        .default_size(card_rect.size())
        .order(Order::Foreground)
        .fade_in(false)
        .interactable(true)
        .show(ctx, |ui| {
            ui.set_min_size(card_rect.size());
            ui.set_max_size(card_rect.size());
            ui.multiply_opacity(t);
            let modal_shadow = tokens.shadow_modal();
            ui.painter()
                .add(modal_shadow.as_shape(card_rect, CornerRadius::same(RADIUS_MODAL)));
            ui.painter().rect_filled(
                card_rect,
                CornerRadius::same(RADIUS_MODAL),
                tokens.l3_modal,
            );

            ui.scope_builder(egui::UiBuilder::new().max_rect(card_rect), |ui| {
                ui.set_clip_rect(card_rect);
                ui.set_min_size(card_rect.size());
                ui.set_max_size(card_rect.size());
                ui.spacing_mut().item_spacing = Vec2::ZERO;

                // Header (`p: 12`, `36px` search box + optical-centered `Esc` = exact `60px`)
                Frame::new()
                    .inner_margin(Margin::same(12))
                    .show(ui, |ui| {
                        ui.set_width((dialog_w - 24.0).max(120.0));
                        Frame::new()
                            .fill(tokens.control_fill)
                            .stroke(Stroke::new(1.0, tokens.border_control))
                            .corner_radius(CornerRadius::same(10))
                            .inner_margin(Margin::symmetric(10, 6))
                            .show(ui, |ui| {
                                ui.set_width(ui.available_width());
                                ui.set_min_height(24.0);
                                ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                                    ui.spacing_mut().item_spacing.x = 8.0;
                                    let (ir, _) =
                                        ui.allocate_exact_size(Vec2::splat(16.0), Sense::hover());
                                    paint_icon_in_rect(
                                        ui,
                                        &mut state.icons,
                                        IconKind::Search,
                                        ir,
                                        15.0,
                                        tokens.fg_muted,
                                    );
                                    let te = ui.add(
                                        egui::TextEdit::singleline(&mut state.ui.quick_search_query)
                                            .frame(Frame::NONE)
                                            .hint_text(&placeholder)
                                            .desired_width((ui.available_width() - 48.0).max(80.0)),
                                    );
                                    if te.changed() {
                                        state.ui.quick_search_selected = 0;
                                    }
                                    te.request_focus();
                                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                        kbd_badge_inline(ui, "Esc", tokens);
                                    });
                                });
                            });
                    });
                let hy = card_rect.top() + 60.0;
                ui.painter().line_segment(
                    [
                        Pos2::new(card_rect.left() + 1.0, hy),
                        Pos2::new(card_rect.right() - 1.0, hy),
                    ],
                    Stroke::new(1.0, tokens.border_subtle),
                );

                // Scrollable results body (`60px` header + `list_h` + `34px` footer = exact `dialog_h`)
                let list_h = (dialog_h - 60.0 - 34.0).max(80.0);
                let row_h = 44.0f32;
                let mut scroll = ScrollArea::vertical()
                    .id_salt("candy_qs_scroll")
                    .max_width(dialog_w)
                    .max_height(list_h)
                    .min_scrolled_height(list_h);
                if kb_moved && hits_len > 0 {
                    let row_stride = row_h + 3.0;
                    let target_y = (state.ui.quick_search_selected as f32 * row_stride
                        - (list_h - row_h) * 0.5)
                        .max(0.0);
                    scroll = scroll.vertical_scroll_offset(target_y);
                }
                if hits_len == 0 {
                    scroll.show(ui, |ui| {
                        Frame::new()
                            .inner_margin(Margin::symmetric(10, 4))
                            .show(ui, |ui| {
                                ui.set_width((dialog_w - 20.0).max(120.0));
                                ui.vertical_centered(|ui| {
                                    ui.add_space(((list_h - 28.0) * 0.42).max(16.0));
                                    ui.label(
                                        egui::RichText::new(&empty_msg)
                                            .size(FONT_SM)
                                            .color(tokens.fg_muted),
                                    );
                                });
                            });
                    });
                } else {
                    Frame::new()
                        .inner_margin(Margin::symmetric(10, 4))
                        .show(ui, |ui| {
                            ui.set_width((dialog_w - 20.0).max(120.0));
                            ui.spacing_mut().item_spacing.y = 3.0;
                            scroll
                                .max_width((dialog_w - 20.0).max(120.0))
                                .max_height((list_h - 8.0).max(60.0))
                                .min_scrolled_height((list_h - 8.0).max(60.0))
                                .show_rows(ui, row_h, hits_len, |ui, range| {
                                    ui.spacing_mut().item_spacing.y = 3.0;
                                    for i in range {
                                        let Some(hit) = state
                                            .ui
                                            .quick_search_cache
                                            .as_ref()
                                            .and_then(|c| c.hits.get(i))
                                        else {
                                            continue;
                                        };
                                        let sel = i == state.ui.quick_search_selected;
                                        let (r, resp) = ui.allocate_exact_size(
                                            Vec2::new(ui.available_width(), 44.0),
                                            Sense::click(),
                                        );
                                        if sel {
                                            ui.painter().rect_filled(
                                                r,
                                                CornerRadius::same(9),
                                                tokens.selected_row_bg,
                                            );
                                            ui.painter().rect_stroke(
                                                r,
                                                CornerRadius::same(9),
                                                Stroke::new(1.0, tokens.selected_row_border),
                                                StrokeKind::Inside,
                                            );
                                        } else if resp.is_pointer_button_down_on() {
                                            ui.painter().rect_filled(
                                                r,
                                                CornerRadius::same(9),
                                                tokens.row_pressed,
                                            );
                                        } else if resp.hovered() {
                                            ui.painter().rect_filled(
                                                r,
                                                CornerRadius::same(9),
                                                tokens.control_fill,
                                            );
                                        }
                                        let mut right_lim = r.right() - 10.0;
                                        if !hit.badge.is_empty() {
                                            let short_badge = hit
                                                .badge
                                                .split_whitespace()
                                                .next()
                                                .unwrap_or(&hit.badge);
                                            let badge_font = FontId::monospace(FONT_XS);
                                            let g = ui.painter().layout_no_wrap(
                                                short_badge.to_owned(),
                                                badge_font.clone(),
                                                tokens.fg_secondary,
                                            );
                                            let bw = (g.size().x + 14.0).clamp(38.0, 110.0).ceil();
                                            let br = Rect::from_center_size(
                                                Pos2::new(
                                                    r.right() - 10.0 - bw * 0.5,
                                                    r.center().y,
                                                ),
                                                Vec2::new(bw, 20.0),
                                            );
                                            ui.painter().rect_filled(
                                                br,
                                                CornerRadius::same(5),
                                                tokens.control_fill,
                                            );
                                            let badge_txt = truncate_text_to_width(
                                                ui,
                                                short_badge,
                                                badge_font.clone(),
                                                bw - 8.0,
                                            );
                                            let clipped = ui.painter().with_clip_rect(br);
                                            paint_text_centered_y(
                                                ui,
                                                &clipped,
                                                br.center().x,
                                                br.center().y,
                                                Align::Center,
                                                &badge_txt,
                                                badge_font,
                                                tokens.fg_secondary,
                                            );
                                            right_lim = br.left() - 8.0;
                                        }
                                        let text_w = (right_lim - (r.left() + 12.0)).max(40.0);
                                        let text_clip = Rect::from_min_max(
                                            Pos2::new(r.left() + 12.0, r.top()),
                                            Pos2::new(r.left() + 12.0 + text_w, r.bottom()),
                                        );
                                        let title_font = FontId::proportional(FONT_MD);
                                        let sub_font = FontId::proportional(FONT_XS);
                                        let title_txt = truncate_text_to_width(
                                            ui,
                                            &hit.title,
                                            title_font.clone(),
                                            text_w,
                                        );
                                        let sub_txt = truncate_text_to_width(
                                            ui,
                                            &hit.subtitle,
                                            sub_font.clone(),
                                            text_w,
                                        );
                                        let clipped = ui.painter().with_clip_rect(text_clip);
                                        paint_text_centered_y(
                                            ui,
                                            &clipped,
                                            r.left() + 12.0,
                                            r.top() + 15.0,
                                            Align::Min,
                                            &title_txt,
                                            title_font,
                                            if sel {
                                                tokens.accent_primary_hover
                                            } else {
                                                tokens.fg_primary
                                            },
                                        );
                                        paint_text_centered_y(
                                            ui,
                                            &clipped,
                                            r.left() + 12.0,
                                            r.bottom() - 12.0,
                                            Align::Min,
                                            &sub_txt,
                                            sub_font,
                                            tokens.fg_muted,
                                        );
                                        if resp.hovered() {
                                            ctx.set_cursor_icon(egui::CursorIcon::PointingHand);
                                            if pointer_moved {
                                                state.ui.quick_search_selected = i;
                                            }
                                        }
                                        if resp.clicked() {
                                            activate =
                                                Some((hit.playlist_idx, hit.history_raw.clone()));
                                        }
                                    }
                                });
                        });
                }

                // `34px` `pill_track` footer hugging bottom rounded corners with top divider
                let fy = card_rect.bottom() - 34.0;
                ui.painter().line_segment(
                    [
                        Pos2::new(card_rect.left() + 1.0, fy),
                        Pos2::new(card_rect.right() - 1.0, fy),
                    ],
                    Stroke::new(1.0, tokens.border_subtle),
                );
                Frame::new()
                    .fill(tokens.pill_track)
                    .corner_radius(CornerRadius {
                        nw: 0,
                        ne: 0,
                        sw: RADIUS_MODAL.saturating_sub(1),
                        se: RADIUS_MODAL.saturating_sub(1),
                    })
                    .inner_margin(Margin::symmetric(14, 7))
                    .show(ui, |ui| {
                        let foot_w = (dialog_w - 28.0).max(120.0);
                        ui.set_width(foot_w);
                        ui.set_min_height(20.0);
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            ui.spacing_mut().item_spacing.x = 6.0;
                            ui.add(
                                egui::Label::new(
                                    egui::RichText::new(&count_lbl)
                                        .size(FONT_XS)
                                        .monospace()
                                        .color(tokens.fg_muted),
                                )
                                .wrap_mode(TextWrapMode::Extend)
                                .selectable(false),
                            );
                            if foot_w >= 260.0 {
                                ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                                    ui.spacing_mut().item_spacing.x = 6.0;
                                    kbd_badge_inline(ui, "↑", tokens);
                                    kbd_badge_inline(ui, "↓", tokens);
                                    ui.add(
                                        egui::Label::new(
                                            egui::RichText::new(&hint_select)
                                                .size(FONT_XS)
                                                .color(tokens.fg_muted),
                                        )
                                        .wrap_mode(TextWrapMode::Extend)
                                        .selectable(false),
                                    );
                                    if foot_w >= 340.0 {
                                        kbd_badge_inline(ui, "Enter", tokens);
                                        ui.add(
                                            egui::Label::new(
                                                egui::RichText::new(&hint_play)
                                                    .size(FONT_XS)
                                                    .color(tokens.fg_muted),
                                            )
                                            .truncate()
                                            .selectable(false),
                                        );
                                    }
                                });
                            }
                        });
                    });
            });

            ui.painter().rect_stroke(
                card_rect,
                CornerRadius::same(RADIUS_MODAL),
                Stroke::new(1.0, tokens.border_modal),
                StrokeKind::Inside,
            );
            paint_top_specular_line(
                ui.painter(),
                card_rect,
                f32::from(RADIUS_MODAL),
                t,
                ctx.pixels_per_point(),
            );
        });
    ctx.move_to_top(qs_card_resp.response.layer_id);

    if let Some((pi, raw_opt)) = activate {
        state.ui.show_quick_search = false;
        if let Some(idx) = pi {
            state.play_index(ctx, idx);
        } else if let Some(raw) = raw_opt {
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
    } else if scrim_clicked || ctx.input(|i| i.key_pressed(Key::Escape)) {
        state.ui.show_quick_search = false;
    }
}

/// `ContactSheetModal` (`620×524`, right header `[3×3 | 4×4 | 5×5]` + info toggle + scrollable tile grid).
pub fn render_contact_sheet_modal(
    state: &mut PlayerState,
    ctx: &egui::Context,
    stage_rect: Rect,
    tokens: &ThemeTokens,
) {
    let mut action: Option<u8> = None;
    let busy = state.ui.export_busy;
    let is_local = matches!(
        state
            .current_index
            .and_then(|i| state.playlist.get(i))
            .map(|e| &e.source),
        Some(PlaylistSource::LocalFile(_))
    );
    let dims = [3usize, 4, 5][state.ui.contact_sheet_grid.min(2)];
    let dur = state.active_duration_sec().max(1.0);
    let total_tiles = dims * dims;
    let tile_timestamps = candy_engine::thumbnail::plan_contact_sheet_timestamps(dur, dims);
    let tiles_s = total_tiles.to_string();

    let title = state.i18n.tr("modal_contact_sheet").to_string();
    let info_lbl = state.i18n.tr("cs_header_info").to_string();
    let footer_lbl = if busy {
        state.i18n.tr("cs_generating").to_string()
    } else {
        state.i18n.tr_fmt("cs_footer_fmt", &[("n", &tiles_s)])
    };
    let save_lbl = state.i18n.tr("action_save_image").to_string();
    let cancel_lbl = state.i18n.tr("action_cancel").to_string();
    let media_name = if state.filename.is_empty() {
        state.i18n.tr("app_name").to_string()
    } else {
        state.filename.clone()
    };

    let dialog_h = (stage_rect.height() - 32.0).clamp(180.0, 524.0).round();
    let body_h = (dialog_h - 48.0 - 54.0).max(60.0);

    let (scrim_clicked, _) = show_modal_dialog(
        ctx,
        "candy_contact_sheet",
        stage_rect,
        620.0,
        dialog_h,
        tokens,
        |ui| {
            // Custom `48px` header: RIGHT controls first so left title truncates cleanly without wrapping
            let w = ui.available_width();
            let narrow_hdr = w < 440.0;
            Frame::new()
                .inner_margin(Margin::symmetric(20, 9))
                .show(ui, |ui| {
                    ui.set_width((w - 40.0).max(120.0));
                    ui.set_min_height(30.0);
                    ui.set_max_height(30.0);
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        ui.spacing_mut().item_spacing.x = 8.0;
                        if icon_button(
                            ui,
                            &mut state.icons,
                            IconKind::Close,
                            28.0,
                            13.0,
                            tokens,
                            false,
                            busy,
                        )
                        .clicked()
                        {
                            action = Some(0);
                        }
                        toggle_switch_ex(ui, &mut state.ui.contact_sheet_header, busy, tokens);
                        if !narrow_hdr {
                            ui.add(
                                egui::Label::new(
                                    egui::RichText::new(&info_lbl)
                                        .size(FONT_SM)
                                        .color(if busy {
                                            tokens.fg_muted
                                        } else {
                                            tokens.fg_secondary
                                        }),
                                )
                                .wrap_mode(egui::TextWrapMode::Extend),
                            );
                            ui.add_space(4.0);
                        }
                        if let Some(g) = pill_group_ex(
                            ui,
                            &["3×3", "4×4", "5×5"],
                            Some(state.ui.contact_sheet_grid),
                            busy,
                            tokens,
                        ) {
                            state.ui.contact_sheet_grid = g;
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
                    });
                });
            let y = ui.cursor().top();
            ui.painter().line_segment(
                [
                    Pos2::new(ui.cursor().left(), y),
                    Pos2::new(ui.cursor().left() + w, y),
                ],
                Stroke::new(1.0, tokens.border_subtle),
            );

            // Scrollable body pinned strictly to `body_h` so footer is never clipped
            ScrollArea::vertical()
                .id_salt("candy_contact_sheet_scroll")
                .max_width(w)
                .max_height(body_h)
                .min_scrolled_height(body_h)
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    Frame::new()
                        .inner_margin(Margin::symmetric(20, 14))
                        .show(ui, |ui| {
                            let inner_w = (w - 40.0).max(160.0);
                            ui.set_width(inner_w);
                            if state.ui.contact_sheet_header {
                                Frame::new()
                                    .fill(tokens.pill_track)
                                    .stroke(Stroke::new(1.0, tokens.border_subtle))
                                    .corner_radius(CornerRadius::same(8))
                                    .inner_margin(Margin::symmetric(12, 8))
                                    .show(ui, |ui| {
                                        ui.set_width(ui.available_width());
                                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                            ui.add(
                                                egui::Label::new(
                                                    egui::RichText::new(format!(
                                                        "{} · {dims}×{dims}",
                                                        format_timecode(dur)
                                                    ))
                                                    .size(FONT_XS)
                                                    .monospace()
                                                    .color(tokens.fg_muted),
                                                )
                                                .wrap_mode(egui::TextWrapMode::Extend),
                                            );
                                            ui.add_space(10.0);
                                            ui.with_layout(
                                                Layout::left_to_right(Align::Center),
                                                |ui| {
                                                    ui.add(
                                                        egui::Label::new(
                                                            egui::RichText::new(&media_name)
                                                                .size(FONT_SM)
                                                                .color(tokens.fg_primary),
                                                        )
                                                        .truncate(),
                                                    );
                                                },
                                            );
                                        });
                                    });
                                ui.add_space(10.0);
                            }

                            let gap = 6.0f32;
                            let max_tile_w = ((inner_w - gap * (dims.saturating_sub(1) as f32))
                                / (dims as f32))
                                .floor()
                                .max(40.0);
                            let base_tile_w: f32 = match dims {
                                3 => 186.0,
                                4 => 138.0,
                                _ => 109.0,
                            };
                            let tile_w = base_tile_w.min(max_tile_w);
                            let tile_h = (tile_w * 9.0 / 16.0).round();
                            let row_w =
                                tile_w * (dims as f32) + gap * (dims.saturating_sub(1) as f32);
                            let left_pad = ((inner_w - row_w) * 0.5).max(0.0);

                            ui.spacing_mut().item_spacing = Vec2::splat(gap);
                            for row in 0..dims {
                                ui.horizontal(|ui| {
                                    ui.spacing_mut().item_spacing.x = gap;
                                    if left_pad > 0.5 {
                                        ui.add_space(left_pad);
                                    }
                                    for col in 0..dims {
                                        let idx = row * dims + col;
                                        let ts = tile_timestamps.get(idx).copied().unwrap_or(0.0);
                                        let (tr, _) = ui.allocate_exact_size(
                                            Vec2::new(tile_w, tile_h),
                                            Sense::hover(),
                                        );
                                        ui.painter().rect_filled(
                                            tr,
                                            CornerRadius::same(6),
                                            tokens.l0_stage,
                                        );
                                        ui.painter().rect_stroke(
                                            tr,
                                            CornerRadius::same(6),
                                            Stroke::new(1.0, tokens.border_subtle),
                                            StrokeKind::Inside,
                                        );
                                        ui.painter().text(
                                            Pos2::new(tr.right() - 5.0, tr.bottom() - 4.0),
                                            Align2::RIGHT_BOTTOM,
                                            format_timecode(ts),
                                            FontId::monospace(10.0),
                                            tokens.fg_secondary,
                                        );
                                    }
                                });
                            }
                        });
                });

            modal_footer_bar(ui, tokens, |ui| {
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    ui.spacing_mut().item_spacing.x = 8.0;
                    let busy_lbl = if busy {
                        state.i18n.tr("action_generating").to_string()
                    } else {
                        save_lbl.clone()
                    };
                    if primary_button(ui, &busy_lbl, busy || !is_local, tokens).clicked() {
                        action = Some(1);
                    }
                    if secondary_button(
                        ui,
                        &cancel_lbl,
                        ButtonTone::Normal,
                        busy,
                        tokens,
                    )
                    .clicked()
                    {
                        action = Some(0);
                    }
                    ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                        ui.add(
                            egui::Label::new(
                                egui::RichText::new(&footer_lbl)
                                    .size(FONT_XS)
                                    .color(if busy {
                                        tokens.accent_primary
                                    } else {
                                        tokens.fg_muted
                                    }),
                            )
                            .truncate(),
                        );
                    });
                });
            });
        },
    );

    if !busy && (scrim_clicked || action == Some(0)) {
        state.ui.show_contact_sheet = false;
    } else if !busy && action == Some(1) {
        state.export_contact_sheet_async();
    }
}

/// `GifSnapModal` (`460×282`, 4 `popover_divider_row`s + local-file validation + `modal_footer_bar`).
pub fn render_gif_snap_modal(
    state: &mut PlayerState,
    ctx: &egui::Context,
    stage_rect: Rect,
    tokens: &ThemeTokens,
) {
    let mut action: Option<u8> = None;
    let busy = state.ui.export_busy;
    let durs = [2u32, 3, 5, 8, 10];
    let dur_s = durs[state.ui.gif_duration_idx.min(durs.len() - 1)];
    let total_dur = state.active_duration_sec();
    let max_start = if total_dur > 0.5 {
        (total_dur - 0.5).max(0.0)
    } else {
        f64::MAX
    };
    state.ui.gif_start_sec = state.ui.gif_start_sec.clamp(0.0, max_start);
    let end_sec = if total_dur > 0.1 {
        (state.ui.gif_start_sec + f64::from(dur_s)).min(total_dur)
    } else {
        state.ui.gif_start_sec + f64::from(dur_s)
    };
    let is_local = matches!(
        state.current_index.and_then(|i| state.playlist.get(i)).map(|e| &e.source),
        Some(PlaylistSource::LocalFile(_))
    );

    let title = state.i18n.tr("modal_gif_snap").to_string();
    let lbl_start = state.i18n.tr("gif_start_time").to_string();
    let lbl_cur = state.i18n.tr("gif_current_pos").to_string();
    let lbl_dur = state.i18n.tr("gif_duration").to_string();
    let lbl_width = state.i18n.tr("gif_width").to_string();
    let lbl_fps = state.i18n.tr("gif_fps").to_string();
    let lbl_local_only = state.i18n.tr("gif_local_only").to_string();
    let lbl_export = if busy {
        state.i18n.tr("action_exporting").to_string()
    } else {
        state.i18n.tr("action_export_gif").to_string()
    };
    let lbl_cancel = state.i18n.tr("action_cancel").to_string();
    let start_tc = format_timecode(state.ui.gif_start_sec);
    let end_tc = format_timecode(end_sec);
    let footer_lbl = if busy {
        state.i18n.tr("action_exporting").to_string()
    } else {
        state
            .i18n
            .tr_fmt("gif_save_folder_fmt", &[("start", &start_tc), ("end", &end_tc)])
    };

    let nominal_h = if is_local { 282.0f32 } else { 308.0f32 };
    let clamped_h = nominal_h.min((stage_rect.height() - 32.0).max(180.0)).round();
    let body_h = (clamped_h - 48.0 - 54.0).max(60.0);

    let (scrim_clicked, _) = show_modal_dialog(
        ctx,
        "candy_gif_snap",
        stage_rect,
        460.0,
        clamped_h,
        tokens,
        |ui| {
            let w = ui.available_width();
            Frame::new()
                .inner_margin(Margin::symmetric(20, 9))
                .show(ui, |ui| {
                    ui.set_width((w - 40.0).max(120.0));
                    ui.set_min_height(30.0);
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if icon_button(
                            ui,
                            &mut state.icons,
                            IconKind::Close,
                            28.0,
                            13.0,
                            tokens,
                            false,
                            busy,
                        )
                        .clicked()
                        {
                            action = Some(0);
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
                    });
                });
            let hy = ui.cursor().top();
            ui.painter().line_segment(
                [
                    Pos2::new(ui.cursor().left(), hy),
                    Pos2::new(ui.cursor().left() + w, hy),
                ],
                Stroke::new(1.0, tokens.border_subtle),
            );
            ScrollArea::vertical()
                .id_salt("candy_gif_snap_scroll")
                .max_height(body_h)
                .min_scrolled_height(body_h)
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    Frame::new()
                        .inner_margin(Margin::symmetric(20, 14))
                        .show(ui, |ui| {
                            ui.set_width(ui.available_width());
                            popover_divider_row(ui, &lbl_start, false, tokens, |ui| {
                                ui.spacing_mut().item_spacing.x = 6.0;
                                if secondary_button(ui, &lbl_cur, ButtonTone::Normal, busy, tokens)
                                    .clicked()
                                {
                                    state.ui.gif_start_sec =
                                        state.active_position_sec().clamp(0.0, max_start);
                                }
                                if secondary_button(ui, "+1s", ButtonTone::Normal, busy, tokens)
                                    .clicked()
                                {
                                    state.ui.gif_start_sec =
                                        (state.ui.gif_start_sec + 1.0).clamp(0.0, max_start);
                                }
                                ui.add(
                                    egui::Label::new(
                                        egui::RichText::new(&start_tc)
                                            .size(FONT_SM)
                                            .monospace()
                                            .color(tokens.fg_primary),
                                    )
                                    .wrap_mode(egui::TextWrapMode::Extend),
                                );
                                if secondary_button(ui, "−1s", ButtonTone::Normal, busy, tokens)
                                    .clicked()
                                {
                                    state.ui.gif_start_sec = (state.ui.gif_start_sec - 1.0).max(0.0);
                                }
                            });
                            popover_divider_row(ui, &lbl_dur, false, tokens, |ui| {
                                if let Some(i) = pill_group_ex(
                                    ui,
                                    &["2s", "3s", "5s", "8s", "10s"],
                                    Some(state.ui.gif_duration_idx),
                                    busy,
                                    tokens,
                                ) {
                                    state.ui.gif_duration_idx = i;
                                }
                            });
                            popover_divider_row(ui, &lbl_width, false, tokens, |ui| {
                                if let Some(i) = pill_group_ex(
                                    ui,
                                    &["480px", "640px", "720px"],
                                    Some(state.ui.gif_width_idx),
                                    busy,
                                    tokens,
                                ) {
                                    state.ui.gif_width_idx = i;
                                }
                            });
                            popover_divider_row(ui, &lbl_fps, true, tokens, |ui| {
                                if let Some(i) = pill_group_ex(
                                    ui,
                                    &["10 fps", "15 fps", "24 fps"],
                                    Some(state.ui.gif_fps_idx),
                                    busy,
                                    tokens,
                                ) {
                                    state.ui.gif_fps_idx = i;
                                }
                            });
                            if !is_local {
                                ui.add_space(10.0);
                                ui.label(
                                    egui::RichText::new(&lbl_local_only)
                                        .size(FONT_XS)
                                        .color(tokens.accent_hdr),
                                );
                            }
                        });
                });

            modal_footer_bar(ui, tokens, |ui| {
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    ui.spacing_mut().item_spacing.x = 8.0;
                    if primary_button(
                        ui,
                        &lbl_export,
                        !is_local || busy,
                        tokens,
                    )
                    .clicked()
                    {
                        action = Some(1);
                    }
                    if secondary_button(
                        ui,
                        &lbl_cancel,
                        ButtonTone::Normal,
                        busy,
                        tokens,
                    )
                    .clicked()
                    {
                        action = Some(0);
                    }
                    ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                        ui.add(
                            egui::Label::new(
                                egui::RichText::new(&footer_lbl)
                                    .size(FONT_XS)
                                    .monospace()
                                    .color(if busy {
                                        tokens.accent_primary
                                    } else {
                                        tokens.fg_muted
                                    }),
                            )
                            .truncate(),
                        );
                    });
                });
            });
        },
    );

    if !busy && (scrim_clicked || action == Some(0)) {
        state.ui.show_gif_snap = false;
    } else if !busy && action == Some(1) {
        state.export_gif_clip_async();
    }
}
