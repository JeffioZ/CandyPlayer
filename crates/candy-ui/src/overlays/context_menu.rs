//! Grouped right-click context menu (`232px`) aligned 1:1 with `proto/app.js` `syncControlAvailability`
//! and `.ctx-scale-row` inline window scale chips (`0.5x / 1.0x / 1.5x / 2.0x`).

use crate::app_shell::PlayerShell;
use crate::components::motion::animate_card_drop;
use crate::components::tooltip::kbd_badge;
use crate::controller::ActivePopover;
use candy_core::state::MediaKind;
use gpui::{
    AnyElement, Context, InteractiveElement, IntoElement, MouseButton, ParentElement, SharedString,
    Styled, Window, div, px, rgba,
};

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
    let menu_w = 232.0f32;
    let menu_h = 374.0f32;
    let x = raw_x.clamp(8.0, (win_w - menu_w - 8.0).max(8.0));
    let y = raw_y.clamp(8.0, (win_h - menu_h - 8.0).max(8.0));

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
        let active =
            !ctrl.snapshot.mini_audio_mode && ctrl.window_scale_preset == Some(idx as u8);
        let id = SharedString::from(format!("ctx-scale-chip-{idx}"));
        scale_pills = scale_pills.child(
            div()
                .id(id)
                .h(px(21.0))
                .px(px(6.0))
                .rounded(px(5.0))
                .bg(if active {
                    tokens.accent_primary
                } else {
                    rgba(0x00000000)
                })
                .text_size(px(10.5))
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
                )
                .child(lbl),
        );
    }

    let scale_row = div()
        .w_full()
        .h(px(30.0))
        .px(px(10.0))
        .flex()
        .items_center()
        .justify_between()
        .child(
            div()
                .text_size(px(12.5))
                .text_color(tokens.fg_primary)
                .child("窗口尺寸"),
        )
        .child(scale_pills);

    Some(animate_card_drop(
        "ctx-menu-drop",
        y,
        div()
            .id("canvas-context-menu")
            .absolute()
            .left(px(x))
            .top(px(y))
            .w(px(menu_w))
            .p(px(6.0))
            .rounded(px(12.0))
            .border_1()
            .border_color(tokens.border_modal)
            .bg(tokens.l3_modal)
            .flex()
            .flex_col()
            .gap(px(2.0))
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .child(ctx_item(
                "ctx-play",
                "播放 / 暂停",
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
                "ctx-open",
                "打开文件…",
                Some("Ctrl+O"),
                false,
                tokens,
                cx.listener(|this, _, _, cx| {
                    this.open_files_async(cx);
                    cx.notify();
                }),
            ))
            .child(ctx_item(
                "ctx-open-dir",
                "打开文件夹…",
                None,
                false,
                tokens,
                cx.listener(|this, _, _, cx| {
                    this.open_folder_async(cx);
                    cx.notify();
                }),
            ))
            .child(ctx_item(
                "ctx-open-url",
                "打开网址 / 流媒体…",
                Some("Ctrl+U"),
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
                "画面调校",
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
                "视频截图",
                Some("Ctrl+E"),
                is_empty || is_audio,
                tokens,
                cx.listener(|this, _, _, cx| {
                    this.ctrl.context_menu_pos = None;
                    let dest = std::env::temp_dir().join("CandyPlayer_Capture.png");
                    let inc = this.ctrl.settings.playback.screenshot_include_subtitles;
                    let _ = this.ctrl.engine.take_screenshot(&dest, inc);
                    this.ctrl
                        .show_hud(format!("已保存截图 · {}", dest.display()), None, false);
                    cx.notify();
                }),
            ))
            .child(ctx_item(
                "ctx-shot-grid",
                "保存缩略图",
                Some("Alt+S"),
                is_empty || is_audio,
                tokens,
                cx.listener(|this, _, _, cx| {
                    this.ctrl.context_menu_pos = None;
                    this.ctrl.active_popover = Some(ActivePopover::ContactSheet);
                    cx.notify();
                }),
            ))
            .child(ctx_item(
                "ctx-audio-only",
                if ctrl.snapshot.audio_only_mode {
                    "恢复视频画面"
                } else {
                    "仅播音频（省电听声）"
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
                "切换迷你音乐条",
                Some("Ctrl+M"),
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
                "快速搜片",
                Some("Ctrl+K"),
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
                "播放列表",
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
                "媒体规格 / MediaInfo",
                Some("Tab"),
                is_empty,
                tokens,
                cx.listener(|this, _, _, cx| {
                    this.ctrl.context_menu_pos = None;
                    if this.ctrl.specs_card_open {
                        this.ctrl.close_specs_card();
                    } else {
                        this.ctrl.specs_card_open = true;
                    }
                    cx.notify();
                }),
            ))
            .child(ctx_item(
                "ctx-settings",
                "偏好设置",
                Some("Ctrl+,"),
                false,
                tokens,
                cx.listener(|this, _, _, cx| {
                    this.ctrl.context_menu_pos = None;
                    this.ctrl.toggle_popover(ActivePopover::Settings);
                    cx.notify();
                }),
            )),
    ))
}

fn sep(tokens: crate::theme::tokens::ThemeTokens) -> AnyElement {
    div()
        .h(px(1.0))
        .my(px(3.0))
        .mx(px(6.0))
        .bg(tokens.border_subtle)
        .into_any_element()
}

fn ctx_item(
    id: &'static str,
    label: &'static str,
    kbd: Option<&'static str>,
    disabled: bool,
    tokens: crate::theme::tokens::ThemeTokens,
    on_click: impl Fn(&gpui::MouseDownEvent, &mut Window, &mut gpui::App) + 'static,
) -> AnyElement {
    let mut row = div()
        .id(id)
        .w_full()
        .h(px(28.0))
        .px(px(10.0))
        .rounded(px(7.0))
        .flex()
        .items_center()
        .justify_between()
        .text_size(px(12.5))
        .text_color(tokens.fg_primary)
        .child(label);

    if let Some(k) = kbd {
        row = row.child(kbd_badge(k, tokens));
    }
    if disabled {
        row = row.opacity(0.35);
    } else {
        row = row
            .cursor_pointer()
            .hover(|s| s.bg(tokens.control_hover))
            .on_mouse_down(MouseButton::Left, on_click);
    }
    row.into_any_element()
}
