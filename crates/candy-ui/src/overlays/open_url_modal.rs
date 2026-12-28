//! `Ctrl+U` Open Network Stream / URL modal (`http/https/m3u8/rtsp/rtmp/smb/dav`).

use crate::app_shell::PlayerShell;
use crate::child_window::ChildWindowKind;
use crate::components::button::{icon_button, primary_button, secondary_button};
use crate::components::svg_icon::IconKind;
use gpui::{
    AnyElement, Context, InteractiveElement, IntoElement, ParentElement, Styled,
    WindowControlArea, div, px,
};

pub fn render_open_url_window_content(
    shell: &PlayerShell,
    cx: &mut Context<PlayerShell>,
) -> AnyElement {
    let ctrl = &shell.ctrl;
    let tokens = ctrl.tokens();
    let raw = ctrl.open_url_input.trim();
    let has_text = !ctrl.open_url_input.is_empty();
    let can_play = raw.contains("://") && raw.len() > 7;

    let display_text = if has_text {
        ctrl.open_url_input.clone()
    } else {
        "输入或粘贴流媒体网址（如 https://… / .m3u8 / rtsp://）".to_string()
    };

    div()
        .id("open-url-modal")
        .size_full()
        .px(px(18.0))
        .pt(px(13.0))
        .pb(px(18.0))
        .flex()
        .flex_col()
        .justify_between()
        .gap(px(12.0))
        .child(
            div()
                .flex()
                .items_center()
                .justify_between()
                .gap(px(10.0))
                .child(
                    div()
                        .flex_1()
                        .window_control_area(WindowControlArea::Drag)
                        .text_size(px(14.0))
                        .font_weight(gpui::FontWeight::SEMIBOLD)
                        .text_color(tokens.fg_primary)
                        .child(ctrl.i18n.tr("open_url_nas").to_string()),
                )
                .child(icon_button(
                    "open-url-close-btn",
                    IconKind::Close,
                    26.0,
                    12.5,
                    tokens,
                    false,
                    false,
                    cx.listener(|this, _, _, cx| {
                        this.ctrl.close_child_window(ChildWindowKind::OpenUrl);
                        cx.notify();
                    }),
                )),
        )
                    .child(
                        div()
                            .w_full()
                            .h(px(40.0))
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
                            ),
                    )
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .justify_between()
                            .gap(px(8.0))
                            .child(
                                div()
                                    .flex_1()
                                    .min_w(px(0.0))
                                    .overflow_hidden()
                                    .whitespace_nowrap()
                                    .text_ellipsis()
                                    .text_size(px(11.0))
                                    .text_color(if has_text && !can_play {
                                        tokens.accent_hdr
                                    } else {
                                        tokens.fg_muted
                                    })
                                    .child(if has_text && !can_play {
                                        "请输入包含协议前缀的完整地址（如 https:// 或 rtsp://）"
                                    } else {
                                        if cfg!(target_os = "macos") {
                                            "支持 HTTP / HLS (.m3u8) / RTSP / RTMP / WebDAV · Cmd+V 粘贴"
                                        } else {
                                            "支持 HTTP / HLS (.m3u8) / RTSP / RTMP / WebDAV · Ctrl+V 粘贴"
                                        }
                                    }),
                            )
                            .child(
                                div()
                                    .flex_shrink_0()
                                    .flex()
                                    .items_center()
                                    .gap(px(8.0))
                                    .child(secondary_button(
                                        "open-url-paste-btn",
                                        ctrl.i18n.tr("action_paste"),
                                        tokens,
                                        false,
                                        false,
                                        cx.listener(|this, _, _, cx| {
                                            if let Some(item) = cx.read_from_clipboard()
                                                && let Some(text) = item.text()
                                            {
                                                this.ctrl.open_url_input = text.trim().to_string();
                                                cx.notify();
                                            }
                                        }),
                                    ))
                                    .children(has_text.then(|| {
                                        secondary_button(
                                            "open-url-clear-btn",
                                            ctrl.i18n.tr("action_clear"),
                                            tokens,
                                            false,
                                            false,
                                            cx.listener(|this, _, _, cx| {
                                                this.ctrl.open_url_input.clear();
                                                cx.notify();
                                            }),
                                        )
                                    }))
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
                                    )),
                            ),
                    )
                    .into_any_element()
}
