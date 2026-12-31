//! Compact Floating Mini Music Capsule (`364px` wide, zero clipped shadow halo):
//! 1px real-bounds scrubber, unified 1.5px stroke icons, slim lyrics dock, and collapsible mini queue.

use crate::app_shell::PlayerShell;
use crate::chrome::control_bar::with_tip;
use crate::components::button::icon_button;
use crate::components::scrollbar::with_vertical_scrollbar;
use crate::components::media_cover::{CoverArtKind, render_default_cover};
use crate::components::svg_icon::{IconKind, render_icon};
use crate::controller::format_timecode;
use crate::playlist::drawer::{loop_mode_meta, render_loop_mode_popover};
use candy_core::audio_meta::cover::CoverSource;
use candy_core::state::LoopMode;
use gpui::{
    Animation, AnimationExt as _, AnyElement, Bounds, Context, InteractiveElement, IntoElement,
    MouseButton, MouseDownEvent, MouseMoveEvent, ObjectFit, ParentElement, Pixels, SharedString,
    StatefulInteractiveElement, Styled, StyledImage as _, canvas, div, ease_out_quint, img, px,
    rgba,
};
use std::cell::Cell;
use std::path::PathBuf;
use std::rc::Rc;
use std::time::Duration;

/// Compute exact logical window `(width, height)` required for the currently active Mini Audio capsules.
pub fn desired_mini_window_logical_size(lyrics_open: bool, playlist_open: bool) -> (f32, f32) {
    let mut h = 58.0; // 54px main bar + 2px top/bottom inset
    if lyrics_open {
        h += 50.0; // 44px slim lyrics dock + 6px gap
    }
    if playlist_open {
        h += 178.0; // 172px mini tracklist dock + 6px gap
    }
    (364.0, h)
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
        .unwrap_or_else(|| ("暂无歌词".into(), String::new()));

    // Zero outer box-shadow on capsules so Win32 transparent window never shows a clipped gray halo!
    let mut rig = div()
        .size_full()
        .bg(rgba(0x00000000))
        .p(px(2.0))
        .flex()
        .flex_col()
        .items_center()
        .justify_start()
        .gap(px(6.0));

    let now = std::time::Instant::now();
    let lyrics_closing = !ctrl.mini_lyrics_dock_open
        && ctrl.mini_lyrics_closing_until.is_some_and(|u| now < u);
    let playlist_closing = !ctrl.mini_playlist_dock_open
        && ctrl.mini_playlist_closing_until.is_some_and(|u| now < u);

    if ctrl.mini_lyrics_dock_open || lyrics_closing {
        let has_real_lyrics = ctrl
            .current_lyrics
            .as_ref()
            .is_some_and(|d| !d.lines.is_empty());
        let lrc_anim_id = SharedString::from(format!(
            "mini-lyrics-dock-{}-{}",
            if lyrics_closing { "out" } else { "in" },
            ctrl.mini_lyrics_seq
        ));
        // Wrap in a fixed 44px relative slot so the inner slide animation never shifts `main_bar` below it!
        rig = rig.child(
            div()
                .w_full()
                .h(px(44.0))
                .flex_shrink_0()
                .relative()
                .child(
                    div()
                        .id("mini-lyrics-dock")
                        .absolute()
                        .left_0()
                        .right_0()
                        .h(px(44.0))
                        .px(px(14.0))
                        .rounded(px(12.0))
                        .border_1()
                        .border_color(tokens.border_glass)
                        .bg(tokens.l2_popover)
                        .flex()
                        .flex_col()
                        .items_center()
                        .justify_center()
                        .gap(px(1.0))
                        .on_mouse_down(
                            MouseButton::Left,
                            cx.listener(|this, _, _, cx| {
                                if this.ctrl.mini_loop_menu_open {
                                    this.ctrl.mini_loop_menu_open = false;
                                    cx.notify();
                                }
                                this.begin_native_drag();
                            }),
                        )
                        .child(
                            div()
                                .max_w_full()
                                .overflow_hidden()
                                .whitespace_nowrap()
                                .text_ellipsis()
                                .text_size(px(12.0))
                                .font_weight(if has_real_lyrics {
                                    gpui::FontWeight::SEMIBOLD
                                } else {
                                    gpui::FontWeight::NORMAL
                                })
                                .text_color(if has_real_lyrics {
                                    tokens.fg_primary
                                } else {
                                    tokens.fg_muted
                                })
                                .child(curr_lyric),
                        )
                        .children((!next_lyric.is_empty()).then(|| {
                            div()
                                .max_w_full()
                                .overflow_hidden()
                                .whitespace_nowrap()
                                .text_ellipsis()
                                .text_size(px(11.0))
                                .text_color(tokens.fg_muted)
                                .child(next_lyric)
                        }))
                        .with_animation(
                            lrc_anim_id,
                            Animation::new(crate::components::motion::motion_duration(
                                if lyrics_closing { 145 } else { 165 },
                            ))
                            .with_easing(ease_out_quint()),
                            move |el, t| {
                                let reduced = crate::components::motion::is_reduced_motion();
                                if lyrics_closing {
                                    let op = (1.0 - t).max(0.0);
                                    if reduced {
                                        el.opacity(op)
                                    } else {
                                        el.opacity(op).top(px(5.0 * t))
                                    }
                                } else if reduced {
                                    el.opacity(t)
                                } else {
                                    el.opacity(t).top(px(5.0 * (1.0 - t)))
                                }
                            },
                        ),
                ),
        );
    } else {
        // Reserve fixed 44px upper slot (clipped click-through via Win32 SetWindowRgn) so `main_bar` stays pinned at y=52px.
        rig = rig.child(div().w_full().h(px(44.0)).flex_shrink_0());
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
        .unwrap_or_else(|| "本地音频".into());
    let time_str = format_timecode(ctrl.snapshot.position_sec, false);

    let cover_el = match &ctrl.current_cover {
        CoverSource::CachedImage(p) | CoverSource::ExternalImage(p) => img(p.clone())
            .size_full()
            .rounded(px(8.0))
            .object_fit(ObjectFit::Cover)
            .into_any_element(),
        CoverSource::VinylVectorFallback => {
            let kind = ctrl
                .snapshot
                .media_path
                .as_deref()
                .map(|p| CoverArtKind::from_path_and_kind(p, ctrl.snapshot.media_kind))
                .unwrap_or(CoverArtKind::StandardAudio);
            render_default_cover(kind, 7.0)
        }
    };

    let scrub_bounds: Rc<Cell<Option<Bounds<Pixels>>>> = Rc::new(Cell::new(None));
    let capture_scrub = Rc::clone(&scrub_bounds);
    let down_scrub = Rc::clone(&scrub_bounds);
    let move_scrub = Rc::clone(&scrub_bounds);

    let scrub_ratio = |x: Pixels, cell: &Rc<Cell<Option<Bounds<Pixels>>>>| -> Option<f32> {
        let b = cell.get()?;
        let w = f32::from(b.size.width).max(1.0);
        Some(crate::components::slider::clamp_unit_f32(
            (f32::from(x) - f32::from(b.origin.x)) / w,
        ))
    };

    const MINI_SCRUB_DRAG_ID: &str = "mini-scrub";
    let progress_scrubber = div()
        .id("mini-progress-scrubber")
        .group("mini-scrub")
        .absolute()
        .left(px(12.0))
        .right(px(12.0))
        .bottom_0()
        .h(px(8.0))
        .flex()
        .items_end()
        .pb(px(2.0))
        .cursor_pointer()
        .on_mouse_down(
            MouseButton::Left,
            cx.listener(move |this, ev: &MouseDownEvent, _, cx| {
                cx.stop_propagation();
                crate::components::slider::begin_slider_drag(MINI_SCRUB_DRAG_ID);
                if let Some(r) = scrub_ratio(ev.position.x, &down_scrub) {
                    let target = f64::from(r) * this.ctrl.snapshot.duration_sec;
                    let _ = this.ctrl.engine.seek_absolute(target);
                    this.ctrl.snapshot.position_sec = target;
                    cx.notify();
                }
            }),
        )
        .on_mouse_up(MouseButton::Left, |_, _, _| {
            crate::components::slider::end_slider_drag(MINI_SCRUB_DRAG_ID);
        })
        .on_mouse_move(cx.listener(move |this, ev: &MouseMoveEvent, _, cx| {
            if ev.pressed_button == Some(MouseButton::Left) {
                if crate::components::slider::is_slider_dragging(MINI_SCRUB_DRAG_ID)
                    && let Some(r) = scrub_ratio(ev.position.x, &move_scrub)
                {
                    let target = f64::from(r) * this.ctrl.snapshot.duration_sec;
                    let _ = this.ctrl.engine.seek_absolute(target);
                    this.ctrl.snapshot.position_sec = target;
                    cx.notify();
                }
            } else {
                crate::components::slider::end_slider_drag(MINI_SCRUB_DRAG_ID);
            }
        }))
        .child(
            canvas(
                move |b, _, _| {
                    capture_scrub.set(Some(b));
                },
                |_, _, _, _| {},
            )
            .absolute()
            .inset_0(),
        )
        .child(
            div()
                .w_full()
                .h(px(2.0))
                .group_hover("mini-scrub", |s| s.h(px(4.0)))
                .rounded(px(999.0))
                .overflow_hidden()
                .bg(tokens.slider_track)
                .child(
                    div()
                        .h_full()
                        .w(gpui::relative(progress))
                        .rounded(px(999.0))
                        .bg(tokens.accent_primary),
                ),
        );

    let main_tip_below = !ctrl.mini_lyrics_dock_open && ctrl.mini_playlist_dock_open;
    let main_bar = div()
        .id("mini-audio-main-bar")
        .w_full()
        .h(px(54.0))
        .pl(px(9.0))
        .pr(px(10.0))
        .pb(px(3.0))
        .rounded(px(13.0))
        .border_1()
        .border_color(tokens.border_glass)
        .bg(tokens.l2_popover)
        .relative()
        .overflow_hidden()
        .flex()
        .items_center()
        .justify_between()
        .gap(px(8.0))
        .on_scroll(cx.listener(|this, ev: &gpui::ScrollEvent, _, cx| {
            let dy = ev.delta.pixel_delta(px(20.0)).y;
            let step = if f32::from(dy) > 0.0 { 5 } else { -5 };
            this.ctrl.adjust_volume(step, false);
            cx.notify();
        }))
        .on_mouse_down(
            MouseButton::Left,
            cx.listener(|this, ev: &MouseDownEvent, _, cx| {
                if this.ctrl.mini_loop_menu_open {
                    this.ctrl.mini_loop_menu_open = false;
                    cx.notify();
                }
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
                .w(px(34.0))
                .h(px(34.0))
                .flex_shrink_0()
                .rounded(px(8.0))
                .border_1()
                .border_color(tokens.border_subtle)
                .bg(tokens.l0_stage)
                .overflow_hidden()
                .flex()
                .items_center()
                .justify_center()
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
                        .overflow_hidden()
                        .whitespace_nowrap()
                        .text_ellipsis()
                        .text_size(px(12.0))
                        .font_weight(gpui::FontWeight::SEMIBOLD)
                        .text_color(tokens.fg_primary)
                        .child(title),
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
                                .flex_shrink_0()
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
                .gap(px(2.0))
                .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                .child(with_tip(
                    "mini-prev",
                    "上一曲".into(),
                    None,
                    main_tip_below,
                    icon_button(
                        "mini-prev",
                        IconKind::Prev,
                        24.0,
                        13.5,
                        tokens,
                        false,
                        false,
                        cx.listener(|this, _, _, cx| {
                            this.ctrl.step_playlist(-1);
                            cx.notify();
                        }),
                    ),
                    cx,
                ))
                .child(with_tip(
                    "mini-play",
                    if ctrl.snapshot.is_playing {
                        "暂停".into()
                    } else {
                        "播放".into()
                    },
                    None,
                    main_tip_below,
                    div()
                        .id("mini-play")
                        .w(px(28.0))
                        .h(px(28.0))
                        .rounded(px(999.0))
                        .bg(tokens.accent_primary)
                        .flex()
                        .items_center()
                        .justify_center()
                        .cursor_pointer()
                        .hover(|s| s.bg(tokens.accent_primary_hover))
                        .active(|s| {
                            s.bg(tokens.accent_primary_active)
                                .shadow(crate::components::motion::pressed_inset_shadow())
                                .pt(px(1.0))
                        })
                        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.ctrl.toggle_play_pause();
                            cx.notify();
                        }))
                        .child(render_icon(
                            if ctrl.snapshot.is_playing {
                                IconKind::Pause
                            } else {
                                IconKind::Play
                            },
                            13.5,
                            tokens.fg_inverse,
                        ))
                        .into_any_element(),
                    cx,
                ))
                .child(with_tip(
                    "mini-next",
                    "下一曲".into(),
                    None,
                    main_tip_below,
                    icon_button(
                        "mini-next",
                        IconKind::Next,
                        24.0,
                        13.5,
                        tokens,
                        false,
                        false,
                        cx.listener(|this, _, _, cx| {
                            this.ctrl.step_playlist(1);
                            cx.notify();
                        }),
                    ),
                    cx,
                ))
                .child(
                    div()
                        .w(px(1.0))
                        .h(px(12.0))
                        .mx(px(2.0))
                        .bg(tokens.border_subtle),
                )
                .child(with_tip(
                    "mini-lrc-toggle",
                    if ctrl.mini_lyrics_dock_open {
                        "收起歌词".into()
                    } else {
                        "展开歌词".into()
                    },
                    None,
                    main_tip_below,
                    icon_button(
                        "mini-lrc-toggle",
                        IconKind::LyricsNote,
                        24.0,
                        13.5,
                        tokens,
                        ctrl.mini_lyrics_dock_open,
                        false,
                        cx.listener(|this, _, _, cx| {
                            let next = !this.ctrl.mini_lyrics_dock_open;
                            this.ctrl.mini_lyrics_dock_open = next;
                            this.ctrl.mini_lyrics_seq = this.ctrl.mini_lyrics_seq.wrapping_add(1);
                            this.ctrl.mini_lyrics_closing_until = if next {
                                None
                            } else {
                                Some(std::time::Instant::now() + Duration::from_millis(145))
                            };
                            cx.notify();
                        }),
                    ),
                    cx,
                ))
                .child(with_tip(
                    "mini-queue-toggle",
                    if ctrl.mini_playlist_dock_open {
                        "收起播放列表".into()
                    } else {
                        "展开播放列表".into()
                    },
                    None,
                    main_tip_below,
                    icon_button(
                        "mini-queue-toggle",
                        IconKind::Playlist,
                        24.0,
                        13.5,
                        tokens,
                        ctrl.mini_playlist_dock_open,
                        false,
                        cx.listener(|this, _, _, cx| {
                            let next = !this.ctrl.mini_playlist_dock_open;
                            this.ctrl.mini_playlist_dock_open = next;
                            if !next {
                                this.ctrl.mini_loop_menu_open = false;
                            }
                            this.ctrl.mini_playlist_seq =
                                this.ctrl.mini_playlist_seq.wrapping_add(1);
                            this.ctrl.mini_playlist_closing_until = if next {
                                None
                            } else {
                                Some(std::time::Instant::now() + Duration::from_millis(145))
                            };
                            cx.notify();
                        }),
                    ),
                    cx,
                ))
                .child(with_tip(
                    "mini-restore-btn",
                    "返回主窗口".into(),
                    None,
                    main_tip_below,
                    icon_button(
                        "mini-restore-btn",
                        IconKind::ExpandWindow,
                        24.0,
                        13.5,
                        tokens,
                        false,
                        false,
                        cx.listener(|this, _, _, cx| {
                            this.ctrl.mini_loop_menu_open = false;
                            this.ctrl.snapshot.mini_audio_mode = false;
                            cx.notify();
                        }),
                    ),
                    cx,
                )),
        )
        .child(progress_scrubber);

    rig = rig.child(main_bar);

    if ctrl.mini_playlist_dock_open || playlist_closing {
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
            .gap(px(2.0));

        let audio_items: Vec<_> = ctrl
            .playlist_items
            .iter()
            .filter(|it| it.media_kind == candy_core::state::MediaKind::Audio)
            .collect();
        let audio_count = audio_items.len();

        let audio_empty = audio_items.is_empty();
        for (i, item) in audio_items.into_iter().enumerate() {
            let p = PathBuf::from(&item.path);
            let is_cur = item.path == active_path;
            let row_bg = if is_cur {
                tokens.selected_row_bg
            } else {
                rgba(0x00000000)
            };
            let row_fg = if is_cur {
                tokens.fg_primary
            } else {
                tokens.fg_secondary
            };
            list = list.child(
                div()
                    .id(SharedString::from(format!("mini-pl-item-{i}")))
                    .w_full()
                    .h(px(26.0))
                    .px(px(8.0))
                    .rounded(px(6.0))
                    .bg(row_bg)
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap(px(8.0))
                    .cursor_pointer()
                    .hover(|s| {
                        if is_cur {
                            s
                        } else {
                            s.bg(tokens.control_fill)
                        }
                    })
                    .active(|s| s.bg(tokens.row_pressed))
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(move |this, _, _, cx| {
                            this.ctrl.mini_loop_menu_open = false;
                            this.ctrl.open_path(p.clone(), true);
                            cx.notify();
                        }),
                    )
                    .child(
                        div()
                            .flex_1()
                            .overflow_hidden()
                            .flex()
                            .items_center()
                            .gap(px(6.0))
                            .children(is_cur.then(|| {
                                div()
                                    .w(px(5.0))
                                    .h(px(5.0))
                                    .flex_shrink_0()
                                    .rounded(px(999.0))
                                    .bg(tokens.accent_primary)
                            }))
                            .child(
                                div()
                                    .flex_1()
                                    .overflow_hidden()
                                    .whitespace_nowrap()
                                    .text_ellipsis()
                                    .text_size(px(12.0))
                                    .text_color(row_fg)
                                    .child(item.title.clone()),
                            ),
                    )
                    .children((item.duration_sec > 0.5).then(|| {
                        div()
                            .flex_shrink_0()
                            .font_family(crate::theme::tokens::mono_font_family())
                            .text_size(px(11.0))
                            .text_color(tokens.fg_muted)
                            .child(format_timecode(item.duration_sec, false))
                    })),
            );
        }

        if audio_empty {
            list = list.child(
                div()
                    .py(px(36.0))
                    .text_center()
                    .text_size(px(12.0))
                    .text_color(tokens.fg_muted)
                    .child("暂无音频曲目"),
            );
        }

        let (cur_loop_icon, _) = loop_mode_meta(ctrl.loop_mode);
        let cur_loop_lbl = ctrl
            .i18n
            .tr(crate::playlist::drawer::loop_mode_i18n_key(ctrl.loop_mode));
        let mini_loop_popover = (ctrl.mini_loop_menu_open && !playlist_closing).then(|| {
            render_loop_mode_popover(
                shell,
                "mini-loop-mode-popover",
                "mini-loop-pop-anim",
                35.0,
                9.0,
                184.0,
                24.0,
                15.0,
                true,
                cx,
            )
        });

        let scroll_list = with_vertical_scrollbar(
            "mini-pl-scrollbar",
            list,
            &ctrl.scrolls.playlist_queue,
            ctrl,
            cx,
        );
        rig = rig.child(
            div()
                .id("mini-playlist-dock")
                .relative()
                .w_full()
                .h(px(172.0))
                .px(px(9.0))
                .pt(px(7.0))
                .pb(px(8.0))
                .rounded(px(12.0))
                .border_1()
                .border_color(tokens.border_glass)
                .bg(tokens.l2_popover)
                .flex()
                .flex_col()
                .gap(px(5.0))
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(|this, _, _, cx| {
                        if this.ctrl.mini_loop_menu_open {
                            this.ctrl.mini_loop_menu_open = false;
                            cx.notify();
                        }
                    }),
                )
                .child(
                    div()
                        .px(px(4.0))
                        .pb(px(4.0))
                        .border_b_1()
                        .border_color(tokens.border_subtle)
                        .flex()
                        .items_center()
                        .justify_between()
                        .child(
                            div()
                                .text_size(px(11.0))
                                .font_weight(gpui::FontWeight::MEDIUM)
                                .text_color(tokens.fg_secondary)
                                .child(format!("播放列表 · {audio_count} 项")),
                        )
                        .child(with_tip(
                            "mini-loop-btn",
                            ctrl.i18n
                                .tr_fmt("hud_loop_mode_fmt", &[("mode", cur_loop_lbl)]),
                            None,
                            true,
                            icon_button(
                                "mini-loop-btn",
                                cur_loop_icon,
                                26.0,
                                15.0,
                                tokens,
                                ctrl.mini_loop_menu_open || ctrl.loop_mode != LoopMode::Sequential,
                                false,
                                cx.listener(|this, _, _, cx| {
                                    cx.stop_propagation();
                                    this.ctrl.mini_loop_menu_open = !this.ctrl.mini_loop_menu_open;
                                    cx.notify();
                                }),
                            ),
                            cx,
                        )),
                )
                .child(div().flex_1().min_h(px(0.0)).child(scroll_list))
                .children(mini_loop_popover)
                .with_animation(
                    SharedString::from(format!(
                        "mini-playlist-dock-{}-{}",
                        if playlist_closing { "out" } else { "in" },
                        ctrl.mini_playlist_seq
                    )),
                    Animation::new(crate::components::motion::motion_duration(
                        if playlist_closing { 145 } else { 180 },
                    ))
                    .with_easing(ease_out_quint()),
                    move |el, t| {
                        let reduced = crate::components::motion::is_reduced_motion();
                        if playlist_closing {
                            let op = (1.0 - t).max(0.0);
                            if reduced {
                                el.opacity(op)
                            } else {
                                el.opacity(op).mt(px(-6.0 * t))
                            }
                        } else if reduced {
                            el.opacity(t)
                        } else {
                            el.opacity(t).mt(px(-6.0 * (1.0 - t)))
                        }
                    },
                ),
        );
    }

    rig.into_any_element()
}
