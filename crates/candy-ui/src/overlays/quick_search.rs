//! `Ctrl+K` Quick Search modal over added local & NAS resources (backed by SQLite FTS5, never scans full disk).

use crate::app_shell::PlayerShell;
use crate::components::motion::elevated_modal_shadow;
use crate::components::scrollbar::with_vertical_scrollbar;
use crate::components::svg_icon::{IconKind, render_icon};
use crate::components::tooltip::kbd_badge;
use crate::controller::ActivePopover;
use gpui::{
    Animation, AnimationExt as _, AnyElement, Context, InteractiveElement, IntoElement,
    MouseButton, ParentElement, SharedString, Styled, div, ease_out_quint, px,
};
use std::path::PathBuf;
use std::time::Duration;

pub fn render_quick_search_modal(
    shell: &PlayerShell,
    cx: &mut Context<PlayerShell>,
) -> Option<AnyElement> {
    let is_closing = shell.ctrl.is_popover_closing(ActivePopover::QuickSearch);
    if shell.ctrl.active_popover != Some(ActivePopover::QuickSearch) && !is_closing {
        return None;
    }
    let ctrl = &shell.ctrl;
    let tokens = ctrl.tokens();
    let placeholder = ctrl.i18n.tr("quick_search_placeholder").to_string();
    let query_display = if ctrl.quick_search_query.is_empty() {
        placeholder
    } else {
        ctrl.quick_search_query.clone()
    };

    let mut results = div()
        .id("quick-search-results")
        .size_full()
        .pr(px(8.0))
        .flex()
        .flex_col()
        .gap(px(4.0));

    if ctrl.quick_search_hits.is_empty() {
        results = results.child(
            div()
                .h_full()
                .flex()
                .items_center()
                .justify_center()
                .text_size(px(13.0))
                .text_color(tokens.fg_muted)
                .child("未找到匹配项（仅检索已添加至播放器的资源）"),
        );
    } else {
        for (idx, hit) in ctrl.quick_search_hits.iter().enumerate() {
            let target_path = PathBuf::from(&hit.path);
            let row_id = SharedString::from(format!("qs-hit-{idx}"));
            let selected = idx == ctrl.quick_search_selected_idx;
            let sub = if hit.artist.is_empty() {
                hit.origin_label.clone()
            } else {
                format!("{} · {}", hit.artist, hit.album)
            };
            results = results.child(
                div()
                    .id(row_id)
                    .w_full()
                    .px(px(12.0))
                    .py(px(8.0))
                    .rounded(px(9.0))
                    .border_1()
                    .border_color(if selected {
                        tokens.selected_row_border
                    } else {
                        gpui::rgba(0x00000000)
                    })
                    .bg(if selected {
                        tokens.selected_row_bg
                    } else {
                        gpui::rgba(0x00000000)
                    })
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap(px(10.0))
                    .cursor_pointer()
                    .hover(|s| s.bg(tokens.control_hover))
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(move |this, _, _, cx| {
                            this.ctrl.close_active_popover();
                            this.ctrl.open_path(target_path.clone(), true);
                            cx.notify();
                        }),
                    )
                    .child(
                        div()
                            .flex_1()
                            .min_w(px(0.0))
                            .flex()
                            .flex_col()
                            .gap(px(2.0))
                            .child(
                                div()
                                    .overflow_hidden()
                                    .whitespace_nowrap()
                                    .text_ellipsis()
                                    .text_size(px(13.0))
                                    .font_weight(gpui::FontWeight::MEDIUM)
                                    .text_color(tokens.fg_primary)
                                    .child(hit.title.clone()),
                            )
                            .child(
                                div()
                                    .overflow_hidden()
                                    .whitespace_nowrap()
                                    .text_ellipsis()
                                    .text_size(px(11.0))
                                    .text_color(tokens.fg_muted)
                                    .child(sub),
                            ),
                    )
                    .child(kbd_badge(
                        if hit.format_tags.is_empty() {
                            "LOCAL".to_string()
                        } else {
                            hit.format_tags.clone()
                        },
                        tokens,
                    )),
            );
        }
    }

    Some(
        div()
            .id("quick-search-scrim")
            .absolute()
            .inset_0()
            .occlude()
            .bg(tokens.l4_scrim)
            .flex()
            .justify_center()
            .pt(px(64.0))
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|this, _, _, cx| {
                    cx.stop_propagation();
                    this.ctrl.close_active_popover();
                    cx.notify();
                }),
            )
            .child(
                div()
                    .id("quick-search-dialog")
                    .w(px(520.0))
                    .h(px(312.0))
                    .p(px(14.0))
                    .rounded(px(16.0))
                    .border_1()
                    .border_color(tokens.border_modal)
                    .bg(tokens.l3_modal)
                    .shadow(elevated_modal_shadow())
                    .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                    .flex()
                    .flex_col()
                    .gap(px(10.0))
                    .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                    .child(
                        div()
                            .h(px(36.0))
                            .px(px(10.0))
                            .rounded(px(9.0))
                            .border_1()
                            .border_color(tokens.border_control)
                            .bg(tokens.control_fill)
                            .flex()
                            .items_center()
                            .justify_between()
                            .gap(px(8.0))
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap(px(8.0))
                                    .child(render_icon(IconKind::Search, 15.0, tokens.fg_muted))
                                    .child(
                                        div()
                                            .text_size(px(13.0))
                                            .text_color(if ctrl.quick_search_query.is_empty() {
                                                tokens.fg_muted
                                            } else {
                                                tokens.fg_primary
                                            })
                                            .child(query_display),
                                    ),
                            )
                            .child(kbd_badge("Esc", tokens)),
                    )
                    .child(
                        div()
                            .w_full()
                            .h(px(240.0))
                            .child(with_vertical_scrollbar(
                                "qs-scrollbar",
                                results,
                                &ctrl.scrolls.quick_search,
                                ctrl,
                                cx,
                            )),
                    )
                    .with_animation(
                        if is_closing { "quick-search-exit" } else { "quick-search-pop" },
                        Animation::new(Duration::from_millis(if is_closing { 135 } else { 180 })).with_easing(ease_out_quint()),
                        move |el, t| {
                            if is_closing {
                                el.opacity((1.0 - t).max(0.0)).mt(px(6.0 * t))
                            } else {
                                el.opacity(t).mt(px(-6.0 * (1.0 - t)))
                            }
                        },
                    ),
            )
            .with_animation(
                if is_closing { "quick-search-scrim-exit" } else { "quick-search-scrim-fade" },
                Animation::new(Duration::from_millis(if is_closing { 135 } else { 150 })).with_easing(ease_out_quint()),
                move |el, t| el.opacity(if is_closing { (1.0 - t).max(0.0) } else { t }),
            )
            .into_any_element(),
    )
}
