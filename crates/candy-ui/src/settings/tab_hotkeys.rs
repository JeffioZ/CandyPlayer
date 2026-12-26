//! Settings Tab 4 — Hotkeys (`热键`): Isomorphic `PotPlayer / IINA / VLC` presets, click-to-record, and conflict detection.

use crate::app_shell::PlayerShell;
use crate::components::button::secondary_button;
use crate::components::pill_group::pill_group;
use crate::settings::{settings_group, settings_row};
use candy_core::config::keymaps::KeymapPreset;
use gpui::{
    AnyElement, Context, InteractiveElement, IntoElement, MouseButton, ParentElement, SharedString,
    Styled, div, px, rgba,
};

pub fn render_tab_hotkeys(
    shell: &PlayerShell,
    cx: &mut Context<PlayerShell>,
) -> AnyElement {
    let ctrl = &shell.ctrl;
    let tokens = ctrl.tokens();
    let preset = ctrl.settings.keymap_preset;
    let resolved = ctrl.keymaps.resolve_all(preset);

    let preset_group = settings_group(
        "热键方案（三套方案功能集合与顺序 100% 同构）",
        vec![settings_row(
            "基础习惯方案",
            false,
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
                    "恢复默认",
                    tokens,
                    false,
                    false,
                    cx.listener(|this, _, _, cx| {
                        this.ctrl.keymaps.reset_all();
                        this.ctrl.recording_hotkey_action = None;
                        this.ctrl.hotkey_conflict_notice = None;
                        let _ = this.ctrl.keymaps.save_atomic(&this.ctrl.paths.keymaps_toml);
                        this.ctrl.show_hud("热键已恢复默认方案", None, false);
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
            "请按键… (Esc 取消)".to_string()
        } else if chord.is_empty() {
            "未绑定".to_string()
        } else {
            chord
        };

        let rec_btn = div()
            .id(btn_id)
            .h(px(26.0))
            .px(px(10.0))
            .rounded(px(7.0))
            .border_1()
            .border_color(if is_recording {
                tokens.accent_hdr
            } else {
                tokens.border_control
            })
            .bg(if is_recording {
                rgba(0xf0b44c29)
            } else {
                tokens.control_fill
            })
            .text_size(px(11.5))
            .text_color(if is_recording {
                tokens.accent_hdr
            } else {
                tokens.fg_primary
            })
            .flex()
            .items_center()
            .cursor_pointer()
            .hover(|s| s.bg(tokens.control_hover))
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(move |this, _, _, cx| {
                    this.ctrl.recording_hotkey_action = Some(action);
                    this.ctrl.hotkey_conflict_notice = None;
                    cx.notify();
                }),
            )
            .child(display_text)
            .into_any_element();

        action_rows.push(settings_row(spec.label_zh, false, rec_btn, tokens));
    }

    let mut col = div().w_full().flex().flex_col().child(preset_group);
    if let Some(conflict) = &ctrl.hotkey_conflict_notice {
        col = col.child(
            div()
                .mt(px(8.0))
                .p(px(8.0))
                .rounded(px(8.0))
                .border_1()
                .border_color(tokens.accent_hdr)
                .bg(rgba(0xf0b44c1f))
                .text_size(px(11.5))
                .text_color(tokens.accent_hdr)
                .child(conflict.clone()),
        );
    }
    col.child(settings_group("点击键位可录制自定义快捷键", action_rows, tokens))
        .into_any_element()
}
