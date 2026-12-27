//! `38px` single-line Compact Playlist Row with multi-select checkbox & native GPUI drag-to-reorder.

use crate::app_shell::PlayerShell;
use crate::controller::format_timecode;
use crate::playlist::{DragPlaylistGhost, DragPlaylistPayload, playlist_checkbox};
use crate::theme::tokens::ThemeTokens;
use candy_core::storage::playlist_repo::PlaylistItem;
use gpui::{
    AnyElement, AppContext as _, Context, InteractiveElement, IntoElement, MouseButton,
    MouseDownEvent, ParentElement, SharedString, StatefulInteractiveElement, Styled, div, px, rgba,
};
use std::path::PathBuf;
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
    let target = PathBuf::from(&item.path);
    let item_path = item.path.clone();
    let rclick_path = item.path.clone();
    let drop_path = item.path.clone();
    let missing = false;
    let row_id = SharedString::from(format!("pl-compact-row-{idx}"));
    let highlighted = is_active || is_selected;

    let title_w: usize = item
        .title
        .chars()
        .map(|c| if c.is_ascii() { 1 } else { 2 })
        .sum();
    let overflow_tip = (title_w > 30).then(|| item.title.clone());
    let tip_anchor = SharedString::from(format!("pl-compact-tip-{idx}"));

    let mut row = div()
        .id(row_id)
        .w_full()
        .h(px(38.0))
        .px(px(10.0))
        .rounded(px(8.0))
        .border_1()
        .border_color(if is_selected {
            tokens.accent_primary
        } else if is_active {
            tokens.selected_row_border
        } else {
            rgba(0x00000000)
        })
        .bg(if highlighted {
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
            if highlighted {
                s
            } else {
                s.bg(tokens.control_fill)
            }
        })
        .active(|s| s.bg(tokens.row_pressed));

    if let Some(full_tip) = overflow_tip {
        let anchor_id = tip_anchor.clone();
        row = row.on_hover(cx.listener(move |this, hovered: &bool, _, cx| {
            if *hovered {
                let (px_x, px_y) = this.ctrl.last_pointer_pos;
                let is_same = this
                    .ctrl
                    .hovered_tooltip
                    .as_ref()
                    .is_some_and(|t| t.anchor_id == anchor_id);
                if !is_same {
                    this.ctrl.tooltip_seq = this.ctrl.tooltip_seq.wrapping_add(1);
                }
                this.ctrl.hovered_tooltip = Some(crate::controller::ActiveTooltip {
                    label: full_tip.clone(),
                    shortcut: None,
                    anchor_id: anchor_id.clone(),
                    anchor_x: Some(px_x),
                    anchor_y: Some(px_y - 14.0),
                    below: false,
                    seq: this.ctrl.tooltip_seq,
                });
                cx.notify();
            } else if this
                .ctrl
                .hovered_tooltip
                .as_ref()
                .is_some_and(|t| t.anchor_id == anchor_id)
            {
                this.ctrl.hovered_tooltip = None;
                cx.notify();
            }
        }));
    }

    row
        .on_drag(drag_payload, move |payload, _, _, cx| {
            cx.new(|_| DragPlaylistGhost {
                label: payload.label.clone(),
                tokens,
            })
        })
        .drag_over::<DragPlaylistPayload>(move |s, _, _, _| {
            s.border_t_2().border_color(tokens.accent_primary)
        })
        .on_drop::<DragPlaylistPayload>(cx.listener(move |this, dragged: &DragPlaylistPayload, _, cx| {
            this.ctrl
                .reorder_playlist_items(&dragged.paths, &drop_path);
            cx.notify();
        }))
        .on_click(cx.listener(move |this, ev: &gpui::ClickEvent, _, cx| {
            this.ctrl.hovered_tooltip = None;
            this.ctrl.playlist_row_menu = None;
            let mods = ev.modifiers();
            let mod_select = mods.control || mods.platform || mods.shift;
            if show_checkbox || mod_select {
                this.ctrl.playlist_select_mode = true;
                this.ctrl.toggle_playlist_selection(
                    &item_path,
                    mods.shift,
                    &visible_paths,
                );
            } else {
                this.ctrl.open_path(target.clone(), true);
            }
            cx.notify();
        }))
        .on_mouse_down(
            MouseButton::Right,
            cx.listener(move |this, ev: &MouseDownEvent, _, cx| {
                cx.stop_propagation();
                this.ctrl.context_menu_pos = None;
                this.ctrl.playlist_loop_menu_open = false;
                this.ctrl.playlist_row_menu = Some((
                    rclick_path.clone(),
                    f32::from(ev.position.x),
                    f32::from(ev.position.y),
                ));
                cx.notify();
            }),
        )
        .children(show_checkbox.then(|| playlist_checkbox(is_selected, tokens)))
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
                .text_color(if missing {
                    tokens.fg_muted
                } else {
                    tokens.fg_primary
                })
                .child(item.title.clone()),
        )
        .child(
            div()
                .flex_shrink_0()
                .whitespace_nowrap()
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
