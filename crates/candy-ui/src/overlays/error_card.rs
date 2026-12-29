//! L3 Error Recovery Card (`移除记录` left / `跳下一项 · 重新定位` right + `Esc`/backdrop dismiss),
//! Left-Bottom `4.5s` Undo Toast (`Ctrl+Z`), and Top-Center Power Countdown Banner.

use crate::app_shell::PlayerShell;
use crate::chrome::control_bar::with_tip;
use crate::components::button::{
    icon_button, primary_button, secondary_button, secondary_danger_button,
};
use crate::components::motion::{elevated_modal_shadow, elevated_popover_shadow};
use crate::components::popover_row::modal_footer_bar;
use crate::components::svg_icon::{IconKind, render_icon};
use crate::components::tooltip::kbd_badge;
use candy_core::state::ErrorKind;
use gpui::{
    Animation, AnimationExt as _, AnyElement, Context, InteractiveElement, IntoElement,
    MouseButton, ParentElement, StatefulInteractiveElement, Styled, div, ease_out_quint, px,
};
use std::time::Instant;

pub fn render_error_recovery_card(
    shell: &PlayerShell,
    win_w: f32,
    cx: &mut Context<PlayerShell>,
) -> Option<AnyElement> {
    let err = shell.ctrl.snapshot.active_error.as_ref()?;
    let ctrl = &shell.ctrl;
    let tokens = ctrl.tokens();
    let raw_path_str = err.raw_path.to_string_lossy().into_owned();
    let has_other_playlist_item = ctrl.has_other_queue_item(&raw_path_str);
    let has_removable_record = ctrl.has_removable_record(&raw_path_str);
    let card_w = (win_w - 32.0).clamp(320.0, 420.0);
    let title_color = match err.kind {
        ErrorKind::MissingFile => tokens.accent_hdr,
        ErrorKind::CorruptOrUnsupported | ErrorKind::NetworkDisconnected => tokens.accent_danger,
    };

    let path_el = div()
        .px(px(12.0))
        .py(px(8.0))
        .rounded(px(8.0))
        .border_1()
        .border_color(tokens.border_subtle)
        .bg(tokens.pill_track)
        .font_family(crate::theme::tokens::mono_font_family())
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
            .px(px(10.0))
            .py(px(6.0))
            .rounded(px(6.0))
            .bg(tokens.pill_track)
            .font_family(crate::theme::tokens::mono_font_family())
            .text_size(px(11.0))
            .text_color(tokens.fg_muted)
            .child(ctrl.i18n.tr_fmt("err_detail_fmt", &[("detail", tech)]))
    });

    let footer = modal_footer_bar(
        secondary_danger_button(
            "err-remove-btn",
            ctrl.i18n.tr("action_remove_record"),
            tokens,
            !has_removable_record,
            cx.listener(move |this, _, _, cx| {
                this.ctrl.remove_failed_media_entry(&raw_path_str);
                cx.notify();
            }),
        ),
        div()
            .flex_shrink_0()
            .flex()
            .items_center()
            .gap(px(8.0))
            .child(secondary_button(
                "err-next-btn",
                ctrl.i18n.tr("action_skip_next"),
                tokens,
                false,
                !has_other_playlist_item,
                cx.listener(|this, _, _, cx| {
                    this.ctrl.step_playlist(1);
                    cx.notify();
                }),
            ))
            .child(primary_button(
                "err-relocate-btn",
                ctrl.i18n.tr("action_relocate"),
                tokens,
                false,
                cx.listener(|this, _, _, cx| {
                    this.ctrl.dismiss_active_error();
                    this.open_files_async(cx);
                    cx.notify();
                }),
            ))
            .into_any_element(),
        tokens,
    );

    Some(
        div()
            .absolute()
            .inset_0()
            .occlude()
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
                    .rounded(px(16.0))
                    .border_1()
                    .border_color(tokens.border_modal)
                    .bg(tokens.l3_modal)
                    .shadow(elevated_modal_shadow())
                    .overflow_hidden()
                    .flex()
                    .flex_col()
                    .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                    .on_mouse_up(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                    .child(
                        div()
                            .h(px(48.0))
                            .px(px(20.0))
                            .border_b_1()
                            .border_color(tokens.border_subtle)
                            .flex()
                            .items_center()
                            .justify_between()
                            .gap(px(10.0))
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap(px(8.0))
                                    .child(render_icon(IconKind::WarningTriangle, 15.0, title_color))
                                    .child(
                                        div()
                                            .text_size(px(14.0))
                                            .font_weight(gpui::FontWeight::SEMIBOLD)
                                            .text_color(title_color)
                                            .child(err.title.clone()),
                                    ),
                            )
                            .child(icon_button(
                                "err-card-close",
                                IconKind::Close,
                                28.0,
                                13.0,
                                tokens,
                                false,
                                false,
                                cx.listener(|this, _, _, cx| {
                                    this.ctrl.dismiss_active_error();
                                    cx.notify();
                                }),
                            )),
                    )
                    .child(
                        div()
                            .px(px(20.0))
                            .py(px(14.0))
                            .flex()
                            .flex_col()
                            .gap(px(10.0))
                            .child(path_row)
                            .child(
                                div()
                                    .text_size(px(12.0))
                                    .text_color(tokens.fg_secondary)
                                    .child(err.detail.clone()),
                            )
                            .children(tech_row),
                    )
                    .child(footer)
                    .with_animation(
                        "err-card-slide-in",
                        Animation::new(crate::components::motion::motion_duration(175))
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
            .with_animation(
                "err-card-in",
                Animation::new(crate::components::motion::motion_duration(175))
                    .with_easing(ease_out_quint()),
                |el, t| el.opacity(t),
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
    let kbd_label = if cfg!(target_os = "macos") {
        "Cmd+Z"
    } else {
        "Ctrl+Z"
    };

    Some(
        div()
            .absolute()
            .left(px(20.0))
            .bottom(px(96.0))
            .max_w(px(420.0))
            .h(px(40.0))
            .pl(px(14.0))
            .pr(px(8.0))
            .rounded(px(11.0))
            .border_1()
            .border_color(tokens.border_glass)
            .bg(tokens.l2_popover)
            .shadow(elevated_popover_shadow())
            .flex()
            .items_center()
            .gap(px(12.0))
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .child(
                div()
                    .flex_1()
                    .min_w(px(0.0))
                    .overflow_hidden()
                    .whitespace_nowrap()
                    .text_ellipsis()
                    .text_size(px(12.0))
                    .text_color(tokens.fg_primary)
                    .child(banner.message.clone()),
            )
            .child(
                div()
                    .id("undo-toast-btn")
                    .h(px(26.0))
                    .px(px(9.0))
                    .rounded(px(7.0))
                    .border_1()
                    .border_color(tokens.border_control)
                    .bg(tokens.control_fill)
                    .flex()
                    .items_center()
                    .gap(px(6.0))
                    .cursor_pointer()
                    .hover(|s| {
                        s.bg(tokens.control_hover)
                            .border_color(tokens.border_control_hover)
                    })
                    .active(|s| s.bg(tokens.row_pressed))
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(|this, _, _, cx| {
                            cx.stop_propagation();
                            this.ctrl.undo_last_playlist_removal();
                            cx.notify();
                        }),
                    )
                    .child(
                        div()
                            .text_size(px(12.0))
                            .font_weight(gpui::FontWeight::MEDIUM)
                            .text_color(tokens.fg_primary)
                            .child(shell.ctrl.i18n.tr("action_undo").to_string()),
                    )
                    .child(kbd_badge(kbd_label, tokens)),
            )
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
    let ctrl = &shell.ctrl;
    let tokens = ctrl.tokens();
    let top_px = if ctrl.chrome_visible { 54.0 } else { 18.0 };
    let act_name = match action {
        candy_core::state::AfterPlayAction::None => return None,
        candy_core::state::AfterPlayAction::QuitPlayer => ctrl.i18n.tr("after_play_quit"),
        candy_core::state::AfterPlayAction::SystemSleep => ctrl.i18n.tr("after_play_sleep"),
        candy_core::state::AfterPlayAction::LockScreen => ctrl.i18n.tr("after_play_lock"),
        candy_core::state::AfterPlayAction::Shutdown => ctrl.i18n.tr("after_play_shutdown"),
    };
    let rem_s = rem.to_string();
    let countdown_text = ctrl
        .i18n
        .tr_fmt("power_countdown_fmt", &[("sec", &rem_s), ("action", act_name)]);

    Some(
        div()
            .id("power-countdown-banner")
            .absolute()
            .left_0()
            .right_0()
            .top(px(top_px))
            .flex()
            .justify_center()
            .child(
                div()
                    .h(px(42.0))
                    .pl(px(14.0))
                    .pr(px(8.0))
                    .rounded(px(12.0))
                    .border_1()
                    .border_color(tokens.accent_hdr_border)
                    .bg(tokens.l3_modal)
                    .shadow(elevated_popover_shadow())
                    .flex()
                    .items_center()
                    .gap(px(10.0))
                    .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                    .child(render_icon(IconKind::WarningTriangle, 14.0, tokens.accent_hdr))
                    .child(
                        div()
                            .text_size(px(12.0))
                            .font_weight(gpui::FontWeight::SEMIBOLD)
                            .text_color(tokens.accent_hdr)
                            .child(countdown_text),
                    )
                    .child(secondary_button(
                        "power-cd-now-btn",
                        ctrl.i18n.tr("action_run_now"),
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
                        ctrl.i18n.tr("action_cancel"),
                        tokens,
                        false,
                        cx.listener(|this, _, _, cx| {
                            this.ctrl.pending_power_countdown = None;
                            let msg = this.ctrl.i18n.tr("hud_sleep_canceled").to_string();
                            this.ctrl.show_hud(msg, None, false);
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
