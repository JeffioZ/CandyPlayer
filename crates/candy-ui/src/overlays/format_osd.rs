//! Right-Top (`top: 58px; right: 22px`) unified Cinema Format Certification OSD (`VISION | ATMOS` joint Double-D lockup).

use crate::app_shell::PlayerShell;
use crate::components::motion::elevated_popover_shadow;
use crate::components::svg_icon::{IconKind, render_icon};
use gpui::{
    Animation, AnimationExt as _, AnyElement, IntoElement, ParentElement, Styled, div,
    ease_out_quint, px,
};
use std::time::{Duration, Instant};

pub fn render_format_osd(shell: &PlayerShell) -> Option<AnyElement> {
    let until = shell.ctrl.format_osd_until?;
    let now = Instant::now();
    if now >= until {
        return None;
    }
    let is_exiting = until.saturating_duration_since(now) <= Duration::from_millis(240);
    let cert = &shell.ctrl.snapshot.certification;
    if cert.video_badge.is_none() && cert.audio_badge.is_none() {
        return None;
    }
    let tokens = shell.ctrl.tokens();

    let badge_icon = if cert.is_dual_dolby
        || cert
            .video_badge
            .as_deref()
            .is_some_and(|v| v.contains("DOLBY"))
        || cert
            .audio_badge
            .as_deref()
            .is_some_and(|a| a.contains("DOLBY"))
    {
        IconKind::DolbyDoubleD
    } else if cert
        .video_badge
        .as_deref()
        .is_some_and(|v| v.contains("HDR") || v.contains("HLG"))
    {
        IconKind::Hdr10Badge
    } else if cert
        .audio_badge
        .as_deref()
        .is_some_and(|a| a.contains("DTS"))
    {
        IconKind::DtsBadge
    } else {
        IconKind::HiResWave
    };

    let mut plaque = div()
        .absolute()
        .top(px(48.0))
        .right(px(22.0))
        .h(px(48.0))
        .px(px(14.0))
        .rounded(px(12.0))
        .border_1()
        .border_color(tokens.border_osd)
        .bg(tokens.l_osd_badge)
        .flex()
        .items_center()
        .gap(px(11.0))
        .child(render_icon(badge_icon, 22.0, tokens.fg_primary));

    if cert.is_dual_dolby {
        // Unified Dual-Dolby lockup: single Double-D emblem + `DOLBY VISION | DOLBY ATMOS`
        plaque = plaque
            .child(cert_col(
                "DOLBY VISION",
                cert.video_sub.as_deref().unwrap_or("HDR 直通"),
                tokens,
            ))
            .child(div().w(px(1.0)).h(px(26.0)).bg(tokens.border_osd))
            .child(cert_col(
                "DOLBY ATMOS",
                cert.audio_sub.as_deref().unwrap_or("源码直通"),
                tokens,
            ));
    } else {
        if let Some(vb) = &cert.video_badge {
            plaque = plaque.child(cert_col(
                vb,
                cert.video_sub.as_deref().unwrap_or("GPU-Next"),
                tokens,
            ));
        }
        if cert.video_badge.is_some() && cert.audio_badge.is_some() {
            plaque = plaque.child(div().w(px(1.0)).h(px(26.0)).bg(tokens.border_osd));
        }
        if let Some(ab) = &cert.audio_badge {
            plaque = plaque.child(cert_col(
                ab,
                cert.audio_sub.as_deref().unwrap_or("无损输出"),
                tokens,
            ));
        }
    }

    Some(
        plaque
            .shadow(elevated_popover_shadow())
            .with_animation(
                if is_exiting { "format-osd-exit" } else { "format-osd-slide" },
                Animation::new(Duration::from_millis(if is_exiting { 230 } else { 420 }))
                    .with_easing(ease_out_quint()),
                move |el, t| {
                    if is_exiting {
                        el.opacity((1.0 - t).max(0.0)).right(px(22.0 - 14.0 * t))
                    } else {
                        el.opacity(t).right(px(4.0 + 18.0 * t))
                    }
                },
            )
            .into_any_element(),
    )
}

fn cert_col(
    main_title: &str,
    sub_label: &str,
    tokens: crate::theme::tokens::ThemeTokens,
) -> AnyElement {
    div()
        .flex()
        .flex_col()
        .gap(px(1.5))
        .child(
            div()
                .text_size(px(13.0))
                .font_weight(gpui::FontWeight::BOLD)
                .text_color(tokens.fg_primary)
                .child(main_title.to_string()),
        )
        .child(
            div()
                .text_size(px(11.0))
                .text_color(tokens.accent_hdr)
                .child(sub_label.to_string()),
        )
        .into_any_element()
}
