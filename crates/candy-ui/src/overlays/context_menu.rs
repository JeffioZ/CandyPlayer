//! Grouped right-click context menu (`232px`) aligned 1:1 with `proto/app.js` `syncControlAvailability`
//! and `.ctx-scale-row` inline window scale chips (`0.5x / 1.0x / 1.5x / 2.0x`).

use crate::app_shell::PlayerShell;
use crate::components::motion::animate_card_drop;
use crate::components::scrollbar::with_vertical_scrollbar;
use crate::components::tooltip::kbd_badge;
use crate::controller::ActivePopover;
use candy_core::state::MediaKind;
use gpui::{
    AnyElement, Context, InteractiveElement, IntoElement, MouseButton, ParentElement, SharedString,
    StatefulInteractiveElement, Styled, Window, div, px, rgba,
};

fn place_menu_in_bounds(raw_x: f32, raw_y: f32, menu_w: f32, menu_h: f32, win_w: f32, win_h: f32) -> (f32, f32, f32) {
    let max_h = (win_h - 16.0).max(120.0);
    let eff_h = menu_h.min(max_h);
    let x = if raw_x + menu_w + 8.0 <= win_w {
        raw_x.max(8.0)
    } else if raw_x - menu_w >= 8.0 {
        raw_x - menu_w
    } else {
        (win_w - menu_w - 8.0).max(8.0)
    };
    let y = if raw_y + eff_h + 8.0 <= win_h {
        raw_y.max(8.0)
    } else if raw_y - eff_h >= 8.0 {
        raw_y - eff_h
    } else {
        (win_h - eff_h - 8.0).max(8.0)
    };
    (x, y, max_h)
}

pub fn render_context_menu(
    shell: &PlayerShell,
    win_w: f32,
    win_h: f32,
    cx: &mut Context<PlayerShell>,
) -> Option<AnyElement> {
    let (raw_x, raw_y) = shell.ctrl.context_menu_pos?;
    let ctrl = &shell.ctrl;
    let tokens = ctrl.tokens();
    let is_empty = ctrl.snapshot.media_kind == MediaKind::Empty;
    let is_audio = !is_empty
        && (ctrl.snapshot.media_kind == MediaKind::Audio || ctrl.snapshot.audio_only_mode);
    let menu_w = 260.0f32;
    let menu_h = 578.0f32;
    let (x, y, max_h) = place_menu_in_bounds(raw_x, raw_y, menu_w, menu_h, win_w, win_h);
    let scale_disabled = is_empty || ctrl.snapshot.mini_audio_mode;

    let mut scale_pills = div()
        .p(px(2.0))
        .rounded(px(7.0))
        .border_1()
        .border_color(tokens.border_subtle)
        .bg(tokens.pill_track)
        .flex()
        .items_center()
        .gap(px(2.0));
    for (idx, lbl) in ["0.5x", "1.0x", "1.5x", "2.0x"].into_iter().enumerate() {
        let active = !scale_disabled && ctrl.window_scale_preset == Some(idx as u8);
        let id = SharedString::from(format!("ctx-scale-chip-{idx}"));
        let mut chip = div()
            .id(id)
            .h(px(21.0))
            .px(px(6.0))
            .rounded(px(5.0))
            .bg(if active {
                tokens.accent_primary
            } else {
                rgba(0x00000000)
            })
            .text_size(px(11.0))
            .font_weight(if active {
                gpui::FontWeight::SEMIBOLD
            } else {
                gpui::FontWeight::MEDIUM
            })
            .text_color(if active {
                tokens.fg_inverse
            } else {
                tokens.fg_secondary
            })
            .flex()
            .items_center()
            .child(lbl);

        if !scale_disabled {
            chip = chip
                .cursor_pointer()
                .hover(|s| {
                    if active {
                        s
                    } else {
                        s.bg(tokens.control_hover).text_color(tokens.fg_primary)
                    }
                })
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(move |this, _, win, cx| {
                        this.ctrl.context_menu_pos = None;
                        let sc = [0.5, 1.0, 1.5, 2.0][idx];
                        this.apply_window_scale(sc, idx as u8, win);
                        cx.notify();
                    }),
                );
        }
        scale_pills = scale_pills.child(chip);
    }

    let scale_row = div()
        .w_full()
        .h(px(30.0))
        .px(px(10.0))
        .gap(px(8.0))
        .opacity(if scale_disabled { 0.35 } else { 1.0 })
        .flex()
        .items_center()
        .justify_between()
        .child(
            div()
                .flex_1()
                .min_w(px(0.0))
                .overflow_hidden()
                .whitespace_nowrap()
                .text_ellipsis()
                .text_size(px(12.0))
                .text_color(tokens.fg_primary)
                .child(ctrl.i18n.tr("window_size").to_string()),
        )
        .child(div().flex_shrink_0().child(scale_pills));

    let menu_items = div()
        .id("canvas-context-menu-scroll")
        .w_full()
        .max_h(px((max_h - 14.0).max(100.0)))
        .flex()
        .flex_col()
        .gap(px(1.5))
        .child(ctx_item(
                "ctx-play",
                if ctrl.snapshot.is_playing {
                    ctrl.i18n.tr("tip_pause")
                } else {
                    ctrl.i18n.tr("tip_play")
                },
                Some("Space"),
                is_empty,
                tokens,
                cx.listener(|this, _, _, cx| {
                    this.ctrl.context_menu_pos = None;
                    this.ctrl.toggle_play_pause();
                    cx.notify();
                }),
            ))
            .child(ctx_item(
                "ctx-stop",
                ctrl.i18n.tr("ctx_stop_playback"),
                None,
                is_empty,
                tokens,
                cx.listener(|this, _, _, cx| {
                    this.ctrl.context_menu_pos = None;
                    this.ctrl.stop_playback();
                    cx.notify();
                }),
            ))
            .child(ctx_item(
                "ctx-goto-time",
                ctrl.i18n.tr("ctx_goto_time_dots"),
                Some(if cfg!(target_os = "macos") { "Cmd+G" } else { "Ctrl+G" }),
                is_empty,
                tokens,
                cx.listener(|this, _, _, cx| {
                    this.ctrl.context_menu_pos = None;
                    this.ctrl.toggle_popover(ActivePopover::GoToTime);
                    cx.notify();
                }),
            ))
            .child(sep(tokens))
            .child(ctx_item(
                "ctx-open",
                ctrl.i18n.tr("ctx_open_file_dots"),
                Some(if cfg!(target_os = "macos") { "Cmd+O" } else { "Ctrl+O" }),
                false,
                tokens,
                cx.listener(|this, _, _, cx| {
                    this.ctrl.context_menu_pos = None;
                    this.open_files_async(cx);
                    cx.notify();
                }),
            ))
            .child(ctx_item(
                "ctx-open-dir",
                ctrl.i18n.tr("ctx_open_folder_dots"),
                None,
                false,
                tokens,
                cx.listener(|this, _, _, cx| {
                    this.ctrl.context_menu_pos = None;
                    this.open_folder_async(cx);
                    cx.notify();
                }),
            ))
            .child(ctx_item(
                "ctx-open-url",
                ctrl.i18n.tr("ctx_open_url_dots"),
                Some(if cfg!(target_os = "macos") { "Cmd+U" } else { "Ctrl+U" }),
                false,
                tokens,
                cx.listener(|this, _, _, cx| {
                    this.ctrl.context_menu_pos = None;
                    this.ctrl.toggle_popover(ActivePopover::OpenUrl);
                    cx.notify();
                }),
            ))
            .child(sep(tokens))
            .child(scale_row)
            .child(ctx_item(
                "ctx-tune-video",
                ctrl.i18n.tr("video_tune"),
                None,
                is_empty || is_audio,
                tokens,
                cx.listener(|this, _, _, cx| {
                    this.ctrl.context_menu_pos = None;
                    this.ctrl.toggle_popover(ActivePopover::Video);
                    cx.notify();
                }),
            ))
            .child(ctx_item(
                "ctx-shot",
                ctrl.i18n.tr("tools_screenshot"),
                Some(if cfg!(target_os = "macos") { "Cmd+S" } else { "Ctrl+E" }),
                is_empty || is_audio,
                tokens,
                cx.listener(|this, _, _, cx| {
                    this.ctrl.context_menu_pos = None;
                    this.ctrl.capture_screenshot(None);
                    cx.notify();
                }),
            ))
            .child(ctx_item(
                "ctx-shot-grid",
                ctrl.i18n.tr("ctx_contact_sheet_dots"),
                Some("Alt+S"),
                is_empty || is_audio,
                tokens,
                cx.listener(|this, _, _, cx| {
                    this.ctrl.context_menu_pos = None;
                    this.ctrl.toggle_popover(ActivePopover::ContactSheet);
                    cx.notify();
                }),
            ))
            .child(ctx_item(
                "ctx-gif-snap",
                ctrl.i18n.tr("ctx_gif_snap_dots"),
                None,
                is_empty || is_audio,
                tokens,
                cx.listener(|this, _, _, cx| {
                    this.ctrl.context_menu_pos = None;
                    this.ctrl.toggle_popover(ActivePopover::GifSnap);
                    cx.notify();
                }),
            ))
            .child(ctx_item(
                "ctx-audio-only",
                if ctrl.snapshot.audio_only_mode {
                    ctrl.i18n.tr("restore_video")
                } else {
                    ctrl.i18n.tr("audio_only_mode")
                },
                None,
                is_empty || ctrl.snapshot.media_kind == MediaKind::Audio,
                tokens,
                cx.listener(|this, _, _, cx| {
                    this.ctrl.context_menu_pos = None;
                    this.ctrl.snapshot.audio_only_mode = !this.ctrl.snapshot.audio_only_mode;
                    if !this.ctrl.snapshot.audio_only_mode {
                        this.ctrl.snapshot.mini_audio_mode = false;
                    }
                    this.ctrl.apply_engine_smart_policy();
                    cx.notify();
                }),
            ))
            .child(ctx_item(
                "ctx-mini-bar",
                if ctrl.snapshot.mini_audio_mode {
                    ctrl.i18n.tr("ctx_exit_mini")
                } else {
                    ctrl.i18n.tr("ctx_enter_mini")
                },
                Some(if cfg!(target_os = "macos") { "Cmd+Shift+M" } else { "Ctrl+M" }),
                !is_audio,
                tokens,
                cx.listener(|this, _, _, cx| {
                    this.ctrl.context_menu_pos = None;
                    this.ctrl.snapshot.mini_audio_mode = !this.ctrl.snapshot.mini_audio_mode;
                    cx.notify();
                }),
            ))
            .child(sep(tokens))
            .child(ctx_item(
                "ctx-search",
                ctrl.i18n.tr("ctx_quick_search"),
                Some(if cfg!(target_os = "macos") { "Cmd+K" } else { "Ctrl+K" }),
                false,
                tokens,
                cx.listener(|this, _, _, cx| {
                    this.ctrl.context_menu_pos = None;
                    this.ctrl.toggle_popover(ActivePopover::QuickSearch);
                    cx.notify();
                }),
            ))
            .child(ctx_item(
                "ctx-playlist",
                ctrl.i18n.tr("playlist"),
                Some("L"),
                false,
                tokens,
                cx.listener(|this, _, _, cx| {
                    this.ctrl.context_menu_pos = None;
                    this.ctrl.toggle_popover(ActivePopover::Playlist);
                    cx.notify();
                }),
            ))
            .child(ctx_item(
                "ctx-specs",
                ctrl.i18n.tr("specs_title"),
                Some("Tab"),
                is_empty,
                tokens,
                cx.listener(|this, _, _, cx| {
                    this.ctrl.context_menu_pos = None;
                    if this.ctrl.specs_card_open {
                        this.ctrl.close_specs_card();
                    } else {
                        this.ctrl.closing_specs_until = None;
                        this.ctrl.specs_card_open = true;
                    }
                    cx.notify();
                }),
            ))
            .child(ctx_item(
                "ctx-settings",
                ctrl.i18n.tr("settings_title"),
                Some(if cfg!(target_os = "macos") { "Cmd+," } else { "Ctrl+," }),
                false,
                tokens,
                cx.listener(|this, _, _, cx| {
                    this.ctrl.context_menu_pos = None;
                    this.ctrl.toggle_popover(ActivePopover::Settings);
                    cx.notify();
                }),
            ));

    let body = with_vertical_scrollbar("ctx-menu-scrollbar", menu_items, &ctrl.scrolls.context_menu, ctrl, cx);

    Some(animate_card_drop(
        gpui::SharedString::from(format!("ctx-menu-drop-{}", ctrl.context_menu_seq)),
        y,
        div()
            .id("canvas-context-menu")
            .absolute()
            .left(px(x))
            .top(px(y))
            .w(px(menu_w))
            .max_h(px(max_h))
            .p(px(6.0))
            .rounded(px(12.0))
            .border_1()
            .border_color(tokens.border_modal)
            .bg(tokens.l3_modal)
            .overflow_hidden()
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .on_mouse_up(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .child(body),
    ))
}

fn sep(tokens: crate::theme::tokens::ThemeTokens) -> AnyElement {
    div()
        .h(px(1.0))
        .my(px(4.0))
        .mx(px(6.0))
        .bg(tokens.border_subtle)
        .into_any_element()
}

fn ctx_item(
    id: &'static str,
    label: impl Into<String>,
    kbd: Option<&'static str>,
    disabled: bool,
    tokens: crate::theme::tokens::ThemeTokens,
    on_click: impl Fn(&gpui::MouseDownEvent, &mut Window, &mut gpui::App) + 'static,
) -> AnyElement {
    ctx_item_styled(id, label, kbd, disabled, false, tokens, on_click)
}

fn ctx_item_styled(
    id: &'static str,
    label: impl Into<String>,
    kbd: Option<&'static str>,
    disabled: bool,
    danger: bool,
    tokens: crate::theme::tokens::ThemeTokens,
    on_click: impl Fn(&gpui::MouseDownEvent, &mut Window, &mut gpui::App) + 'static,
) -> AnyElement {
    let mut row = div()
        .id(id)
        .w_full()
        .h(px(30.0))
        .px(px(10.0))
        .gap(px(8.0))
        .rounded(px(7.0))
        .flex()
        .items_center()
        .justify_between()
        .text_size(px(12.0))
        .text_color(if danger {
            tokens.accent_danger
        } else {
            tokens.fg_primary
        })
        .child(
            div()
                .flex_1()
                .min_w(px(0.0))
                .overflow_hidden()
                .whitespace_nowrap()
                .text_ellipsis()
                .child(label.into()),
        );

    if let Some(k) = kbd {
        row = row.child(div().flex_shrink_0().child(kbd_badge(k, tokens)));
    }
    if disabled {
        row = row.opacity(0.35);
    } else {
        row = row
            .cursor_pointer()
            .hover(|s| s.bg(tokens.control_hover))
            .active(|s| s.bg(tokens.row_pressed))
            .on_mouse_down(MouseButton::Left, on_click);
    }
    row.into_any_element()
}

/// Right-click context menu for any Playlist row (`播放 / 在文件夹中显示 / 添加同目录相似文件 / 查看规格 / 移除`).
pub fn render_playlist_row_menu(
    shell: &PlayerShell,
    win_w: f32,
    win_h: f32,
    cx: &mut Context<PlayerShell>,
) -> Option<AnyElement> {
    let (item_path, raw_x, raw_y) = shell.ctrl.playlist_row_menu.as_ref()?;
    let tokens = shell.ctrl.tokens();
    let menu_w = 216.0f32;
    let menu_h = 184.0f32;
    let (x, y, max_h) = place_menu_in_bounds(*raw_x, *raw_y, menu_w, menu_h, win_w, win_h);

    let p_play = std::path::PathBuf::from(item_path);
    let p_reveal = std::path::PathBuf::from(item_path);
    let p_sib = std::path::PathBuf::from(item_path);
    let p_specs = std::path::PathBuf::from(item_path);
    let p_del = item_path.clone();
    let is_local = p_reveal.exists();

    Some(animate_card_drop(
        gpui::SharedString::from(format!("pl-row-ctx-drop-{}", shell.ctrl.context_menu_seq)),
        y,
        div()
            .id("playlist-row-context-menu")
            .absolute()
            .left(px(x))
            .top(px(y))
            .w(px(menu_w))
            .max_h(px(max_h))
            .overflow_hidden()
            .p(px(6.0))
            .rounded(px(12.0))
            .border_1()
            .border_color(tokens.border_modal)
            .bg(tokens.l3_modal)
            .flex()
            .flex_col()
            .gap(px(2.0))
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .on_mouse_up(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .child(ctx_item(
                "pl-ctx-play",
                shell.ctrl.i18n.tr("ctx_play_now"),
                None,
                false,
                tokens,
                cx.listener(move |this, _, _, cx| {
                    this.ctrl.playlist_row_menu = None;
                    this.ctrl.open_path(p_play.clone(), true);
                    cx.notify();
                }),
            ))
            .child(ctx_item(
                "pl-ctx-reveal",
                shell.ctrl.i18n.tr("action_reveal_folder"),
                None,
                !is_local,
                tokens,
                cx.listener(move |this, _, _, cx| {
                    this.ctrl.playlist_row_menu = None;
                    let _ = this.ctrl.platform.reveal_in_file_manager(&p_reveal);
                    cx.notify();
                }),
            ))
            .child(ctx_item(
                "pl-ctx-siblings",
                shell.ctrl.i18n.tr("ctx_add_siblings"),
                None,
                !is_local,
                tokens,
                cx.listener(move |this, _, _, cx| {
                    this.ctrl.playlist_row_menu = None;
                    this.ctrl.enqueue_siblings_of(&p_sib);
                    cx.notify();
                }),
            ))
            .child(ctx_item(
                "pl-ctx-specs",
                shell.ctrl.i18n.tr("ctx_view_specs"),
                None,
                !is_local,
                tokens,
                cx.listener(move |this, _, _, cx| {
                    this.ctrl.playlist_row_menu = None;
                    if this.ctrl.snapshot.media_path.as_ref() != Some(&p_specs) {
                        this.ctrl.open_path(p_specs.clone(), true);
                    }
                    this.ctrl.specs_card_open = true;
                    this.ctrl.specs_mediainfo_tab = false;
                    cx.notify();
                }),
            ))
            .child(sep(tokens))
            .child(ctx_item_styled(
                "pl-ctx-remove",
                shell.ctrl.i18n.tr("ctx_remove_from_list"),
                None,
                false,
                true,
                tokens,
                cx.listener(move |this, _, _, cx| {
                    this.ctrl.playlist_row_menu = None;
                    if this.ctrl.playlist_repo.remove_with_undo(&p_del).unwrap_or(false) {
                        this.ctrl.playlist_items =
                            this.ctrl.playlist_repo.list_all().unwrap_or_default();
                        this.ctrl.playlist_selected.remove(&p_del);
                        let msg = this.ctrl.i18n.tr("undo_removed_one").to_string();
                        this.ctrl.undo_banner = Some(crate::controller::UndoBanner {
                            message: msg,
                            expires_at: std::time::Instant::now()
                                + std::time::Duration::from_millis(4500),
                        });
                    }
                    cx.notify();
                }),
            )),
    ))
}

/// Right-click context menu directly on the Timeline rail (`设 A/B 点 / 片头片尾跳过 / 精确跳转`).
pub fn render_timeline_context_menu(
    shell: &PlayerShell,
    win_w: f32,
    win_h: f32,
    cx: &mut Context<PlayerShell>,
) -> Option<AnyElement> {
    let (target_sec, raw_x, raw_y) = shell.ctrl.timeline_menu?;
    let tokens = shell.ctrl.tokens();
    let has_ab = shell.ctrl.snapshot.ab_loop.is_some();
    let menu_w = 224.0f32;
    let menu_h = 252.0f32;
    let (x, y, max_h) = place_menu_in_bounds(raw_x, (raw_y - menu_h - 8.0).max(8.0), menu_w, menu_h, win_w, win_h);
    let tc = crate::controller::format_timecode(target_sec, false);

    Some(animate_card_drop(
        gpui::SharedString::from(format!("tl-ctx-drop-{}", shell.ctrl.context_menu_seq)),
        y,
        div()
            .id("timeline-context-menu")
            .absolute()
            .left(px(x))
            .top(px(y))
            .w(px(menu_w))
            .max_h(px(max_h))
            .overflow_hidden()
            .p(px(6.0))
            .rounded(px(12.0))
            .border_1()
            .border_color(tokens.border_modal)
            .bg(tokens.l3_modal)
            .flex()
            .flex_col()
            .gap(px(2.0))
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .on_mouse_up(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .child(
                div()
                    .px(px(10.0))
                    .py(px(4.0))
                    .text_size(px(11.0))
                    .text_color(tokens.fg_muted)
                    .child(shell.ctrl.i18n.tr_fmt("ctx_time_point_fmt", &[("tc", &tc)])),
            )
            .child(ctx_item(
                "tl-ctx-ab-a",
                shell.ctrl.i18n.tr("ctx_set_ab_a"),
                None,
                false,
                tokens,
                cx.listener(move |this, _, _, cx| {
                    this.ctrl.timeline_menu = None;
                    let b = this.ctrl.snapshot.ab_loop.and_then(|(_, b)| b).filter(|&b| b > target_sec + 0.2);
                    this.ctrl.snapshot.ab_loop = Some((target_sec, b));
                    let t_s = crate::controller::format_timecode(target_sec, false);
                    let msg = this.ctrl.i18n.tr_fmt("hud_ab_a_set_fmt", &[("tc", &t_s)]);
                    this.ctrl.show_hud(msg, None, false);
                    cx.notify();
                }),
            ))
            .child(ctx_item(
                "tl-ctx-ab-b",
                shell.ctrl.i18n.tr("ctx_set_ab_b"),
                None,
                false,
                tokens,
                cx.listener(move |this, _, _, cx| {
                    this.ctrl.timeline_menu = None;
                    let a = this.ctrl.snapshot.ab_loop.map_or(0.0, |(a, _)| a);
                    if target_sec > a + 0.2 {
                        this.ctrl.snapshot.ab_loop = Some((a, Some(target_sec)));
                        let a_tc = crate::controller::format_timecode(a, false);
                        let b_tc = crate::controller::format_timecode(target_sec, false);
                        let msg = this
                            .ctrl
                            .i18n
                            .tr_fmt("hud_ab_loop_fmt", &[("a", &a_tc), ("b", &b_tc)]);
                        this.ctrl.show_hud(msg, None, false);
                    } else {
                        let msg = this.ctrl.i18n.tr("hud_ab_b_invalid").to_string();
                        this.ctrl.show_hud(msg, None, true);
                    }
                    cx.notify();
                }),
            ))
            .child(ctx_item(
                "tl-ctx-ab-clr",
                shell.ctrl.i18n.tr("ctx_clear_ab"),
                None,
                !has_ab,
                tokens,
                cx.listener(|this, _, _, cx| {
                    this.ctrl.timeline_menu = None;
                    this.ctrl.snapshot.ab_loop = None;
                    let msg = this.ctrl.i18n.tr("hud_ab_cleared").to_string();
                    this.ctrl.show_hud(msg, None, false);
                    cx.notify();
                }),
            ))
            .child(sep(tokens))
            .child(ctx_item(
                "tl-ctx-intro",
                shell.ctrl.i18n.tr("ctx_set_intro"),
                None,
                false,
                tokens,
                cx.listener(move |this, _, _, cx| {
                    this.ctrl.timeline_menu = None;
                    this.ctrl.intro_skip_sec = Some(target_sec);
                    let t_s = crate::controller::format_timecode(target_sec, false);
                    let msg = this.ctrl.i18n.tr_fmt("hud_intro_set_fmt", &[("tc", &t_s)]);
                    this.ctrl.show_hud(msg, None, false);
                    cx.notify();
                }),
            ))
            .child(ctx_item(
                "tl-ctx-outro",
                shell.ctrl.i18n.tr("ctx_set_outro"),
                None,
                false,
                tokens,
                cx.listener(move |this, _, _, cx| {
                    this.ctrl.timeline_menu = None;
                    this.ctrl.outro_skip_sec = Some(target_sec);
                    let t_s = crate::controller::format_timecode(target_sec, false);
                    let msg = this.ctrl.i18n.tr_fmt("hud_outro_set_fmt", &[("tc", &t_s)]);
                    this.ctrl.show_hud(msg, None, false);
                    cx.notify();
                }),
            ))
            .child(sep(tokens))
            .child(ctx_item(
                "tl-ctx-goto",
                shell.ctrl.i18n.tr("ctx_goto_time_dots"),
                Some(if cfg!(target_os = "macos") { "Cmd+G" } else { "Ctrl+G" }),
                false,
                tokens,
                cx.listener(|this, _, _, cx| {
                    this.ctrl.timeline_menu = None;
                    this.ctrl.toggle_popover(ActivePopover::GoToTime);
                    cx.notify();
                }),
            )),
    ))
}
