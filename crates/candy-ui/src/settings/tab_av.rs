//! Settings Tab 3 — Audio & Video (`影音`): HDR 120nit dimming, Win11 HDR Calibration, HDMI Passthrough,
//! Bit-Perfect Exclusive (auto-bypasses ReplayGain!), and 3-tier Subtitle Fonts.

use crate::app_shell::PlayerShell;
use crate::components::button::secondary_button;
use crate::components::pill_group::pill_group;
use crate::components::switch::toggle_switch;
use crate::settings::{settings_group, settings_row};
use gpui::{AnyElement, Context, IntoElement, ParentElement, Styled, div};

pub fn render_tab_av(shell: &PlayerShell, cx: &mut Context<PlayerShell>) -> AnyElement {
    let av = &shell.ctrl.settings.av;
    let tokens = shell.ctrl.tokens();
    let exclusive = av.exclusive_bit_perfect;

    let mut hdr_rows = vec![settings_row(
        "HDR 界面与字幕亮度",
        false,
        pill_group(
            "set-hdr-dim-seg",
            &[(true, "柔和压暗 (~120nit)"), (false, "标准亮度")],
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
    {
        hdr_rows.push(settings_row(
            "Windows 11 HDR 屏幕峰值校准引导",
            false,
            secondary_button(
                "set-win-hdr-calib",
                "打开官方 HDR 校准工具",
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
        "无损音频链路",
        vec![
            settings_row(
                "输出设备类型",
                false,
                pill_group(
                    "set-audio-dev-seg",
                    &[
                        (0u8, "跟随系统"),
                        (1, "HDMI 功放"),
                        (2, "USB DAC"),
                        (3, "耳机/扬声器"),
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
            settings_row(
                "HDMI 源码直通（全景声 / DTS:X 直出功放）",
                false,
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
            settings_row(
                "独占音频设备 Bit-Perfect（USB DAC 零重采样）",
                false,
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
            settings_row(
                "音乐响度均衡 ReplayGain（独占模式自动旁路）",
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
        "字幕字体与智能适配",
        vec![
            settings_row(
                "文本字幕默认字体（中西文双字体配对）",
                false,
                pill_group(
                    "set-sub-font-seg",
                    &[(0u8, "系统优选"), (1, "黑体"), (2, "楷体"), (3, "宋体"), (4, "等宽")],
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
            settings_row(
                "自动临时挂载同目录 Fonts 字体（不污染系统）",
                false,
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
                "ASS 脚本字幕默认策略",
                false,
                pill_group(
                    "set-ass-policy",
                    &[(false, "保留原片特效"), (true, "统一覆盖字体")],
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
            settings_row(
                "全自动智能适配（硬解 / HDR / 声道 / 字幕）",
                false,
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
            settings_row(
                "手机陀螺仪防抖（默认关以保持 100% 原始画幅）",
                false,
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
        .child(settings_group("HDR 与色彩", hdr_rows, tokens))
        .child(audio_group)
        .child(sub_smart_group)
        .into_any_element()
}
