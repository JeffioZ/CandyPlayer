//! Settings Tab 5 — File Associations (`关联`): 5-category full format matrix (`FORMAT_CATALOG`),
//! zero silent registry hijack on portable launch, and Win11 UCPD Default Apps helper.

use crate::app_shell::PlayerShell;
use crate::components::button::{primary_button, secondary_button};
use crate::components::svg_icon::{IconKind, render_icon};
use crate::components::switch::toggle_switch;
use crate::settings::{settings_group, settings_row, settings_row_with_hint};
use candy_core::associations::{AssocCategory, ExtensionMediaRole, FORMAT_CATALOG};
use gpui::{
    Animation, AnimationExt as _, AnyElement, Context, InteractiveElement, IntoElement,
    MouseButton, ParentElement, SharedString, StatefulInteractiveElement, Styled, div,
    ease_out_quint, prelude::FluentBuilder as _, px, rgba,
};

const CATEGORIES: &[AssocCategory] = &[
    AssocCategory::MainVideo,
    AssocCategory::DiscBroadcastVideo,
    AssocCategory::HiResAudio,
    AssocCategory::StandardAudio,
    AssocCategory::LegacyVideoAndPlaylist,
];

pub fn render_tab_assoc(
    shell: &PlayerShell,
    cx: &mut Context<PlayerShell>,
) -> AnyElement {
    let assoc = &shell.ctrl.settings.associations;
    let tokens = shell.ctrl.tokens();
    let total_selected = assoc.selected_extensions.len();

    let quick_actions = div()
        .flex()
        .items_center()
        .gap(px(6.0))
        .child(secondary_button(
            "assoc-sel-all",
            format!("全选 ({})", FORMAT_CATALOG.len()),
            tokens,
            false,
            false,
            cx.listener(|this, _, _, cx| {
                this.ctrl.settings.associations.selected_extensions =
                    FORMAT_CATALOG.iter().map(|f| f.ext.to_string()).collect();
                let _ = this.ctrl.settings.save_atomic(&this.ctrl.paths.config_toml);
                cx.notify();
            }),
        ))
        .child(secondary_button(
            "assoc-sel-video",
            "仅视频",
            tokens,
            false,
            false,
            cx.listener(|this, _, _, cx| {
                this.ctrl.settings.associations.selected_extensions = FORMAT_CATALOG
                    .iter()
                    .filter(|f| f.role == ExtensionMediaRole::Video)
                    .map(|f| f.ext.to_string())
                    .collect();
                let _ = this.ctrl.settings.save_atomic(&this.ctrl.paths.config_toml);
                cx.notify();
            }),
        ))
        .child(secondary_button(
            "assoc-sel-audio",
            "仅音频",
            tokens,
            false,
            false,
            cx.listener(|this, _, _, cx| {
                this.ctrl.settings.associations.selected_extensions = FORMAT_CATALOG
                    .iter()
                    .filter(|f| f.role == ExtensionMediaRole::Audio)
                    .map(|f| f.ext.to_string())
                    .collect();
                let _ = this.ctrl.settings.save_atomic(&this.ctrl.paths.config_toml);
                cx.notify();
            }),
        ))
        .child(secondary_button(
            "assoc-sel-none",
            "清空",
            tokens,
            false,
            false,
            cx.listener(|this, _, _, cx| {
                this.ctrl.settings.associations.selected_extensions.clear();
                let _ = this.ctrl.settings.save_atomic(&this.ctrl.paths.config_toml);
                cx.notify();
            }),
        ))
        .into_any_element();

    let header_group = settings_group(
        format!("已勾选 {total_selected} / {} 种媒体与列表格式", FORMAT_CATALOG.len()),
        vec![
            settings_row("快捷勾选", false, quick_actions, tokens),
            settings_row_with_hint(
                "启动时保持关联",
                "绿色便携版默认关闭，不主动修改系统注册表",
                toggle_switch(
                    "assoc-keep-startup",
                    assoc.keep_on_startup,
                    false,
                    tokens,
                    cx.listener(|this, _, _, cx| {
                        this.ctrl.settings.associations.keep_on_startup =
                            !this.ctrl.settings.associations.keep_on_startup;
                        let _ = this.ctrl.settings.save_atomic(&this.ctrl.paths.config_toml);
                        cx.notify();
                    }),
                ),
                tokens,
            ),
            settings_row_with_hint(
                "添加到系统右键菜单",
                "在资源管理器右键文件或文件夹时显示「使用 CandyPlayer 播放」（当前用户生效，无需管理员权限）",
                toggle_switch(
                    "assoc-explorer-ctx",
                    assoc.explorer_context_menu,
                    false,
                    tokens,
                    cx.listener(|this, _, _, cx| {
                        let next = !this.ctrl.settings.associations.explorer_context_menu;
                        match this.ctrl.platform.set_explorer_context_menu(next) {
                            Ok(()) => {
                                this.ctrl.settings.associations.explorer_context_menu = next;
                                let _ = this
                                    .ctrl
                                    .settings
                                    .save_atomic(&this.ctrl.paths.config_toml);
                                this.ctrl.show_hud(
                                    if next {
                                        "已添加到系统右键菜单"
                                    } else {
                                        "已从系统右键菜单移除"
                                    },
                                    None,
                                    false,
                                );
                            }
                            Err(e) => {
                                this.ctrl.show_hud(format!("操作失败：{e}"), None, true);
                            }
                        }
                        cx.notify();
                    }),
                ),
                tokens,
            ),
            settings_row(
                "应用文件关联",
                false,
                div()
                    .flex()
                    .items_center()
                    .gap(px(8.0))
                    .child(secondary_button(
                        "assoc-open-os-btn",
                        "打开系统默认应用",
                        tokens,
                        false,
                        false,
                        cx.listener(|this, _, _, _| {
                            let _ = this.ctrl.platform.open_os_default_apps_settings();
                        }),
                    ))
                    .child(primary_button(
                        "assoc-apply-btn",
                        "应用关联",
                        tokens,
                        total_selected == 0,
                        cx.listener(|this, _, _, cx| {
                            let exts = this.ctrl.settings.associations.selected_extensions.clone();
                            match this.ctrl.platform.apply_file_associations(&exts) {
                                Ok(n) => {
                                    this.ctrl.show_hud(format!("已注册 {n} 种格式关联"), None, false)
                                }
                                Err(e) => this.ctrl.show_hud(
                                    format!("注册文件关联失败（{e}），可点击「打开系统默认应用」手动设置"),
                                    None,
                                    true,
                                ),
                            }
                            cx.notify();
                        }),
                    ))
                    .into_any_element(),
                tokens,
            ),
        ],
        tokens,
    );

    let mut page = div().w_full().flex().flex_col().child(header_group);

    for (cat_idx, cat) in CATEGORIES.iter().copied().enumerate() {
        let cat_entries: Vec<_> = FORMAT_CATALOG
            .iter()
            .filter(|e| e.category == cat)
            .collect();
        let cat_sel = cat_entries
            .iter()
            .filter(|e| assoc.selected_extensions.iter().any(|s| s == e.ext))
            .count();
        let is_open = shell.ctrl.assoc_cat_open[cat_idx];
        let is_closing = shell.ctrl.is_assoc_cat_closing(cat_idx);
        let body_visible = is_open || is_closing;
        let fold_head_id = SharedString::from(format!("assoc-fold-head-{cat_idx}"));

        let all_selected = cat_sel == cat_entries.len() && !cat_entries.is_empty();
        let mut fold_card = div()
            .w_full()
            .mt(px(10.0))
            .rounded(px(12.0))
            .border_1()
            .border_color(tokens.border_subtle)
            .bg(tokens.pill_track)
            .overflow_hidden()
            .flex()
            .flex_col()
            .child(
                div()
                    .id(fold_head_id)
                    .w_full()
                    .px(px(14.0))
                    .py(px(10.0))
                    .when(body_visible, |d| {
                        d.rounded_tl(px(11.0))
                            .rounded_tr(px(11.0))
                            .border_b_1()
                            .border_color(tokens.border_subtle)
                    })
                    .when(!body_visible, |d| d.rounded(px(11.0)))
                    .flex()
                    .items_center()
                    .justify_between()
                    .cursor_pointer()
                    .hover(|s| s.bg(tokens.control_fill))
                    .active(|s| s.bg(tokens.row_pressed))
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(move |this, _, _, cx| {
                            this.ctrl.toggle_assoc_category(cat_idx);
                            cx.notify();
                        }),
                    )
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(8.0))
                            .child(
                                div()
                                    .text_size(px(13.0))
                                    .font_weight(gpui::FontWeight::MEDIUM)
                                    .text_color(tokens.fg_primary)
                                    .child(cat.label_zh()),
                            )
                            .child(
                                div()
                                    .px(px(7.0))
                                    .py(px(1.5))
                                    .rounded(px(999.0))
                                    .bg(if all_selected {
                                        tokens.selected_row_bg
                                    } else {
                                        tokens.control_fill
                                    })
                                    .text_size(px(11.0))
                                    .font_weight(gpui::FontWeight::MEDIUM)
                                    .text_color(if all_selected {
                                        tokens.accent_primary_hover
                                    } else {
                                        tokens.fg_muted
                                    })
                                    .child(format!("{cat_sel} / {}", cat_entries.len())),
                            ),
                    )
                    .child(
                        gpui::svg()
                            .data(crate::components::svg_icon::icon_svg_bytes(
                                IconKind::ChevronDown,
                            ))
                            .size(px(13.0))
                            .text_color(tokens.fg_muted)
                            .with_spring(
                                SharedString::from(format!("assoc-chev-rot-{cat_idx}")),
                                crate::components::motion::snappy_spring(if is_open {
                                    std::f32::consts::PI
                                } else {
                                    0.0
                                }),
                                |el, rad| {
                                    el.with_transformation(gpui::Transformation::rotate(
                                        gpui::radians(rad),
                                    ))
                                },
                            ),
                    ),
            );

        if body_visible {
            let mut chips = div().p(px(12.0)).flex().flex_wrap().gap(px(6.5));
            for entry in &cat_entries {
                let ext_str = entry.ext.to_string();
                let selected = assoc.selected_extensions.iter().any(|s| s == entry.ext);
                let chip_id = SharedString::from(format!("ext-chip-{}", entry.ext));

                let checkbox = div()
                    .w(px(15.0))
                    .h(px(15.0))
                    .flex_shrink_0()
                    .rounded(px(4.5))
                    .border_1()
                    .border_color(if selected {
                        tokens.accent_primary
                    } else {
                        tokens.border_control
                    })
                    .bg(if selected {
                        tokens.accent_primary
                    } else {
                        rgba(0xffffff08)
                    })
                    .flex()
                    .items_center()
                    .justify_center()
                    .children(selected.then(|| {
                        render_icon(IconKind::Check, 10.0, tokens.fg_inverse)
                    }));

                chips = chips.child(
                    div()
                        .id(chip_id)
                        .w(px(94.0))
                        .h(px(30.0))
                        .px(px(9.0))
                        .rounded(px(8.0))
                        .border_1()
                        .border_color(if selected {
                            tokens.selected_row_border
                        } else {
                            tokens.border_subtle
                        })
                        .bg(if selected {
                            tokens.selected_row_bg
                        } else {
                            rgba(0xffffff05)
                        })
                        .text_size(px(12.0))
                        .font_weight(if selected {
                            gpui::FontWeight::MEDIUM
                        } else {
                            gpui::FontWeight::NORMAL
                        })
                        .text_color(if selected {
                            tokens.fg_primary
                        } else {
                            tokens.fg_secondary
                        })
                        .flex()
                        .items_center()
                        .gap(px(7.0))
                        .cursor_pointer()
                        .hover(|s| {
                            if selected {
                                s.bg(tokens.control_hover)
                            } else {
                                s.bg(tokens.control_fill).text_color(tokens.fg_primary)
                            }
                        })
                        .on_mouse_down(
                            MouseButton::Left,
                            cx.listener(move |this, _, _, cx| {
                                let vec = &mut this.ctrl.settings.associations.selected_extensions;
                                if let Some(pos) = vec.iter().position(|x| x == &ext_str) {
                                    vec.remove(pos);
                                } else {
                                    vec.push(ext_str.clone());
                                }
                                let _ = this.ctrl.settings.save_atomic(&this.ctrl.paths.config_toml);
                                cx.notify();
                            }),
                        )
                        .child(checkbox)
                        .child(format!(".{}", entry.ext)),
                );
            }
            let rows = cat_entries.len().div_ceil(5).max(1);
            let target_h = 24.0 + (rows as f32) * 30.0 + ((rows.saturating_sub(1)) as f32) * 6.5;
            let anim_id = SharedString::from(format!(
                "assoc-chips-{cat_idx}-{}-{}",
                if is_closing { "out" } else { "in" },
                shell.ctrl.assoc_cat_seq[cat_idx]
            ));
            fold_card = fold_card.child(
                div()
                    .w_full()
                    .overflow_hidden()
                    .child(chips)
                    .with_animation(
                        anim_id,
                        Animation::new(crate::components::motion::motion_duration(180))
                            .with_easing(ease_out_quint()),
                        move |el, t| {
                            let k = if is_closing { (1.0 - t).max(0.0) } else { t };
                            el.max_h(px(target_h * k)).opacity(k)
                        },
                    ),
            );
        }

        page = page.child(fold_card);
    }

    page.into_any_element()
}
