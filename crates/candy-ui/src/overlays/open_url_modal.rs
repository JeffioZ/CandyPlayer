//! `Ctrl+U` Open Network Stream / URL modal (`http/https/m3u8/rtsp/rtmp/smb/dav`).

use crate::app_shell::PlayerShell;
use crate::components::button::{icon_button, primary_button, secondary_button};
use crate::components::motion::elevated_modal_shadow;
use crate::components::svg_icon::IconKind;
use crate::controller::ActivePopover;
use gpui::{
    Animation, AnimationExt as _, AnyElement, Context, InteractiveElement, IntoElement,
    MouseButton, ParentElement, Styled, div, ease_out_quint, px,
};
use std::time::Duration;

pub fn render_open_url_modal(
    shell: &PlayerShell,
    cx: &mut Context<PlayerShell>,
) -> Option<AnyElement> {
    let is_closing = shell.ctrl.is_popover_closing(ActivePopover::OpenUrl);
    if shell.ctrl.active_popover != Some(ActivePopover::OpenUrl) && !is_closing {
        return None;
    }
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

    Some(
        div()
            .id("open-url-scrim")
            .absolute()
            .inset_0()
            .bg(tokens.l4_scrim)
            .flex()
            .items_center()
            .justify_center()
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|this, _, _, cx| {
                    this.ctrl.close_active_popover();
                    cx.notify();
                }),
            )
            .child(
                div()
                    .id("open-url-modal")
                    .w(px(520.0))
                    .p(px(18.0))
                    .rounded(px(16.0))
                    .border_1()
                    .border_color(tokens.border_modal)
                    .bg(tokens.l3_modal)
                    .shadow(elevated_modal_shadow())
                    .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                    .on_mouse_up(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                    .flex()
                    .flex_col()
                    .gap(px(12.0))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .justify_between()
                            .child(
                                div()
                                    .text_size(px(14.5))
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
                                    this.ctrl.close_active_popover();
                                    cx.notify();
                                }),
                            )),
                    )
                    .child(
                        div()
                            .w_full()
                            .min_h(px(40.0))
                            .px(px(12.0))
                            .py(px(9.0))
                            .rounded(px(10.0))
                            .border_1()
                            .border_color(if has_text {
                                tokens.selected_row_border
                            } else {
                                tokens.border_control
                            })
                            .bg(tokens.control_fill)
                            .overflow_hidden()
                            .text_size(px(12.5))
                            .text_color(if has_text {
                                tokens.fg_primary
                            } else {
                                tokens.fg_muted
                            })
                            .child(display_text),
                    )
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .justify_between()
                            .gap(px(8.0))
                            .child(
                                div()
                                    .text_size(px(11.0))
                                    .text_color(tokens.fg_muted)
                                    .child("支持 HTTP / HLS (.m3u8) / RTSP / RTMP / WebDAV · Ctrl+V 粘贴"),
                            )
                            .child(
                                div()
                                    .flex_shrink_0()
                                    .flex()
                                    .items_center()
                                    .gap(px(8.0))
                                    .child(secondary_button(
                                        "open-url-paste-btn",
                                        "粘贴",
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
                                            "清空",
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
                                        "播放",
                                        tokens,
                                        !can_play,
                                        cx.listener(|this, _, _, cx| {
                                            let url = this.ctrl.open_url_input.trim().to_string();
                                            if !url.is_empty() {
                                                this.ctrl.close_active_popover();
                                                this.ctrl.open_url(&url);
                                                cx.notify();
                                            }
                                        }),
                                    )),
                            ),
                    )
                    .with_animation(
                        if is_closing { "open-url-exit" } else { "open-url-pop" },
                        Animation::new(Duration::from_millis(if is_closing { 130 } else { 190 }))
                            .with_easing(ease_out_quint()),
                        move |el, t| {
                            if is_closing {
                                el.opacity((1.0 - t).max(0.0)).mt(px(6.0 * t))
                            } else {
                                el.opacity(t).mt(px(-6.0 * (1.0 - t)))
                            }
                        },
                    ),
            )
            .into_any_element(),
    )
}
