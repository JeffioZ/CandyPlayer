//! Dynamic built-in Chapters tab (`章节`) for UHD Blu-ray & concert videos.

use crate::app_shell::PlayerShell;
use crate::components::scrollbar::with_vertical_scrollbar;
use crate::controller::format_timecode;
use gpui::{
    AnyElement, Context, InteractiveElement, IntoElement, MouseButton, ParentElement, SharedString,
    StatefulInteractiveElement, Styled, div, px, rgba,
};

pub fn render_chapters_tab(
    shell: &PlayerShell,
    cx: &mut Context<PlayerShell>,
) -> AnyElement {
    let ctrl = &shell.ctrl;
    let tokens = ctrl.tokens();
    let pos = ctrl.snapshot.position_sec;

    let mut list = div()
        .id("chapters-scroll")
        .size_full()
        .pr(px(8.0))
        .flex()
        .flex_col()
        .gap(px(4.0));

    for (i, ch) in ctrl.snapshot.chapters.iter().enumerate() {
        let next_start = ctrl
            .snapshot
            .chapters
            .get(i + 1)
            .map_or(f64::INFINITY, |n| n.start_sec);
        let active = pos >= ch.start_sec && pos < next_start;
        let seek_to = ch.start_sec;
        let id = SharedString::from(format!("chapter-row-{i}"));

        list = list.child(
            div()
                .id(id)
                .w_full()
                .px(px(10.0))
                .py(px(8.0))
                .rounded(px(8.0))
                .border_1()
                .border_color(if active {
                    tokens.selected_row_border
                } else {
                    rgba(0x00000000)
                })
                .bg(if active {
                    tokens.selected_row_bg
                } else {
                    rgba(0x00000000)
                })
                .flex()
                .items_center()
                .justify_between()
                .gap(px(10.0))
                .cursor_pointer()
                .hover(|s| {
                    if active {
                        s
                    } else {
                        s.bg(tokens.control_fill)
                    }
                })
                .active(|s| s.bg(tokens.row_pressed))
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(move |this, _, _, cx| {
                        let _ = this.ctrl.engine.seek_absolute(seek_to);
                        this.ctrl.snapshot.position_sec = seek_to;
                        cx.notify();
                    }),
                )
                .child(
                    div()
                        .flex_1()
                        .overflow_hidden()
                        .whitespace_nowrap()
                        .text_ellipsis()
                        .text_size(px(12.0))
                        .text_color(tokens.fg_primary)
                        .child(ch.title.clone()),
                )
                .child(
                    div()
                        .flex_shrink_0()
                        .whitespace_nowrap()
                        .text_size(px(11.0))
                        .text_color(tokens.fg_muted)
                        .child(format_timecode(ch.start_sec, false)),
                ),
        );
    }

    div()
        .flex_1()
        .min_h(px(0.0))
        .child(with_vertical_scrollbar(
            "chapters-scrollbar",
            list,
            &ctrl.scrolls.playlist_chapters,
            ctrl,
            cx,
        ))
        .into_any_element()
}
