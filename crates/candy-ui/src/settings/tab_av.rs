//! Settings Tab 3 — Audio & Video (`影音`): HDR 120nit dimming, Win11/macOS HDR Calibration,
//! HDMI Passthrough, Bit-Perfect Exclusive (auto-bypasses ReplayGain!), and 3-tier Subtitle Fonts.

use crate::app_shell::PlayerShell;
#[cfg(any(target_os = "windows", target_os = "macos"))]
use crate::components::button::secondary_button;
#[cfg(any(target_os = "windows", target_os = "macos"))]
use crate::settings::settings_row;
use crate::settings::{settings_group, settings_pill_row, settings_toggle_row};
use gpui::{AnyElement, Context, IntoElement, ParentElement, Styled, div};

const AUDIO_DEVICES: &[(&str, &str)] = &[
    ("auto", "系统默认"),
    ("avr-earc", "HDMI 功放"),
    ("usb-dac", "USB DAC"),
    ("headphone", "耳机"),
];

const SUB_FONT_PRESETS: &[(&str, &str)] = &[
    ("default", "系统"),
    ("hei", "黑体"),
    ("kai", "楷体"),
    ("song", "宋体"),
    ("mono", "等宽"),
];

pub fn render_tab_av(shell: &PlayerShell, cx: &mut Context<PlayerShell>) -> AnyElement {
    let av = &shell.ctrl.settings.av;
    let i18n = &shell.ctrl.i18n;
    let tokens = shell.ctrl.tokens();
    let exclusive = av.exclusive_bit_perfect;

    #[cfg_attr(
        not(any(target_os = "windows", target_os = "macos")),
        allow(unused_mut)
    )]
    let mut hdr_rows = vec![settings_pill_row(
        "set-hdr-dim-seg",
        i18n.tr("set_hdr_dim"),
        None,
        &[(true, "柔和压暗"), (false, "标准亮度")],
        av.hdr_ui_dim_120nit,
        tokens,
        cx,
        |this, dim| {
            this.ctrl.settings.av.hdr_ui_dim_120nit = dim;
            this.ctrl.apply_engine_smart_policy();
        },
    )];

    #[cfg(target_os = "windows")]
    hdr_rows.push(settings_toggle_row(
        "set-sdr-gamma-fix",
        i18n.tr("set_sdr_gamma_fix"),
        Some(i18n.tr("set_sdr_gamma_fix_hint")),
        av.sdr_gamma_fix_on_hdr,
        false,
        tokens,
        cx,
        |this| {
            this.ctrl.settings.av.sdr_gamma_fix_on_hdr ^= true;
            this.ctrl.refresh_display_hdr_state();
            this.ctrl.apply_engine_smart_policy();
        },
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

    let dev_idx = AUDIO_DEVICES
        .iter()
        .position(|(k, _)| *k == av.audio_device.as_str())
        .unwrap_or(0) as u8;
    let font_idx = SUB_FONT_PRESETS
        .iter()
        .position(|(k, _)| *k == av.subtitle_font_preset.as_str())
        .unwrap_or(0) as u8;

    let audio_group = settings_group(
        i18n.tr("set_grp_audio"),
        vec![
            settings_pill_row(
                "set-audio-dev-seg",
                i18n.tr("set_audio_dev"),
                None,
                &[
                    (0u8, AUDIO_DEVICES[0].1),
                    (1, AUDIO_DEVICES[1].1),
                    (2, AUDIO_DEVICES[2].1),
                    (3, AUDIO_DEVICES[3].1),
                ],
                dev_idx,
                tokens,
                cx,
                |this, idx| {
                    this.ctrl.settings.av.audio_device = AUDIO_DEVICES
                        .get(usize::from(idx))
                        .map_or("auto", |(k, _)| *k)
                        .into();
                    this.ctrl.apply_engine_smart_policy();
                },
            ),
            settings_toggle_row(
                "set-hdmi-pass",
                i18n.tr("set_hdmi_pass"),
                Some(i18n.tr("set_hdmi_pass_hint")),
                av.hdmi_passthrough,
                false,
                tokens,
                cx,
                |this| {
                    this.ctrl.settings.av.hdmi_passthrough ^= true;
                    this.ctrl.apply_engine_smart_policy();
                },
            ),
            settings_toggle_row(
                "set-bit-perfect",
                i18n.tr("set_bit_perfect"),
                Some(i18n.tr("set_bit_perfect_hint")),
                exclusive,
                false,
                tokens,
                cx,
                |this| {
                    this.ctrl.settings.av.exclusive_bit_perfect ^= true;
                    this.ctrl.apply_engine_smart_policy();
                },
            ),
            // Anti-double-dimming: when Bit-Perfect Exclusive is ON, ReplayGain is auto-bypassed & dimmed cleanly
            settings_toggle_row(
                "set-replaygain",
                i18n.tr("set_replaygain"),
                Some(i18n.tr("set_replaygain_hint")),
                av.replay_gain && !exclusive,
                exclusive,
                tokens,
                cx,
                |this| {
                    this.ctrl.settings.av.replay_gain ^= true;
                    this.ctrl.apply_engine_smart_policy();
                },
            ),
        ],
        tokens,
    );

    let sub_smart_group = settings_group(
        i18n.tr("set_grp_sub"),
        vec![
            settings_pill_row(
                "set-sub-font-seg",
                i18n.tr("set_sub_font"),
                None,
                &[
                    (0u8, SUB_FONT_PRESETS[0].1),
                    (1, SUB_FONT_PRESETS[1].1),
                    (2, SUB_FONT_PRESETS[2].1),
                    (3, SUB_FONT_PRESETS[3].1),
                    (4, SUB_FONT_PRESETS[4].1),
                ],
                font_idx,
                tokens,
                cx,
                |this, idx| {
                    this.ctrl.settings.av.subtitle_font_preset = SUB_FONT_PRESETS
                        .get(usize::from(idx))
                        .map_or("default", |(k, _)| *k)
                        .into();
                    this.ctrl.apply_engine_smart_policy();
                },
            ),
            settings_toggle_row(
                "set-sandbox-fonts",
                i18n.tr("set_sandbox_fonts"),
                Some(i18n.tr("set_sandbox_fonts_hint")),
                av.auto_load_sibling_fonts,
                false,
                tokens,
                cx,
                |this| this.ctrl.settings.av.auto_load_sibling_fonts ^= true,
            ),
            settings_pill_row(
                "set-ass-policy",
                i18n.tr("set_ass_policy"),
                None,
                &[(false, "保留特效"), (true, "统一字体")],
                av.ass_override_default,
                tokens,
                cx,
                |this, ov| this.ctrl.settings.av.ass_override_default = ov,
            ),
            settings_toggle_row(
                "set-smart-auto",
                i18n.tr("set_smart_auto"),
                Some(i18n.tr("set_smart_auto_hint")),
                av.smart_auto_adapt,
                false,
                tokens,
                cx,
                |this| this.ctrl.settings.av.smart_auto_adapt ^= true,
            ),
            settings_toggle_row(
                "set-gyro",
                i18n.tr("set_gyro"),
                Some(i18n.tr("set_gyro_hint")),
                av.gyro_stabilization,
                false,
                tokens,
                cx,
                |this| this.ctrl.settings.av.gyro_stabilization ^= true,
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
