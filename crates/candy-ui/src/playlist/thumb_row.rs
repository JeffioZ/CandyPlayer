//! Adaptive Cinema Thumbnail Row:
//! - Video / Disc items: `80x45` 16:9 keyframe slot + bottom-right duration pill.
//! - Audio-only tab (or pure-audio queue): `46x46` uncropped 1:1 square album cover + right-aligned duration.
//! - Mixed All tab (`Video + Audio`): locked `80x45` left slot so title edges stay laser-aligned, framing audio
//!   as a centered `45x45` uncropped square cover over a quiet matte backdrop.

use crate::app_shell::PlayerShell;
use crate::components::media_cover::{CoverArtKind, render_default_cover};
use crate::controller::format_timecode;
use crate::playlist::{DragPlaylistPayload, playlist_row_frame};
use crate::theme::tokens::ThemeTokens;
use candy_core::state::MediaKind;
use candy_core::storage::playlist_repo::PlaylistItem;
use gpui::{
    AnyElement, Context, ImageSource, IntoElement, ObjectFit, ParentElement, RenderImage,
    SharedString, Styled, StyledImage as _, div, img, px, rgba,
};
use std::path::Path;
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
    let is_audio = item.media_kind == MediaKind::Audio;
    let cover_kind = CoverArtKind::from_path_and_kind(Path::new(&item.path), item.media_kind);
    let show_right_duration = is_audio && item.duration_sec > 0.5;
    let thumb_border = if is_active {
        tokens.selected_row_border
    } else {
        tokens.border_subtle
    };

    let render_art = |radius: f32| match thumb {
        Some(image) => {
            let mut im = img(ImageSource::Render(image))
                .size_full()
                .object_fit(ObjectFit::Cover);
            if radius > 0.0 {
                im = im.rounded(px(radius));
            }
            im.into_any_element()
        }
        None => render_default_cover(cover_kind, radius),
    };

    let (box_w, box_h) = if is_audio && square_audio_mode {
        (46.0, 46.0)
    } else {
        (80.0, 45.0)
    };
    let mut thumb_box = div()
        .w(px(box_w))
        .h(px(box_h))
        .flex_shrink_0()
        .rounded(px(7.0))
        .border_1()
        .border_color(thumb_border)
        .bg(tokens.l0_stage)
        .overflow_hidden()
        .relative()
        .flex()
        .items_center()
        .justify_center();

    if is_audio && square_audio_mode {
        thumb_box = thumb_box.child(render_art(6.0));
    } else if is_audio {
        thumb_box = thumb_box.child(div().w(px(45.0)).h(px(45.0)).flex_shrink_0().child(render_art(0.0)));
    } else {
        thumb_box = thumb_box.child(render_art(6.0)).children((item.duration_sec > 0.5).then(|| {
            div()
                .absolute()
                .right(px(3.0))
                .bottom(px(3.0))
                .px(px(4.0))
                .rounded(px(4.0))
                .bg(rgba(0x090b0fd9))
                .text_size(px(11.0))
                .text_color(tokens.fg_secondary)
                .child(format_timecode(item.duration_sec, false))
        }));
    }

    let primary_meta = if !item.artist.is_empty() {
        item.artist.as_str()
    } else if !item.folder_group.is_empty() {
        item.folder_group.as_str()
    } else {
        "本地"
    };
    let sub_meta = if item.format_tags.is_empty() {
        primary_meta.to_string()
    } else {
        format!("{primary_meta} · {}", item.format_tags)
    };

    let cjk_width = |s: &str| -> usize { s.chars().map(|c| if c.is_ascii() { 1 } else { 2 }).sum() };
    let overflow_tip = (cjk_width(&item.title) > 24 || cjk_width(&sub_meta) > 26)
        .then(|| format!("{} · {sub_meta}", item.title));

    playlist_row_frame(
        SharedString::from(format!("pl-thumb-row-{idx}")),
        SharedString::from(format!("pl-thumb-tip-{idx}")),
        59.0,
        10.0,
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
    .p(px(6.0))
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
                    .text_color(tokens.fg_primary)
                    .child(item.title.clone()),
            )
            .child(
                div()
                    .overflow_hidden()
                    .whitespace_nowrap()
                    .text_ellipsis()
                    .text_size(px(11.0))
                    .text_color(tokens.fg_muted)
                    .child(sub_meta),
            ),
    )
    .children(show_right_duration.then(|| {
        div()
            .flex_shrink_0()
            .pl(px(4.0))
            .text_size(px(11.0))
            .text_color(tokens.fg_muted)
            .child(format_timecode(item.duration_sec, false))
    }))
    .into_any_element()
}
