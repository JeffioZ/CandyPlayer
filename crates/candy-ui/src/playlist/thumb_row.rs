//! Default Cinema Thumbnail Row (`80x45` 16:9 keyframe slot + duration badge + vinyl audio fallback).

use crate::app_shell::PlayerShell;
use crate::components::svg_icon::{IconKind, render_icon};
use crate::controller::format_timecode;
use crate::theme::tokens::ThemeTokens;
use candy_core::state::MediaKind;
use candy_core::storage::playlist_repo::PlaylistItem;
use gpui::{
    AnyElement, Context, ImageSource, InteractiveElement, IntoElement, MouseButton, ObjectFit,
    ParentElement, RenderImage, SharedString, Styled, StyledImage as _, div, img, px, rgba,
};
use std::path::PathBuf;
use std::sync::Arc;

pub fn render_thumb_row(
    idx: usize,
    item: &PlaylistItem,
    is_active: bool,
    thumb: Option<Arc<RenderImage>>,
    tokens: ThemeTokens,
    cx: &mut Context<PlayerShell>,
) -> AnyElement {
    let target = PathBuf::from(&item.path);
    let missing = item.is_missing_local();
    let row_id = SharedString::from(format!("pl-thumb-row-{idx}"));

    let thumb_visual = if let Some(image) = thumb {
        img(ImageSource::Render(image))
            .size_full()
            .object_fit(ObjectFit::Cover)
            .into_any_element()
    } else if item.media_kind == MediaKind::Audio {
        render_icon(IconKind::VinylFallback, 28.0, tokens.accent_primary).into_any_element()
    } else {
        render_icon(
            IconKind::Play,
            14.0,
            if is_active {
                tokens.accent_primary
            } else {
                tokens.fg_muted
            },
        )
        .into_any_element()
    };

    let thumb_box = div()
        .w(px(80.0))
        .h(px(45.0))
        .flex_shrink_0()
        .rounded(px(7.0))
        .border_1()
        .border_color(if is_active {
            tokens.selected_row_border
        } else {
            tokens.border_subtle
        })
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
                .text_size(px(9.5))
                .text_color(tokens.fg_secondary)
                .child(format_timecode(item.duration_sec, false))
        }));

    let sub_meta = if missing {
        "文件丢失".to_string()
    } else if !item.artist.is_empty() {
        format!("{} · {}", item.artist, item.format_tags)
    } else if !item.folder_group.is_empty() {
        format!("{} · {}", item.folder_group, item.format_tags)
    } else {
        format!("本地 · {}", item.format_tags)
    };

    div()
        .id(row_id)
        .w_full()
        .p(px(6.0))
        .rounded(px(10.0))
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
        .gap(px(10.0))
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
                        .text_size(px(10.5))
                        .text_color(if missing {
                            tokens.accent_danger
                        } else {
                            tokens.fg_muted
                        })
                        .child(sub_meta),
                ),
        )
        .into_any_element()
}
