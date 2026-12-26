//! Settings Tab 2 — Playback (`播放`): Resume `>=96%` reset, Sibling Queue, Headphone Unplug Pause, OSD, and Screenshots.

use crate::app_shell::PlayerShell;
use crate::components::pill_group::pill_group;
use crate::components::switch::toggle_switch;
use crate::settings::{settings_group, settings_row};
use candy_core::config::settings::ScreenshotFormat;
use candy_core::state::{AfterPlayAction, OsdStyle};
use gpui::{AnyElement, Context, IntoElement, ParentElement, Styled, div};

pub fn render_tab_playback(
    shell: &PlayerShell,
    cx: &mut Context<PlayerShell>,
) -> AnyElement {
    let p = &shell.ctrl.settings.playback;
    let tokens = shell.ctrl.tokens();

    let habits_group = settings_group(
        "播控习惯",
        vec![
            settings_row(
                "记住播放进度（≥96% 自动归零断点）",
                false,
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
            settings_row(
                "同目录剧集自动连播（仅匹配同前缀连续剧集）",
                false,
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
            settings_row(
                "耳机断开自动暂停（拔出/蓝牙断连防外放）",
                false,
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
            settings_row(
                "单击画面暂停 / 播放（默认关以优先拖窗聚焦）",
                false,
                toggle_switch(
                    "set-click-pause",
                    p.click_canvas_to_pause,
                    false,
                    tokens,
                    cx.listener(|this, _, _, cx| {
                        this.ctrl.settings.playback.click_canvas_to_pause =
                            !this.ctrl.settings.playback.click_canvas_to_pause;
                        let _ = this.ctrl.settings.save_atomic(&this.ctrl.paths.config_toml);
                        cx.notify();
                    }),
                ),
                tokens,
            ),
            settings_row(
                "倍速跨集保持（纯音频始终锁定 1.0x）",
                false,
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
            settings_row(
                "左上角画面状态 OSD（零高斯模糊）",
                false,
                pill_group(
                    "set-osd-style",
                    &[
                        (OsdStyle::CompactGraphic, "简洁图文"),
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
            settings_row(
                "暂停时方向键 ←/→ 逐帧（默认关仍进退 5 秒）",
                false,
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
            settings_row(
                "本次播完后动作（退出自动复位）",
                false,
                pill_group(
                    "set-after-play",
                    &[
                        (AfterPlayAction::None, "无动作"),
                        (AfterPlayAction::QuitPlayer, "退出"),
                        (AfterPlayAction::SystemSleep, "睡眠"),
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

    let shot_group = settings_group(
        "视频截图",
        vec![
            settings_row(
                "截图默认包含字幕",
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
                "输出格式",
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
        ],
        tokens,
    );

    div()
        .w_full()
        .flex()
        .flex_col()
        .child(habits_group)
        .child(shot_group)
        .into_any_element()
}
