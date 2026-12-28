//! L2 Error Recovery Card (`打开其他文件 / 跳下一项 / 移除记录` + `Esc`/backdrop dismiss) & Left-Bottom `4.5s` Undo Toast (`Ctrl+Z`).

use crate::app_shell::PlayerShell;
use crate::chrome::control_bar::with_tip;
use crate::components::button::{
    icon_button, primary_button, secondary_button, secondary_danger_button,
};
use crate::components::motion::elevated_popover_shadow;
use crate::components::svg_icon::IconKind;
use candy_core::state::ErrorKind;
use gpui::{
    Animation, AnimationExt as _, AnyElement, Context, InteractiveElement, IntoElement,
    MouseButton, ParentElement, Styled, div, ease_out_quint, px,
};
use std::time::Instant;

pub fn render_error_recovery_card(
    shell: &PlayerShell,
    win_w: f32,
    cx: &mut Context<PlayerShell>,
) -> Option<AnyElement> {
    let err = shell.ctrl.snapshot.active_error.as_ref()?;
    let tokens = shell.ctrl.tokens();
    let raw_path_str = err.raw_path.to_string_lossy().into_owned();
    let has_other_playlist_item = shell.ctrl.has_other_queue_item(&raw_path_str);
    let has_removable_record = shell.ctrl.has_removable_record(&raw_path_str);
    let card_w = (win_w - 32.0).clamp(260.0, 368.0);
    let title_color = match err.kind {
        ErrorKind::MissingFile => tokens.accent_hdr,
        ErrorKind::CorruptOrUnsupported | ErrorKind::NetworkDisconnected => tokens.accent_danger,
    };

    let path_el = div()
        .text_size(px(12.0))
        .text_color(tokens.fg_primary)
        .overflow_hidden()
        .whitespace_nowrap()
        .text_ellipsis()
        .child(err.display_path.clone())
        .into_any_element();
    let path_row = if !raw_path_str.is_empty() && err.display_path != raw_path_str {
        with_tip("err-card-path", raw_path_str.clone(), None, false, path_el, cx)
    } else {
        path_el
    };

    let tech_row = err.technical_detail.as_ref().map(|tech| {
        div()
            .text_size(px(11.0))
            .text_color(tokens.fg_muted)
            .opacity(0.82)
            .child(format!("详情：{tech}"))
    });

    Some(
        div()
            .absolute()
            .inset_0()
            .bg(tokens.l4_scrim)
            .flex()
            .items_center()
            .justify_center()
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|this, _, _, cx| {
                    cx.stop_propagation();
                    this.ctrl.dismiss_active_error();
                    cx.notify();
                }),
            )
            .child(
                div()
                    .w(px(card_w))
                    .px(px(16.0))
                    .pt(px(12.0))
                    .pb(px(16.0))
                    .rounded(px(14.0))
                    .border_1()
                    .border_color(tokens.border_glass)
                    .bg(tokens.l2_popover)
                    .shadow(elevated_popover_shadow())
                    .flex()
                    .flex_col()
                    .gap(px(8.0))
                    .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .justify_between()
                            .child(
                                div()
                                    .text_size(px(14.0))
                                    .font_weight(gpui::FontWeight::SEMIBOLD)
                                    .text_color(title_color)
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
                                    this.ctrl.dismiss_active_error();
                                    cx.notify();
                                }),
                            )),
                    )
                    .child(path_row)
                    .child(
                        div()
                            .text_size(px(12.0))
                            .text_color(tokens.fg_muted)
                            .child(err.detail.clone()),
                    )
                    .children(tech_row)
                    .child(
                        div()
                            .mt(px(4.0))
                            .flex()
                            .items_center()
                            .gap(px(8.0))
                            .child(primary_button(
                                "err-relocate-btn",
                                "打开其他文件",
                                tokens,
                                false,
                                cx.listener(|this, _, _, cx| {
                                    this.ctrl.dismiss_active_error();
                                    this.open_files_async(cx);
                                    cx.notify();
                                }),
                            ))
                            .child(secondary_button(
                                "err-next-btn",
                                "跳下一项",
                                tokens,
                                false,
                                !has_other_playlist_item,
                                cx.listener(|this, _, _, cx| {
                                    this.ctrl.step_playlist(1);
                                    cx.notify();
                                }),
                            ))
                            .child(secondary_danger_button(
                                "err-remove-btn",
                                "移除记录",
                                tokens,
                                !has_removable_record,
                                cx.listener(move |this, _, _, cx| {
                                    this.ctrl.remove_failed_media_entry(&raw_path_str);
                                    cx.notify();
                                }),
                            )),
                    ),
            )
            .with_animation(
                "err-card-in",
                Animation::new(crate::components::motion::motion_duration(175))
                    .with_easing(ease_out_quint()),
                |el, t| {
                    if crate::components::motion::is_reduced_motion() {
                        el.opacity(t)
                    } else {
                        el.opacity(t).mt(px(-6.0 * (1.0 - t)))
                    }
                },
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
            .shadow(elevated_popover_shadow())
            .flex()
            .items_center()
            .gap(px(10.0))
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .child(
                div()
                    .text_size(px(12.0))
                    .text_color(tokens.fg_primary)
                    .child(banner.message.clone()),
            )
            .child(secondary_button(
                "undo-toast-btn",
                if cfg!(target_os = "macos") {
                    "撤销 (Cmd+Z)"
                } else {
                    "撤销 (Ctrl+Z)"
                },
                tokens,
                false,
                false,
                cx.listener(|this, _, _, cx| {
                    this.ctrl.undo_last_playlist_removal();
                    cx.notify();
                }),
            ))
            .with_animation(
                "undo-toast-in",
                Animation::new(crate::components::motion::motion_duration(165))
                    .with_easing(ease_out_quint()),
                |el, t| {
                    if crate::components::motion::is_reduced_motion() {
                        el.opacity(t)
                    } else {
                        el.opacity(t).mb(px(-6.0 * (1.0 - t)))
                    }
                },
            )
            .into_any_element(),
    )
}

/// 15-second safe countdown banner before executing armed `AfterPlayAction` (`Quit / Sleep / Lock / Shutdown`).
pub fn render_power_countdown_banner(
    shell: &PlayerShell,
    cx: &mut Context<PlayerShell>,
) -> Option<AnyElement> {
    let (action, deadline) = shell.ctrl.pending_power_countdown?;
    let rem = deadline
        .saturating_duration_since(Instant::now())
        .as_secs()
        .max(1);
    let tokens = shell.ctrl.tokens();
    let act_name = match action {
        candy_core::state::AfterPlayAction::None => return None,
        candy_core::state::AfterPlayAction::QuitPlayer => "退出播放器",
        candy_core::state::AfterPlayAction::SystemSleep => "系统睡眠",
        candy_core::state::AfterPlayAction::LockScreen => "锁定屏幕",
        candy_core::state::AfterPlayAction::Shutdown => "关闭电脑",
    };

    Some(
        div()
            .id("power-countdown-banner")
            .absolute()
            .left_0()
            .right_0()
            .top(px(62.0))
            .flex()
            .justify_center()
            .child(
                div()
                    .h(px(40.0))
                    .px(px(14.0))
                    .rounded(px(12.0))
                    .border_1()
                    .border_color(tokens.accent_hdr)
                    .bg(tokens.l3_modal)
                    .shadow(elevated_popover_shadow())
                    .flex()
                    .items_center()
                    .gap(px(10.0))
                    .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                    .child(
                        div()
                            .text_size(px(12.0))
                            .font_weight(gpui::FontWeight::MEDIUM)
                            .text_color(tokens.accent_hdr)
                            .child(format!("{rem} 秒后将{act_name}")),
                    )
                    .child(secondary_button(
                        "power-cd-now-btn",
                        "立即执行",
                        tokens,
                        false,
                        false,
                        cx.listener(move |this, _, _, cx| {
                            this.ctrl.pending_power_countdown = None;
                            this.execute_after_play_action(action, cx);
                        }),
                    ))
                    .child(primary_button(
                        "power-cd-cancel-btn",
                        "取消",
                        tokens,
                        false,
                        cx.listener(|this, _, _, cx| {
                            this.ctrl.pending_power_countdown = None;
                            this.ctrl.show_hud("已取消定时动作", None, false);
                            cx.notify();
                        }),
                    ))
                    .with_animation(
                        "power-cd-in",
                        Animation::new(crate::components::motion::motion_duration(170))
                            .with_easing(ease_out_quint()),
                        |el, t| {
                            if crate::components::motion::is_reduced_motion() {
                                el.opacity(t)
                            } else {
                                el.opacity(t).mt(px(-6.0 * (1.0 - t)))
                            }
                        },
                    ),
            )
            .into_any_element(),
    )
}
