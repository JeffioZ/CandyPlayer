//! Settings Tab 1 — General (`通用`): Multi-language, Window & Magnetic Snap, Privacy (default all OFF), and Updater.

use crate::app_shell::PlayerShell;
use crate::components::button::secondary_button;
use crate::components::pill_group::pill_group;
use crate::components::select::dropdown_select;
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
    let i18n = &shell.ctrl.i18n;
    let tokens = shell.ctrl.tokens();

    let open_win_hint = match g.open_window_behavior {
        OpenWindowBehavior::KeepWindow => "保持当前窗口大小，画面在窗内缩放，切集不跳变",
        OpenWindowBehavior::FitVideo => "按片源分辨率自动贴合去黑边，超屏时收敛至 85%",
        OpenWindowBehavior::FitAspect => "保持当前窗口宽度，仅按片源比例调整高度去黑边",
    };

    let lang_options = vec![
        (UiLanguage::System, i18n.tr("lang_system").to_string()),
        (UiLanguage::ZhCn, "简体中文".to_string()),
        (UiLanguage::ZhTw, "繁體中文".to_string()),
        (UiLanguage::En, "English".to_string()),
        (UiLanguage::Ja, "日本語".to_string()),
    ];

    let appearance_group = settings_group(
        i18n.tr("set_grp_appearance"),
        vec![settings_row(
            i18n.tr("set_lang"),
            false,
            dropdown_select(
                "set-lang-dd",
                &lang_options,
                g.language,
                shell.ctrl.lang_dropdown_open,
                156.0,
                tokens,
                cx.listener(|this, _, _, cx| {
                    cx.stop_propagation();
                    this.ctrl.lang_dropdown_open = !this.ctrl.lang_dropdown_open;
                    cx.notify();
                }),
                cx.listener(|this, &lang, _, cx| {
                    this.ctrl.lang_dropdown_open = false;
                    this.ctrl.settings.general.language = lang;
                    this.ctrl.i18n = I18nDict::load(lang);
                    let _ = this.ctrl.settings.save_atomic(&this.ctrl.paths.config_toml);
                    cx.notify();
                }),
            ),
            tokens,
        )],
        tokens,
    );

    let win_group = settings_group(
        i18n.tr("set_grp_window"),
        vec![
            settings_row_with_hint(
                i18n.tr("set_open_win"),
                open_win_hint,
                pill_group(
                    "set-open-win-seg",
                    &[
                        (OpenWindowBehavior::KeepWindow, "适应窗口"),
                        (OpenWindowBehavior::FitVideo, "适应画面"),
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
            settings_row_with_hint(
                "记住窗口位置与尺寸",
                "重启后恢复上次窗口位置和大小；原显示器断开时自动居中回落主屏",
                toggle_switch(
                    "set-remember-geom",
                    g.remember_window_geometry,
                    false,
                    tokens,
                    cx.listener(|this, _, _, cx| {
                        this.ctrl.settings.general.remember_window_geometry =
                            !this.ctrl.settings.general.remember_window_geometry;
                        let _ = this.ctrl.settings.save_atomic(&this.ctrl.paths.config_toml);
                        cx.notify();
                    }),
                ),
                tokens,
            ),
            settings_row(
                i18n.tr("set_pin_mode"),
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
            settings_row_with_hint(
                i18n.tr("set_edge_snap"),
                i18n.tr("set_edge_snap_hint"),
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
            settings_row_with_hint(
                i18n.tr("set_chrome_lock"),
                i18n.tr("set_chrome_lock_hint"),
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
            settings_row_with_hint(
                "允许多开程序",
                "开启后可同时运行多个播放窗口；关闭时重复启动会唤起已有窗口",
                toggle_switch(
                    "set-multi-instance",
                    g.allow_multi_instance,
                    false,
                    tokens,
                    cx.listener(|this, _, _, cx| {
                        this.ctrl.settings.general.allow_multi_instance =
                            !this.ctrl.settings.general.allow_multi_instance;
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
        i18n.tr("set_grp_privacy"),
        vec![
            settings_row_with_hint(
                i18n.tr("set_stealth"),
                i18n.tr("set_stealth_hint"),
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
            settings_row_with_hint(
                i18n.tr("set_boss_key"),
                i18n.tr("set_boss_key_hint"),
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
            settings_row_with_hint(
                i18n.tr("set_clear_exit"),
                i18n.tr("set_clear_exit_hint"),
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
        i18n.tr("set_grp_update"),
        vec![
            settings_row(
                i18n.tr("set_auto_update"),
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
            settings_row_with_hint(
                format!("{} v{}", i18n.tr("set_cur_version"), env!("CARGO_PKG_VERSION")),
                i18n.tr("set_cur_version_hint"),
                secondary_button(
                    "set-check-upd-btn",
                    i18n.tr("set_check_update"),
                    tokens,
                    false,
                    false,
                    cx.listener(|this, _, _, cx| {
                        this.ctrl.show_hud(
                            format!("当前已是最新正式版本 v{}", env!("CARGO_PKG_VERSION")),
                            None,
                            false,
                        );
                        cx.notify();
                    }),
                ),
                tokens,
            ),
        ],
        tokens,
    );

    gpui::ParentElement::children(div().w_full().flex().flex_col(), [
        appearance_group,
        win_group,
        privacy_group,
        update_group,
    ])
    .into_any_element()
}
