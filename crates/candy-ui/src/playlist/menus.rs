//! Playlist filter, natural sort, multi-format import/export, and invalid-item cleanup toolbar.

use crate::app_shell::PlayerShell;
use crate::components::button::secondary_button;
use crate::components::pill_group::pill_group;
use candy_core::playlist::filter::PlaylistTypeFilter;
use gpui::{AnyElement, Context, IntoElement, ParentElement, Styled, div, px};

pub fn render_playlist_toolbar(
    shell: &PlayerShell,
    cx: &mut Context<PlayerShell>,
) -> AnyElement {
    let ctrl = &shell.ctrl;
    let tokens = ctrl.tokens();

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
                        .text_size(px(11.0))
                        .text_color(tokens.fg_muted)
                        .child(format!("{} 项", ctrl.playlist_items.len())),
                ),
        )
        .child(
            div()
                .flex()
                .items_center()
                .gap(px(6.0))
                .child(secondary_button(
                    "pl-import-btn",
                    "导入",
                    tokens,
                    false,
                    false,
                    cx.listener(|this, _, _, cx| {
                        this.import_playlist_async(cx);
                    }),
                ))
                .child(secondary_button(
                    "pl-export-btn",
                    "导出 .m3u8",
                    tokens,
                    false,
                    false,
                    cx.listener(|this, _, _, cx| {
                        this.export_playlist_async(cx);
                    }),
                ))
                .child(secondary_button(
                    "pl-clean-btn",
                    "清除失效项",
                    tokens,
                    false,
                    false,
                    cx.listener(|this, _, _, cx| {
                        this.ctrl.prune_invalid_playlist_items();
                        cx.notify();
                    }),
                )),
        )
        .into_any_element()
}
