//! `38px` single-line Compact Playlist Row with tabular index slot.

use crate::app_shell::PlayerShell;
use crate::controller::format_timecode;
use crate::theme::tokens::ThemeTokens;
use candy_core::storage::playlist_repo::PlaylistItem;
use gpui::{
    AnyElement, Context, InteractiveElement, IntoElement, MouseButton, ParentElement, SharedString,
    Styled, div, px, rgba,
};
use std::path::PathBuf;

pub fn render_compact_row(
    idx: usize,
    item: &PlaylistItem,
    is_active: bool,
    tokens: ThemeTokens,
    cx: &mut Context<PlayerShell>,
) -> AnyElement {
    let target = PathBuf::from(&item.path);
    let missing = item.is_missing_local();
    let row_id = SharedString::from(format!("pl-compact-row-{idx}"));

    div()
        .id(row_id)
        .w_full()
        .h(px(38.0))
        .px(px(10.0))
        .rounded(px(8.0))
        .border_1()
        .border_color(if is_active {
            tokens.selected_row_border
        } else {
            rgba(0x00000000)
        })
        .bg(if is_active {
            tokens.selected_row_bg
        } else {
            rgba(0x00000000)
        })
        .flex()
        .items_center()
        .justify_between()
        .gap(px(8.0))
        .cursor_pointer()
        .hover(|s| {
            if is_active {
                s
            } else {
                s.bg(tokens.control_fill)
            }
        })
        .on_mouse_down(
            MouseButton::Left,
            cx.listener(move |this, _, _, cx| {
                this.ctrl.open_path(target.clone(), true);
                cx.notify();
            }),
        )
        .child(
            div()
                .w(px(22.0))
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
                .text_size(px(12.0))
                .text_color(if missing {
                    tokens.fg_muted
                } else {
                    tokens.fg_primary
                })
                .child(item.title.clone()),
        )
        .child(
            div()
                .text_size(px(11.0))
                .text_color(if missing {
                    tokens.accent_danger
                } else {
                    tokens.fg_muted
                })
                .child(if missing {
                    "失效".to_string()
                } else if item.duration_sec > 0.5 {
                    format_timecode(item.duration_sec, false)
                } else {
                    item.format_tags.clone()
                }),
        )
        .into_any_element()
}
