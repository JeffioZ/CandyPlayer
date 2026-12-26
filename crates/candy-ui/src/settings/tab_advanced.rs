//! Settings Tab 6 — Advanced (`高级`): Hardware Decode Strategy, Multi-GPU auto-hide on single-GPU machines,
//! hot-togglable Debug Logging (`default OFF`), 200 MB LRU Cache cleanup, and Factory Reset.

use crate::app_shell::PlayerShell;
use crate::components::button::secondary_button;
use crate::components::pill_group::pill_group;
use crate::components::switch::toggle_switch;
use crate::settings::{settings_group, settings_row};
use candy_core::config::settings::{DecodeStrategy, GpuPreference, Settings};
use gpui::{AnyElement, Context, IntoElement, ParentElement, Styled, div, px};

pub fn render_tab_advanced(
    shell: &PlayerShell,
    cx: &mut Context<PlayerShell>,
) -> AnyElement {
    let ctrl = &shell.ctrl;
    let adv = &ctrl.settings.advanced;
    let tokens = ctrl.tokens();
    let gpus = ctrl.platform.enumerate_gpus();

    let mut hw_rows = vec![settings_row(
        "解码排障策略",
        false,
        pill_group(
            "set-hwdec-seg",
            &[
                (DecodeStrategy::AutoHardwareZeroCopy, "自动零拷贝硬解"),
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
    if gpus.len() > 1 {
        hw_rows.push(settings_row(
            "多显卡智能调度",
            false,
            pill_group(
                "set-gpu-pref",
                &[
                    (GpuPreference::Auto, "自动"),
                    (GpuPreference::Integrated, "集显省电"),
                    (GpuPreference::Discrete, "独显算力"),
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
    hw_rows.push(settings_row(
        "调试日志（默认关闭零落盘 · 开启即时生效并自动脱敏）",
        false,
        div()
            .flex()
            .items_center()
            .gap(px(8.0))
            .children(log_on.then(|| {
                secondary_button(
                    "set-open-log-dir",
                    "打开日志目录",
                    tokens,
                    false,
                    false,
                    move |_, _, _| {
                        let _ = std::fs::create_dir_all(&log_dir);
                        #[cfg(target_os = "windows")]
                        {
                            let _ = std::process::Command::new("explorer").arg(&log_dir).spawn();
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

    let cache_mb = ctrl.cache.total_bytes() as f64 / (1024.0 * 1024.0);
    let maint_group = settings_group(
        "缓存与出厂重置",
        vec![
            settings_row(
                "缩略图与元数据 LRU 缓存（上限 200 MB）",
                false,
                div()
                    .flex()
                    .items_center()
                    .gap(px(10.0))
                    .child(
                        div()
                            .text_size(px(11.5))
                            .text_color(tokens.fg_muted)
                            .child(format!("{cache_mb:.1} MB / 200 MB")),
                    )
                    .child(secondary_button(
                        "set-clear-cache-btn",
                        "清理缓存",
                        tokens,
                        false,
                        false,
                        cx.listener(|this, _, _, cx| {
                            let _ = this.ctrl.cache.clear_all();
                            this.ctrl.show_hud("已清理本地缩略图与元数据缓存", None, false);
                            cx.notify();
                        }),
                    ))
                    .into_any_element(),
                tokens,
            ),
            settings_row(
                "重置全部偏好设置与自定义热键",
                false,
                secondary_button(
                    "set-factory-reset-btn",
                    "恢复出厂默认",
                    tokens,
                    true,
                    false,
                    cx.listener(|this, _, _, cx| {
                        this.ctrl.settings = Settings::default();
                        this.ctrl.keymaps.reset_all();
                        this.ctrl.logger.set_enabled(false);
                        let _ = this.ctrl.settings.save_atomic(&this.ctrl.paths.config_toml);
                        let _ = this.ctrl.keymaps.save_atomic(&this.ctrl.paths.keymaps_toml);
                        this.ctrl.apply_engine_smart_policy();
                        this.ctrl.show_hud("已恢复全部出厂默认设置", None, false);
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
        .child(settings_group("硬件解码与诊断", hw_rows, tokens))
        .child(maint_group)
        .into_any_element()
}
