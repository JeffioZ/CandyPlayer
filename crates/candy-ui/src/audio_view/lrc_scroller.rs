//! Universal Synced Lyrics Scroller: bilingual primary + translation, focal depth ladder (`1.0 / 0.48 / 0.31 / 0.20`),
//! single-click direct seek on timed lyrics, and safe free-reading mode on untimed plain text.

use crate::app_shell::PlayerShell;
use crate::components::button::secondary_button;
use crate::components::motion::is_reduced_motion;
use crate::components::scrollbar::with_vertical_scrollbar;
use gpui::{
    AnyElement, Context, InteractiveElement, IntoElement, MouseButton, ParentElement,
    ScrollEvent, SharedString, StatefulInteractiveElement, Styled, canvas, div, point, px,
};
use std::time::{Duration, Instant};

pub fn render_lrc_scroller(
    shell: &PlayerShell,
    cx: &mut Context<PlayerShell>,
) -> AnyElement {
    let ctrl = &shell.ctrl;
    let tokens = ctrl.tokens();

    let Some(doc) = ctrl.current_lyrics.as_ref().filter(|d| !d.lines.is_empty()) else {
        return div()
            .flex_1()
            .h_full()
            .flex()
            .flex_col()
            .items_center()
            .justify_center()
            .gap(px(10.0))
            .child(
                div()
                    .text_size(px(14.0))
                    .text_color(tokens.fg_muted)
                    .child("暂无歌词"),
            )
            .child(secondary_button(
                "empty-load-lrc-btn",
                "加载歌词",
                tokens,
                false,
                false,
                cx.listener(|this, _, _, cx| {
                    this.load_external_lyrics_async(cx);
                }),
            ))
            .into_any_element();
    };

    let pos_ms = ((ctrl.snapshot.position_sec.max(0.0) * 1000.0) - ctrl.lyric_delay_ms as f64)
        .max(0.0)
        .round() as u64;
    let active_idx = doc.active_line_index(pos_ms);
    let show_trans = ctrl.settings.av.show_bilingual_lyric_translation;
    let main_px = f32::from(ctrl.settings.av.lyric_font_size_px.clamp(16, 30));

    let mut scroll = div()
        .id("lyrics-scroller")
        .size_full()
        .py(px(28.0))
        .flex()
        .flex_col()
        .gap(px(14.0))
        .on_scroll(cx.listener(|this, _ev: &ScrollEvent, _, _| {
            // Pause auto-follow for 3.5s when user manually scrolls lyrics.
            this.ctrl.lyrics_user_scroll_until =
                Some(Instant::now() + Duration::from_millis(3500));
        }));

    let shell_entity = cx.entity().clone();
    let reduced = is_reduced_motion();

    for (idx, line) in doc.lines.iter().enumerate() {
        let dist = active_idx.map_or(0, |a| a.abs_diff(idx));
        let is_current = active_idx == Some(idx);
        let opacity = if !doc.is_timed || is_current {
            1.0
        } else {
            match dist {
                1 => 0.48,
                2 => 0.31,
                _ => 0.20,
            }
        };

        let mut row = div()
            .id(SharedString::from(format!("lrc-line-{idx}")))
            .relative()
            .w_full()
            .px(px(12.0))
            .py(px(4.0))
            .rounded(px(8.0))
            .opacity(opacity)
            .flex()
            .flex_col()
            .gap(px(3.0))
            .child(
                div()
                    // Uniform `main_px` size across lines prevents vertical reflow jitter on line advance;
                    // visual hierarchy is carried cleanly by weight, color, and focal depth opacity.
                    .text_size(px(main_px))
                    .font_weight(if is_current {
                        gpui::FontWeight::SEMIBOLD
                    } else {
                        gpui::FontWeight::MEDIUM
                    })
                    .text_color(if is_current {
                        tokens.fg_primary
                    } else {
                        tokens.fg_secondary
                    })
                    .child(line.text.clone()),
            );

        // Smooth frame-rate-independent damped auto-scroll to center the active timed lyric line (drops to 0fps once settled).
        if doc.is_timed && is_current {
            let handle = ctrl.scrolls.lyrics.clone();
            let shell_for_scroll = shell_entity.clone();
            row = row.child(
                canvas(
                    move |line_bounds, window, cx| {
                        thread_local! {
                            static LAST_SCROLL_AT: std::cell::Cell<Option<Instant>> = const { std::cell::Cell::new(None) };
                        }
                        let viewport = handle.bounds();
                        let vp_h = f32::from(viewport.size.height);
                        if vp_h <= 20.0 {
                            return;
                        }
                        let paused = shell_for_scroll
                            .read(cx)
                            .ctrl
                            .lyrics_user_scroll_until
                            .is_some_and(|u| Instant::now() < u);
                        if paused {
                            LAST_SCROLL_AT.with(|c| c.set(None));
                            return;
                        }
                        let cur_top = (-f32::from(handle.offset().y)).max(0.0);
                        let max_top = f32::from(handle.max_offset().y).max(0.0);
                        let desired_shift =
                            f32::from(line_bounds.center().y) - f32::from(viewport.center().y);
                        let target_top = (cur_top + desired_shift).clamp(0.0, max_top);
                        let diff = target_top - cur_top;
                        if diff.abs() < 0.75 {
                            LAST_SCROLL_AT.with(|c| c.set(None));
                            return;
                        }
                        let now = Instant::now();
                        let dt = LAST_SCROLL_AT
                            .with(|c| c.replace(Some(now)))
                            .map_or(1.0 / 60.0, |prev| now.saturating_duration_since(prev).as_secs_f32())
                            .clamp(1.0 / 240.0, 0.05);
                        let alpha = 1.0 - (-10.5 * dt).exp();
                        let next_top = if reduced || diff.abs() < 1.5 {
                            target_top
                        } else {
                            cur_top + diff * alpha
                        };
                        handle.set_offset(point(px(0.0), px(-next_top)));
                        if !reduced && (target_top - next_top).abs() >= 0.75 {
                            window.request_animation_frame();
                        } else {
                            LAST_SCROLL_AT.with(|c| c.set(None));
                        }
                    },
                    |_, _, _, _| {},
                )
                .absolute()
                .inset_0(),
            );
        }

        if show_trans
            && let Some(tr) = &line.translation
        {
            row = row.child(
                div()
                    .text_size(px(14.0))
                    .text_color(tokens.fg_secondary)
                    .child(tr.clone()),
            );
        }

        // Timed formats support 1-click direct seek; untimed plain text disables seeking to prevent wrong ratio jumps!
        if doc.is_timed {
            let seek_sec = line.start_ms as f64 / 1000.0;
            row = row
                .cursor_pointer()
                .hover(|s| s.opacity(0.92).bg(tokens.control_fill))
                .active(|s| s.bg(tokens.row_pressed))
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(move |this, _, _, cx| {
                        cx.stop_propagation();
                        this.ctrl.lyrics_user_scroll_until = None;
                        let _ = this.ctrl.engine.seek_absolute(seek_sec);
                        this.ctrl.snapshot.position_sec = seek_sec;
                        cx.notify();
                    }),
                );
        }

        scroll = scroll.child(row);
    }

    div()
        .flex_1()
        .h_full()
        .min_w(px(0.0))
        .min_h(px(0.0))
        .child(with_vertical_scrollbar(
            "lyrics-scrollbar",
            scroll,
            &ctrl.scrolls.lyrics,
            ctrl,
            cx,
        ))
        .into_any_element()
}
