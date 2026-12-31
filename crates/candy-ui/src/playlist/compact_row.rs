//! `38px` single-line Compact Playlist Row with multi-select checkbox & native GPUI drag-to-reorder.

use crate::app_shell::PlayerShell;
use crate::controller::format_timecode;
use crate::playlist::{DragPlaylistPayload, playlist_row_frame};
use crate::theme::tokens::ThemeTokens;
use candy_core::storage::playlist_repo::PlaylistItem;
use gpui::{AnyElement, Context, IntoElement, ParentElement, SharedString, Styled, div, px};
use std::sync::Arc;

#[allow(clippy::too_many_arguments)]
pub fn render_compact_row(
    idx: usize,
    item: &PlaylistItem,
    is_active: bool,
    is_selected: bool,
    show_checkbox: bool,
    visible_paths: Arc<Vec<String>>,
    drag_payload: DragPlaylistPayload,
    tokens: ThemeTokens,
    cx: &mut Context<PlayerShell>,
) -> AnyElement {
    let title_w: usize = item
        .title
        .chars()
        .map(|c| if c.is_ascii() { 1 } else { 2 })
        .sum();
    let overflow_tip = (title_w > 30).then(|| item.title.clone());

    playlist_row_frame(
        SharedString::from(format!("pl-compact-row-{idx}")),
        SharedString::from(format!("pl-compact-tip-{idx}")),
        38.0,
        8.0,
        &item.path,
        overflow_tip,
        is_active,
        is_selected,
        show_checkbox,
        visible_paths,
        drag_payload,
        tokens,
        cx,
    )
    .px(px(10.0))
    .justify_between()
    .child(
        div()
            .w(px(22.0))
            .flex_shrink_0()
            .text_size(px(11.0))
            .text_color(if is_active {
                tokens.accent_primary
            } else {
                tokens.fg_muted
            })
            .child(format!("{:02}", idx + 1)),
    )
    .child(
        div()
            .flex_1()
            .overflow_hidden()
            .whitespace_nowrap()
            .text_ellipsis()
            .text_size(px(12.0))
            .text_color(tokens.fg_primary)
            .child(item.title.clone()),
    )
    .child(
        div()
            .flex_shrink_0()
            .whitespace_nowrap()
            .text_size(px(11.0))
            .text_color(tokens.fg_muted)
            .child(if item.duration_sec > 0.5 {
                format_timecode(item.duration_sec, false)
            } else {
                item.format_tags.clone()
            }),
    )
    .into_any_element()
}
