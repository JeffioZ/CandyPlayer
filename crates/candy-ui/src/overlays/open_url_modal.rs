//! `Ctrl+U` Open Network Address modal (`http/https/m3u8/rtsp/rtmp/smb/dav`).

use crate::app_shell::PlayerShell;
use crate::child_window::ChildWindowKind;
use crate::components::button::{ghost_button, icon_button, primary_button, secondary_button};
use crate::components::popover_row::{modal_footer_bar, modal_header_bar};
use crate::components::svg_icon::IconKind;
use gpui::{
    AnyElement, Context, InteractiveElement, IntoElement, ParentElement, Styled, div, px,
};

pub fn render_open_url_window_content(
    shell: &PlayerShell,
    cx: &mut Context<PlayerShell>,
) -> AnyElement {
    let ctrl = &shell.ctrl;
    let tokens = ctrl.tokens();
    let raw = ctrl.open_url_input.trim();
    let has_text = !ctrl.open_url_input.is_empty();
    let can_play = (raw.contains("://") && raw.len() > 7) || (raw.starts_with(r"\\") && raw.len() > 4);

    let display_text = if has_text {
        ctrl.open_url_input.clone()
    } else {
        ctrl.i18n.tr("open_url_placeholder").to_string()
    };

    let header = modal_header_bar(
        ctrl.i18n.tr("open_url_nas"),
        icon_button(
            "open-url-close-btn",
            IconKind::Close,
            28.0,
            13.0,
            tokens,
            false,
            false,
            cx.listener(|this, _, _, cx| {
                this.ctrl.close_child_window(ChildWindowKind::OpenUrl);
                cx.notify();
            }),
        ),
        tokens,
    );

    let body = div()
        .flex_1()
        .px(px(20.0))
        .py(px(16.0))
        .flex()
        .flex_col()
        .justify_center()
        .gap(px(10.0))
        .child(
            div()
                .w_full()
                .h(px(38.0))
                .px(px(12.0))
                .rounded(px(10.0))
                .border_1()
                .border_color(if has_text && !can_play {
                    tokens.accent_hdr
                } else if has_text {
                    tokens.selected_row_border
                } else {
                    tokens.border_control
                })
                .bg(tokens.control_fill)
                .flex()
                .items_center()
                .gap(px(8.0))
                .overflow_hidden()
                .child(
                    div()
                        .flex_1()
                        .min_w(px(0.0))
                        .overflow_hidden()
                        .whitespace_nowrap()
                        .text_ellipsis()
                        .text_size(px(13.0))
                        .text_color(if has_text {
                            tokens.fg_primary
                        } else {
                            tokens.fg_muted
                        })
                        .child(display_text),
                )
                .children(has_text.then(|| {
                    ghost_button(
                        "open-url-clear-btn",
                        ctrl.i18n.tr("action_clear"),
                        tokens,
                        false,
                        cx.listener(|this, _, _, cx| {
                            this.ctrl.open_url_input.clear();
                            cx.notify();
                        }),
                    )
                })),
        )
        .child(
            div()
                .text_size(px(11.0))
                .text_color(if has_text && !can_play {
                    tokens.accent_hdr
                } else if can_play {
                    tokens.accent_ok
                } else {
                    tokens.fg_muted
                })
                .child(if has_text && !can_play {
                    ctrl.i18n.tr("open_url_invalid").to_string()
                } else {
                    ctrl.i18n.tr("open_url_hint").to_string()
                }),
        );

    let footer = modal_footer_bar(
        ghost_button(
            "open-url-paste-btn",
            ctrl.i18n.tr("action_paste_clipboard"),
            tokens,
            false,
            cx.listener(|this, _, _, cx| {
                if let Some(item) = cx.read_from_clipboard()
                    && let Some(text) = item.text()
                {
                    this.ctrl.open_url_input = text.trim().to_string();
                    cx.notify();
                }
            }),
        ),
        div()
            .flex_shrink_0()
            .flex()
            .items_center()
            .gap(px(8.0))
            .child(secondary_button(
                "open-url-cancel-btn",
                ctrl.i18n.tr("action_cancel"),
                tokens,
                false,
                false,
                cx.listener(|this, _, _, cx| {
                    this.ctrl.close_child_window(ChildWindowKind::OpenUrl);
                    cx.notify();
                }),
            ))
            .child(primary_button(
                "open-url-play-btn",
                ctrl.i18n.tr("action_play"),
                tokens,
                !can_play,
                cx.listener(|this, _, _, cx| {
                    let url = this.ctrl.open_url_input.trim().to_string();
                    if !url.is_empty() {
                        this.ctrl.close_child_window(ChildWindowKind::OpenUrl);
                        this.ctrl.open_url(&url);
                        cx.notify();
                    }
                }),
            ))
            .into_any_element(),
        tokens,
    );

    div()
        .id("open-url-modal")
        .size_full()
        .flex()
        .flex_col()
        .child(header)
        .child(body)
        .child(footer)
        .into_any_element()
}
