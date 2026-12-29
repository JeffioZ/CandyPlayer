//! Pure-Audio / Music Stage: adaptive gallery layout (centered Hero showcase when no lyrics exist,
//! balanced 2-column Cover + Synced Lyrics stage when lyrics are loaded) with lightweight metadata strip.

use crate::app_shell::PlayerShell;
use crate::audio_view::backdrop::cached_fallback_backdrop;
use crate::audio_view::lrc_scroller::render_lrc_scroller;
use crate::components::button::secondary_button;
use crate::components::media_cover::{CoverArtKind, render_default_cover};
use crate::components::svg_icon::{IconKind, render_icon_hoverable};
use candy_core::audio_meta::cover::CoverSource;
use candy_core::config::settings::MouseWheelAction;
use gpui::{
    Animation, AnimationExt as _, AnyElement, BoxShadow, Context, ImageSource, InteractiveElement,
    IntoElement, MouseButton, ObjectFit, ParentElement, ScrollEvent, SharedString,
    StatefulInteractiveElement, Styled,
    StyledImage as _, div, ease_out_quint, hsla, img, point, px,
};
use std::sync::Arc;
use std::time::Instant;

pub fn render_audio_album_stage(
    shell: &PlayerShell,
    win_w: f32,
    win_h: f32,
    cx: &mut Context<PlayerShell>,
) -> AnyElement {
    let ctrl = &shell.ctrl;
    let tokens = ctrl.tokens();
    let has_lyrics = ctrl
        .current_lyrics
        .as_ref()
        .is_some_and(|d| !d.lines.is_empty());

    let cover_px = if has_lyrics {
        (win_w * 0.22).min(win_h * 0.42).clamp(112.0, 260.0)
    } else {
        (win_w * 0.25).min(win_h * 0.44).clamp(132.0, 272.0)
    };

    let fallback_kind = ctrl
        .snapshot
        .media_path
        .as_deref()
        .map(|p| CoverArtKind::from_path_and_kind(p, ctrl.snapshot.media_kind))
        .unwrap_or(CoverArtKind::StandardAudio);

    let cover_visual = match &ctrl.current_cover {
        CoverSource::CachedImage(p) | CoverSource::ExternalImage(p) => img(p.clone())
            .size_full()
            .rounded(px(18.0))
            .object_fit(ObjectFit::Cover)
            .into_any_element(),
        CoverSource::VinylVectorFallback => render_default_cover(fallback_kind, 17.0),
    };

    let backdrop_img = ctrl
        .current_audio_backdrop
        .as_ref()
        .map(Arc::clone)
        .unwrap_or_else(|| cached_fallback_backdrop(fallback_kind));

    let title = ctrl
        .current_audio_meta
        .as_ref()
        .and_then(|m| m.title.clone())
        .unwrap_or_else(|| ctrl.snapshot.filename.clone());
    let artist_line = ctrl
        .current_audio_meta
        .as_ref()
        .map(|m| {
            let artist = m.artist.as_deref().unwrap_or("未知艺术家");
            match &m.album {
                Some(alb) if !alb.is_empty() => format!("{artist} · {alb}"),
                _ => artist.to_string(),
            }
        })
        .unwrap_or_else(|| "本地音频".into());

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

    let engine_note = if ctrl.settings.av.exclusive_bit_perfect {
        "Bit-Perfect 独占"
    } else if ctrl.settings.av.replay_gain {
        "ReplayGain"
    } else {
        "SoX 64-bit"
    };

    let cover_card = div()
        .w(px(cover_px))
        .h(px(cover_px))
        .rounded(px(18.0))
        .border_1()
        .border_color(tokens.border_glass)
        .bg(tokens.l2_popover)
        .shadow(vec![BoxShadow {
            color: hsla(0.0, 0.0, 0.0, 0.58),
            offset: point(px(0.0), px(22.0)),
            blur_radius: px(56.0),
            spread_radius: px(0.0),
            inset: false,
        }])
        .overflow_hidden()
        .flex()
        .items_center()
        .justify_center()
        .child(cover_visual);

    let meta_strip = (win_h > 400.0).then(|| {
        div()
            .flex()
            .items_center()
            .gap(px(6.0))
            .child(
                div()
                    .w(px(5.0))
                    .h(px(5.0))
                    .rounded(px(999.0))
                    .bg(tokens.accent_ok),
            )
            .child(
                div()
                    .text_size(px(11.0))
                    .font_weight(gpui::FontWeight::MEDIUM)
                    .text_color(tokens.fg_secondary)
                    .child(format!("{spec_badge} · {engine_note}")),
            )
    });

    let subtle_actions = div()
        .pt(px(2.0))
        .flex()
        .items_center()
        .gap(px(8.0))
        .children((!has_lyrics).then(|| {
            div()
                .id("audio-load-lrc-ghost")
                .group("audio-load-lrc-ghost")
                .h(px(26.0))
                .px(px(10.0))
                .rounded(px(7.0))
                .flex()
                .items_center()
                .gap(px(5.0))
                .text_size(px(12.0))
                .text_color(tokens.fg_muted)
                .cursor_pointer()
                .hover(|s| s.bg(tokens.control_fill).text_color(tokens.fg_primary))
                .active(|s| s.bg(tokens.row_pressed).pt(px(1.5)))
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(|this, _, _, cx| {
                        cx.stop_propagation();
                        this.load_external_lyrics_async(cx);
                    }),
                )
                .child(render_icon_hoverable(
                    IconKind::LyricsNote,
                    13.0,
                    tokens.fg_muted,
                    Some(tokens.fg_primary),
                    "audio-load-lrc-ghost",
                ))
                .child("加载歌词")
        }))
        .children(ctrl.snapshot.audio_only_mode.then(|| {
            secondary_button(
                "audio-restore-video-btn",
                "切回视频画面",
                tokens,
                false,
                false,
                cx.listener(|this, _, _, cx| {
                    this.ctrl.snapshot.audio_only_mode = false;
                    this.ctrl.apply_engine_smart_policy();
                    cx.notify();
                }),
            )
        }));

    let showcase = if has_lyrics {
        // Balanced left showcase beside synced lyrics scroller
        div()
            .w(px((cover_px + 40.0).clamp(200.0, 320.0)))
            .flex()
            .flex_col()
            .gap(px(14.0))
            .child(cover_card)
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(5.0))
                    .child(
                        div()
                            .text_size(px(19.0))
                            .font_weight(gpui::FontWeight::SEMIBOLD)
                            .text_color(tokens.fg_primary)
                            .child(title),
                    )
                    .child(
                        div()
                            .text_size(px(13.0))
                            .text_color(tokens.fg_secondary)
                            .child(artist_line),
                    ),
            )
            .children(meta_strip)
            .child(subtle_actions)
            .into_any_element()
    } else {
        // Intentional centered Hero stage when no lyrics are loaded (no empty lopsided right half!)
        div()
            .max_w(px(460.0))
            .flex()
            .flex_col()
            .items_center()
            .gap(px(14.0))
            .child(cover_card)
            .child(
                div()
                    .flex()
                    .flex_col()
                    .items_center()
                    .gap(px(5.0))
                    .child(
                        div()
                            .text_center()
                            .text_size(px(20.0))
                            .font_weight(gpui::FontWeight::SEMIBOLD)
                            .text_color(tokens.fg_primary)
                            .child(title),
                    )
                    .child(
                        div()
                            .text_center()
                            .text_size(px(13.0))
                            .text_color(tokens.fg_secondary)
                            .child(artist_line),
                    ),
            )
            .children(meta_strip)
            .child(subtle_actions)
            .into_any_element()
    };

    let stage_body = if has_lyrics {
        div()
            .w_full()
            .max_w(px(1080.0))
            .h_full()
            .flex()
            .items_center()
            .gap(px(44.0))
            .child(showcase)
            .child(render_lrc_scroller(shell, cx))
            .into_any_element()
    } else {
        div()
            .w_full()
            .h_full()
            .flex()
            .items_center()
            .justify_center()
            .child(showcase)
            .into_any_element()
    };

    div()
        .relative()
        .overflow_hidden()
        .size_full()
        .bg(tokens.l0_stage)
        .children(ctrl.prev_audio_backdrop.as_ref().map(|prev| {
            div().absolute().inset_0().child(
                img(ImageSource::Render(Arc::clone(prev)))
                    .size_full()
                    .object_fit(ObjectFit::Cover),
            )
        }))
        .child(
            div()
                .id(SharedString::from(format!(
                    "audio-backdrop-{}",
                    ctrl.audio_backdrop_seq
                )))
                .absolute()
                .inset_0()
                .child(
                    img(ImageSource::Render(backdrop_img))
                        .size_full()
                        .object_fit(ObjectFit::Cover),
                )
                .with_animation(
                    SharedString::from(format!(
                        "audio-backdrop-fade-{}",
                        ctrl.audio_backdrop_seq
                    )),
                    Animation::new(crate::components::motion::motion_duration(420))
                        .with_easing(ease_out_quint()),
                    |el, t| el.opacity(t),
                ),
        )
        .child(
            div()
                .relative()
                .size_full()
                .px(px(40.0))
                .pt(px(56.0))
                .pb(px(102.0))
                .flex()
                .items_center()
                .justify_center()
                .on_scroll(cx.listener(|this, ev: &ScrollEvent, _, cx| {
                    this.ctrl.last_pointer_activity = Instant::now();
                    this.ctrl.platform.set_cursor_visible(true);
                    if this.ctrl.has_modal_open() {
                        return;
                    }
                    let dy = f32::from(ev.delta.pixel_delta(px(24.0)).y);
                    if dy.abs() < 0.5 {
                        return;
                    }
                    match this.ctrl.settings.playback.mouse_wheel {
                        MouseWheelAction::Volume => {
                            let delta = if dy > 0.0 { 5 } else { -5 };
                            this.ctrl.adjust_volume(delta, dy > 0.0);
                            cx.notify();
                        }
                        MouseWheelAction::Seek => {
                            let step = if dy > 0.0 {
                                f64::from(this.ctrl.settings.playback.seek_forward_secs)
                            } else {
                                -f64::from(this.ctrl.settings.playback.seek_backward_secs)
                            };
                            let _ = this.ctrl.engine.seek_relative(step);
                            this.ctrl.show_hud_typed(
                                crate::controller::HudKind::Seek,
                                if step > 0.0 {
                                    format!("快进 +{step:.0}s")
                                } else {
                                    format!("快退 {step:.0}s")
                                },
                                None,
                                false,
                            );
                            cx.notify();
                        }
                        MouseWheelAction::None => {}
                    }
                }))
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(|this, ev: &gpui::MouseDownEvent, win, cx| {
                        if this.ctrl.context_menu_pos.take().is_some()
                            || this.ctrl.playlist_row_menu.take().is_some()
                            || this.ctrl.timeline_menu.take().is_some()
                            || this.ctrl.close_active_popover()
                        {
                            cx.notify();
                            return;
                        }
                        if ev.click_count == 2 {
                            this.ctrl.pending_window_drag = None;
                            this.maximize_host(win);
                            cx.notify();
                        } else if !this.ctrl.is_fullscreen {
                            this.ctrl.pending_window_drag =
                                Some((f32::from(ev.position.x), f32::from(ev.position.y)));
                        }
                    }),
                )
                .child(stage_body),
        )
        .with_animation(
            "audio-stage-reveal",
            Animation::new(crate::components::motion::motion_duration(220))
                .with_easing(ease_out_quint()),
            |el, t| el.opacity(t),
        )
        .into_any_element()
}
