//! Settings Tab 4 — Hotkeys (`热键`): Isomorphic `PotPlayer / IINA / VLC` presets, click-to-record, and conflict detection.

use crate::app_shell::PlayerShell;
use crate::components::button::secondary_button;
use crate::components::pill_group::pill_group;
use crate::settings::{settings_group, settings_row, settings_row_with_hint};
use candy_core::config::keymaps::KeymapPreset;
use candy_core::config::settings::{MouseClickAction, MouseWheelAction};
use gpui::{
    AnyElement, Context, InteractiveElement, IntoElement, MouseButton, ParentElement, SharedString,
    StatefulInteractiveElement, Styled, div, px,
};

pub fn render_tab_hotkeys(
    shell: &PlayerShell,
    cx: &mut Context<PlayerShell>,
) -> AnyElement {
    let ctrl = &shell.ctrl;
    let i18n = &ctrl.i18n;
    let tokens = ctrl.tokens();
    let preset = ctrl.settings.keymap_preset;
    let p = &ctrl.settings.playback;
    let resolved = ctrl.keymaps.resolve_all(preset);

    let effective_left = if p.click_canvas_to_pause {
        MouseClickAction::TogglePlayPause
    } else {
        p.mouse_left_click
    };

    let mouse_group = settings_group(
        i18n.tr("set_grp_mouse"),
        vec![
            settings_row(
                i18n.tr("set_mouse_left"),
                false,
                pill_group(
                    "set-mouse-left",
                    &[
                        (MouseClickAction::DragWindow, "拖动窗口"),
                        (MouseClickAction::TogglePlayPause, "暂停/播放"),
                        (MouseClickAction::None, "无动作"),
                    ],
                    effective_left,
                    tokens,
                    cx.listener(|this, &act, _, cx| {
                        this.ctrl.settings.playback.mouse_left_click = act;
                        this.ctrl.settings.playback.click_canvas_to_pause =
                            act == MouseClickAction::TogglePlayPause;
                        let _ = this.ctrl.settings.save_atomic(&this.ctrl.paths.config_toml);
                        cx.notify();
                    }),
                ),
                tokens,
            ),
            settings_row(
                i18n.tr("set_mouse_dbl"),
                false,
                pill_group(
                    "set-mouse-dbl",
                    &[
                        (MouseClickAction::ToggleFullscreen, "全屏切换"),
                        (MouseClickAction::TogglePlayPause, "暂停/播放"),
                        (MouseClickAction::None, "无动作"),
                    ],
                    p.mouse_left_double_click,
                    tokens,
                    cx.listener(|this, &act, _, cx| {
                        this.ctrl.settings.playback.mouse_left_double_click = act;
                        let _ = this.ctrl.settings.save_atomic(&this.ctrl.paths.config_toml);
                        cx.notify();
                    }),
                ),
                tokens,
            ),
            settings_row(
                i18n.tr("set_mouse_mid"),
                false,
                pill_group(
                    "set-mouse-mid",
                    &[
                        (MouseClickAction::TogglePlayPause, "暂停/播放"),
                        (MouseClickAction::ToggleFullscreen, "全屏切换"),
                        (MouseClickAction::ToggleMute, "静音"),
                        (MouseClickAction::None, "无动作"),
                    ],
                    p.mouse_middle_click,
                    tokens,
                    cx.listener(|this, &act, _, cx| {
                        this.ctrl.settings.playback.mouse_middle_click = act;
                        let _ = this.ctrl.settings.save_atomic(&this.ctrl.paths.config_toml);
                        cx.notify();
                    }),
                ),
                tokens,
            ),
            settings_row(
                i18n.tr("set_mouse_wheel"),
                false,
                pill_group(
                    "set-mouse-wheel",
                    &[
                        (MouseWheelAction::Volume, "调节音量"),
                        (MouseWheelAction::Seek, "快进/快退"),
                        (MouseWheelAction::None, "无动作"),
                    ],
                    p.mouse_wheel,
                    tokens,
                    cx.listener(|this, &act, _, cx| {
                        this.ctrl.settings.playback.mouse_wheel = act;
                        let _ = this.ctrl.settings.save_atomic(&this.ctrl.paths.config_toml);
                        cx.notify();
                    }),
                ),
                tokens,
            ),
        ],
        tokens,
    );

    let preset_group = settings_group(
        i18n.tr("set_grp_keymap"),
        vec![settings_row_with_hint(
            i18n.tr("set_keymap_base"),
            "点击下方任意键位即可重新录制，按退格键清空单项绑定",
            div()
                .flex()
                .items_center()
                .gap(px(8.0))
                .child(pill_group(
                    "set-keymap-preset",
                    &[
                        (KeymapPreset::PotPlayer, "PotPlayer"),
                        (KeymapPreset::Iina, "IINA"),
                        (KeymapPreset::Vlc, "VLC"),
                    ],
                    preset,
                    tokens,
                    cx.listener(|this, &kp, _, cx| {
                        this.ctrl.settings.keymap_preset = kp;
                        this.ctrl.recording_hotkey_action = None;
                        let _ = this.ctrl.settings.save_atomic(&this.ctrl.paths.config_toml);
                        cx.notify();
                    }),
                ))
                .child(secondary_button(
                    "set-keymap-reset",
                    i18n.tr("set_keymap_reset"),
                    tokens,
                    false,
                    false,
                    cx.listener(|this, _, _, cx| {
                        this.ctrl.keymaps.reset_all();
                        this.ctrl.recording_hotkey_action = None;
                        this.ctrl.hotkey_conflict_notice = None;
                        let _ = this.ctrl.keymaps.save_atomic(&this.ctrl.paths.keymaps_toml);
                        this.ctrl.show_hud("快捷键已恢复默认", None, false);
                        cx.notify();
                    }),
                ))
                .into_any_element(),
            tokens,
        )],
        tokens,
    );

    let mut action_rows = Vec::with_capacity(resolved.len());
    for (idx, (spec, chord)) in resolved.into_iter().enumerate() {
        let is_recording = ctrl.recording_hotkey_action == Some(spec.action);
        let action = spec.action;
        let btn_id = SharedString::from(format!("hotkey-rec-{idx}"));
        let display_text = if is_recording {
            "请按键… (退格清空 / Esc 取消)".to_string()
        } else if chord.is_empty() {
            "未绑定".to_string()
        } else {
            chord
        };

        let rec_btn_base = div()
            .id(btn_id.clone())
            .h(px(30.0))
            .px(px(11.0))
            .rounded(px(8.0))
            .border_1()
            .border_color(if is_recording {
                tokens.accent_hdr
            } else {
                tokens.border_control
            })
            .bg(if is_recording {
                tokens.accent_hdr_bg
            } else {
                tokens.control_fill
            })
            .text_size(px(12.0))
            .text_color(if is_recording {
                tokens.accent_hdr
            } else {
                tokens.fg_primary
            })
            .flex()
            .items_center()
            .cursor_pointer()
            .hover(|s| {
                s.bg(tokens.control_hover)
                    .border_color(tokens.border_control_hover)
            })
            .active(|s| {
                s.bg(tokens.control_pressed)
                    .border_color(tokens.border_control_pressed)
                    .shadow(crate::components::motion::pressed_inset_shadow())
                    .pt(px(1.0))
            })
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(move |this, _, _, cx| {
                    cx.stop_propagation();
                    this.ctrl.recording_hotkey_action = Some(action);
                    this.ctrl.hotkey_conflict_notice = None;
                    cx.notify();
                }),
            )
            .child(display_text);

        let rec_btn = if is_recording && !crate::components::motion::is_reduced_motion() {
            use gpui::AnimationExt as _;
            rec_btn_base
                .with_animation(
                    SharedString::from(format!("hotkey-rec-pulse-{idx}")),
                    gpui::Animation::new(std::time::Duration::from_millis(1200)).repeat(),
                    |el, delta| {
                        let wave = 0.5 - 0.5 * (delta * std::f32::consts::TAU).cos();
                        el.opacity(0.68 + 0.32 * wave)
                    },
                )
                .into_any_element()
        } else {
            rec_btn_base.into_any_element()
        };

        action_rows.push(settings_row(spec.label_zh, false, rec_btn, tokens));
    }

    let mut col = div().w_full().flex().flex_col().child(mouse_group).child(preset_group);
    if let Some(conflict) = &ctrl.hotkey_conflict_notice {
        use gpui::AnimationExt as _;
        col = col.child(
            div()
                .mt(px(8.0))
                .p(px(8.0))
                .rounded(px(8.0))
                .border_1()
                .border_color(tokens.accent_hdr)
                .bg(tokens.accent_hdr_bg)
                .text_size(px(12.0))
                .text_color(tokens.accent_hdr)
                .child(conflict.clone())
                .with_animation(
                    "hotkey-conflict-fade",
                    gpui::Animation::new(crate::components::motion::motion_duration(150))
                        .with_easing(gpui::ease_out_quint()),
                    |el, t| el.opacity(t),
                ),
        );
    }
    col.child(settings_group(i18n.tr("set_grp_keymap_list"), action_rows, tokens))
        .into_any_element()
}
