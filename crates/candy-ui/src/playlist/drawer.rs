//! Right floating Playlist Drawer (`340px`), `[ 列表 | 最近 | 章节(动态) ]` tabs, and zero-item clean empty state.

use crate::app_shell::PlayerShell;
use crate::chrome::control_bar::with_tip;
use crate::components::button::{icon_button, secondary_button};
use crate::components::motion::{
    animate_card_drop, animate_drawer_slide_state, animate_pane_reveal,
};
use crate::components::pill_group::pill_group;
use crate::components::scrollbar::with_vertical_scrollbar;
use crate::components::svg_icon::{IconKind, render_icon};
use crate::controller::{ActivePopover, PlaylistTab};
use crate::playlist::chapters_tab::render_chapters_tab;
use crate::playlist::compact_row::render_compact_row;
use crate::playlist::menus::render_playlist_toolbar;
use crate::playlist::recent_groups::render_recent_groups;
use crate::playlist::thumb_row::render_thumb_row;
use gpui::StatefulInteractiveElement as _;
use candy_core::playlist::filter::PlaylistWatchFilter;
use candy_core::playlist::sort::PlaylistSortMode;
use candy_core::state::LoopMode;
use gpui::{
    Animation, AnimationExt as _, AnyElement, Context, InteractiveElement, IntoElement,
    MouseButton, ParentElement, SharedString, Styled, div, ease_out_quint, px, rgba,
};
use std::time::{Duration, Instant};

pub fn loop_mode_i18n_key(mode: LoopMode) -> &'static str {
    match mode {
        LoopMode::Sequential => "loop_sequential",
        LoopMode::LoopPlaylist => "loop_playlist",
        LoopMode::LoopSingle => "loop_single",
        LoopMode::Shuffle => "loop_shuffle",
        LoopMode::PauseAfterCurrent => "loop_pause_after",
    }
}

pub fn loop_mode_meta(mode: LoopMode) -> (IconKind, &'static str) {
    match mode {
        LoopMode::Sequential => (IconKind::ListOrdered, "顺序连播"),
        LoopMode::LoopPlaylist => (IconKind::Repeat, "列表循环"),
        LoopMode::LoopSingle => (IconKind::RepeatOne, "单集循环"),
        LoopMode::Shuffle => (IconKind::Shuffle, "随机播放"),
        LoopMode::PauseAfterCurrent => (IconKind::PauseCircle, "播完暂停"),
    }
}

/// Shared floating Play Mode (`LoopMode`) popover used by both the full Playlist Drawer and the Mini Playlist Dock.
#[allow(clippy::too_many_arguments)]
pub fn render_loop_mode_popover(
    shell: &PlayerShell,
    popover_id: &'static str,
    anim_id: &'static str,
    top_px: f32,
    right_px: f32,
    width_px: f32,
    row_height_px: f32,
    icon_size_px: f32,
    is_mini: bool,
    cx: &mut Context<PlayerShell>,
) -> AnyElement {
    let ctrl = &shell.ctrl;
    let tokens = ctrl.tokens();
    let modes = [
        LoopMode::Sequential,
        LoopMode::LoopPlaylist,
        LoopMode::LoopSingle,
        LoopMode::Shuffle,
        LoopMode::PauseAfterCurrent,
    ];
    let mut menu = div()
        .id(popover_id)
        .absolute()
        .right(px(right_px))
        .w(px(width_px))
        .p(px(if is_mini { 4.0 } else { 5.0 }))
        .rounded(px(if is_mini { 10.0 } else { 12.0 }))
        .border_1()
        .border_color(tokens.border_modal)
        .bg(tokens.l3_modal)
        .flex()
        .flex_col()
        .gap(px(if is_mini { 1.0 } else { 2.0 }))
        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
        .on_mouse_up(MouseButton::Left, |_, _, cx| cx.stop_propagation());

    for (idx, mode) in modes.into_iter().enumerate() {
        let (icon, _) = loop_mode_meta(mode);
        let mode_key = loop_mode_i18n_key(mode);
        let label = ctrl.i18n.tr(mode_key).to_string();
        let active = ctrl.loop_mode == mode;
        let fg = if active {
            tokens.accent_primary_hover
        } else {
            tokens.fg_primary
        };
        menu = menu.child(
            div()
                .id(SharedString::from(format!("{popover_id}-opt-{idx}")))
                .w_full()
                .h(px(row_height_px))
                .px(px(if is_mini { 8.0 } else { 9.0 }))
                .rounded(px(if is_mini { 6.0 } else { 8.0 }))
                .bg(if active {
                    tokens.selected_row_bg
                } else {
                    rgba(0x00000000)
                })
                .flex()
                .items_center()
                .justify_between()
                .cursor_pointer()
                .hover(|s| {
                    if active {
                        s
                    } else {
                        s.bg(tokens.control_hover)
                    }
                })
                .active(|s| s.bg(tokens.row_pressed))
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(move |this, _, _, cx| {
                        cx.stop_propagation();
                        this.ctrl.loop_mode = mode;
                        if is_mini {
                            this.ctrl.mini_loop_menu_open = false;
                        } else {
                            this.ctrl.playlist_loop_menu_open = false;
                            let mode_lbl = this.ctrl.i18n.tr(mode_key);
                            let msg = this
                                .ctrl
                                .i18n
                                .tr_fmt("hud_loop_mode_fmt", &[("mode", mode_lbl)]);
                            this.ctrl.show_hud(msg, None, false);
                        }
                        cx.notify();
                    }),
                )
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(8.0))
                        .text_size(px(if is_mini { 11.0 } else { 12.0 }))
                        .font_weight(if active {
                            gpui::FontWeight::SEMIBOLD
                        } else {
                            gpui::FontWeight::NORMAL
                        })
                        .text_color(fg)
                        .child(render_icon(icon, icon_size_px, fg))
                        .child(label),
                )
                .children(active.then(|| {
                    render_icon(
                        IconKind::Check,
                        if is_mini { 13.5 } else { 14.0 },
                        tokens.accent_primary,
                    )
                })),
        );
    }
    animate_card_drop(anim_id, top_px, menu)
}

pub fn render_playlist_drawer(
    shell: &PlayerShell,
    cx: &mut Context<PlayerShell>,
) -> Option<AnyElement> {
    let is_closing = shell.ctrl.is_popover_closing(ActivePopover::Playlist);
    if shell.ctrl.active_popover != Some(ActivePopover::Playlist) && !is_closing {
        return None;
    }
    let ctrl = &shell.ctrl;
    let tokens = ctrl.tokens();
    let has_chapters = !ctrl.snapshot.chapters.is_empty();
    let queue_lbl = ctrl.i18n.tr("playlist_queue_tab");
    let recent_lbl = ctrl.i18n.tr("recent");
    let chapters_lbl = ctrl.i18n.tr("chapters");
    let tab_opts: Vec<(PlaylistTab, &str)> = if has_chapters {
        vec![
            (PlaylistTab::Queue, queue_lbl),
            (PlaylistTab::Recent, recent_lbl),
            (PlaylistTab::Chapters, chapters_lbl),
        ]
    } else {
        vec![
            (PlaylistTab::Queue, queue_lbl),
            (PlaylistTab::Recent, recent_lbl),
        ]
    };

    let active_path = ctrl
        .snapshot
        .media_path
        .as_ref()
        .map(|p| p.to_string_lossy().into_owned())
        .unwrap_or_default();

    let content = match ctrl.playlist_tab {
        PlaylistTab::Queue => {
            if ctrl.playlist_items.is_empty() {
                // 0-item empty state hides meaningless sort/filter toolbar (user_global Iron Law #5)
                let net_shortcut = if cfg!(target_os = "macos") {
                    "⌘U"
                } else {
                    "Ctrl+U"
                };
                div()
                    .flex_1()
                    .px(px(16.0))
                    .py(px(12.0))
                    .flex()
                    .flex_col()
                    .items_center()
                    .justify_center()
                    .gap(px(18.0))
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .items_center()
                            .gap(px(10.0))
                            .child(
                                div()
                                    .w(px(54.0))
                                    .h(px(54.0))
                                    .rounded(px(16.0))
                                    .border_1()
                                    .border_color(tokens.border_subtle)
                                    .bg(tokens.pill_track)
                                    .flex()
                                    .items_center()
                                    .justify_center()
                                    .child(render_icon(
                                        IconKind::Playlist,
                                        22.0,
                                        tokens.accent_primary,
                                    )),
                            )
                            .child(
                                div()
                                    .flex()
                                    .flex_col()
                                    .items_center()
                                    .gap(px(4.0))
                                    .child(
                                        div()
                                            .text_size(px(14.0))
                                            .font_weight(gpui::FontWeight::SEMIBOLD)
                                            .text_color(tokens.fg_primary)
                                            .child(ctrl.i18n.tr("playlist_empty_msg").to_string()),
                                    )
                                    .child(
                                        div()
                                            .max_w(px(236.0))
                                            .text_center()
                                            .text_size(px(11.5))
                                            .text_color(tokens.fg_muted)
                                            .child(ctrl.i18n.tr("playlist_empty_hint").to_string()),
                                    ),
                            ),
                    )
                    .child(
                        div()
                            .w_full()
                            .max_w(px(268.0))
                            .flex()
                            .flex_col()
                            .gap(px(10.0))
                            .child(
                                div()
                                    .w_full()
                                    .flex()
                                    .items_center()
                                    .gap(px(8.0))
                                    .child(
                                        div()
                                            .id("pl-empty-add-btn")
                                            .flex_1()
                                            .h(px(36.0))
                                            .px(px(10.0))
                                            .rounded(px(10.0))
                                            .bg(tokens.accent_primary)
                                            .hover(|s| s.bg(tokens.accent_primary_hover))
                                            .active(|s| s.bg(tokens.accent_primary))
                                            .flex()
                                            .items_center()
                                            .justify_center()
                                            .gap(px(6.0))
                                            .cursor_pointer()
                                            .on_mouse_down(
                                                MouseButton::Left,
                                                cx.listener(|this, _, _, cx| {
                                                    cx.stop_propagation();
                                                    this.open_files_async(cx);
                                                }),
                                            )
                                            .child(render_icon(
                                                IconKind::Plus,
                                                13.0,
                                                tokens.fg_inverse,
                                            ))
                                            .child(
                                                div()
                                                    .overflow_hidden()
                                                    .whitespace_nowrap()
                                                    .text_ellipsis()
                                                    .text_size(px(12.5))
                                                    .font_weight(gpui::FontWeight::MEDIUM)
                                                    .text_color(tokens.fg_inverse)
                                                    .child(
                                                        ctrl.i18n
                                                            .tr("playlist_add_files")
                                                            .to_string(),
                                                    ),
                                            ),
                                    )
                                    .child(
                                        div()
                                            .id("pl-empty-add-folder-btn")
                                            .flex_1()
                                            .h(px(36.0))
                                            .px(px(10.0))
                                            .rounded(px(10.0))
                                            .border_1()
                                            .border_color(tokens.border_control)
                                            .bg(tokens.control_fill)
                                            .hover(|s| {
                                                s.bg(tokens.control_hover)
                                                    .border_color(tokens.focus_ring)
                                            })
                                            .active(|s| s.bg(tokens.row_pressed))
                                            .flex()
                                            .items_center()
                                            .justify_center()
                                            .gap(px(6.0))
                                            .cursor_pointer()
                                            .on_mouse_down(
                                                MouseButton::Left,
                                                cx.listener(|this, _, _, cx| {
                                                    cx.stop_propagation();
                                                    this.open_folder_async(cx);
                                                }),
                                            )
                                            .child(render_icon(
                                                IconKind::Folder,
                                                13.5,
                                                tokens.fg_secondary,
                                            ))
                                            .child(
                                                div()
                                                    .overflow_hidden()
                                                    .whitespace_nowrap()
                                                    .text_ellipsis()
                                                    .text_size(px(12.5))
                                                    .font_weight(gpui::FontWeight::MEDIUM)
                                                    .text_color(tokens.fg_primary)
                                                    .child(
                                                        ctrl.i18n
                                                            .tr("playlist_add_folder")
                                                            .to_string(),
                                                    ),
                                            ),
                                    ),
                            )
                            .child(
                                div()
                                    .w_full()
                                    .p(px(4.0))
                                    .rounded(px(11.0))
                                    .border_1()
                                    .border_color(tokens.border_subtle)
                                    .bg(tokens.pill_track)
                                    .flex()
                                    .flex_col()
                                    .gap(px(2.0))
                                    .child(empty_source_row(
                                        "pl-empty-open-url-btn",
                                        IconKind::TabLink,
                                        ctrl.i18n.tr("open_url_nas"),
                                        net_shortcut,
                                        tokens,
                                        cx.listener(|this, _, _, cx| {
                                            cx.stop_propagation();
                                            this.ctrl.toggle_popover(ActivePopover::OpenUrl);
                                            cx.notify();
                                        }),
                                    ))
                                    .child(empty_source_row(
                                        "pl-empty-import-list-btn",
                                        IconKind::ListOrdered,
                                        ctrl.i18n.tr("playlist_import_list"),
                                        ".m3u8",
                                        tokens,
                                        cx.listener(|this, _, _, cx| {
                                            cx.stop_propagation();
                                            this.import_playlist_async(cx);
                                        }),
                                    )),
                            ),
                    )
                    .into_any_element()
            } else {
                let filtered = ctrl
                    .playlist_filter
                    .filter_items_with_watched(&ctrl.playlist_items, &ctrl.watched_paths);
                let mut list = div()
                    .id("playlist-queue-scroll")
                    .size_full()
                    .pr(px(8.0))
                    .flex()
                    .flex_col()
                    .gap(px(4.0));

                if filtered.is_empty() {
                    list = list.child(
                        div()
                            .py(px(32.0))
                            .flex()
                            .flex_col()
                            .items_center()
                            .gap(px(10.0))
                            .child(
                                div()
                                    .text_center()
                                    .text_size(px(12.0))
                                    .text_color(tokens.fg_muted)
                                    .child(ctrl.i18n.tr("playlist_no_match").to_string()),
                            )
                            .child(secondary_button(
                                "pl-filter-reset-empty-btn",
                                ctrl.i18n.tr("playlist_reset_filter"),
                                tokens,
                                false,
                                false,
                                cx.listener(|this, _, _, cx| {
                                    this.ctrl.playlist_filter = Default::default();
                                    this.ctrl.set_playlist_search_open(false);
                                    cx.notify();
                                }),
                            )),
                    );
                } else {
                    let show_checkbox =
                        ctrl.playlist_select_mode || !ctrl.playlist_selected.is_empty();
                    let visible_paths = std::sync::Arc::new(
                        filtered.iter().map(|i| i.path.clone()).collect::<Vec<_>>(),
                    );
                    let total_filtered = filtered.len();
                    let row_stride = if ctrl.settings.general.playlist_thumbnail_view {
                        63.0f32
                    } else {
                        42.0f32
                    };
                    let raw_scroll_top =
                        (-f32::from(ctrl.scrolls.playlist_queue.offset().y)).max(0.0);
                    let viewport_h =
                        f32::from(ctrl.scrolls.playlist_queue.bounds().size.height).max(320.0);
                    let total_content_h = (total_filtered as f32) * row_stride;
                    let max_scroll = (total_content_h - viewport_h).max(0.0);
                    let scroll_top = raw_scroll_top.clamp(0.0, max_scroll);
                    if raw_scroll_top > max_scroll + 1.0 {
                        ctrl.scrolls
                            .playlist_queue
                            .set_offset(gpui::point(px(0.0), px(-scroll_top)));
                    }
                    let overscan = 5usize;
                    let start_idx = ((scroll_top / row_stride).floor() as usize)
                        .saturating_sub(overscan)
                        .min(total_filtered);
                    let visible_count =
                        (viewport_h / row_stride).ceil() as usize + overscan * 2 + 2;
                    let end_idx = (start_idx + visible_count).min(total_filtered);

                    if start_idx > 0 {
                        let top_h = ((start_idx as f32) * row_stride - 4.0).max(0.0);
                        list = list.child(div().w_full().h(px(top_h)).flex_shrink_0());
                    }

                    let square_audio_mode = ctrl.playlist_filter.media_type
                        == candy_core::playlist::filter::PlaylistTypeFilter::AudioOnlySkipVideo
                        || (!filtered.is_empty()
                            && filtered
                                .iter()
                                .all(|it| it.media_kind == candy_core::state::MediaKind::Audio));

                    let multi_drag_payload = (ctrl.playlist_selected.len() > 1).then(|| {
                        let paths: Vec<String> = ctrl
                            .playlist_items
                            .iter()
                            .filter(|i| ctrl.playlist_selected.contains(&i.path))
                            .map(|i| i.path.clone())
                            .collect();
                        let n_s = paths.len().to_string();
                        crate::playlist::DragPlaylistPayload {
                            paths,
                            label: ctrl.i18n.tr_fmt("pl_move_n_fmt", &[("n", &n_s)]),
                        }
                    });

                    for (idx, item) in filtered
                        .into_iter()
                        .enumerate()
                        .skip(start_idx)
                        .take(end_idx.saturating_sub(start_idx))
                    {
                        let is_cur = item.path == active_path;
                        let is_sel = ctrl.playlist_selected.contains(&item.path);
                        let drag_payload = if is_sel
                            && let Some(multi) = &multi_drag_payload
                        {
                            multi.clone()
                        } else {
                            crate::playlist::DragPlaylistPayload {
                                paths: vec![item.path.clone()],
                                label: ctrl
                                    .i18n
                                    .tr_fmt("pl_move_one_fmt", &[("title", &item.title)]),
                            }
                        };
                        let thumb = ctrl
                            .playlist_thumbs
                            .get(&item.path)
                            .and_then(|opt| opt.clone());
                        let row = if ctrl.settings.general.playlist_thumbnail_view {
                            render_thumb_row(
                                idx,
                                item,
                                is_cur,
                                is_sel,
                                show_checkbox,
                                square_audio_mode,
                                std::sync::Arc::clone(&visible_paths),
                                drag_payload,
                                thumb,
                                tokens,
                                cx,
                            )
                        } else {
                            render_compact_row(
                                idx,
                                item,
                                is_cur,
                                is_sel,
                                show_checkbox,
                                std::sync::Arc::clone(&visible_paths),
                                drag_payload,
                                tokens,
                                cx,
                            )
                        };
                        list = list.child(row);
                    }

                    if end_idx < total_filtered {
                        let bot_h =
                            (((total_filtered - end_idx) as f32) * row_stride - 4.0).max(0.0);
                        list = list.child(div().w_full().h(px(bot_h)).flex_shrink_0());
                    }
                }

                let scroll_list = with_vertical_scrollbar(
                    "pl-queue-scrollbar",
                    list,
                    &ctrl.scrolls.playlist_queue,
                    ctrl,
                    cx,
                );

                let is_search_closing = ctrl.is_playlist_search_closing();
                let search_bar = (ctrl.playlist_search_open || is_search_closing).then(|| {
                    let has_q = !ctrl.playlist_filter.query.is_empty();
                    let q_display = if has_q {
                        ctrl.playlist_filter.query.clone()
                    } else {
                        ctrl.i18n.tr("pl_search_placeholder").to_string()
                    };
                    let search_anim_id = SharedString::from(format!(
                        "pl-search-bar-{}-{}",
                        if is_search_closing { "out" } else { "in" },
                        ctrl.playlist_search_seq
                    ));
                    div()
                        .w_full()
                        .overflow_hidden()
                        .child(
                            div()
                                .w_full()
                                .h(px(30.0))
                                .px(px(9.0))
                                .rounded(px(8.0))
                                .border_1()
                                .border_color(if has_q {
                                    tokens.selected_row_border
                                } else {
                                    tokens.border_control
                                })
                                .bg(tokens.control_fill)
                                .flex()
                                .items_center()
                                .justify_between()
                                .gap(px(6.0))
                                .child(
                                    div()
                                        .flex_1()
                                        .overflow_hidden()
                                        .flex()
                                        .items_center()
                                        .gap(px(6.0))
                                        .child(render_icon(IconKind::Search, 12.5, tokens.fg_muted))
                                        .child(
                                            div()
                                                .flex_1()
                                                .overflow_hidden()
                                                .whitespace_nowrap()
                                                .text_ellipsis()
                                                .text_size(px(12.0))
                                                .text_color(if has_q {
                                                    tokens.fg_primary
                                                } else {
                                                    tokens.fg_muted
                                                })
                                                .child(q_display),
                                        ),
                                )
                                .child(icon_button(
                                    "pl-search-clear-btn",
                                    IconKind::Close,
                                    20.0,
                                    10.0,
                                    tokens,
                                    false,
                                    false,
                                    cx.listener(|this, _, _, cx| {
                                        cx.stop_propagation();
                                        if this.ctrl.playlist_filter.query.is_empty() {
                                            this.ctrl.set_playlist_search_open(false);
                                        } else {
                                            this.ctrl.playlist_filter.query.clear();
                                        }
                                        cx.notify();
                                    }),
                                )),
                        )
                        .with_animation(
                            search_anim_id,
                            Animation::new(crate::components::motion::motion_duration(165))
                                .with_easing(ease_out_quint()),
                            move |el, t| {
                                let k = if is_search_closing {
                                    (1.0 - t).max(0.0)
                                } else {
                                    t
                                };
                                el.h(px(30.0 * k)).mb(px(8.0 * k)).opacity(k)
                            },
                        )
                });

                div()
                    .flex_1()
                    .min_h(px(0.0))
                    .flex()
                    .flex_col()
                    .children(search_bar)
                    .child(
                        div()
                            .flex_1()
                            .min_h(px(0.0))
                            .flex()
                            .flex_col()
                            .gap(px(8.0))
                            .child(render_playlist_toolbar(shell, cx))
                            .child(div().flex_1().min_h(px(0.0)).child(scroll_list)),
                    )
                    .into_any_element()
            }
        }
        PlaylistTab::Recent => render_recent_groups(shell, cx),
        PlaylistTab::Chapters => render_chapters_tab(shell, cx),
    };

    let (cur_loop_icon, _) = loop_mode_meta(ctrl.loop_mode);

    let loop_popover = ctrl.playlist_loop_menu_open.then(|| {
        render_loop_mode_popover(
            shell,
            "pl-loop-mode-popover",
            "pl-loop-pop-anim",
            44.0,
            12.0,
            192.0,
            30.0,
            15.5,
            false,
            cx,
        )
    });

    let filter_popover = ctrl.playlist_filter_menu_open.then(|| {
        let sorts = [
            (PlaylistSortMode::NaturalNameAsc, "pl_sort_name_asc"),
            (PlaylistSortMode::NaturalNameDesc, "pl_sort_name_desc"),
            (PlaylistSortMode::DurationDesc, "pl_sort_duration_desc"),
            (PlaylistSortMode::AddedOrder, "pl_sort_added"),
        ];
        let watches = [
            (PlaylistWatchFilter::All, "pl_watch_all"),
            (PlaylistWatchFilter::Unwatched, "pl_watch_unwatched"),
            (PlaylistWatchFilter::Watched, "pl_watch_watched"),
        ];
        let mut menu = div()
            .id("pl-filter-sort-popover")
            .absolute()
            .right(px(40.0))
            .w(px(164.0))
            .p(px(5.0))
            .rounded(px(12.0))
            .border_1()
            .border_color(tokens.border_modal)
            .bg(tokens.l3_modal)
            .flex()
            .flex_col()
            .gap(px(2.0))
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .on_mouse_up(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .child(
                div()
                    .px(px(8.0))
                    .py(px(3.0))
                    .text_size(px(11.0))
                    .text_color(tokens.fg_muted)
                    .child(ctrl.i18n.tr("pl_sort_by").to_string()),
            );
        for (idx, (mode, label_key)) in sorts.into_iter().enumerate() {
            let active = ctrl.playlist_sort == mode;
            let label = ctrl.i18n.tr(label_key).to_string();
            menu = menu.child(
                div()
                    .id(SharedString::from(format!("pl-sort-opt-{idx}")))
                    .w_full()
                    .h(px(30.0))
                    .px(px(10.0))
                    .rounded(px(7.0))
                    .bg(if active { tokens.selected_row_bg } else { rgba(0x00000000) })
                    .flex()
                    .items_center()
                    .justify_between()
                    .cursor_pointer()
                    .hover(|s| if active { s } else { s.bg(tokens.control_hover) })
                    .active(|s| s.bg(tokens.row_pressed))
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(move |this, _, _, cx| {
                            cx.stop_propagation();
                            this.ctrl.playlist_sort = mode;
                            candy_core::playlist::sort::sort_playlist_items(
                                &mut this.ctrl.playlist_items,
                                mode,
                            );
                            let _ = this.ctrl.playlist_repo.replace_all(&this.ctrl.playlist_items);
                            this.ctrl.playlist_filter_menu_open = false;
                            let m = this.ctrl.i18n.tr(label_key);
                            let msg = this.ctrl.i18n.tr_fmt("hud_pl_sort_fmt", &[("mode", m)]);
                            this.ctrl.show_hud(msg, None, false);
                            cx.notify();
                        }),
                    )
                    .child(
                        div()
                            .text_size(px(12.0))
                            .text_color(if active {
                                tokens.accent_primary_hover
                            } else {
                                tokens.fg_primary
                            })
                            .child(label),
                    )
                    .children(active.then(|| render_icon(IconKind::Check, 12.5, tokens.accent_primary))),
            );
        }
        menu = menu
            .child(div().h(px(1.0)).my(px(3.0)).mx(px(6.0)).bg(tokens.border_subtle))
            .child(
                div()
                    .px(px(8.0))
                    .py(px(3.0))
                    .text_size(px(11.0))
                    .text_color(tokens.fg_muted)
                    .child(ctrl.i18n.tr("pl_watch_state").to_string()),
            );
        for (idx, (wf, label_key)) in watches.into_iter().enumerate() {
            let active = ctrl.playlist_filter.watch_status == wf;
            let label = ctrl.i18n.tr(label_key).to_string();
            menu = menu.child(
                div()
                    .id(SharedString::from(format!("pl-watch-opt-{idx}")))
                    .w_full()
                    .h(px(30.0))
                    .px(px(10.0))
                    .rounded(px(7.0))
                    .bg(if active { tokens.selected_row_bg } else { rgba(0x00000000) })
                    .flex()
                    .items_center()
                    .justify_between()
                    .cursor_pointer()
                    .hover(|s| if active { s } else { s.bg(tokens.control_hover) })
                    .active(|s| s.bg(tokens.row_pressed))
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(move |this, _, _, cx| {
                            cx.stop_propagation();
                            this.ctrl.refresh_recent_groups_if_dirty();
                            this.ctrl.playlist_filter.watch_status = wf;
                            this.ctrl.playlist_filter_menu_open = false;
                            cx.notify();
                        }),
                    )
                    .child(
                        div()
                            .text_size(px(12.0))
                            .text_color(if active {
                                tokens.accent_primary_hover
                            } else {
                                tokens.fg_primary
                            })
                            .child(label),
                    )
                    .children(active.then(|| render_icon(IconKind::Check, 12.5, tokens.accent_primary))),
            );
        }
        let pop_top = if ctrl.playlist_search_open { 120.0 } else { 82.0 };
        animate_card_drop("pl-filter-pop-anim", pop_top, menu)
    });

    let more_popover = ctrl.playlist_more_menu_open.then(|| {
        let awaiting_clear = ctrl
            .playlist_clear_confirm_until
            .is_some_and(|u| Instant::now() < u);
        let empty_list = ctrl.playlist_items.is_empty();
        let menu = div()
            .id("pl-more-actions-popover")
            .absolute()
            .right(px(12.0))
            .w(px(216.0))
            .p(px(5.0))
            .rounded(px(12.0))
            .border_1()
            .border_color(tokens.border_modal)
            .bg(tokens.l3_modal)
            .flex()
            .flex_col()
            .gap(px(2.0))
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .on_mouse_up(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .child(more_menu_row(
                "pl-act-add-files",
                ctrl.i18n.tr("ctx_open_file_dots"),
                false,
                false,
                tokens,
                cx.listener(|this, _, _, cx| {
                    cx.stop_propagation();
                    this.ctrl.playlist_more_menu_open = false;
                    this.open_files_async(cx);
                    cx.notify();
                }),
            ))
            .child(more_menu_row(
                "pl-act-add-dir",
                ctrl.i18n.tr("ctx_open_folder_dots"),
                false,
                false,
                tokens,
                cx.listener(|this, _, _, cx| {
                    cx.stop_propagation();
                    this.ctrl.playlist_more_menu_open = false;
                    this.open_folder_async(cx);
                    cx.notify();
                }),
            ))
            .child(div().h(px(1.0)).my(px(3.0)).mx(px(6.0)).bg(tokens.border_subtle))
            .child(more_menu_row(
                "pl-act-import",
                ctrl.i18n.tr("pl_import_m3u8"),
                false,
                false,
                tokens,
                cx.listener(|this, _, _, cx| {
                    cx.stop_propagation();
                    this.ctrl.playlist_more_menu_open = false;
                    this.import_playlist_async(cx);
                    cx.notify();
                }),
            ))
            .child(more_menu_row(
                "pl-act-export",
                ctrl.i18n.tr("pl_export_m3u8"),
                false,
                empty_list,
                tokens,
                cx.listener(|this, _, _, cx| {
                    cx.stop_propagation();
                    this.ctrl.playlist_more_menu_open = false;
                    this.export_playlist_async(cx);
                    cx.notify();
                }),
            ))
            .child(div().h(px(1.0)).my(px(3.0)).mx(px(6.0)).bg(tokens.border_subtle))
            .child(more_menu_row(
                "pl-act-prune",
                ctrl.i18n.tr("pl_prune_missing"),
                false,
                empty_list,
                tokens,
                cx.listener(|this, _, _, cx| {
                    cx.stop_propagation();
                    this.ctrl.playlist_more_menu_open = false;
                    this.ctrl.prune_invalid_playlist_items();
                    cx.notify();
                }),
            ))
            .child(more_menu_row(
                "pl-act-clear",
                if awaiting_clear {
                    ctrl.i18n.tr("pl_clear_confirm")
                } else {
                    ctrl.i18n.tr("pl_clear_all")
                },
                awaiting_clear,
                empty_list,
                tokens,
                cx.listener(|this, _, _, cx| {
                    cx.stop_propagation();
                    let now = Instant::now();
                    if this
                        .ctrl
                        .playlist_clear_confirm_until
                        .is_some_and(|u| now < u)
                    {
                        this.ctrl.playlist_more_menu_open = false;
                        this.ctrl.clear_entire_playlist();
                    } else {
                        this.ctrl.playlist_clear_confirm_until =
                            Some(now + Duration::from_secs(3));
                    }
                    cx.notify();
                }),
            ));
        let pop_top = if ctrl.playlist_search_open { 120.0 } else { 82.0 };
        animate_card_drop("pl-more-pop-anim", pop_top, menu)
    });

    Some(animate_drawer_slide_state(
        if is_closing { "playlist-drawer-exit" } else { "playlist-drawer-slide" },
        16.0,
        is_closing,
        div()
            .id("playlist-drawer")
            .absolute()
            .right(px(16.0))
            .top(px(48.0))
            .bottom(px(90.0))
            .w(px(340.0))
            .p(px(12.0))
            .rounded(px(16.0))
            .border_1()
            .border_color(tokens.border_glass)
            .bg(tokens.l2_popover)
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|this, _, _, cx| {
                    cx.stop_propagation();
                    let mut changed = false;
                    if this.ctrl.playlist_loop_menu_open {
                        this.ctrl.playlist_loop_menu_open = false;
                        changed = true;
                    }
                    if this.ctrl.playlist_filter_menu_open {
                        this.ctrl.playlist_filter_menu_open = false;
                        changed = true;
                    }
                    if this.ctrl.playlist_more_menu_open {
                        this.ctrl.playlist_more_menu_open = false;
                        changed = true;
                    }
                    if this.ctrl.playlist_row_menu.take().is_some() {
                        changed = true;
                    }
                    if changed {
                        cx.notify();
                    }
                }),
            )
            .flex()
            .flex_col()
            .gap(px(10.0))
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .child(pill_group(
                        "pl-top-tabs",
                        &tab_opts,
                        ctrl.playlist_tab,
                        tokens,
                        cx.listener(|this, &tab, _, cx| {
                            this.ctrl.playlist_tab = tab;
                            this.ctrl.playlist_loop_menu_open = false;
                            this.ctrl
                                .scrolls
                                .playlist_queue
                                .set_offset(gpui::point(px(0.0), px(0.0)));
                            if tab == PlaylistTab::Recent {
                                this.ctrl.refresh_recent_groups_if_dirty();
                            }
                            cx.notify();
                        }),
                    ))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(2.0))
                            .children(
                                (ctrl.playlist_tab == PlaylistTab::Queue
                                    && !ctrl.playlist_items.is_empty())
                                .then(|| {
                                    with_tip(
                                        "pl-search-toggle",
                                    ctrl.i18n.tr("pl_tip_search").into(),
                                    Some(if cfg!(target_os = "macos") { "Cmd+F" } else { "Ctrl+F" }),
                                    true,
                                    icon_button(
                                        "pl-search-toggle",
                                        IconKind::Search,
                                        26.0,
                                        15.0,
                                        tokens,
                                        ctrl.playlist_search_open
                                            || !ctrl.playlist_filter.query.is_empty(),
                                        false,
                                        cx.listener(|this, _, _, cx| {
                                            cx.stop_propagation();
                                            this.ctrl.playlist_loop_menu_open = false;
                                            this.ctrl.playlist_filter_menu_open = false;
                                            this.ctrl.playlist_more_menu_open = false;
                                            let next = !this.ctrl.playlist_search_open;
                                            this.ctrl.set_playlist_search_open(next);
                                            cx.notify();
                                        }),
                                    ),
                                    cx,
                                )
                            }))
                            .children((ctrl.playlist_tab == PlaylistTab::Queue).then(|| {
                                with_tip(
                                    "pl-layout-toggle",
                                    if ctrl.settings.general.playlist_thumbnail_view {
                                        ctrl.i18n.tr("pl_tip_compact").into()
                                    } else {
                                        ctrl.i18n.tr("pl_tip_thumbs").into()
                                    },
                                    None,
                                    true,
                                    icon_button(
                                        "pl-layout-toggle",
                                        if ctrl.settings.general.playlist_thumbnail_view {
                                            IconKind::ViewThumb
                                        } else {
                                            IconKind::ViewCompact
                                        },
                                        26.0,
                                        15.0,
                                        tokens,
                                        ctrl.settings.general.playlist_thumbnail_view,
                                        false,
                                        cx.listener(|this, _, _, cx| {
                                            this.ctrl.playlist_loop_menu_open = false;
                                            this.ctrl.playlist_filter_menu_open = false;
                                            this.ctrl.playlist_more_menu_open = false;
                                            this.ctrl.settings.general.playlist_thumbnail_view =
                                                !this.ctrl.settings.general.playlist_thumbnail_view;
                                            let _ = this
                                                .ctrl
                                                .settings
                                                .save_atomic(&this.ctrl.paths.config_toml);
                                            cx.notify();
                                        }),
                                    ),
                                    cx,
                                )
                            }))
                            .children((ctrl.playlist_tab == PlaylistTab::Queue).then(|| {
                                let loop_lbl = ctrl.i18n.tr(loop_mode_i18n_key(ctrl.loop_mode));
                                with_tip(
                                    "pl-loop-toggle",
                                    ctrl.i18n
                                        .tr_fmt("hud_loop_mode_fmt", &[("mode", loop_lbl)]),
                                    None,
                                    true,
                                    icon_button(
                                        "pl-loop-toggle",
                                        cur_loop_icon,
                                        26.0,
                                        15.0,
                                        tokens,
                                        ctrl.playlist_loop_menu_open
                                            || ctrl.loop_mode != LoopMode::Sequential,
                                        false,
                                        cx.listener(|this, _, _, cx| {
                                            cx.stop_propagation();
                                            this.ctrl.playlist_filter_menu_open = false;
                                            this.ctrl.playlist_more_menu_open = false;
                                            this.ctrl.playlist_loop_menu_open =
                                                !this.ctrl.playlist_loop_menu_open;
                                            cx.notify();
                                        }),
                                    ),
                                    cx,
                                )
                            }))
                            .child(with_tip(
                                "pl-close-btn",
                                ctrl.i18n.tr("pl_tip_close").into(),
                                Some("Esc"),
                                true,
                                icon_button(
                                    "pl-close-btn",
                                    IconKind::Close,
                                    26.0,
                                    13.0,
                                    tokens,
                                    false,
                                    false,
                                    cx.listener(|this, _, _, cx| {
                                        this.ctrl.playlist_loop_menu_open = false;
                                        this.ctrl.playlist_filter_menu_open = false;
                                        this.ctrl.playlist_more_menu_open = false;
                                        this.ctrl.close_active_popover();
                                        cx.notify();
                                    }),
                                ),
                                cx,
                            )),
                    ),
            )
            .child(animate_pane_reveal(
                SharedString::from(format!(
                    "pl-tab-{}-{}",
                    ctrl.playlist_tab as usize, ctrl.settings.general.playlist_thumbnail_view as usize
                )),
                div().flex_1().min_h(px(0.0)).flex().flex_col().child(content),
            ))
            .children(loop_popover)
            .children(filter_popover)
            .children(more_popover),
    ))
}

fn more_menu_row(
    id: &'static str,
    label: impl Into<String>,
    amber: bool,
    disabled: bool,
    tokens: crate::theme::tokens::ThemeTokens,
    on_click: impl Fn(&gpui::MouseDownEvent, &mut gpui::Window, &mut gpui::App) + 'static,
) -> AnyElement {
    let mut el = div()
        .id(id)
        .w_full()
        .h(px(30.0))
        .px(px(10.0))
        .rounded(px(7.0))
        .flex()
        .items_center()
        .text_size(px(12.0))
        .text_color(if amber {
            tokens.accent_hdr
        } else {
            tokens.fg_primary
        })
        .child(
            div()
                .flex_1()
                .min_w(px(0.0))
                .overflow_hidden()
                .whitespace_nowrap()
                .text_ellipsis()
                .child(label.into()),
        );
    if disabled {
        el = el.opacity(0.35);
    } else {
        el = el
            .cursor_pointer()
            .hover(|s| s.bg(tokens.control_hover))
            .active(|s| s.bg(tokens.row_pressed))
            .on_mouse_down(MouseButton::Left, on_click);
    }
    el.into_any_element()
}

fn empty_source_row(
    id: &'static str,
    icon: IconKind,
    label: impl Into<String>,
    hint: &'static str,
    tokens: crate::theme::tokens::ThemeTokens,
    on_click: impl Fn(&gpui::MouseDownEvent, &mut gpui::Window, &mut gpui::App) + 'static,
) -> AnyElement {
    div()
        .id(id)
        .w_full()
        .h(px(32.0))
        .px(px(10.0))
        .rounded(px(8.0))
        .flex()
        .items_center()
        .gap(px(8.0))
        .cursor_pointer()
        .hover(|s| s.bg(tokens.control_hover))
        .active(|s| s.bg(tokens.row_pressed))
        .on_mouse_down(MouseButton::Left, on_click)
        .child(render_icon(icon, 13.5, tokens.fg_secondary))
        .child(
            div()
                .flex_1()
                .min_w(px(0.0))
                .overflow_hidden()
                .whitespace_nowrap()
                .text_ellipsis()
                .text_size(px(12.0))
                .text_color(tokens.fg_primary)
                .child(label.into()),
        )
        .child(
            div()
                .flex_shrink_0()
                .text_size(px(10.5))
                .text_color(tokens.fg_muted)
                .child(hint),
        )
        .into_any_element()
}

