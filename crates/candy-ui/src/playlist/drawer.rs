//! Right floating Playlist Drawer (`338px`), `[ 列表 | 最近 | 章节(动态) ]` tabs, and zero-item clean empty state.

use crate::app_shell::PlayerShell;
use crate::components::button::{icon_button, primary_button};
use crate::components::motion::animate_drawer_slide_state;
use crate::components::pill_group::pill_group;
use crate::components::scrollbar::with_vertical_scrollbar;
use crate::components::svg_icon::IconKind;
use crate::controller::{ActivePopover, PlaylistTab};
use crate::playlist::chapters_tab::render_chapters_tab;
use crate::playlist::compact_row::render_compact_row;
use crate::playlist::menus::render_playlist_toolbar;
use crate::playlist::recent_groups::render_recent_groups;
use crate::playlist::thumb_row::render_thumb_row;
use candy_core::state::LoopMode;
use gpui::{
    AnyElement, Context, InteractiveElement, IntoElement, MouseButton, ParentElement, Styled, div,
    px,
};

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
    let tab_opts: &[(PlaylistTab, &'static str)] = if has_chapters {
        &[
            (PlaylistTab::Queue, "列表"),
            (PlaylistTab::Recent, "最近"),
            (PlaylistTab::Chapters, "章节"),
        ]
    } else {
        &[(PlaylistTab::Queue, "列表"), (PlaylistTab::Recent, "最近")]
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
                div()
                    .flex_1()
                    .flex()
                    .flex_col()
                    .items_center()
                    .justify_center()
                    .gap(px(10.0))
                    .child(
                        div()
                            .text_size(px(13.0))
                            .text_color(tokens.fg_muted)
                            .child("播放列表为空"),
                    )
                    .child(primary_button(
                        "pl-empty-add-btn",
                        "添加文件",
                        tokens,
                        false,
                        cx.listener(|this, _, _, cx| {
                            this.open_files_async(cx);
                        }),
                    ))
                    .into_any_element()
            } else {
                let filtered = ctrl.playlist_filter.filter_items(&ctrl.playlist_items);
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
                            .text_center()
                            .text_size(px(12.0))
                            .text_color(tokens.fg_muted)
                            .child("未找到匹配项"),
                    );
                } else {
                    for (idx, item) in filtered.into_iter().enumerate() {
                        let is_cur = item.path == active_path;
                        let row = if ctrl.settings.general.playlist_thumbnail_view {
                            render_thumb_row(idx, item, is_cur, tokens, cx)
                        } else {
                            render_compact_row(idx, item, is_cur, tokens, cx)
                        };
                        list = list.child(row);
                    }
                }

                let scroll_list = with_vertical_scrollbar(
                    "pl-queue-scrollbar",
                    list,
                    &ctrl.scrolls.playlist_queue,
                    cx,
                );

                div()
                    .flex_1()
                    .min_h(px(0.0))
                    .flex()
                    .flex_col()
                    .gap(px(8.0))
                    .child(render_playlist_toolbar(shell, cx))
                    .child(div().flex_1().min_h(px(0.0)).child(scroll_list))
                    .into_any_element()
            }
        }
        PlaylistTab::Recent => render_recent_groups(shell, cx),
        PlaylistTab::Chapters => render_chapters_tab(shell, cx),
    };

    Some(animate_drawer_slide_state(
        if is_closing { "playlist-drawer-exit" } else { "playlist-drawer-slide" },
        16.0,
        is_closing,
        div()
            .id("playlist-drawer")
            .absolute()
            .right(px(16.0))
            .top(px(56.0))
            .bottom(px(104.0))
            .w(px(338.0))
            .min_h(px(360.0))
            .p(px(12.0))
            .rounded(px(16.0))
            .border_1()
            .border_color(tokens.border_glass)
            .bg(tokens.l2_popover)
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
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
                        tab_opts,
                        ctrl.playlist_tab,
                        tokens,
                        cx.listener(|this, &tab, _, cx| {
                            this.ctrl.playlist_tab = tab;
                            cx.notify();
                        }),
                    ))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(2.0))
                            .child(icon_button(
                                "pl-layout-toggle",
                                if ctrl.settings.general.playlist_thumbnail_view {
                                    IconKind::ViewThumb
                                } else {
                                    IconKind::ViewCompact
                                },
                                26.0,
                                14.0,
                                tokens,
                                ctrl.settings.general.playlist_thumbnail_view,
                                false,
                                cx.listener(|this, _, _, cx| {
                                    this.ctrl.settings.general.playlist_thumbnail_view =
                                        !this.ctrl.settings.general.playlist_thumbnail_view;
                                    let _ = this.ctrl.settings.save_atomic(&this.ctrl.paths.config_toml);
                                    cx.notify();
                                }),
                            ))
                            .child(icon_button(
                                "pl-loop-toggle",
                                IconKind::Repeat,
                                26.0,
                                14.0,
                                tokens,
                                ctrl.loop_mode != LoopMode::Sequential,
                                false,
                                cx.listener(|this, _, _, cx| {
                                    let (next, msg) = match this.ctrl.loop_mode {
                                        LoopMode::Sequential => (LoopMode::LoopPlaylist, "列表循环"),
                                        LoopMode::LoopPlaylist => (LoopMode::LoopSingle, "单集循环"),
                                        LoopMode::LoopSingle => (LoopMode::Shuffle, "随机播放"),
                                        LoopMode::Shuffle => (LoopMode::PauseAfterCurrent, "播完暂停"),
                                        LoopMode::PauseAfterCurrent => (LoopMode::Sequential, "顺序连播"),
                                    };
                                    this.ctrl.loop_mode = next;
                                    this.ctrl.show_hud(format!("播放顺序 · {msg}"), None, false);
                                    cx.notify();
                                }),
                            ))
                            .child(icon_button(
                                "pl-close-btn",
                                IconKind::Close,
                                26.0,
                                13.0,
                                tokens,
                                false,
                                false,
                                cx.listener(|this, _, _, cx| {
                                    this.ctrl.close_active_popover();
                                    cx.notify();
                                }),
                            )),
                    ),
            )
            .child(content),
    ))
}
