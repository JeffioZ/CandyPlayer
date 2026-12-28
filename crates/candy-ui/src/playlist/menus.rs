//! Sleek single-row Playlist Toolbar: `[ 全部 | 视频 | 仅音频 ]` + count + icon triggers
//! (`Sort & Filter` popover, `Multi-Select` mode, `More Actions` popover), smoothly swapping to a
//! locked-height batch bar in Multi-Select mode.

use crate::app_shell::PlayerShell;
use crate::chrome::control_bar::with_tip;
use crate::components::button::{icon_button, secondary_button};
use crate::components::motion::animate_pane_reveal;
use crate::components::pill_group::pill_group;
use crate::components::svg_icon::IconKind;
use candy_core::playlist::filter::{PlaylistTypeFilter, PlaylistWatchFilter};
use candy_core::playlist::sort::PlaylistSortMode;
use gpui::{AnyElement, Context, IntoElement, ParentElement, Styled, div, px};

pub fn render_playlist_toolbar(
    shell: &PlayerShell,
    cx: &mut Context<PlayerShell>,
) -> AnyElement {
    let ctrl = &shell.ctrl;
    let tokens = ctrl.tokens();

    let total = ctrl.playlist_items.len();
    let filtered = ctrl
        .playlist_filter
        .filter_items_with_watched(&ctrl.playlist_items, &ctrl.watched_paths)
        .len();
    let sel_count = ctrl.playlist_selected.len();
    let in_select = ctrl.playlist_select_mode || sel_count > 0;
    let filter_active = ctrl.playlist_sort != PlaylistSortMode::NaturalNameAsc
        || ctrl.playlist_filter.watch_status != PlaylistWatchFilter::All;

    if in_select {
        let all_selected = filtered > 0 && sel_count >= filtered;
        return animate_pane_reveal(
            "pl-toolbar-select",
            div()
                .w_full()
                .h(px(28.0))
                .flex()
                .items_center()
                .justify_between()
                .gap(px(4.0))
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(4.0))
                        .child(secondary_button(
                            "pl-sel-all-btn",
                            if all_selected { "取消全选" } else { "全选" },
                            tokens,
                            false,
                            filtered == 0,
                            cx.listener(|this, _, _, cx| {
                                this.ctrl.select_all_visible_playlist();
                                cx.notify();
                            }),
                        ))
                        .child(with_tip(
                            "pl-move-up-btn",
                            "上移选中项".into(),
                            None,
                            true,
                            icon_button(
                                "pl-move-up-btn",
                                IconKind::ArrowUp,
                                26.0,
                                13.0,
                                tokens,
                                false,
                                sel_count == 0,
                                cx.listener(|this, _, _, cx| {
                                    cx.stop_propagation();
                                    this.ctrl.move_selected_playlist_items(-1);
                                    cx.notify();
                                }),
                            ),
                            cx,
                        ))
                        .child(with_tip(
                            "pl-move-dn-btn",
                            "下移选中项".into(),
                            None,
                            true,
                            icon_button(
                                "pl-move-dn-btn",
                                IconKind::ArrowDown,
                                26.0,
                                13.0,
                                tokens,
                                false,
                                sel_count == 0,
                                cx.listener(|this, _, _, cx| {
                                    cx.stop_propagation();
                                    this.ctrl.move_selected_playlist_items(1);
                                    cx.notify();
                                }),
                            ),
                            cx,
                        )),
                )
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(4.0))
                        .child(secondary_button(
                            "pl-del-sel-btn",
                            if sel_count > 0 {
                                format!("移除({sel_count})")
                            } else {
                                "移除".to_string()
                            },
                            tokens,
                            sel_count > 0,
                            sel_count == 0,
                            cx.listener(|this, _, _, cx| {
                                this.ctrl.remove_selected_playlist_items();
                                cx.notify();
                            }),
                        ))
                        .child(secondary_button(
                            "pl-sel-done-btn",
                            "完成",
                            tokens,
                            false,
                            false,
                            cx.listener(|this, _, _, cx| {
                                this.ctrl.clear_playlist_selection();
                                cx.notify();
                            }),
                        )),
                ),
        );
    }

    let count_label = if filtered == total {
        format!("{total}")
    } else {
        format!("{filtered}/{total}")
    };

    div()
        .w_full()
        .h(px(28.0))
        .flex()
        .items_center()
        .justify_between()
        .gap(px(6.0))
        .child(pill_group(
            "pl-type-filter",
            &[
                (PlaylistTypeFilter::All, "全部"),
                (PlaylistTypeFilter::VideoOnly, "视频"),
                (PlaylistTypeFilter::AudioOnlySkipVideo, "音频"),
            ],
            ctrl.playlist_filter.media_type,
            tokens,
            cx.listener(|this, &tf, _, cx| {
                this.ctrl.playlist_filter.media_type = tf;
                this.ctrl
                    .scrolls
                    .playlist_queue
                    .set_offset(gpui::point(px(0.0), px(0.0)));
                cx.notify();
            }),
        ))
        .child(
            div()
                .flex()
                .items_center()
                .gap(px(3.0))
                .child(
                    div()
                        .pr(px(3.0))
                        .text_size(px(11.0))
                        .text_color(tokens.fg_muted)
                        .child(count_label),
                )
                .child(with_tip(
                    "pl-filter-sort-btn",
                    "排序与筛选".into(),
                    None,
                    true,
                    icon_button(
                        "pl-filter-sort-btn",
                        IconKind::FilterSort,
                        26.0,
                        15.0,
                        tokens,
                        ctrl.playlist_filter_menu_open || filter_active,
                        false,
                        cx.listener(|this, _, _, cx| {
                            cx.stop_propagation();
                            this.ctrl.playlist_loop_menu_open = false;
                            this.ctrl.playlist_more_menu_open = false;
                            this.ctrl.playlist_row_menu = None;
                            this.ctrl.playlist_filter_menu_open =
                                !this.ctrl.playlist_filter_menu_open;
                            cx.notify();
                        }),
                    ),
                    cx,
                ))
                .child(with_tip(
                    "pl-select-mode-btn",
                    "多选管理".into(),
                    Some(if cfg!(target_os = "macos") { "Cmd+A" } else { "Ctrl+A" }),
                    true,
                    icon_button(
                        "pl-select-mode-btn",
                        IconKind::CheckSquare,
                        26.0,
                        15.0,
                        tokens,
                        false,
                        total == 0,
                        cx.listener(|this, _, _, cx| {
                            cx.stop_propagation();
                            this.ctrl.playlist_loop_menu_open = false;
                            this.ctrl.playlist_filter_menu_open = false;
                            this.ctrl.playlist_more_menu_open = false;
                            this.ctrl.playlist_select_mode = true;
                            cx.notify();
                        }),
                    ),
                    cx,
                ))
                .child(with_tip(
                    "pl-more-actions-btn",
                    "更多列表操作".into(),
                    None,
                    true,
                    icon_button(
                        "pl-more-actions-btn",
                        IconKind::MoreDots,
                        26.0,
                        15.0,
                        tokens,
                        ctrl.playlist_more_menu_open,
                        false,
                        cx.listener(|this, _, _, cx| {
                            cx.stop_propagation();
                            this.ctrl.playlist_loop_menu_open = false;
                            this.ctrl.playlist_filter_menu_open = false;
                            this.ctrl.playlist_row_menu = None;
                            this.ctrl.playlist_more_menu_open =
                                !this.ctrl.playlist_more_menu_open;
                            cx.notify();
                        }),
                    ),
                    cx,
                )),
        )
        .into_any_element()
}
