//! Recent playback date-grouped view (`今天 / 昨天 / 本周 / 更早`, hiding empty groups).

use crate::app_shell::PlayerShell;
use crate::components::scrollbar::with_vertical_scrollbar;
use gpui::{
    AnyElement, Context, InteractiveElement, IntoElement, MouseButton, ParentElement, SharedString,
    StatefulInteractiveElement, Styled, div, px,
};
use std::path::PathBuf;

pub fn render_recent_groups(
    shell: &PlayerShell,
    cx: &mut Context<PlayerShell>,
) -> AnyElement {
    let tokens = shell.ctrl.tokens();
    let groups = &shell.ctrl.cached_recent_groups;

    if groups.is_empty() {
        return div()
            .flex_1()
            .flex()
            .flex_col()
            .items_center()
            .justify_center()
            .gap(px(4.0))
            .child(
                div()
                    .text_size(px(13.0))
                    .text_color(tokens.fg_secondary)
                    .child("暂无最近播放记录"),
            )
            .child(
                div()
                    .text_size(px(12.0))
                    .text_color(tokens.fg_muted)
                    .child("播放过的文件会自动按日期归档"),
            )
            .into_any_element();
    }

    let mut scroll = div()
        .id("recent-history-scroll")
        .size_full()
        .pr(px(8.0))
        .flex()
        .flex_col()
        .gap(px(6.0));

    let mut row_seq = 0usize;
    for (group, entries) in groups {
        scroll = scroll.child(
            div()
                .mt(px(6.0))
                .mb(px(2.0))
                .px(px(6.0))
                .text_size(px(11.0))
                .font_weight(gpui::FontWeight::SEMIBOLD)
                .text_color(tokens.fg_muted)
                .child(group.label_zh()),
        );
        for entry in entries {
            let target = PathBuf::from(&entry.path);
            let id = SharedString::from(format!("recent-row-{row_seq}"));
            row_seq += 1;
            scroll = scroll.child(
                div()
                    .id(id)
                    .w_full()
                    .px(px(10.0))
                    .py(px(7.0))
                    .rounded(px(8.0))
                    .flex()
                    .items_center()
                    .justify_between()
                    .cursor_pointer()
                    .hover(|s| s.bg(tokens.control_fill))
                    .active(|s| s.bg(tokens.row_pressed))
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(move |this, _, _, cx| {
                            this.ctrl.open_path(target.clone(), true);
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
                            .child(entry.title.clone()),
                    ),
            );
        }
    }

    div()
        .flex_1()
        .min_h(px(0.0))
        .child(with_vertical_scrollbar(
            "recent-scrollbar",
            scroll,
            &shell.ctrl.scrolls.playlist_recent,
            &shell.ctrl,
            cx,
        ))
        .into_any_element()
}
