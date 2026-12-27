//! Playlist filter, multi-select batch bar (select all / move up / move down / delete), import/export, and 2-step clear.

use crate::app_shell::PlayerShell;
use crate::components::button::secondary_button;
use crate::components::pill_group::pill_group;
use crate::theme::tokens::{FONT_XS, RADIUS_SM, ThemeTokens};
use candy_core::playlist::filter::{PlaylistTypeFilter, PlaylistWatchFilter};
use candy_core::playlist::sort::PlaylistSortMode;
use gpui::{
    AnyElement, Context, InteractiveElement, IntoElement, MouseButton, MouseDownEvent,
    ParentElement, SharedString, StatefulInteractiveElement, Styled, Window, div, px,
};
use std::time::{Duration, Instant};

fn compact_toolbar_btn(
    id: &'static str,
    label: impl Into<SharedString>,
    tokens: ThemeTokens,
    highlight_amber: bool,
    disabled: bool,
    on_click: impl Fn(&MouseDownEvent, &mut Window, &mut gpui::App) + 'static,
) -> AnyElement {
    let mut el = div()
        .id(id)
        .h(px(26.0))
        .px(px(7.0))
        .rounded(px(RADIUS_SM))
        .border_1()
        .border_color(tokens.border_control)
        .bg(tokens.control_fill)
        .text_size(px(FONT_XS))
        .font_weight(gpui::FontWeight::MEDIUM)
        .text_color(if highlight_amber {
            tokens.accent_hdr
        } else {
            tokens.fg_primary
        })
        .whitespace_nowrap()
        .flex()
        .items_center()
        .justify_center()
        .child(label.into());
    if disabled {
        el = el.opacity(0.38);
    } else {
        el = el
            .cursor_pointer()
            .hover(|s| s.bg(tokens.control_hover))
            .active(|s| s.bg(tokens.control_pressed))
            .on_mouse_down(MouseButton::Left, on_click);
    }
    el.into_any_element()
}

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
    let awaiting_clear = ctrl
        .playlist_clear_confirm_until
        .is_some_and(|u| Instant::now() < u);

    let sort_label = match ctrl.playlist_sort {
        PlaylistSortMode::NaturalNameAsc => "名称↑",
        PlaylistSortMode::NaturalNameDesc => "名称↓",
        PlaylistSortMode::DurationDesc => "时长↓",
        PlaylistSortMode::AddedOrder => "默认序",
    };
    let watch_label = match ctrl.playlist_filter.watch_status {
        PlaylistWatchFilter::All => "状态",
        PlaylistWatchFilter::Unwatched => "未播",
        PlaylistWatchFilter::Watched => "已播",
    };

    let count_label = if in_select && sel_count > 0 {
        format!("已选 {sel_count}")
    } else if filtered == total {
        format!("{total} 项")
    } else {
        format!("{filtered} / {total}")
    };

    // Row 2 locks `h(px(28.0))` so toggling between Normal & Multi-Select batch bar never jumps layout height!
    let action_row = if in_select {
        let all_selected = filtered > 0 && sel_count >= filtered;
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
                    .child(secondary_button(
                        "pl-move-up-btn",
                        "上移",
                        tokens,
                        false,
                        sel_count == 0,
                        cx.listener(|this, _, _, cx| {
                            this.ctrl.move_selected_playlist_items(-1);
                            cx.notify();
                        }),
                    ))
                    .child(secondary_button(
                        "pl-move-dn-btn",
                        "下移",
                        tokens,
                        false,
                        sel_count == 0,
                        cx.listener(|this, _, _, cx| {
                            this.ctrl.move_selected_playlist_items(1);
                            cx.notify();
                        }),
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
            )
    } else {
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
                    .child(compact_toolbar_btn(
                        "pl-sort-btn",
                        sort_label,
                        tokens,
                        ctrl.playlist_sort != PlaylistSortMode::NaturalNameAsc,
                        total < 2,
                        cx.listener(|this, _, _, cx| {
                            this.ctrl.cycle_playlist_sort();
                            cx.notify();
                        }),
                    ))
                    .child(compact_toolbar_btn(
                        "pl-watch-filter-btn",
                        watch_label,
                        tokens,
                        ctrl.playlist_filter.watch_status != PlaylistWatchFilter::All,
                        false,
                        cx.listener(|this, _, _, cx| {
                            this.ctrl.refresh_recent_groups_if_dirty();
                            this.ctrl.playlist_filter.watch_status =
                                match this.ctrl.playlist_filter.watch_status {
                                    PlaylistWatchFilter::All => PlaylistWatchFilter::Unwatched,
                                    PlaylistWatchFilter::Unwatched => PlaylistWatchFilter::Watched,
                                    PlaylistWatchFilter::Watched => PlaylistWatchFilter::All,
                                };
                            cx.notify();
                        }),
                    ))
                    .child(compact_toolbar_btn(
                        "pl-import-btn",
                        "导入",
                        tokens,
                        false,
                        false,
                        cx.listener(|this, _, _, cx| {
                            this.import_playlist_async(cx);
                        }),
                    ))
                    .child(compact_toolbar_btn(
                        "pl-export-btn",
                        "导出",
                        tokens,
                        false,
                        false,
                        cx.listener(|this, _, _, cx| {
                            this.export_playlist_async(cx);
                        }),
                    ))
                    .child(compact_toolbar_btn(
                        "pl-clean-btn",
                        "清失效",
                        tokens,
                        false,
                        false,
                        cx.listener(|this, _, _, cx| {
                            this.ctrl.prune_invalid_playlist_items();
                            cx.notify();
                        }),
                    )),
            )
            .child(compact_toolbar_btn(
                "pl-clear-all-btn",
                if awaiting_clear { "确认清空" } else { "清空" },
                tokens,
                awaiting_clear,
                total == 0,
                cx.listener(|this, _, _, cx| {
                    let now = Instant::now();
                    if this
                        .ctrl
                        .playlist_clear_confirm_until
                        .is_some_and(|u| now < u)
                    {
                        this.ctrl.clear_entire_playlist();
                    } else {
                        this.ctrl.playlist_clear_confirm_until =
                            Some(now + Duration::from_secs(3));
                    }
                    cx.notify();
                }),
            ))
    };

    div()
        .w_full()
        .flex()
        .flex_col()
        .gap(px(6.0))
        .child(
            div()
                .flex()
                .items_center()
                .justify_between()
                .gap(px(6.0))
                .child(pill_group(
                    "pl-type-filter",
                    &[
                        (PlaylistTypeFilter::All, "全部"),
                        (PlaylistTypeFilter::VideoOnly, "视频"),
                        (PlaylistTypeFilter::AudioOnlySkipVideo, "仅音频"),
                    ],
                    ctrl.playlist_filter.media_type,
                    tokens,
                    cx.listener(|this, &tf, _, cx| {
                        this.ctrl.playlist_filter.media_type = tf;
                        cx.notify();
                    }),
                ))
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(6.0))
                        .child(
                            div()
                                .text_size(px(11.0))
                                .text_color(if in_select && sel_count > 0 {
                                    tokens.accent_primary_hover
                                } else {
                                    tokens.fg_muted
                                })
                                .child(count_label),
                        )
                        .child(secondary_button(
                            "pl-select-mode-btn",
                            if in_select { "取消" } else { "多选" },
                            tokens,
                            in_select,
                            total == 0,
                            cx.listener(|this, _, _, cx| {
                                if this.ctrl.playlist_select_mode
                                    || !this.ctrl.playlist_selected.is_empty()
                                {
                                    this.ctrl.clear_playlist_selection();
                                } else {
                                    this.ctrl.playlist_select_mode = true;
                                }
                                cx.notify();
                            }),
                        )),
                ),
        )
        .child(action_row)
        .into_any_element()
}
