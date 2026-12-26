//! Settings Tab 2 — Playback (`播放`): Resume `>=96%` reset, Sibling Queue, Headphone Unplug Pause, OSD, and Screenshots.

use crate::app_shell::PlayerShell;
use crate::components::pill_group::pill_group;
use crate::components::switch::toggle_switch;
use crate::settings::{settings_group, settings_row, settings_row_with_hint};
use candy_core::config::settings::{MouseClickAction, ScreenshotFormat};
use candy_core::state::{AfterPlayAction, OsdStyle};
use gpui::{AnyElement, Context, IntoElement, ParentElement, Styled, div};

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
                i18n.tr("set_after_play"),
                i18n.tr("set_after_play_hint"),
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
