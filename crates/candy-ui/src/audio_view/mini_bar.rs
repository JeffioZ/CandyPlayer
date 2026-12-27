//! AirPlay 3-inspired Magnetic Translucent Mini Music Bar (`492x64px` main capsule + optional top lyrics dock + bottom mini queue).
//! Outer stage is 100% transparent (`rgba(0x00000000)`) and OS window shrinks tightly around the active capsules!

use crate::app_shell::PlayerShell;
use crate::components::button::icon_button;
use crate::components::motion::elevated_popover_shadow;
use crate::components::scrollbar::with_vertical_scrollbar;
use crate::components::svg_icon::{IconKind, render_icon, render_vinyl_cover};
use crate::controller::format_timecode;
use candy_core::audio_meta::cover::CoverSource;
use candy_core::state::LoopMode;
use gpui::{
    AnyElement, Context, InteractiveElement, IntoElement, MouseButton, ParentElement, SharedString,
    Styled, div, img, px, rgba,
};
use std::path::PathBuf;

/// Compute exact logical window `(width, height)` required for the currently active Mini Audio capsules.
pub fn desired_mini_window_logical_size(lyrics_open: bool, playlist_open: bool) -> (f32, f32) {
    let mut h = 76.0; // 64px main bar + 6px top/bottom breathing margin
    if lyrics_open {
        h += 66.0; // 58px 2-line lyrics dock + 8px gap
    }
    if playlist_open {
        h += 188.0; // 180px mini tracklist dock + 8px gap
    }
    (504.0, h)
}

pub fn render_mini_audio_bar(
    shell: &PlayerShell,
    cx: &mut Context<PlayerShell>,
) -> AnyElement {
    let ctrl = &shell.ctrl;
    let tokens = ctrl.tokens();
    let pos_ms = ((ctrl.snapshot.position_sec * 1000.0) - ctrl.lyric_delay_ms as f64)
        .max(0.0)
        .round() as u64;

    let (curr_lyric, next_lyric) = ctrl
        .current_lyrics
        .as_ref()
        .and_then(|doc| {
            let idx = doc.active_line_index(pos_ms)?;
            let curr = doc.lines.get(idx)?.text.clone();
            let next = doc
                .lines
                .get(idx + 1)
                .map(|l| l.text.clone())
                .unwrap_or_default();
            Some((curr, next))
        })
        .unwrap_or_else(|| ("纯享无损音乐模式 · 双击封面返回标准窗口".into(), String::new()));

    // 100% transparent backdrop: ONLY the floating rounded glass capsules exist on screen!
    let mut rig = div()
        .size_full()
        .bg(rgba(0x00000000))
        .px(px(6.0))
        .py(px(6.0))
        .flex()
        .flex_col()
        .items_center()
        .justify_center()
        .gap(px(8.0));

    if ctrl.mini_lyrics_dock_open {
        rig = rig.child(
            div()
                .id("mini-lyrics-dock")
                .w_full()
                .h(px(58.0))
                .px(px(16.0))
                .rounded(px(14.0))
                .border_1()
                .border_color(tokens.border_glass)
                .bg(rgba(0x12161ed8))
                .shadow(elevated_popover_shadow())
                .flex()
                .flex_col()
                .items_center()
                .justify_center()
                .gap(px(2.0))
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(|this, _, _, _| {
                        this.begin_native_drag();
                    }),
                )
                .child(
                    div()
                        .max_w_full()
                        .overflow_hidden()
                        .text_size(px(14.0))
                        .font_weight(gpui::FontWeight::SEMIBOLD)
                        .text_color(tokens.fg_primary)
                        .child(curr_lyric.clone()),
                )
                .children((!next_lyric.is_empty()).then(|| {
                    div()
                        .max_w_full()
                        .overflow_hidden()
                        .text_size(px(12.0))
                        .text_color(tokens.fg_muted)
                        .child(next_lyric)
                })),
        );
    }

    let dur = ctrl.snapshot.duration_sec;
    let progress = if dur > 0.1 {
        (ctrl.snapshot.position_sec / dur).clamp(0.0, 1.0) as f32
    } else {
        0.0
    };
    let title = ctrl
        .current_audio_meta
        .as_ref()
        .and_then(|m| m.title.clone())
        .unwrap_or_else(|| ctrl.snapshot.filename.clone());
    let artist = ctrl
        .current_audio_meta
        .as_ref()
        .and_then(|m| m.artist.clone())
        .unwrap_or_else(|| {
            if !ctrl.mini_lyrics_dock_open {
                curr_lyric
            } else {
                "Lossless Audio".into()
            }
        });
    let time_str = format!(
        "{} / {}",
        format_timecode(ctrl.snapshot.position_sec, false),
        format_timecode(dur, false)
    );

    let cover_el = match &ctrl.current_cover {
        CoverSource::CachedImage(p) | CoverSource::ExternalImage(p) => {
            img(p.clone()).size_full().rounded(px(10.0)).into_any_element()
        }
        CoverSource::VinylVectorFallback => render_vinyl_cover(30.0).into_any_element(),
    };

    let mut progress_hits = div()
        .absolute()
        .left(px(14.0))
        .right(px(14.0))
        .bottom_0()
        .h(px(8.0))
        .flex();
    for i in 0..=24 {
        let r = i as f32 / 24.0;
        let seg_id = SharedString::from(format!("mini-prog-seg-{i}"));
        progress_hits = progress_hits.child(
            div()
                .id(seg_id)
                .flex_1()
                .h_full()
                .cursor_pointer()
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(move |this, _, _, cx| {
                        cx.stop_propagation();
                        let target = f64::from(r) * this.ctrl.snapshot.duration_sec;
                        let _ = this.ctrl.engine.seek_absolute(target);
                        this.ctrl.snapshot.position_sec = target;
                        cx.notify();
                    }),
                ),
        );
    }

    let main_bar = div()
        .id("mini-audio-main-bar")
        .w_full()
        .h(px(64.0))
        .pl(px(10.0))
        .pr(px(12.0))
        .pb(px(3.0))
        .rounded(px(16.0))
        .border_1()
        .border_color(tokens.border_glass)
        .bg(tokens.l2_popover)
        .shadow(elevated_popover_shadow())
        .relative()
        .overflow_hidden()
        .flex()
        .items_center()
        .justify_between()
        .gap(px(10.0))
        .on_scroll(cx.listener(|this, ev: &gpui::ScrollEvent, _, cx| {
            let dy = ev.delta.pixel_delta(px(20.0)).y;
            let step = if f32::from(dy) > 0.0 { 5 } else { -5 };
            this.ctrl.adjust_volume(step, false);
            cx.notify();
        }))
        .on_mouse_down(
            MouseButton::Left,
            cx.listener(|this, ev: &gpui::MouseDownEvent, _, cx| {
                if ev.click_count == 2 {
                    this.ctrl.pending_window_drag = None;
                    this.ctrl.snapshot.mini_audio_mode = false;
                    cx.notify();
                } else {
                    this.ctrl.pending_window_drag =
                        Some((f32::from(ev.position.x), f32::from(ev.position.y)));
                }
            }),
        )
        .child(
            div()
                .id("mini-cover-restore")
                .w(px(42.0))
                .h(px(42.0))
                .rounded(px(10.0))
                .border_1()
                .border_color(tokens.border_subtle)
                .bg(tokens.l0_stage)
                .overflow_hidden()
                .flex()
                .items_center()
                .justify_center()
                .cursor_pointer()
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(|this, _, _, cx| {
                        cx.stop_propagation();
                        this.ctrl.snapshot.mini_audio_mode = false;
                        cx.notify();
                    }),
                )
                .child(cover_el),
        )
        .child(
            div()
                .flex_1()
                .min_w(px(0.0))
                .overflow_hidden()
                .flex()
                .flex_col()
                .gap(px(2.0))
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(6.0))
                        .child(
                            div()
                                .flex_1()
                                .overflow_hidden()
                                .whitespace_nowrap()
                                .text_ellipsis()
                                .text_size(px(13.0))
                                .font_weight(gpui::FontWeight::SEMIBOLD)
                                .text_color(tokens.fg_primary)
                                .child(title),
                        )
                        .child(
                            div()
                                .px(px(5.0))
                                .py(px(1.0))
                                .rounded(px(4.0))
                                .border_1()
                                .border_color(rgba(0x4dd19d5c))
                                .bg(rgba(0x4dd19d24))
                                .text_size(px(10.0))
                                .font_weight(gpui::FontWeight::SEMIBOLD)
                                .text_color(tokens.accent_ok)
                                .child(ctrl.snapshot.specs_anchor_label.clone()),
                        ),
                )
                .child(
                    div()
                        .flex()
                        .items_center()
                        .justify_between()
                        .gap(px(6.0))
                        .child(
                            div()
                                .flex_1()
                                .overflow_hidden()
                                .whitespace_nowrap()
                                .text_ellipsis()
                                .text_size(px(11.0))
                                .text_color(tokens.fg_secondary)
                                .child(artist),
                        )
                        .child(
                            div()
                                .text_size(px(11.0))
                                .text_color(tokens.fg_muted)
                                .child(time_str),
                        ),
                ),
        )
        .child(
            div()
                .flex()
                .items_center()
                .gap(px(3.0))
                .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                .child(icon_button(
                    "mini-prev",
                    IconKind::Prev,
                    26.0,
                    13.0,
                    tokens,
                    false,
                    false,
                    cx.listener(|this, _, _, cx| {
                        this.ctrl.step_playlist(-1);
                        cx.notify();
                    }),
                ))
                .child(
                    div()
                        .id("mini-play")
                        .w(px(30.0))
                        .h(px(30.0))
                        .rounded(px(999.0))
                        .bg(tokens.accent_primary)
                        .flex()
                        .items_center()
                        .justify_center()
                        .cursor_pointer()
                        .hover(|s| s.bg(tokens.accent_primary_hover))
                        .on_mouse_down(
                            MouseButton::Left,
                            cx.listener(|this, _, _, cx| {
                                this.ctrl.toggle_play_pause();
                                cx.notify();
                            }),
                        )
                        .child(render_icon(
                            if ctrl.snapshot.is_playing {
                                IconKind::Pause
                            } else {
                                IconKind::Play
                            },
                            13.0,
                            tokens.fg_inverse,
                        )),
                )
                .child(icon_button(
                    "mini-next",
                    IconKind::Next,
                    26.0,
                    13.0,
                    tokens,
                    false,
                    false,
                    cx.listener(|this, _, _, cx| {
                        this.ctrl.step_playlist(1);
                        cx.notify();
                    }),
                ))
                .child(div().w(px(1.0)).h(px(14.0)).mx(px(2.0)).bg(tokens.border_subtle))
                .child(icon_button(
                    "mini-loop-btn",
                    match ctrl.loop_mode {
                        LoopMode::LoopPlaylist => IconKind::Repeat,
                        LoopMode::LoopSingle => IconKind::RepeatOne,
                        LoopMode::Shuffle => IconKind::Shuffle,
                        _ => IconKind::ListOrdered,
                    },
                    26.0,
                    13.0,
                    tokens,
                    ctrl.loop_mode != LoopMode::Sequential,
                    false,
                    cx.listener(|this, _, _, cx| {
                        this.ctrl.loop_mode = match this.ctrl.loop_mode {
                            LoopMode::Sequential => LoopMode::LoopPlaylist,
                            LoopMode::LoopPlaylist => LoopMode::LoopSingle,
                            LoopMode::LoopSingle => LoopMode::Shuffle,
                            _ => LoopMode::Sequential,
                        };
                        cx.notify();
                    }),
                ))
                .child(
                    div()
                        .id("mini-lrc-toggle")
                        .px(px(7.0))
                        .h(px(23.0))
                        .rounded(px(6.0))
                        .bg(if ctrl.mini_lyrics_dock_open {
                            tokens.accent_primary
                        } else {
                            tokens.control_fill
                        })
                        .text_size(px(11.0))
                        .font_weight(gpui::FontWeight::SEMIBOLD)
                        .text_color(if ctrl.mini_lyrics_dock_open {
                            tokens.fg_inverse
                        } else {
                            tokens.fg_secondary
                        })
                        .flex()
                        .items_center()
                        .cursor_pointer()
                        .on_mouse_down(
                            MouseButton::Left,
                            cx.listener(|this, _, _, cx| {
                                this.ctrl.mini_lyrics_dock_open = !this.ctrl.mini_lyrics_dock_open;
                                cx.notify();
                            }),
                        )
                        .child("词"),
                )
                .child(icon_button(
                    "mini-queue-toggle",
                    IconKind::Playlist,
                    26.0,
                    13.5,
                    tokens,
                    ctrl.mini_playlist_dock_open,
                    false,
                    cx.listener(|this, _, _, cx| {
                        this.ctrl.mini_playlist_dock_open = !this.ctrl.mini_playlist_dock_open;
                        cx.notify();
                    }),
                ))
                .child(icon_button(
                    "mini-restore-btn",
                    IconKind::Maximize,
                    26.0,
                    12.5,
                    tokens,
                    false,
                    false,
                    cx.listener(|this, _, _, cx| {
                        this.ctrl.snapshot.mini_audio_mode = false;
                        cx.notify();
                    }),
                )),
        )
        .child(
            div()
                .absolute()
                .left(px(14.0))
                .right(px(14.0))
                .bottom(px(2.0))
                .h(px(2.5))
                .rounded(px(999.0))
                .overflow_hidden()
                .bg(rgba(0xffffff1a))
                .child(
                    div()
                        .h_full()
                        .w(gpui::relative(progress))
                        .rounded(px(999.0))
                        .bg(tokens.accent_primary),
                ),
        )
        .child(progress_hits);

    rig = rig.child(main_bar);

    if ctrl.mini_playlist_dock_open {
        let active_path = ctrl
            .snapshot
            .media_path
            .as_ref()
            .map(|p| p.to_string_lossy().into_owned())
            .unwrap_or_default();
        let mut list = div()
            .id("mini-playlist-scroll")
            .size_full()
            .pr(px(8.0))
            .flex()
            .flex_col()
            .gap(px(3.0));

        for (i, item) in ctrl.playlist_items.iter().enumerate() {
            let p = PathBuf::from(&item.path);
            let is_cur = item.path == active_path;
            let row_bg = if is_cur { tokens.selected_row_bg } else { rgba(0x00000000) };
            let row_fg = if is_cur { tokens.fg_primary } else { tokens.fg_secondary };
            list = list.child(
                div()
                    .id(SharedString::from(format!("mini-pl-item-{i}")))
                    .w_full().px(px(10.0)).py(px(5.5)).rounded(px(7.0))
                    .bg(row_bg).text_size(px(12.0)).text_color(row_fg).cursor_pointer()
                    .hover(|s| s.bg(tokens.control_fill).text_color(tokens.fg_primary))
                    .on_mouse_down(MouseButton::Left, cx.listener(move |this, _, _, cx| {
                        this.ctrl.open_path(p.clone(), true);
                        cx.notify();
                    }))
                    .child(item.title.clone()),
            );
        }

        let scroll_list = with_vertical_scrollbar("mini-pl-scrollbar", list, &ctrl.scrolls.playlist_queue, cx);
        rig = rig.child(
            div()
                .id("mini-playlist-dock").w_full().h(px(180.0)).p(px(10.0)).rounded(px(14.0))
                .border_1().border_color(tokens.border_glass).bg(rgba(0x141821eb))
                .shadow(elevated_popover_shadow())
                .child(scroll_list),
        );
    }

    rig.into_any_element()
}
