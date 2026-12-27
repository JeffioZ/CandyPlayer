//! Universal Synced Lyrics Scroller: bilingual primary + translation, focal depth ladder (`1.0 / 0.48 / 0.31 / 0.20`),
//! single-click direct seek on timed lyrics, and safe free-reading mode on untimed plain text.

use crate::app_shell::PlayerShell;
use crate::components::button::secondary_button;
use crate::components::scrollbar::with_vertical_scrollbar;
use gpui::{
    AnyElement, Context, InteractiveElement, IntoElement, MouseButton, ParentElement, SharedString,
    Styled, div, px,
};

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
                    .child("未找到同步歌词"),
            )
            .child(secondary_button(
                "empty-load-lrc-btn",
                "+ 加载歌词 (.lrc / .elrc / .ttml / .yrc)",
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
        .gap(px(14.0));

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
                    .text_size(px(if is_current { main_px } else { (main_px - 3.0).max(14.0) }))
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
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(move |this, _, _, cx| {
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
            cx,
        ))
        .into_any_element()
}
