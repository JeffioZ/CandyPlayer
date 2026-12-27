//! Settings Tab 6 — Advanced (`高级`): Hardware Decode Strategy, Multi-GPU auto-hide on single-GPU machines,
//! hot-togglable Debug Logging (`default OFF`), 200 MB LRU Cache cleanup, and Factory Reset.

use crate::app_shell::PlayerShell;
use crate::components::button::secondary_button;
use crate::components::pill_group::pill_group;
use crate::components::switch::toggle_switch;
use crate::settings::{settings_group, settings_row, settings_row_with_hint};
use candy_core::config::settings::{DecodeStrategy, GpuPreference, Settings};
use gpui::{AnyElement, Context, IntoElement, ParentElement, Styled, div, px};
use std::time::{Duration, Instant};

pub fn render_tab_advanced(
    shell: &PlayerShell,
    cx: &mut Context<PlayerShell>,
) -> AnyElement {
    let ctrl = &shell.ctrl;
    let i18n = &ctrl.i18n;
    let adv = &ctrl.settings.advanced;
    let tokens = ctrl.tokens();
    let gpu_count = ctrl.cached_gpus.as_ref().map_or(1, Vec::len);

    let mut hw_rows = vec![settings_row(
        i18n.tr("set_hwdec"),
        false,
        pill_group(
            "set-hwdec-seg",
            &[
                (DecodeStrategy::AutoHardwareZeroCopy, "自动硬解"),
                (DecodeStrategy::ForceSoftware, "强制软解"),
            ],
            adv.decode_strategy,
            tokens,
            cx.listener(|this, &ds, _, cx| {
                this.ctrl.settings.advanced.decode_strategy = ds;
                this.ctrl.snapshot.hwdec_active = ds == DecodeStrategy::AutoHardwareZeroCopy;
                this.ctrl.apply_engine_smart_policy();
                let _ = this.ctrl.settings.save_atomic(&this.ctrl.paths.config_toml);
                cx.notify();
            }),
        ),
        tokens,
    )];

    // Single-GPU machines automatically hide Multi-GPU scheduling option (PROPOSAL.md Section 三.2)
    if gpu_count > 1 {
        hw_rows.push(settings_row(
            i18n.tr("set_gpu_pref"),
            false,
            pill_group(
                "set-gpu-pref",
                &[
                    (GpuPreference::Auto, "自动"),
                    (GpuPreference::Integrated, "集显省电"),
                    (GpuPreference::Discrete, "独显性能"),
                ],
                adv.gpu_preference,
                tokens,
                cx.listener(|this, &gp, _, cx| {
                    this.ctrl.settings.advanced.gpu_preference = gp;
                    let _ = this.ctrl.settings.save_atomic(&this.ctrl.paths.config_toml);
                    cx.notify();
                }),
            ),
            tokens,
        ));
    }

    let log_on = ctrl.logger.is_enabled();
    let log_dir = ctrl.logger.log_dir().to_path_buf();
    hw_rows.push(settings_row_with_hint(
        i18n.tr("set_debug_log"),
        i18n.tr("set_debug_log_hint"),
        div()
            .flex()
            .items_center()
            .gap(px(8.0))
            .children(log_on.then(|| {
                secondary_button(
                    "set-open-log-dir",
                    "打开目录",
                    tokens,
                    false,
                    false,
                    move |_, _, _| {
                        let _ = std::fs::create_dir_all(&log_dir);
                        #[cfg(target_os = "windows")]
                        {
                            let _ = std::process::Command::new("explorer").arg(&log_dir).spawn();
                        }
                        #[cfg(target_os = "macos")]
                        {
                            let _ = std::process::Command::new("open").arg(&log_dir).spawn();
                        }
                        #[cfg(all(unix, not(target_os = "macos")))]
                        {
                            let _ = std::process::Command::new("xdg-open").arg(&log_dir).spawn();
                        }
                    },
                )
            }))
            .child(toggle_switch(
                "set-debug-log-sw",
                log_on,
                false,
                tokens,
                cx.listener(|this, _, _, cx| {
                    let next = !this.ctrl.logger.is_enabled();
                    this.ctrl.logger.set_enabled(next);
                    this.ctrl.settings.advanced.debug_logging = next;
                    let _ = this.ctrl.settings.save_atomic(&this.ctrl.paths.config_toml);
                    cx.notify();
                }),
            ))
            .into_any_element(),
        tokens,
    ));

    let cache_mb = ctrl.cached_cache_bytes.unwrap_or(0) as f64 / (1024.0 * 1024.0);
    let awaiting_reset_confirm = ctrl
        .factory_reset_confirm_until
        .is_some_and(|u| Instant::now() < u);
    let maint_group = settings_group(
        i18n.tr("set_grp_maint"),
        vec![
            settings_row_with_hint(
                i18n.tr("set_cache"),
                format!("已用 {cache_mb:.1} MB / 200 MB"),
                secondary_button(
                    "set-clear-cache-btn",
                    i18n.tr("set_clear_cache"),
                    tokens,
                    false,
                    false,
                    cx.listener(|this, _, _, cx| {
                        let _ = this.ctrl.cache.clear_all();
                        this.ctrl.cached_cache_bytes = Some(0);
                        this.ctrl.playlist_thumbs.clear();
                        this.ctrl.thumb_loading.clear();
                        this.ctrl.show_hud("已清理本地缩略图与元数据缓存", None, false);
                        cx.notify();
                    }),
                ),
                tokens,
            ),
            settings_row_with_hint(
                i18n.tr("set_factory_reset"),
                i18n.tr("set_factory_reset_hint"),
                secondary_button(
                    "set-factory-reset-btn",
                    if awaiting_reset_confirm {
                        i18n.tr("set_factory_reset_confirm")
                    } else {
                        i18n.tr("set_factory_reset_btn")
                    },
                    tokens,
                    true,
                    false,
                    cx.listener(|this, _, _, cx| {
                        let now = Instant::now();
                        if this
                            .ctrl
                            .factory_reset_confirm_until
                            .is_some_and(|u| now < u)
                        {
                            let had_ctx_menu = this.ctrl.settings.associations.explorer_context_menu;
                            this.ctrl.factory_reset_confirm_until = None;
                            this.ctrl.settings = Settings::default();
                            this.ctrl.i18n = crate::theme::loader::I18nDict::load(
                                this.ctrl.settings.general.language,
                            );
                            this.ctrl.keymaps.reset_all();
                            this.ctrl.after_play_action = candy_core::state::AfterPlayAction::None;
                            this.ctrl.sleep_timer_deadline = None;
                            this.ctrl.lang_dropdown_open = false;
                            this.ctrl.recording_hotkey_action = None;
                            this.ctrl.hotkey_conflict_notice = None;
                            this.ctrl.logger.set_enabled(false);
                            this.sync_host_pin_state();
                            #[cfg(target_os = "windows")]
                            candy_platform::windows::video_host::DualLayerHdrHost::set_edge_snap(
                                this.ctrl.settings.general.edge_snap,
                            );
                            if had_ctx_menu {
                                let _ = this.ctrl.platform.set_explorer_context_menu(false);
                            }
                            let _ = this.ctrl.settings.save_atomic(&this.ctrl.paths.config_toml);
                            let _ = this.ctrl.keymaps.save_atomic(&this.ctrl.paths.keymaps_toml);
                            this.ctrl.apply_engine_smart_policy();
                            this.ctrl.show_hud(
                                "已恢复默认设置（播放列表与观看进度已保留）",
                                None,
                                false,
                            );
                        } else {
                            this.ctrl.factory_reset_confirm_until =
                                Some(now + Duration::from_secs(3));
                        }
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
        .child(settings_group(i18n.tr("set_grp_hw"), hw_rows, tokens))
        .child(maint_group)
        .into_any_element()
}
