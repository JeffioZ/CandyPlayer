//! Settings Tab 2 — Playback (`播放`): Resume `>=96%` reset, Sibling Queue, Headphone Unplug Pause, OSD, and Screenshots.

use crate::app_shell::PlayerShell;
use crate::components::button::secondary_button;
use crate::components::pill_group::pill_group;
use crate::settings::{
    settings_group, settings_pill_row, settings_row_with_hint, settings_toggle_row,
};
use candy_core::config::settings::{FolderDropBehavior, MouseClickAction, ScreenshotFormat};
use candy_core::state::{AfterPlayAction, OsdStyle};
use gpui::{AnyElement, Context, IntoElement, ParentElement, Styled, div, px};

const SEEK_STEPS: &[(u16, &str)] = &[(3, "3s"), (5, "5s"), (10, "10s"), (15, "15s"), (30, "30s")];

pub fn render_tab_playback(shell: &PlayerShell, cx: &mut Context<PlayerShell>) -> AnyElement {
    let p = &shell.ctrl.settings.playback;
    let i18n = &shell.ctrl.i18n;
    let tokens = shell.ctrl.tokens();

    let habits_group = settings_group(
        i18n.tr("set_grp_habits"),
        vec![
            settings_toggle_row(
                "set-resume",
                i18n.tr("set_resume"),
                Some(i18n.tr("set_resume_hint")),
                p.resume_playback,
                false,
                tokens,
                cx,
                |this| this.ctrl.settings.playback.resume_playback ^= true,
            ),
            settings_toggle_row(
                "set-siblings",
                i18n.tr("set_siblings"),
                Some(i18n.tr("set_siblings_hint")),
                p.auto_queue_siblings,
                false,
                tokens,
                cx,
                |this| this.ctrl.settings.playback.auto_queue_siblings ^= true,
            ),
            settings_pill_row(
                "set-folder-drop",
                "导入文件夹子目录",
                Some("拖拽或打开含子目录的文件夹时的默认处理方式"),
                &[
                    (FolderDropBehavior::Ask, "每次询问"),
                    (FolderDropBehavior::IncludeSubfolders, "自动包含"),
                    (FolderDropBehavior::CurrentOnly, "仅当前目录"),
                ],
                p.folder_drop_behavior,
                tokens,
                cx,
                |this, b| this.ctrl.settings.playback.folder_drop_behavior = b,
            ),
            settings_toggle_row(
                "set-keep-speed",
                i18n.tr("set_keep_speed"),
                Some(i18n.tr("set_keep_speed_hint")),
                p.keep_speed_across_episodes,
                false,
                tokens,
                cx,
                |this| this.ctrl.settings.playback.keep_speed_across_episodes ^= true,
            ),
            settings_row_with_hint(
                i18n.tr("set_after_play"),
                i18n.tr("set_after_play_hint"),
                pill_group(
                    "set-after-play",
                    &[
                        (AfterPlayAction::None, "无动作"),
                        (AfterPlayAction::QuitPlayer, "退出"),
                        (AfterPlayAction::SystemSleep, "睡眠"),
                        (AfterPlayAction::LockScreen, "锁屏"),
                        (AfterPlayAction::Shutdown, "关机"),
                    ],
                    shell.ctrl.after_play_action,
                    tokens,
                    cx.listener(|this, &act, _, cx| {
                        this.ctrl.after_play_action = act;
                        cx.notify();
                    }),
                ),
                tokens,
            ),
        ],
        tokens,
    );

    let control_group = settings_group(
        i18n.tr("set_grp_control"),
        vec![
            settings_pill_row(
                "set-seek-fwd",
                "快进步长",
                None,
                SEEK_STEPS,
                p.seek_forward_secs,
                tokens,
                cx,
                |this, sec| this.ctrl.settings.playback.seek_forward_secs = sec,
            ),
            settings_pill_row(
                "set-seek-bwd",
                "快退步长",
                None,
                SEEK_STEPS,
                p.seek_backward_secs,
                tokens,
                cx,
                |this, sec| this.ctrl.settings.playback.seek_backward_secs = sec,
            ),
            settings_toggle_row(
                "set-pause-frame",
                i18n.tr("set_pause_frame"),
                Some(i18n.tr("set_pause_frame_hint")),
                p.pause_arrow_frame_step,
                false,
                tokens,
                cx,
                |this| this.ctrl.settings.playback.pause_arrow_frame_step ^= true,
            ),
            settings_toggle_row(
                "set-scrub-thumbs",
                "进度条悬停画面预览",
                Some("鼠标停在进度条上时异步预览对应时间点的视频帧"),
                p.scrub_thumbnails,
                false,
                tokens,
                cx,
                |this| {
                    this.ctrl.settings.playback.scrub_thumbnails ^= true;
                    if !this.ctrl.settings.playback.scrub_thumbnails {
                        this.ctrl.scrub_thumb = None;
                    }
                },
            ),
            settings_pill_row(
                "set-osd-style",
                i18n.tr("set_osd_style"),
                None,
                &[
                    (OsdStyle::CompactGraphic, "图文"),
                    (OsdStyle::MinimalText, "纯文字"),
                    (OsdStyle::Off, "关闭"),
                ],
                p.osd_style,
                tokens,
                cx,
                |this, st| this.ctrl.settings.playback.osd_style = st,
            ),
            settings_toggle_row(
                "set-click-pause",
                i18n.tr("set_click_pause"),
                Some(i18n.tr("set_click_pause_hint")),
                p.click_canvas_to_pause || p.mouse_left_click == MouseClickAction::TogglePlayPause,
                false,
                tokens,
                cx,
                |this| {
                    let next = !(this.ctrl.settings.playback.click_canvas_to_pause
                        || this.ctrl.settings.playback.mouse_left_click
                            == MouseClickAction::TogglePlayPause);
                    this.ctrl.settings.playback.click_canvas_to_pause = next;
                    this.ctrl.settings.playback.mouse_left_click = if next {
                        MouseClickAction::TogglePlayPause
                    } else {
                        MouseClickAction::DragWindow
                    };
                },
            ),
            settings_toggle_row(
                "set-unplug-pause",
                i18n.tr("set_unplug_pause"),
                Some(i18n.tr("set_unplug_pause_hint")),
                p.pause_on_headphone_unplug,
                false,
                tokens,
                cx,
                |this| this.ctrl.settings.playback.pause_on_headphone_unplug ^= true,
            ),
            settings_toggle_row(
                "set-min-lock-pause",
                "最小化或锁屏时自动暂停",
                Some("窗口最小化或系统锁屏时自动暂停播放"),
                p.pause_on_minimize_or_lock,
                false,
                tokens,
                cx,
                |this| this.ctrl.settings.playback.pause_on_minimize_or_lock ^= true,
            ),
        ],
        tokens,
    );

    let shot_group = settings_group(
        i18n.tr("set_grp_shot"),
        vec![
            settings_toggle_row(
                "set-shot-sub",
                i18n.tr("set_shot_sub"),
                None,
                p.screenshot_include_subtitles,
                false,
                tokens,
                cx,
                |this| this.ctrl.settings.playback.screenshot_include_subtitles ^= true,
            ),
            settings_pill_row(
                "set-shot-fmt",
                i18n.tr("set_shot_fmt"),
                None,
                &[
                    (ScreenshotFormat::PngLossless, "PNG 无损"),
                    (ScreenshotFormat::Jpeg, "JPEG"),
                ],
                p.screenshot_format,
                tokens,
                cx,
                |this, fmt| this.ctrl.settings.playback.screenshot_format = fmt,
            ),
            settings_row_with_hint(
                "截图与 GIF 保存目录",
                crate::controller::middle_elide_path(
                    &shell.ctrl.screenshot_dir_path().to_string_lossy(),
                    42,
                ),
                div()
                    .flex()
                    .items_center()
                    .gap(px(6.0))
                    .child(secondary_button(
                        "set-shot-dir-pick",
                        "更改目录",
                        tokens,
                        false,
                        false,
                        cx.listener(|this, _, _, cx| {
                            this.pick_screenshot_dir_async(cx);
                        }),
                    ))
                    .child(secondary_button(
                        "set-shot-dir-open",
                        "打开",
                        tokens,
                        false,
                        false,
                        cx.listener(|this, _, _, _| {
                            let dir = this.ctrl.resolved_screenshot_dir();
                            let _ = this.ctrl.platform.open_directory(&dir);
                        }),
                    ))
                    .children(p.screenshot_dir.is_some().then(|| {
                        secondary_button(
                            "set-shot-dir-reset",
                            "默认",
                            tokens,
                            false,
                            false,
                            cx.listener(|this, _, _, cx| {
                                this.ctrl.mutate_settings(|s| s.playback.screenshot_dir = None);
                                this.ctrl.show_hud("已恢复默认截图目录", None, false);
                                cx.notify();
                            }),
                        )
                    }))
                    .into_any_element(),
                tokens,
            ),
        ],
        tokens,
    );

    div()
        .w_full()
        .flex()
        .flex_col()
        .child(habits_group)
        .child(control_group)
        .child(shot_group)
        .into_any_element()
}
