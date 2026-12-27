//! Adaptive Cinema Thumbnail Row:
//! - Video / Disc items: `80x45` 16:9 keyframe slot + bottom-right duration pill.
//! - Audio-only tab (or pure-audio queue): `46x46` uncropped 1:1 square album cover + right-aligned duration.
//! - Mixed All tab (`Video + Audio`): locked `80x45` left slot so title edges stay laser-aligned, framing audio
//!   as a centered `41x41` uncropped square cover over a soft color-matched matte backdrop.

use crate::app_shell::PlayerShell;
use crate::components::media_cover::{CoverArtKind, render_default_cover};
use crate::controller::format_timecode;
use crate::playlist::{DragPlaylistGhost, DragPlaylistPayload, playlist_checkbox};
use crate::theme::tokens::ThemeTokens;
use candy_core::state::MediaKind;
use candy_core::storage::playlist_repo::PlaylistItem;
use gpui::{
    AnyElement, AppContext as _, Context, ImageSource, InteractiveElement, IntoElement,
    MouseButton, MouseDownEvent, ObjectFit, ParentElement, RenderImage, SharedString,
    StatefulInteractiveElement, Styled, StyledImage as _, div, img, px, rgba,
};
use std::path::PathBuf;
use std::sync::Arc;

#[allow(clippy::too_many_arguments)]
pub fn render_thumb_row(
    idx: usize,
    item: &PlaylistItem,
    is_active: bool,
    is_selected: bool,
    show_checkbox: bool,
    square_audio_mode: bool,
    visible_paths: Arc<Vec<String>>,
    drag_payload: DragPlaylistPayload,
    thumb: Option<Arc<RenderImage>>,
    tokens: ThemeTokens,
    cx: &mut Context<PlayerShell>,
) -> AnyElement {
    let target = PathBuf::from(&item.path);
    let item_path = item.path.clone();
    let rclick_path = item.path.clone();
    let drop_path = item.path.clone();
    let missing = false;
    let row_id = SharedString::from(format!("pl-thumb-row-{idx}"));
    let highlighted = is_active || is_selected;
    let is_audio = item.media_kind == MediaKind::Audio;
    let cover_kind = CoverArtKind::from_path_and_kind(target.as_path(), item.media_kind);
    let show_right_duration = is_audio && item.duration_sec > 0.5;

    let thumb_border = if is_active {
        tokens.selected_row_border
    } else {
        tokens.border_subtle
    };

    let thumb_box = if is_audio && square_audio_mode {
        // Pure-audio list / Audio tab -> full 46x46 1:1 uncropped square album cover (+34px more text width!)
        let cover = if let Some(image) = thumb {
            img(ImageSource::Render(image))
                .size_full()
                .rounded(px(6.0))
                .object_fit(ObjectFit::Cover)
                .into_any_element()
        } else {
            render_default_cover(cover_kind, 6.0)
        };
        div()
            .w(px(46.0))
            .h(px(46.0))
            .flex_shrink_0()
            .rounded(px(7.0))
            .border_1()
            .border_color(thumb_border)
            .bg(tokens.l0_stage)
            .overflow_hidden()
            .flex()
            .items_center()
            .justify_center()
            .child(cover)
    } else if is_audio {
        // Mixed "All" tab -> quiet dark 80x45 cinema pillarbox (keeps text column aligned with 16:9 videos)
        // with a clean full-height 45x45 uncropped 1:1 square cover centered inside (zero nested border/shadow,
        // zero duplicate-image clutter, zero rounded-corner bleed).
        let square_art = if let Some(image) = thumb {
            img(ImageSource::Render(image))
                .size_full()
                .object_fit(ObjectFit::Cover)
                .into_any_element()
        } else {
            render_default_cover(cover_kind, 0.0)
        };
        div()
            .w(px(80.0))
            .h(px(45.0))
            .flex_shrink_0()
            .rounded(px(7.0))
            .border_1()
            .border_color(thumb_border)
            .bg(tokens.l0_stage)
            .overflow_hidden()
            .flex()
            .items_center()
            .justify_center()
            .child(div().w(px(45.0)).h(px(45.0)).flex_shrink_0().child(square_art))
    } else {
        // Video / Disc item -> classic 80x45 16:9 keyframe + bottom-right duration pill
        let thumb_visual = if let Some(image) = thumb {
            img(ImageSource::Render(image))
                .size_full()
                .rounded(px(6.0))
                .object_fit(ObjectFit::Cover)
                .into_any_element()
        } else {
            render_default_cover(cover_kind, 6.0)
        };
        div()
            .w(px(80.0))
            .h(px(45.0))
            .flex_shrink_0()
            .rounded(px(7.0))
            .border_1()
            .border_color(thumb_border)
            .bg(tokens.l0_stage)
            .overflow_hidden()
            .relative()
            .flex()
            .items_center()
            .justify_center()
            .child(thumb_visual)
            .children((item.duration_sec > 0.5).then(|| {
                div()
                    .absolute()
                    .right(px(3.0))
                    .bottom(px(3.0))
                    .px(px(4.0))
                    .rounded(px(4.0))
                    .bg(rgba(0x090b0fd9))
                    .text_size(px(10.0))
                    .text_color(tokens.fg_secondary)
                    .child(format_timecode(item.duration_sec, false))
            }))
    };

    let sub_meta = if missing {
        "文件丢失".to_string()
    } else if !item.artist.is_empty() {
        if item.format_tags.is_empty() {
            item.artist.clone()
        } else {
            format!("{} · {}", item.artist, item.format_tags)
        }
    } else if !item.folder_group.is_empty() {
        if item.format_tags.is_empty() {
            item.folder_group.clone()
        } else {
            format!("{} · {}", item.folder_group, item.format_tags)
        }
    } else if item.format_tags.is_empty() {
        "本地".to_string()
    } else {
        format!("本地 · {}", item.format_tags)
    };

    let title_w: usize = item
        .title
        .chars()
        .map(|c| if c.is_ascii() { 1 } else { 2 })
        .sum();
    let sub_w: usize = sub_meta
        .chars()
        .map(|c| if c.is_ascii() { 1 } else { 2 })
        .sum();
    let overflow_tip = (title_w > 24 || sub_w > 26).then(|| format!("{} · {}", item.title, sub_meta));
    let tip_anchor = SharedString::from(format!("pl-thumb-tip-{idx}"));

    let mut row = div()
        .id(row_id)
        .w_full()
        .h(px(59.0))
        .flex_shrink_0()
        .p(px(6.0))
        .rounded(px(10.0))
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
        .child(thumb_box)
        .child(
            div()
                .flex_1()
                .overflow_hidden()
                .flex()
                .flex_col()
                .gap(px(3.0))
                .child(
                    div()
                        .overflow_hidden()
                        .whitespace_nowrap()
                        .text_ellipsis()
                        .text_size(px(12.0))
                        .font_weight(if is_active {
                            gpui::FontWeight::SEMIBOLD
                        } else {
                            gpui::FontWeight::NORMAL
                        })
                        .text_color(if missing {
                            tokens.fg_muted
                        } else {
                            tokens.fg_primary
                        })
                        .child(item.title.clone()),
                )
                .child(
                    div()
                        .overflow_hidden()
                        .whitespace_nowrap()
                        .text_ellipsis()
                        .text_size(px(11.0))
                        .text_color(if missing {
                            tokens.accent_danger
                        } else {
                            tokens.fg_muted
                        })
                        .child(sub_meta),
                ),
        )
        .children(show_right_duration.then(|| {
            div()
                .flex_shrink_0()
                .pl(px(4.0))
                .text_size(px(10.5))
                .text_color(tokens.fg_muted)
                .child(format_timecode(item.duration_sec, false))
        }))
        .into_any_element()
}
