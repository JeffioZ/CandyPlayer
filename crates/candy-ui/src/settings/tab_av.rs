//! Settings Tab 3 — Audio & Video (`影音`): HDR 120nit dimming, Win11 HDR Calibration, HDMI Passthrough,
//! Bit-Perfect Exclusive (auto-bypasses ReplayGain!), and 3-tier Subtitle Fonts.

use crate::app_shell::PlayerShell;
use crate::components::button::secondary_button;
use crate::components::pill_group::pill_group;
use crate::components::switch::toggle_switch;
use crate::settings::{
    settings_group, settings_row, settings_row_with_hint, settings_row_with_hint_dim,
};
use gpui::{AnyElement, Context, IntoElement, ParentElement, Styled, div};

pub fn render_tab_av(shell: &PlayerShell, cx: &mut Context<PlayerShell>) -> AnyElement {
    let av = &shell.ctrl.settings.av;
    let i18n = &shell.ctrl.i18n;
    let tokens = shell.ctrl.tokens();
    let exclusive = av.exclusive_bit_perfect;

    let mut hdr_rows = vec![settings_row(
        i18n.tr("set_hdr_dim"),
        false,
        pill_group(
            "set-hdr-dim-seg",
            &[(true, "柔和压暗"), (false, "标准亮度")],
            av.hdr_ui_dim_120nit,
            tokens,
            cx.listener(|this, &dim, _, cx| {
                this.ctrl.settings.av.hdr_ui_dim_120nit = dim;
                this.ctrl.apply_engine_smart_policy();
                let _ = this.ctrl.settings.save_atomic(&this.ctrl.paths.config_toml);
                cx.notify();
            }),
        ),
        tokens,
    )];

    #[cfg(target_os = "windows")]
    hdr_rows.push(settings_row_with_hint(
        i18n.tr("set_sdr_gamma_fix"),
        i18n.tr("set_sdr_gamma_fix_hint"),
        toggle_switch(
            "set-sdr-gamma-fix",
            av.sdr_gamma_fix_on_hdr,
            false,
            tokens,
            cx.listener(|this, _, _, cx| {
                this.ctrl.settings.av.sdr_gamma_fix_on_hdr =
                    !this.ctrl.settings.av.sdr_gamma_fix_on_hdr;
                this.ctrl.refresh_display_hdr_state();
                this.ctrl.apply_engine_smart_policy();
                let _ = this.ctrl.settings.save_atomic(&this.ctrl.paths.config_toml);
                cx.notify();
            }),
        ),
        tokens,
    ));

    #[cfg(any(target_os = "windows", target_os = "macos"))]
    {
        let (calib_label_key, calib_btn_key) = if cfg!(target_os = "macos") {
            ("set_mac_hdr_calib", "set_open_mac_hdr_calib")
        } else {
            ("set_win_hdr_calib", "set_open_hdr_calib")
        };
        hdr_rows.push(settings_row(
            i18n.tr(calib_label_key),
            false,
            secondary_button(
                "set-win-hdr-calib",
                i18n.tr(calib_btn_key),
                tokens,
                false,
                false,
                cx.listener(|this, _, _, _| {
                    let _ = this.ctrl.platform.open_os_hdr_calibration_tool();
                }),
            ),
            tokens,
        ));
    }

    let dev_idx: u8 = match av.audio_device.as_str() {
        "avr-earc" => 1,
        "usb-dac" => 2,
        "headphone" => 3,
        _ => 0,
    };
    let font_idx: u8 = match av.subtitle_font_preset.as_str() {
        "hei" => 1,
        "kai" => 2,
        "song" => 3,
        "mono" => 4,
        _ => 0,
    };

    let audio_group = settings_group(
        i18n.tr("set_grp_audio"),
        vec![
            settings_row(
                i18n.tr("set_audio_dev"),
                false,
                pill_group(
                    "set-audio-dev-seg",
                    &[
                        (0u8, "系统默认"),
                        (1, "HDMI 功放"),
                        (2, "USB DAC"),
                        (3, "耳机"),
                    ],
                    dev_idx,
                    tokens,
                    cx.listener(|this, &idx, _, cx| {
                        this.ctrl.settings.av.audio_device = match idx {
                            1 => "avr-earc",
                            2 => "usb-dac",
                            3 => "headphone",
                            _ => "auto",
                        }
                        .into();
                        this.ctrl.apply_engine_smart_policy();
                        let _ = this.ctrl.settings.save_atomic(&this.ctrl.paths.config_toml);
                        cx.notify();
                    }),
                ),
                tokens,
            ),
            settings_row_with_hint(
                i18n.tr("set_hdmi_pass"),
                i18n.tr("set_hdmi_pass_hint"),
                toggle_switch(
                    "set-hdmi-pass",
                    av.hdmi_passthrough,
                    false,
                    tokens,
                    cx.listener(|this, _, _, cx| {
                        this.ctrl.settings.av.hdmi_passthrough =
                            !this.ctrl.settings.av.hdmi_passthrough;
                        this.ctrl.apply_engine_smart_policy();
                        let _ = this.ctrl.settings.save_atomic(&this.ctrl.paths.config_toml);
                        cx.notify();
                    }),
                ),
                tokens,
            ),
            settings_row_with_hint(
                i18n.tr("set_bit_perfect"),
                i18n.tr("set_bit_perfect_hint"),
                toggle_switch(
                    "set-bit-perfect",
                    exclusive,
                    false,
                    tokens,
                    cx.listener(|this, _, _, cx| {
                        this.ctrl.settings.av.exclusive_bit_perfect =
                            !this.ctrl.settings.av.exclusive_bit_perfect;
                        this.ctrl.apply_engine_smart_policy();
                        let _ = this.ctrl.settings.save_atomic(&this.ctrl.paths.config_toml);
                        cx.notify();
                    }),
                ),
                tokens,
            ),
            // Anti-double-dimming: when Bit-Perfect Exclusive is ON, ReplayGain is auto-bypassed & dimmed cleanly
            settings_row_with_hint_dim(
                i18n.tr("set_replaygain"),
                i18n.tr("set_replaygain_hint"),
                exclusive,
                toggle_switch(
                    "set-replaygain",
                    av.replay_gain && !exclusive,
                    exclusive,
                    tokens,
                    cx.listener(|this, _, _, cx| {
                        this.ctrl.settings.av.replay_gain = !this.ctrl.settings.av.replay_gain;
                        this.ctrl.apply_engine_smart_policy();
                        let _ = this.ctrl.settings.save_atomic(&this.ctrl.paths.config_toml);
                        cx.notify();
                    }),
                ),
                tokens,
            ),
        ],
        tokens,
    );

    let sub_smart_group = settings_group(
        i18n.tr("set_grp_sub"),
        vec![
            settings_row(
                i18n.tr("set_sub_font"),
                false,
                pill_group(
                    "set-sub-font-seg",
                    &[(0u8, "系统"), (1, "黑体"), (2, "楷体"), (3, "宋体"), (4, "等宽")],
                    font_idx,
                    tokens,
                    cx.listener(|this, &idx, _, cx| {
                        this.ctrl.settings.av.subtitle_font_preset = match idx {
                            1 => "hei",
                            2 => "kai",
                            3 => "song",
                            4 => "mono",
                            _ => "default",
                        }
                        .into();
                        this.ctrl.apply_engine_smart_policy();
                        let _ = this.ctrl.settings.save_atomic(&this.ctrl.paths.config_toml);
                        cx.notify();
                    }),
                ),
                tokens,
            ),
            settings_row_with_hint(
                i18n.tr("set_sandbox_fonts"),
                i18n.tr("set_sandbox_fonts_hint"),
                toggle_switch(
                    "set-sandbox-fonts",
                    av.auto_load_sibling_fonts,
                    false,
                    tokens,
                    cx.listener(|this, _, _, cx| {
                        this.ctrl.settings.av.auto_load_sibling_fonts =
                            !this.ctrl.settings.av.auto_load_sibling_fonts;
                        let _ = this.ctrl.settings.save_atomic(&this.ctrl.paths.config_toml);
                        cx.notify();
                    }),
                ),
                tokens,
            ),
            settings_row(
                i18n.tr("set_ass_policy"),
                false,
                pill_group(
                    "set-ass-policy",
                    &[(false, "保留特效"), (true, "统一字体")],
                    av.ass_override_default,
                    tokens,
                    cx.listener(|this, &ov, _, cx| {
                        this.ctrl.settings.av.ass_override_default = ov;
                        let _ = this.ctrl.settings.save_atomic(&this.ctrl.paths.config_toml);
                        cx.notify();
                    }),
                ),
                tokens,
            ),
            settings_row_with_hint(
                i18n.tr("set_smart_auto"),
                i18n.tr("set_smart_auto_hint"),
                toggle_switch(
                    "set-smart-auto",
                    av.smart_auto_adapt,
                    false,
                    tokens,
                    cx.listener(|this, _, _, cx| {
                        this.ctrl.settings.av.smart_auto_adapt =
                            !this.ctrl.settings.av.smart_auto_adapt;
                        let _ = this.ctrl.settings.save_atomic(&this.ctrl.paths.config_toml);
                        cx.notify();
                    }),
                ),
                tokens,
            ),
            settings_row_with_hint(
                i18n.tr("set_gyro"),
                i18n.tr("set_gyro_hint"),
                toggle_switch(
                    "set-gyro",
                    av.gyro_stabilization,
                    false,
                    tokens,
                    cx.listener(|this, _, _, cx| {
                        this.ctrl.settings.av.gyro_stabilization =
                            !this.ctrl.settings.av.gyro_stabilization;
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
        .child(settings_group(i18n.tr("set_grp_hdr"), hdr_rows, tokens))
        .child(audio_group)
        .child(sub_smart_group)
        .into_any_element()
}
