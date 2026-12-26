//! Pure-Audio / Music Stage (`DESIGN.md` Section 七 bounded 2D cover + Vinyl fallback + Hi-Res / Bit-Perfect pills).

use crate::app_shell::PlayerShell;
use crate::audio_view::lrc_scroller::render_lrc_scroller;
use crate::components::button::secondary_button;
use crate::components::svg_icon::render_vinyl_cover;
use candy_core::audio_meta::cover::CoverSource;
use gpui::{
    Animation, AnimationExt as _, AnyElement, BoxShadow, Context, InteractiveElement, IntoElement,
    MouseButton, ParentElement, Styled, div, ease_out_quint, hsla, img, point, px,
};
use std::time::Duration;

pub fn render_audio_album_stage(
    shell: &PlayerShell,
    win_w: f32,
    win_h: f32,
    cx: &mut Context<PlayerShell>,
) -> AnyElement {
    let ctrl = &shell.ctrl;
    let tokens = ctrl.tokens();
    let cover_px = (win_w * 0.19).min(win_h * 0.40).clamp(84.0, 248.0);

    let cover_visual = match &ctrl.current_cover {
        CoverSource::CachedImage(p) | CoverSource::ExternalImage(p) => {
            img(p.clone()).size_full().rounded(px(16.0)).into_any_element()
        }
        CoverSource::VinylVectorFallback => {
            render_vinyl_cover(cover_px * 0.72).into_any_element()
        }
    };

    let title = ctrl
        .current_audio_meta
        .as_ref()
        .and_then(|m| m.title.clone())
        .unwrap_or_else(|| ctrl.snapshot.filename.clone());
    let artist_line = ctrl
        .current_audio_meta
        .as_ref()
        .map(|m| {
            let artist = m.artist.as_deref().unwrap_or("Unknown Artist");
            match &m.album {
                Some(alb) => format!("{artist} · 《{alb}》"),
                None => artist.to_string(),
            }
        })
        .unwrap_or_else(|| "无损音频模式".into());

    let ext = ctrl
        .snapshot
        .media_path
        .as_ref()
        .and_then(|p| p.extension())
        .and_then(|e| e.to_str())
        .unwrap_or("FLAC");
    let spec_badge = ctrl
        .current_audio_meta
        .as_ref()
        .map(|m| m.short_spec_badge(ext))
        .unwrap_or_else(|| ext.to_ascii_uppercase());

    let mode_badge = if ctrl.settings.av.exclusive_bit_perfect {
        "Bit-Perfect 独占"
    } else if ctrl.settings.av.replay_gain {
        "SoX 64-bit · ReplayGain"
    } else {
        "SoX 64-bit 无损混音"
    };

    let left_col = div()
        .w(px((cover_px + 32.0).clamp(160.0, 300.0)))
        .flex()
        .flex_col()
        .gap(px(12.0))
        .child(
            div()
                .w(px(cover_px))
                .h(px(cover_px))
                .rounded(px(16.0))
                .border_1()
                .border_color(tokens.border_glass)
                .bg(tokens.l2_popover)
                .shadow(vec![BoxShadow {
                    color: hsla(0.0, 0.0, 0.0, 0.62),
                    offset: point(px(0.0), px(20.0)),
                    blur_radius: px(52.0),
                    spread_radius: px(0.0),
                    inset: false,
                }])
                .overflow_hidden()
                .flex()
                .items_center()
                .justify_center()
                .child(cover_visual),
        )
        .child(
            div()
                .flex()
                .flex_col()
                .gap(px(4.0))
                .child(
                    div()
                        .text_size(px(18.0))
                        .font_weight(gpui::FontWeight::SEMIBOLD)
                        .text_color(tokens.fg_primary)
                        .child(title),
                )
                .child(
                    div()
                        .text_size(px(12.5))
                        .text_color(tokens.fg_secondary)
                        .child(artist_line),
                ),
        )
        .children((win_h > 430.0).then(|| {
            div()
                .flex()
                .flex_wrap()
                .gap(px(6.0))
                .child(
                    div()
                        .px(px(8.0))
                        .py(px(2.5))
                        .rounded(px(6.0))
                        .border_1()
                        .border_color(tokens.border_subtle)
                        .bg(tokens.control_fill)
                        .text_size(px(11.0))
                        .text_color(tokens.accent_hdr)
                        .child(spec_badge),
                )
                .child(
                    div()
                        .px(px(8.0))
                        .py(px(2.5))
                        .rounded(px(6.0))
                        .border_1()
                        .border_color(tokens.border_subtle)
                        .bg(tokens.control_fill)
                        .text_size(px(11.0))
                        .text_color(tokens.accent_ok)
                        .child(mode_badge),
                )
        }))
        .child(
            div()
                .flex()
                .items_center()
                .gap(px(8.0))
                .child(secondary_button(
                    "audio-enter-mini-btn",
                    "迷你模式 (Ctrl+M)",
                    tokens,
                    false,
                    false,
                    cx.listener(|this, _, _, cx| {
                        this.ctrl.snapshot.mini_audio_mode = true;
                        cx.notify();
                    }),
                ))
                .children(ctrl.snapshot.audio_only_mode.then(|| {
                    secondary_button(
                        "audio-restore-video-btn",
                        "恢复视频画面",
                        tokens,
                        false,
                        false,
                        cx.listener(|this, _, _, cx| {
                            this.ctrl.snapshot.audio_only_mode = false;
                            this.ctrl.apply_engine_smart_policy();
                            cx.notify();
                        }),
                    )
                })),
        );

    div()
        .size_full()
        .bg(tokens.l0_stage)
        .px(px(36.0))
        .pt(px(56.0))
        .pb(px(98.0))
        .flex()
        .items_center()
        .justify_center()
        .on_mouse_down(
            MouseButton::Left,
            cx.listener(|this, _, _, cx| {
                if this.ctrl.context_menu_pos.take().is_some() || this.ctrl.close_active_popover() {
                    cx.notify();
                }
            }),
        )
        .child(
            div()
                .w_full()
                .max_w(px(1160.0))
                .h_full()
                .flex()
                .items_center()
                .gap(px(36.0))
                .child(left_col)
                .child(render_lrc_scroller(shell, cx)),
        )
        .with_animation(
            "audio-stage-reveal",
            Animation::new(Duration::from_millis(240)).with_easing(ease_out_quint()),
            |el, t| el.opacity(t),
        )
        .into_any_element()
}
