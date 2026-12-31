//! Compact Floating Mini Music Capsule (`364px` wide, zero clipped shadow halo):
//! 1px real-bounds scrubber, monospace elapsed/remaining clock, clickable empty-lyrics loader,
//! unified 1.5px stroke icons, and O(1) virtualized mini tracklist dock.

use crate::app_shell::PlayerShell;
use crate::chrome::control_bar::with_tip;
use crate::components::button::icon_button;
use crate::components::media_cover::{CoverArtKind, render_default_cover};
use crate::components::scrollbar::with_vertical_scrollbar;
use crate::components::svg_icon::{IconKind, render_icon};
use crate::controller::format_timecode;
use crate::playlist::drawer::{loop_mode_meta, render_loop_mode_popover};
use candy_core::state::{LoopMode, MediaKind};
use gpui::{
    Animation, AnimationExt as _, AnyElement, Bounds, Context, ImageSource, InteractiveElement,
    IntoElement, MouseButton, MouseDownEvent, MouseMoveEvent, ObjectFit, ParentElement, Pixels,
    SharedString, StatefulInteractiveElement, Styled, StyledImage as _, canvas, div,
    ease_out_quint, img, px, rgba,
};
use std::cell::Cell;
use std::path::PathBuf;
use std::rc::Rc;
use std::sync::Arc;
use std::time::{Duration, Instant};

pub const MINI_WINDOW_W: f32 = 364.0;
pub const MINI_ROW_STRIDE_PX: f32 = 28.0;
const MINI_OVERSCAN_ROWS: usize = 3;
const MINI_SCRUB_DRAG_ID: &str = "mini-scrub";

/// Compute exact logical window `(width, height)` required for the currently active Mini Audio capsules.
pub fn desired_mini_window_logical_size(lyrics_open: bool, playlist_open: bool) -> (f32, f32) {
    let mut h = 58.0; // 54px main bar + 2px top/bottom inset
    if lyrics_open {
        h += 50.0; // 44px slim lyrics dock + 6px gap
    }
    if playlist_open {
        h += 178.0; // 172px mini tracklist dock + 6px gap
    }
    (MINI_WINDOW_W, h)
}

/// Compute O(1) virtualized `(start, end, top_spacer_px, bottom_spacer_px)` for the mini tracklist
/// so 5,000+ audio libraries render at most ~12 rows per frame.
pub fn compute_mini_virtual_window(
    total: usize,
    scroll_top: f32,
    viewport_h: f32,
) -> (usize, usize, f32, f32) {
    if total == 0 {
        return (0, 0, 0.0, 0.0);
    }
    let safe_scroll = scroll_top.max(0.0);
    let safe_vp = viewport_h.max(MINI_ROW_STRIDE_PX);
    let first_vis = (safe_scroll / MINI_ROW_STRIDE_PX).floor() as usize;
    let vis_count = (safe_vp / MINI_ROW_STRIDE_PX).ceil() as usize + 1;
    let start = first_vis.saturating_sub(MINI_OVERSCAN_ROWS).min(total);
    let end = (first_vis + vis_count + MINI_OVERSCAN_ROWS).min(total);
    let top_spacer = (start as f32) * MINI_ROW_STRIDE_PX;
    let bottom_spacer = ((total.saturating_sub(end)) as f32) * MINI_ROW_STRIDE_PX;
    (start, end, top_spacer, bottom_spacer)
}

pub fn render_mini_audio_bar(
    shell: &PlayerShell,
    cx: &mut Context<PlayerShell>,
) -> AnyElement {
    let ctrl = &shell.ctrl;
    let now = Instant::now();
    let lyrics_closing = !ctrl.mini_lyrics_dock_open
        && ctrl.mini_lyrics_closing_until.is_some_and(|u| now < u);
    let playlist_closing = !ctrl.mini_playlist_dock_open
        && ctrl.mini_playlist_closing_until.is_some_and(|u| now < u);

    // Zero outer box-shadow on capsules so Win32 transparent window never shows a clipped gray halo.
    let mut rig = div()
        .size_full()
        .bg(rgba(0x00000000))
        .p(px(2.0))
        .flex()
        .flex_col()
        .items_center()
        .justify_start()
        .gap(px(6.0))
        .child(if ctrl.mini_lyrics_dock_open || lyrics_closing {
            render_lyrics_dock(shell, lyrics_closing, cx)
        } else {
            // Reserve fixed 44px upper slot (clipped click-through via Win32 SetWindowRgn) so `main_bar` stays pinned at y=52px.
            div().w_full().h(px(44.0)).flex_shrink_0().into_any_element()
        })
        .child(render_main_capsule(shell, cx));

    if ctrl.mini_playlist_dock_open || playlist_closing {
        rig = rig.child(render_playlist_dock(shell, playlist_closing, cx));
    }

    rig.into_any_element()
}

fn mini_drag_or_restore_mouse_down(
    this: &mut PlayerShell,
    ev: &MouseDownEvent,
    cx: &mut Context<PlayerShell>,
) {
    if this.ctrl.mini_loop_menu_open {
        this.ctrl.mini_loop_menu_open = false;
        cx.notify();
    }
    if ev.click_count == 2 {
        this.ctrl.pending_window_drag = None;
        this.ctrl.snapshot.mini_audio_mode = false;
        cx.notify();
    } else {
        this.ctrl.pending_window_drag = Some((f32::from(ev.position.x), f32::from(ev.position.y)));
    }
}

#[allow(clippy::too_many_arguments)]
fn mini_ctrl_btn(
    id: &'static str,
    tip: &'static str,
    icon: IconKind,
    active: bool,
    tip_below: bool,
    tokens: crate::theme::tokens::ThemeTokens,
    on_click: impl Fn(&gpui::ClickEvent, &mut gpui::Window, &mut gpui::App) + 'static,
    cx: &mut Context<PlayerShell>,
) -> AnyElement {
    with_tip(
        id,
        tip.into(),
        None,
        tip_below,
        icon_button(id, icon, 24.0, 13.5, tokens, active, false, on_click),
        cx,
    )
}

fn render_lyrics_dock(
    shell: &PlayerShell,
    closing: bool,
    cx: &mut Context<PlayerShell>,
) -> AnyElement {
    let ctrl = &shell.ctrl;
    let tokens = ctrl.tokens();
    let has_real_lyrics = ctrl
        .current_lyrics
        .as_ref()
        .is_some_and(|d| !d.lines.is_empty());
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
        .unwrap_or_default();

    let anim_id = SharedString::from(format!(
        "mini-lyrics-dock-{}-{}",
        if closing { "out" } else { "in" },
        ctrl.mini_lyrics_seq
    ));

    let mut card = div()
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
        .on_mouse_down(MouseButton::Left, cx.listener(|this, ev, _, cx| {
            mini_drag_or_restore_mouse_down(this, ev, cx);
        }));

    if has_real_lyrics {
        card = card
            .child(
                div()
                    .max_w_full()
                    .overflow_hidden()
                    .whitespace_nowrap()
                    .text_ellipsis()
                    .text_size(px(12.0))
                    .font_weight(gpui::FontWeight::SEMIBOLD)
                    .text_color(tokens.fg_primary)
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
            }));
    } else {
        // Subtle actionable empty state: drag anywhere on the bar, or click the ghost pill to load .lrc
        card = card.child(
            div()
                .id("mini-load-lrc-btn")
                .h(px(24.0))
                .px(px(9.0))
                .rounded(px(6.0))
                .flex()
                .items_center()
                .gap(px(5.0))
                .text_size(px(11.5))
                .text_color(tokens.fg_muted)
                .cursor_pointer()
                .hover(|s| s.bg(tokens.control_fill).text_color(tokens.fg_primary))
                .active(|s| s.bg(tokens.row_pressed))
                .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                .on_click(cx.listener(|this, _, _, cx| {
                    cx.stop_propagation();
                    this.load_external_lyrics_async(cx);
                }))
                .child(render_icon(IconKind::LyricsNote, 12.0, tokens.fg_muted))
                .child("暂无歌词 · 加载歌词"),
        );
    }

    // Wrap in a fixed 44px relative slot so the inner slide animation never shifts `main_bar` below it.
    div()
        .w_full()
        .h(px(44.0))
        .flex_shrink_0()
        .relative()
        .child(card.with_animation(
            anim_id,
            Animation::new(crate::components::motion::motion_duration(if closing {
                145
            } else {
                165
            }))
            .with_easing(ease_out_quint()),
            move |el, t| {
                let op = if closing { (1.0 - t).max(0.0) } else { t };
                if crate::components::motion::is_reduced_motion() {
                    el.opacity(op)
                } else {
                    let dy = if closing { 5.0 * t } else { 5.0 * (1.0 - t) };
                    el.opacity(op).top(px(dy))
                }
            },
        ))
        .into_any_element()
}

fn render_main_capsule(
    shell: &PlayerShell,
    cx: &mut Context<PlayerShell>,
) -> AnyElement {
    let ctrl = &shell.ctrl;
    let tokens = ctrl.tokens();
    let dur = ctrl.snapshot.duration_sec;
    let pos = ctrl.snapshot.position_sec;
    let progress = if dur > 0.1 {
        (pos / dur).clamp(0.0, 1.0) as f32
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
    let time_str = if ctrl.show_remaining_time && dur > 0.1 {
        format_timecode((dur - pos).max(0.0), true)
    } else {
        format_timecode(pos, false)
    };

    let cover_el = match ctrl.current_cover_image.as_ref() {
        Some(render_img) => img(ImageSource::Render(Arc::clone(render_img)))
            .size_full()
            .rounded(px(8.0))
            .object_fit(ObjectFit::Cover)
            .into_any_element(),
        None => {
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
                if this.ctrl.snapshot.duration_sec <= 0.1 {
                    return;
                }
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
                if this.ctrl.snapshot.duration_sec > 0.1
                    && crate::components::slider::is_slider_dragging(MINI_SCRUB_DRAG_ID)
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
                move |b, _, _| capture_scrub.set(Some(b)),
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

    let tip_below = !ctrl.mini_lyrics_dock_open && ctrl.mini_playlist_dock_open;
    let play_btn = with_tip(
        "mini-play",
        if ctrl.snapshot.is_playing {
            "暂停".into()
        } else {
            "播放".into()
        },
        None,
        tip_below,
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
    );

    let prev_btn = mini_ctrl_btn(
        "mini-prev",
        "上一曲",
        IconKind::Prev,
        false,
        tip_below,
        tokens,
        cx.listener(|this, _, _, cx| {
            this.ctrl.step_playlist(-1);
            cx.notify();
        }),
        cx,
    );
    let next_btn = mini_ctrl_btn(
        "mini-next",
        "下一曲",
        IconKind::Next,
        false,
        tip_below,
        tokens,
        cx.listener(|this, _, _, cx| {
            this.ctrl.step_playlist(1);
            cx.notify();
        }),
        cx,
    );
    let lrc_btn = mini_ctrl_btn(
        "mini-lrc-toggle",
        if ctrl.mini_lyrics_dock_open {
            "收起歌词"
        } else {
            "展开歌词"
        },
        IconKind::LyricsNote,
        ctrl.mini_lyrics_dock_open,
        tip_below,
        tokens,
        cx.listener(|this, _, _, cx| {
            let next = !this.ctrl.mini_lyrics_dock_open;
            this.ctrl.mini_lyrics_dock_open = next;
            this.ctrl.mini_lyrics_seq = this.ctrl.mini_lyrics_seq.wrapping_add(1);
            this.ctrl.mini_lyrics_closing_until =
                (!next).then(|| Instant::now() + Duration::from_millis(145));
            cx.notify();
        }),
        cx,
    );
    let queue_btn = mini_ctrl_btn(
        "mini-queue-toggle",
        if ctrl.mini_playlist_dock_open {
            "收起播放列表"
        } else {
            "展开播放列表"
        },
        IconKind::Playlist,
        ctrl.mini_playlist_dock_open,
        tip_below,
        tokens,
        cx.listener(|this, _, _, cx| {
            let next = !this.ctrl.mini_playlist_dock_open;
            this.ctrl.mini_playlist_dock_open = next;
            if !next {
                this.ctrl.mini_loop_menu_open = false;
            }
            this.ctrl.mini_playlist_seq = this.ctrl.mini_playlist_seq.wrapping_add(1);
            this.ctrl.mini_playlist_closing_until =
                (!next).then(|| Instant::now() + Duration::from_millis(145));
            cx.notify();
        }),
        cx,
    );
    let restore_btn = mini_ctrl_btn(
        "mini-restore-btn",
        "返回主窗口",
        IconKind::ExpandWindow,
        false,
        tip_below,
        tokens,
        cx.listener(|this, _, _, cx| {
            this.ctrl.mini_loop_menu_open = false;
            this.ctrl.snapshot.mini_audio_mode = false;
            cx.notify();
        }),
        cx,
    );

    div()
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
        .on_mouse_down(MouseButton::Left, cx.listener(|this, ev, _, cx| {
            mini_drag_or_restore_mouse_down(this, ev, cx);
        }))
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
                                .id("mini-timecode-toggle")
                                .flex_shrink_0()
                                .font_family(crate::theme::tokens::mono_font_family())
                                .text_size(px(10.5))
                                .text_color(tokens.fg_muted)
                                .cursor_pointer()
                                .hover(|s| s.text_color(tokens.fg_primary))
                                .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.ctrl.show_remaining_time = !this.ctrl.show_remaining_time;
                                    cx.notify();
                                }))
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
                .child(prev_btn)
                .child(play_btn)
                .child(next_btn)
                .child(
                    div()
                        .w(px(1.0))
                        .h(px(12.0))
                        .mx(px(2.0))
                        .bg(tokens.border_subtle),
                )
                .child(lrc_btn)
                .child(queue_btn)
                .child(restore_btn),
        )
        .child(progress_scrubber)
        .into_any_element()
}

fn render_playlist_dock(
    shell: &PlayerShell,
    closing: bool,
    cx: &mut Context<PlayerShell>,
) -> AnyElement {
    let ctrl = &shell.ctrl;
    let tokens = ctrl.tokens();
    let active_path = ctrl
        .snapshot
        .media_path
        .as_ref()
        .map(|p| p.to_string_lossy().into_owned())
        .unwrap_or_default();

    let audio_items: Vec<_> = ctrl
        .playlist_items
        .iter()
        .filter(|it| it.media_kind == MediaKind::Audio)
        .collect();
    let audio_count = audio_items.len();

    let raw_scroll_top = (-f32::from(ctrl.scrolls.mini_playlist.offset().y)).max(0.0);
    let viewport_h = f32::from(ctrl.scrolls.mini_playlist.bounds().size.height).max(126.0);
    let total_content_h = (audio_count as f32) * MINI_ROW_STRIDE_PX;
    let max_scroll = (total_content_h - viewport_h).max(0.0);
    let scroll_top = raw_scroll_top.clamp(0.0, max_scroll);
    if raw_scroll_top > max_scroll + 1.0 {
        ctrl.scrolls
            .mini_playlist
            .set_offset(gpui::point(px(0.0), px(-max_scroll)));
    }

    let (start, end, top_spacer, bottom_spacer) =
        compute_mini_virtual_window(audio_count, scroll_top, viewport_h);

    let mut list = div()
        .id("mini-playlist-scroll")
        .size_full()
        .pr(px(8.0))
        .flex()
        .flex_col();

    if audio_count == 0 {
        list = list.child(
            div()
                .py(px(36.0))
                .text_center()
                .text_size(px(12.0))
                .text_color(tokens.fg_muted)
                .child("暂无音频曲目"),
        );
    } else {
        if top_spacer > 0.5 {
            list = list.child(div().w_full().h(px(top_spacer)).flex_shrink_0());
        }
        for (i, item) in audio_items[start..end].iter().enumerate() {
            let abs_idx = start + i;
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
                    .w_full()
                    .h(px(MINI_ROW_STRIDE_PX))
                    .pb(px(2.0))
                    .flex_shrink_0()
                    .child(
                        div()
                            .id(SharedString::from(format!("mini-pl-item-{abs_idx}")))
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
                            .hover(|s| if is_cur { s } else { s.bg(tokens.control_fill) })
                            .active(|s| s.bg(tokens.row_pressed))
                            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                            .on_click(cx.listener(move |this, _, _, cx| {
                                this.ctrl.mini_loop_menu_open = false;
                                this.ctrl.open_path(p.clone(), true);
                                cx.notify();
                            }))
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
                    ),
            );
        }
        if bottom_spacer > 0.5 {
            list = list.child(div().w_full().h(px(bottom_spacer)).flex_shrink_0());
        }
    }

    let (cur_loop_icon, _) = loop_mode_meta(ctrl.loop_mode);
    let cur_loop_lbl = ctrl
        .i18n
        .tr(crate::playlist::drawer::loop_mode_i18n_key(ctrl.loop_mode));
    let mini_loop_popover = (ctrl.mini_loop_menu_open && !closing).then(|| {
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
        &ctrl.scrolls.mini_playlist,
        ctrl,
        cx,
    );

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
                if closing { "out" } else { "in" },
                ctrl.mini_playlist_seq
            )),
            Animation::new(crate::components::motion::motion_duration(if closing {
                145
            } else {
                180
            }))
            .with_easing(ease_out_quint()),
            move |el, t| {
                let op = if closing { (1.0 - t).max(0.0) } else { t };
                if crate::components::motion::is_reduced_motion() {
                    el.opacity(op)
                } else {
                    let dy = if closing {
                        -6.0 * t
                    } else {
                        -6.0 * (1.0 - t)
                    };
                    el.opacity(op).mt(px(dy))
                }
            },
        )
        .into_any_element()
}
