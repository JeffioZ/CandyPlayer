//! Settings Tab 2 — Playback (`播放`): Resume `>=96%` reset, Sibling Queue, Headphone Unplug Pause, OSD, and Screenshots.

use crate::app_shell::PlayerShell;
use crate::components::button::secondary_button;
use crate::components::pill_group::pill_group;
use crate::components::switch::toggle_switch;
use crate::settings::{settings_group, settings_row, settings_row_with_hint};
use candy_core::config::settings::{FolderDropBehavior, MouseClickAction, ScreenshotFormat};
use candy_core::state::{AfterPlayAction, OsdStyle};
use gpui::{AnyElement, Context, IntoElement, ParentElement, Styled, div, px};

pub fn render_tab_playback(
    shell: &PlayerShell,
    cx: &mut Context<PlayerShell>,
) -> AnyElement {
    let p = &shell.ctrl.settings.playback;
    let i18n = &shell.ctrl.i18n;
    let tokens = shell.ctrl.tokens();

    let habits_group = settings_group(
        i18n.tr("set_grp_habits"),
        vec![
            settings_row_with_hint(
                i18n.tr("set_resume"),
                i18n.tr("set_resume_hint"),
                toggle_switch(
                    "set-resume",
                    p.resume_playback,
                    false,
                    tokens,
                    cx.listener(|this, _, _, cx| {
                        this.ctrl.settings.playback.resume_playback =
                            !this.ctrl.settings.playback.resume_playback;
                        let _ = this.ctrl.settings.save_atomic(&this.ctrl.paths.config_toml);
                        cx.notify();
                    }),
                ),
                tokens,
            ),
            settings_row_with_hint(
                i18n.tr("set_siblings"),
                i18n.tr("set_siblings_hint"),
                toggle_switch(
                    "set-siblings",
                    p.auto_queue_siblings,
                    false,
                    tokens,
                    cx.listener(|this, _, _, cx| {
                        this.ctrl.settings.playback.auto_queue_siblings =
                            !this.ctrl.settings.playback.auto_queue_siblings;
                        let _ = this.ctrl.settings.save_atomic(&this.ctrl.paths.config_toml);
                        cx.notify();
                    }),
                ),
                tokens,
            ),
            settings_row_with_hint(
                "导入文件夹子目录",
                "拖拽或打开含子目录的文件夹时的默认处理方式",
                pill_group(
                    "set-folder-drop",
                    &[
                        (FolderDropBehavior::Ask, "每次询问"),
                        (FolderDropBehavior::IncludeSubfolders, "自动包含"),
                        (FolderDropBehavior::CurrentOnly, "仅当前目录"),
                    ],
                    p.folder_drop_behavior,
                    tokens,
                    cx.listener(|this, &b, _, cx| {
                        this.ctrl.settings.playback.folder_drop_behavior = b;
                        let _ = this.ctrl.settings.save_atomic(&this.ctrl.paths.config_toml);
                        cx.notify();
                    }),
                ),
                tokens,
            ),
            settings_row_with_hint(
                i18n.tr("set_keep_speed"),
                i18n.tr("set_keep_speed_hint"),
                toggle_switch(
                    "set-keep-speed",
                    p.keep_speed_across_episodes,
                    false,
                    tokens,
                    cx.listener(|this, _, _, cx| {
                        this.ctrl.settings.playback.keep_speed_across_episodes =
                            !this.ctrl.settings.playback.keep_speed_across_episodes;
                        let _ = this.ctrl.settings.save_atomic(&this.ctrl.paths.config_toml);
                        cx.notify();
                    }),
                ),
                tokens,
            ),
            settings_row_with_hint(
                i18n.tr("set_after_play"),
                "列表或当前片播完后自动触发，执行前留 15 秒取消倒计时",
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
            settings_row(
                "快进步长",
                false,
                pill_group(
                    "set-seek-fwd",
                    &[(3u16, "3s"), (5, "5s"), (10, "10s"), (15, "15s"), (30, "30s")],
                    p.seek_forward_secs,
                    tokens,
                    cx.listener(|this, &sec, _, cx| {
                        this.ctrl.settings.playback.seek_forward_secs = sec;
                        let _ = this.ctrl.settings.save_atomic(&this.ctrl.paths.config_toml);
                        cx.notify();
                    }),
                ),
                tokens,
            ),
            settings_row(
                "快退步长",
                false,
                pill_group(
                    "set-seek-bwd",
                    &[(3u16, "3s"), (5, "5s"), (10, "10s"), (15, "15s"), (30, "30s")],
                    p.seek_backward_secs,
                    tokens,
                    cx.listener(|this, &sec, _, cx| {
                        this.ctrl.settings.playback.seek_backward_secs = sec;
                        let _ = this.ctrl.settings.save_atomic(&this.ctrl.paths.config_toml);
                        cx.notify();
                    }),
                ),
                tokens,
            ),
            settings_row_with_hint(
                i18n.tr("set_pause_frame"),
                i18n.tr("set_pause_frame_hint"),
                toggle_switch(
                    "set-pause-frame",
                    p.pause_arrow_frame_step,
                    false,
                    tokens,
                    cx.listener(|this, _, _, cx| {
                        this.ctrl.settings.playback.pause_arrow_frame_step =
                            !this.ctrl.settings.playback.pause_arrow_frame_step;
                        let _ = this.ctrl.settings.save_atomic(&this.ctrl.paths.config_toml);
                        cx.notify();
                    }),
                ),
                tokens,
            ),
            settings_row_with_hint(
                "进度条悬停画面预览",
                "鼠标停在进度条上时异步预览对应时间点的视频帧",
                toggle_switch(
                    "set-scrub-thumbs",
                    p.scrub_thumbnails,
                    false,
                    tokens,
                    cx.listener(|this, _, _, cx| {
                        this.ctrl.settings.playback.scrub_thumbnails =
                            !this.ctrl.settings.playback.scrub_thumbnails;
                        if !this.ctrl.settings.playback.scrub_thumbnails {
                            this.ctrl.scrub_thumb = None;
                        }
                        let _ = this.ctrl.settings.save_atomic(&this.ctrl.paths.config_toml);
                        cx.notify();
                    }),
                ),
                tokens,
            ),
            settings_row(
                i18n.tr("set_osd_style"),
                false,
                pill_group(
                    "set-osd-style",
                    &[
                        (OsdStyle::CompactGraphic, "图文"),
                        (OsdStyle::MinimalText, "纯文字"),
                        (OsdStyle::Off, "关闭"),
                    ],
                    p.osd_style,
                    tokens,
                    cx.listener(|this, &st, _, cx| {
                        this.ctrl.settings.playback.osd_style = st;
                        let _ = this.ctrl.settings.save_atomic(&this.ctrl.paths.config_toml);
                        cx.notify();
                    }),
                ),
                tokens,
            ),
            settings_row_with_hint(
                i18n.tr("set_click_pause"),
                i18n.tr("set_click_pause_hint"),
                toggle_switch(
                    "set-click-pause",
                    p.click_canvas_to_pause || p.mouse_left_click == MouseClickAction::TogglePlayPause,
                    false,
                    tokens,
                    cx.listener(|this, _, _, cx| {
                        let next = !(this.ctrl.settings.playback.click_canvas_to_pause
                            || this.ctrl.settings.playback.mouse_left_click
                                == MouseClickAction::TogglePlayPause);
                        this.ctrl.settings.playback.click_canvas_to_pause = next;
                        this.ctrl.settings.playback.mouse_left_click = if next {
                            MouseClickAction::TogglePlayPause
                        } else {
                            MouseClickAction::DragWindow
                        };
                        let _ = this.ctrl.settings.save_atomic(&this.ctrl.paths.config_toml);
                        cx.notify();
                    }),
                ),
                tokens,
            ),
            settings_row_with_hint(
                i18n.tr("set_unplug_pause"),
                i18n.tr("set_unplug_pause_hint"),
                toggle_switch(
                    "set-unplug-pause",
                    p.pause_on_headphone_unplug,
                    false,
                    tokens,
                    cx.listener(|this, _, _, cx| {
                        this.ctrl.settings.playback.pause_on_headphone_unplug =
                            !this.ctrl.settings.playback.pause_on_headphone_unplug;
                        let _ = this.ctrl.settings.save_atomic(&this.ctrl.paths.config_toml);
                        cx.notify();
                    }),
                ),
                tokens,
            ),
            settings_row_with_hint(
                "最小化或锁屏时自动暂停",
                "窗口最小化或系统锁屏时自动暂停播放",
                toggle_switch(
                    "set-min-lock-pause",
                    p.pause_on_minimize_or_lock,
                    false,
                    tokens,
                    cx.listener(|this, _, _, cx| {
                        this.ctrl.settings.playback.pause_on_minimize_or_lock =
                            !this.ctrl.settings.playback.pause_on_minimize_or_lock;
                        let _ = this.ctrl.settings.save_atomic(&this.ctrl.paths.config_toml);
                        cx.notify();
                    }),
                ),
                tokens,
            ),
        ],
        tokens,
    );

    let shot_group = settings_group(
        i18n.tr("set_grp_shot"),
        vec![
            settings_row(
                i18n.tr("set_shot_sub"),
                false,
                toggle_switch(
                    "set-shot-sub",
                    p.screenshot_include_subtitles,
                    false,
                    tokens,
                    cx.listener(|this, _, _, cx| {
                        this.ctrl.settings.playback.screenshot_include_subtitles =
                            !this.ctrl.settings.playback.screenshot_include_subtitles;
                        let _ = this.ctrl.settings.save_atomic(&this.ctrl.paths.config_toml);
                        cx.notify();
                    }),
                ),
                tokens,
            ),
            settings_row(
                i18n.tr("set_shot_fmt"),
                false,
                pill_group(
                    "set-shot-fmt",
                    &[
                        (ScreenshotFormat::PngLossless, "PNG 无损"),
                        (ScreenshotFormat::Jpeg, "JPEG"),
                    ],
                    p.screenshot_format,
                    tokens,
                    cx.listener(|this, &fmt, _, cx| {
                        this.ctrl.settings.playback.screenshot_format = fmt;
                        let _ = this.ctrl.settings.save_atomic(&this.ctrl.paths.config_toml);
                        cx.notify();
                    }),
                ),
                tokens,
            ),
            settings_row_with_hint(
                "截图与 GIF 保存目录",
                crate::controller::middle_elide_path(
                    &shell.ctrl.resolved_screenshot_dir().to_string_lossy(),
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
                                this.ctrl.settings.playback.screenshot_dir = None;
                                let _ = this
                                    .ctrl
                                    .settings
                                    .save_atomic(&this.ctrl.paths.config_toml);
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
