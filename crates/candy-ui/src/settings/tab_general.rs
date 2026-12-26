//! Settings Tab 1 — General (`通用`): Multi-language, Window & Magnetic Snap, Privacy (default all OFF), and Updater.

use crate::app_shell::PlayerShell;
use crate::components::button::secondary_button;
use crate::components::pill_group::pill_group;
use crate::components::switch::toggle_switch;
use crate::settings::{settings_group, settings_row, settings_row_with_hint};
use crate::theme::loader::I18nDict;
use candy_core::config::settings::{OpenWindowBehavior, UiLanguage};
use candy_core::state::{MediaKind, PinMode};
use gpui::{AnyElement, Context, IntoElement, Styled, div};

pub fn render_tab_general(
    shell: &PlayerShell,
    cx: &mut Context<PlayerShell>,
) -> AnyElement {
    let g = &shell.ctrl.settings.general;
    let tokens = shell.ctrl.tokens();

    let open_win_hint = match g.open_window_behavior {
        OpenWindowBehavior::KeepWindow => "固定窗口大小不变，画面在窗内缩放，切集零尺寸跳变",
        OpenWindowBehavior::FitVideo => "自动贴合片源分辨率消除黑边；超屏 4K/8K 自动收敛至屏幕 85%",
        OpenWindowBehavior::FitAspect => "保持当前窗口宽度不变，仅按片源长宽比平滑调整高度去黑边",
    };

    let win_group = settings_group(
        "窗口与界面",
        vec![
            settings_row(
                "界面语言",
                false,
                pill_group(
                    "set-lang-seg",
                    &[
                        (UiLanguage::ZhCn, "简中"),
                        (UiLanguage::ZhTw, "繁體"),
                        (UiLanguage::En, "EN"),
                        (UiLanguage::Ja, "日本語"),
                    ],
                    g.language,
                    tokens,
                    cx.listener(|this, &lang, _, cx| {
                        this.ctrl.settings.general.language = lang;
                        this.ctrl.i18n = I18nDict::load(lang);
                        let _ = this.ctrl.settings.save_atomic(&this.ctrl.paths.config_toml);
                        cx.notify();
                    }),
                ),
                tokens,
            ),
            settings_row_with_hint(
                "每次播放窗口尺寸",
                open_win_hint,
                pill_group(
                    "set-open-win-seg",
                    &[
                        (OpenWindowBehavior::KeepWindow, "画面适应窗口"),
                        (OpenWindowBehavior::FitVideo, "窗口适应画面"),
                        (OpenWindowBehavior::FitAspect, "定宽去黑边"),
                    ],
                    g.open_window_behavior,
                    tokens,
                    cx.listener(|this, &b, _, cx| {
                        this.ctrl.settings.general.open_window_behavior = b;
                        if b != OpenWindowBehavior::KeepWindow
                            && this.ctrl.snapshot.media_kind == MediaKind::Video
                        {
                            this.ctrl.fit_video_pending = true;
                        }
                        let _ = this.ctrl.settings.save_atomic(&this.ctrl.paths.config_toml);
                        cx.notify();
                    }),
                ),
                tokens,
            ),
            settings_row(
                "窗口置顶策略",
                false,
                pill_group(
                    "set-pin-seg",
                    &[
                        (PinMode::Off, "普通"),
                        (PinMode::WhilePlaying, "播放时"),
                        (PinMode::Always, "始终"),
                    ],
                    g.pin_mode,
                    tokens,
                    cx.listener(|this, &pm, _, cx| {
                        this.ctrl.settings.general.pin_mode = pm;
                        this.sync_host_pin_state();
                        let _ = this.ctrl.settings.save_atomic(&this.ctrl.paths.config_toml);
                        cx.notify();
                    }),
                ),
                tokens,
            ),
            settings_row(
                "窗口边缘自动吸附 (14px 磁吸 · Alt 旁路)",
                false,
                toggle_switch(
                    "set-edge-snap",
                    g.edge_snap,
                    false,
                    tokens,
                    cx.listener(|this, _, _, cx| {
                        let next = !this.ctrl.settings.general.edge_snap;
                        this.ctrl.settings.general.edge_snap = next;
                        #[cfg(target_os = "windows")]
                        candy_platform::windows::video_host::DualLayerHdrHost::set_edge_snap(next);
                        let _ = this.ctrl.settings.save_atomic(&this.ctrl.paths.config_toml);
                        cx.notify();
                    }),
                ),
                tokens,
            ),
            settings_row(
                "播控栏常显（不自动隐身）",
                false,
                toggle_switch(
                    "set-chrome-lock",
                    g.chrome_always_visible,
                    false,
                    tokens,
                    cx.listener(|this, _, _, cx| {
                        this.ctrl.settings.general.chrome_always_visible =
                            !this.ctrl.settings.general.chrome_always_visible;
                        if this.ctrl.settings.general.chrome_always_visible {
                            this.ctrl.chrome_visible = true;
                        }
                        let _ = this.ctrl.settings.save_atomic(&this.ctrl.paths.config_toml);
                        cx.notify();
                    }),
                ),
                tokens,
            ),
        ],
        tokens,
    );

    let privacy_group = settings_group(
        "隐私（默认全部关闭）",
        vec![
            settings_row(
                "隐身模式（鼠标移出窗口隐藏）",
                false,
                toggle_switch(
                    "set-stealth",
                    g.stealth_mode,
                    false,
                    tokens,
                    cx.listener(|this, _, _, cx| {
                        this.ctrl.settings.general.stealth_mode =
                            !this.ctrl.settings.general.stealth_mode;
                        let _ = this.ctrl.settings.save_atomic(&this.ctrl.paths.config_toml);
                        cx.notify();
                    }),
                ),
                tokens,
            ),
            settings_row(
                "老板键 (Alt+B 瞬间静音暂停并隐藏)",
                false,
                toggle_switch(
                    "set-boss-key",
                    g.boss_key_enabled,
                    false,
                    tokens,
                    cx.listener(|this, _, _, cx| {
                        this.ctrl.settings.general.boss_key_enabled =
                            !this.ctrl.settings.general.boss_key_enabled;
                        let _ = this.ctrl.settings.save_atomic(&this.ctrl.paths.config_toml);
                        cx.notify();
                    }),
                ),
                tokens,
            ),
            settings_row(
                "退出时清空播放列表与最近记录",
                false,
                toggle_switch(
                    "set-clear-exit",
                    g.clear_history_on_exit,
                    false,
                    tokens,
                    cx.listener(|this, _, _, cx| {
                        this.ctrl.settings.general.clear_history_on_exit =
                            !this.ctrl.settings.general.clear_history_on_exit;
                        let _ = this.ctrl.settings.save_atomic(&this.ctrl.paths.config_toml);
                        cx.notify();
                    }),
                ),
                tokens,
            ),
        ],
        tokens,
    );

    let update_group = settings_group(
        "更新（Ed25519 签名校验）",
        vec![
            settings_row(
                "退出时静默安装已校验更新",
                false,
                toggle_switch(
                    "set-auto-update",
                    g.auto_install_updates_on_exit,
                    false,
                    tokens,
                    cx.listener(|this, _, _, cx| {
                        this.ctrl.settings.general.auto_install_updates_on_exit =
                            !this.ctrl.settings.general.auto_install_updates_on_exit;
                        let _ = this.ctrl.settings.save_atomic(&this.ctrl.paths.config_toml);
                        cx.notify();
                    }),
                ),
                tokens,
            ),
            settings_row(
                "当前版本 v0.1.0（已是最新）",
                false,
                secondary_button(
                    "set-check-upd-btn",
                    "检查更新",
                    tokens,
                    false,
                    false,
                    cx.listener(|this, _, _, cx| {
                        this.ctrl.show_hud("当前已是最新正式版本 v0.1.0", None, false);
                        cx.notify();
                    }),
                ),
                tokens,
            ),
        ],
        tokens,
    );

    gpui::ParentElement::children(div().w_full().flex().flex_col(), [
        win_group,
        privacy_group,
        update_group,
    ])
    .into_any_element()
}
