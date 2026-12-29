//! Left-Top zero-blur single-pass Status OSD (`<0.03ms`, 3 modes: `CompactGraphic / MinimalText / Off`)
//! + Top-Center `2.0x 长按加速中` hold-to-speed capsule.

use crate::app_shell::PlayerShell;
use crate::components::motion::{
    elevated_popover_shadow, is_reduced_motion, motion_duration, snappy_spring, soft_chrome_spring,
};
use crate::components::svg_icon::{IconKind, render_icon};
use crate::controller::HudKind;
use candy_core::state::OsdStyle;
use gpui::{
    Animation, AnimationExt as _, AnyElement, IntoElement, ParentElement, SharedString, Styled,
    div, ease_out_quint, px,
};
use std::time::Instant;

pub fn render_status_hud(shell: &PlayerShell) -> Option<AnyElement> {
    let style = shell.ctrl.settings.playback.osd_style;
    if style == OsdStyle::Off {
        return None;
    }
    let toast = shell.ctrl.status_hud.as_ref()?;
    let now = Instant::now();
    if now >= toast.expires_at {
        return None;
    }
    let is_exiting = now >= toast.fade_out_at;
    let tokens = shell.ctrl.tokens();
    let format_osd_active = shell.ctrl.format_osd_until.is_some_and(|u| now < u);
    let target_top_y = if shell.ctrl.specs_card_open && format_osd_active {
        118.0
    } else if shell.ctrl.chrome_visible {
        48.0
    } else {
        18.0
    };
    let text_color = if toast.is_warning {
        tokens.accent_hdr
    } else {
        tokens.fg_primary
    };

    let mut pill = div()
        .h(px(30.0))
        .max_w(px(360.0))
        .px(px(12.0))
        .rounded(px(9.0))
        .flex()
        .items_center()
        .gap(px(8.0));

    if style == OsdStyle::CompactGraphic {
        // Zero Gaussian blur sampling: single-pass crisp high-contrast dark background + semantic vector glyph
        // 3 clear visual families:
        // - Warning (Amber WarningTriangle): errors / warnings / limits
        // - Playback (Cobalt Play / Pause / Volume / Mute / FastForward): transport & media state
        // - Confirmed action (Mint Check): completed UI/system actions (revealed in folder, pinned, reset, saved)
        let (icon, ic_col) = if toast.is_warning || toast.kind == HudKind::Warning {
            (IconKind::WarningTriangle, tokens.accent_hdr)
        } else {
            match toast.kind {
                HudKind::Play => (IconKind::Play, tokens.accent_primary),
                HudKind::Pause => (IconKind::Pause, tokens.accent_primary),
                HudKind::Mute => (IconKind::VolumeMute, tokens.accent_primary),
                HudKind::Volume => (IconKind::VolumeOn, tokens.accent_primary),
                HudKind::Speed | HudKind::Seek => (IconKind::FastForward, tokens.accent_primary),
                HudKind::Default => (IconKind::Check, tokens.accent_ok),
                HudKind::Warning => (IconKind::WarningTriangle, tokens.accent_hdr),
            }
        };
        pill = pill
            .border_1()
            .border_color(tokens.border_subtle)
            .bg(tokens.l_osd_badge)
            .child(render_icon(icon, 14.0, ic_col));
    }

    pill = pill.child(
        div()
            .overflow_hidden()
            .whitespace_nowrap()
            .text_ellipsis()
            .text_size(px(13.0))
            .font_weight(gpui::FontWeight::SEMIBOLD)
            .text_color(text_color)
            .child(toast.message.clone()),
    );

    if style == OsdStyle::CompactGraphic
        && let Some(ratio) = toast.meter_ratio
    {
        let fill_c = if toast.is_warning {
            tokens.accent_hdr
        } else {
            tokens.accent_primary
        };
        let target_ratio = ratio.clamp(0.0, 1.0);
        pill = pill.child(
            div()
                .w(px(54.0))
                .h(px(3.0))
                .rounded(px(999.0))
                .bg(tokens.slider_track)
                .overflow_hidden()
                .child(div().h_full().bg(fill_c).with_spring(
                    "status-hud-meter-spring",
                    snappy_spring(target_ratio),
                    |el, r| el.w(gpui::relative(r.clamp(0.0, 1.0))),
                )),
        );
    }

    let reduced = is_reduced_motion();
    let anim_id = SharedString::from(if is_exiting {
        format!("status-hud-out-{}", toast.seq)
    } else {
        format!("status-hud-in-{}", toast.seq)
    });
    let animated_pill = pill.with_animation(
        anim_id,
        Animation::new(motion_duration(if is_exiting { 175 } else { 170 }))
            .with_easing(ease_out_quint()),
        move |el, t| {
            if is_exiting {
                let dy = if reduced { 0.0 } else { -4.0 * t };
                el.opacity((1.0 - t).max(0.0)).mt(px(dy))
            } else {
                let dy = if reduced { 0.0 } else { -5.0 * (1.0 - t) };
                el.opacity(t).mt(px(dy))
            }
        },
    );

    // Outer container springs smoothly between `top: 54px` (chrome visible) and `top: 18px` (chrome hidden).
    let mut anchor = div().absolute().child(animated_pill);
    if shell.ctrl.specs_card_open {
        anchor = anchor.right(px(20.0));
    } else {
        anchor = anchor.left(px(20.0));
    }

    Some(
        anchor
            .with_spring(
                "status-hud-top-spring",
                soft_chrome_spring(target_top_y),
                |el, y| el.top(px(y)),
            )
            .into_any_element(),
    )
}

pub fn render_hold_speed_pill(shell: &PlayerShell) -> Option<AnyElement> {
    if shell.ctrl.pending_power_countdown.is_some() {
        return None;
    }
    let now = Instant::now();
    let (rate, is_exiting) = if let Some(r) = shell.ctrl.snapshot.hold_speed {
        (r, false)
    } else if shell
        .ctrl
        .closing_hold_speed_until
        .is_some_and(|u| now < u)
    {
        (shell.ctrl.last_hold_speed, true)
    } else {
        return None;
    };
    let tokens = shell.ctrl.tokens();
    let reduced = is_reduced_motion();
    let rest_top = if shell.ctrl.chrome_visible { 54.0 } else { 18.0 };
    let suffix = shell.ctrl.i18n.tr("hold_speed_suffix");
    Some(
        div()
            .absolute()
            .left_0()
            .right_0()
            .flex()
            .justify_center()
            .child(
                div()
                    .h(px(30.0))
                    .px(px(14.0))
                    .rounded(px(999.0))
                    .border_1()
                    .border_color(tokens.border_glass)
                    .bg(tokens.l2_popover)
                    .shadow(elevated_popover_shadow())
                    .flex()
                    .items_center()
                    .gap(px(6.0))
                    .text_size(px(12.0))
                    .font_weight(gpui::FontWeight::SEMIBOLD)
                    .text_color(tokens.fg_primary)
                    .child(render_icon(IconKind::FastForward, 13.0, tokens.accent_hdr))
                    .child(format!("{rate:.1}x {suffix}")),
            )
            .with_animation(
                if is_exiting { "hold-speed-exit" } else { "hold-speed-slide" },
                Animation::new(motion_duration(if is_exiting { 135 } else { 160 }))
                    .with_easing(ease_out_quint()),
                move |el, t| {
                    if is_exiting {
                        let y = if reduced { rest_top } else { rest_top - 6.0 * t };
                        el.opacity((1.0 - t).max(0.0)).top(px(y))
                    } else {
                        let y = if reduced { rest_top } else { (rest_top - 6.0) + 6.0 * t };
                        el.opacity(t).top(px(y))
                    }
                },
            )
            .into_any_element(),
    )
}
