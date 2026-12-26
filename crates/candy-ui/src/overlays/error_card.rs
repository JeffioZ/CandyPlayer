//! Non-blocking L2 Error Recovery Card (`重新定位 / 跳下一项 / 从列表移除`) & Left-Bottom `4.5s` Undo Toast (`Ctrl+Z`).

use crate::app_shell::PlayerShell;
use crate::components::button::{icon_button, primary_button, secondary_button};
use crate::components::svg_icon::IconKind;
use gpui::{AnyElement, Context, IntoElement, ParentElement, Styled, div, px};
use std::time::Instant;

pub fn render_error_recovery_card(
    shell: &PlayerShell,
    cx: &mut Context<PlayerShell>,
) -> Option<AnyElement> {
    let err = shell.ctrl.snapshot.active_error.as_ref()?;
    let tokens = shell.ctrl.tokens();
    let raw_path_str = err.raw_path.to_string_lossy().into_owned();

    Some(
        div()
            .absolute()
            .inset_0()
            .flex()
            .items_center()
            .justify_center()
            .child(
                div()
                    .w(px(368.0))
                    .p(px(16.0))
                    .rounded(px(14.0))
                    .border_1()
                    .border_color(tokens.border_glass)
                    .bg(tokens.l2_popover)
                    .flex()
                    .flex_col()
                    .gap(px(8.0))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .justify_between()
                            .child(
                                div()
                                    .text_size(px(13.5))
                                    .font_weight(gpui::FontWeight::SEMIBOLD)
                                    .text_color(tokens.accent_hdr)
                                    .child(err.title.clone()),
                            )
                            .child(icon_button(
                                "err-card-close",
                                IconKind::Close,
                                26.0,
                                12.0,
                                tokens,
                                false,
                                false,
                                cx.listener(|this, _, _, cx| {
                                    this.ctrl.snapshot.active_error = None;
                                    cx.notify();
                                }),
                            )),
                    )
                    .child(
                        div()
                            .text_size(px(11.5))
                            .text_color(tokens.fg_primary)
                            .child(err.display_path.clone()),
                    )
                    .child(
                        div()
                            .text_size(px(11.5))
                            .text_color(tokens.fg_muted)
                            .child(err.detail.clone()),
                    )
                    .child(
                        div()
                            .mt(px(4.0))
                            .flex()
                            .items_center()
                            .gap(px(8.0))
                            .child(primary_button(
                                "err-relocate-btn",
                                "重新定位",
                                tokens,
                                false,
                                cx.listener(|this, _, _, cx| {
                                    this.ctrl.snapshot.active_error = None;
                                    this.open_files_async(cx);
                                    cx.notify();
                                }),
                            ))
                            .child(secondary_button(
                                "err-next-btn",
                                "跳下一项",
                                tokens,
                                false,
                                false,
                                cx.listener(|this, _, _, cx| {
                                    this.ctrl.snapshot.active_error = None;
                                    this.ctrl.step_playlist(1);
                                    cx.notify();
                                }),
                            ))
                            .child(secondary_button(
                                "err-remove-btn",
                                "移除",
                                tokens,
                                true,
                                false,
                                cx.listener(move |this, _, _, cx| {
                                    let _ = this.ctrl.playlist_repo.remove_with_undo(&raw_path_str);
                                    this.ctrl.playlist_items =
                                        this.ctrl.playlist_repo.list_all().unwrap_or_default();
                                    this.ctrl.snapshot.active_error = None;
                                    this.ctrl.undo_banner = Some(crate::controller::UndoBanner {
                                        message: "已从播放列表移除 1 项".into(),
                                        expires_at: Instant::now()
                                            + std::time::Duration::from_millis(4500),
                                    });
                                    cx.notify();
                                }),
                            )),
                    ),
            )
            .into_any_element(),
    )
}

pub fn render_undo_toast(
    shell: &PlayerShell,
    cx: &mut Context<PlayerShell>,
) -> Option<AnyElement> {
    let banner = shell.ctrl.undo_banner.as_ref()?;
    if Instant::now() >= banner.expires_at {
        return None;
    }
    let tokens = shell.ctrl.tokens();

    Some(
        div()
            .absolute()
            .left(px(20.0))
            .bottom(px(96.0))
            .h(px(38.0))
            .px(px(12.0))
            .rounded(px(11.0))
            .border_1()
            .border_color(tokens.border_glass)
            .bg(tokens.l2_popover)
            .flex()
            .items_center()
            .gap(px(10.0))
            .child(
                div()
                    .text_size(px(12.0))
                    .text_color(tokens.fg_primary)
                    .child(banner.message.clone()),
            )
            .child(secondary_button(
                "undo-toast-btn",
                "撤销 (Ctrl+Z)",
                tokens,
                false,
                false,
                cx.listener(|this, _, _, cx| {
                    this.ctrl.undo_last_playlist_removal();
                    cx.notify();
                }),
            ))
            .into_any_element(),
    )
}
