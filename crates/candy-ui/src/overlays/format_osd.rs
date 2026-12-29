//! Right-Top (`top: 58px; right: 22px`) unified Cinema Format Certification OSD (`VISION | ATMOS` joint Double-D lockup).

use crate::app_shell::PlayerShell;
use crate::components::motion::{elevated_popover_shadow, is_reduced_motion, motion_duration};
use crate::components::svg_icon::{IconKind, render_icon};
use gpui::{
    Animation, AnimationExt as _, AnyElement, IntoElement, ParentElement, SharedString, Styled,
    div, ease_out_quint, linear_color_stop, linear_gradient, px, rgba,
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
    let effective_hdr = shell.ctrl.effective_hdr_passthrough();
    let video_sub_label = resolve_video_sub_label(cert, effective_hdr);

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

    let osd_top = if shell.ctrl.chrome_visible { 54.0 } else { 18.0 };
    let mut plaque = div()
        .absolute()
        .top(px(osd_top))
        .right(px(22.0))
        .h(px(48.0))
        .px(px(14.0))
        .rounded(px(12.0))
        .overflow_hidden()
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
            .child(cert_col("DOLBY VISION", &video_sub_label, tokens))
            .child(div().w(px(1.0)).h(px(26.0)).bg(tokens.border_osd))
            .child(cert_col(
                "DOLBY ATMOS",
                cert.audio_sub
                    .as_deref()
                    .unwrap_or(shell.ctrl.i18n.tr("osd_bitstream")),
                tokens,
            ));
    } else {
        if let Some(vb) = &cert.video_badge {
            plaque = plaque.child(cert_col(vb, &video_sub_label, tokens));
        }
        if cert.video_badge.is_some() && cert.audio_badge.is_some() {
            plaque = plaque.child(div().w(px(1.0)).h(px(26.0)).bg(tokens.border_osd));
        }
        if let Some(ab) = &cert.audio_badge {
            plaque = plaque.child(cert_col(
                ab,
                cert.audio_sub
                    .as_deref()
                    .unwrap_or(shell.ctrl.i18n.tr("osd_lossless")),
                tokens,
            ));
        }
    }

    let reduced = is_reduced_motion();
    let seq = shell.ctrl.format_osd_seq;
    // Single-pass 110deg symmetric feathered sheen sweep (DESIGN.md Section 五; skipped under Reduced Motion).
    // Two adjacent 2-stop gradients (`0 -> peak -> 0`) avoid the hard trailing edge of a single 2-stop gradient.
    if !reduced && !is_exiting {
        plaque = plaque.child(
            div()
                .absolute()
                .top_0()
                .bottom_0()
                .w(px(72.0))
                .flex()
                .child(div().w(px(36.0)).h_full().bg(linear_gradient(
                    110.0,
                    linear_color_stop(rgba(0xffffff00), 0.0),
                    linear_color_stop(rgba(0xffffff22), 1.0),
                )))
                .child(div().w(px(36.0)).h_full().bg(linear_gradient(
                    110.0,
                    linear_color_stop(rgba(0xffffff22), 0.0),
                    linear_color_stop(rgba(0xffffff00), 1.0),
                )))
                .with_animation(
                    SharedString::from(format!("format-osd-sheen-{seq}")),
                    Animation::new(Duration::from_millis(1150)).with_easing(ease_out_quint()),
                    |el, t| {
                        let alpha = if t < 0.85 {
                            (t * std::f32::consts::PI).sin().max(0.0)
                        } else {
                            0.0
                        };
                        el.left(px(-80.0 + 360.0 * t)).opacity(alpha)
                    },
                ),
        );
    }

    Some(
        plaque
            .shadow(elevated_popover_shadow())
            .with_animation(
                SharedString::from(if is_exiting {
                    format!("format-osd-exit-{seq}")
                } else {
                    format!("format-osd-slide-{seq}")
                }),
                Animation::new(motion_duration(if is_exiting { 230 } else { 420 }))
                    .with_easing(ease_out_quint()),
                move |el, t| {
                    if is_exiting {
                        let rx = if reduced { 22.0 } else { 22.0 - 14.0 * t };
                        el.opacity((1.0 - t).max(0.0)).right(px(rx))
                    } else {
                        let rx = if reduced { 22.0 } else { 4.0 + 18.0 * t };
                        el.opacity(t).right(px(rx))
                    }
                },
            )
            .into_any_element(),
    )
}

pub fn resolve_video_sub_label(
    cert: &candy_core::state::FormatCertification,
    effective_hdr: bool,
) -> String {
    if cert.is_hdr_active {
        let mode = if effective_hdr { "HDR 直通" } else { "SDR 映射" };
        return match cert.video_sub.as_deref().filter(|s| !s.is_empty()) {
            Some(detail) => format!("{detail} · {mode}"),
            None => mode.to_string(),
        };
    }
    cert.video_sub.as_deref().unwrap_or("SDR").to_string()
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
