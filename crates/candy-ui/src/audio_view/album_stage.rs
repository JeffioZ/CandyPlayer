//! Pure-Audio / Music Stage: adaptive gallery layout (centered Hero showcase when no lyrics exist,
//! balanced 2-column Cover + Synced Lyrics stage when lyrics are loaded) with lightweight metadata strip.

use crate::app_shell::PlayerShell;
use crate::audio_view::backdrop::cached_fallback_backdrop;
use crate::audio_view::lrc_scroller::render_lrc_scroller;
use crate::components::button::secondary_button;
use crate::components::media_cover::{CoverArtKind, render_default_cover};
use crate::components::svg_icon::{IconKind, render_icon_hoverable};
use candy_core::audio_meta::cover::CoverSource;
use gpui::{
    Animation, AnimationExt as _, AnyElement, BoxShadow, Context, ImageSource, InteractiveElement,
    IntoElement, MouseButton, ObjectFit, ParentElement, ScrollEvent, SharedString,
    StatefulInteractiveElement, Styled, StyledImage as _, div, ease_out_quint, hsla, img, point,
    px,
};
use std::sync::Arc;

/// Height- and width-aware safe-area geometry for the Pure-Audio stage.
/// Guarantees album art, metadata, and action buttons stay strictly inside the
/// `[top_inset, win_h - bottom_inset]` chrome safe zone at every window size from `480x270` to 4K.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct AudioStageLayout {
    pub compact_horizontal: bool,
    pub top_inset: f32,
    pub bottom_inset: f32,
    pub pad_x: f32,
    pub safe_w: f32,
    pub safe_h: f32,
    pub cover_px: f32,
    pub cover_radius: f32,
    pub title_size: f32,
    pub section_gap: f32,
    pub col_gap: f32,
    pub lyrics_showcase_w: f32,
    pub show_meta_strip: bool,
    pub est_content_h: f32,
}

pub fn compute_audio_stage_layout(
    win_w: f32,
    win_h: f32,
    has_lyrics: bool,
    has_extra_action: bool,
) -> AudioStageLayout {
    let lerp = |a: f32, b: f32, t: f32| a + (b - a) * t;
    let t_h = ((win_h - 300.0) / 160.0).clamp(0.0, 1.0);
    let t_w = ((win_w - 520.0) / 240.0).clamp(0.0, 1.0);

    // Reserve 40px top titlebar + breathing room and 84px floating bottom control capsule + breathing room.
    let top_inset = lerp(46.0, 56.0, t_h);
    let bottom_inset = lerp(92.0, 104.0, t_h);
    let pad_x = lerp(24.0, 40.0, t_w);
    let safe_h = (win_h - top_inset - bottom_inset).max(80.0);
    let safe_w = (win_w - pad_x * 2.0).max(200.0);

    if has_lyrics {
        let show_meta_strip = safe_h >= 230.0;
        let t_v = ((safe_h - 130.0) / 220.0).clamp(0.0, 1.0);
        let section_gap = lerp(7.0, 14.0, t_v);
        let title_size = lerp(15.0, 19.0, t_v);
        let title_block_h = title_size * 1.35 + 4.0 + 18.0;
        let meta_h = if show_meta_strip {
            18.0 + section_gap
        } else {
            0.0
        };
        let action_h = if has_extra_action {
            30.0 + section_gap
        } else {
            0.0
        };
        let non_cover_h = title_block_h + section_gap + meta_h + action_h;
        let max_cover_h = (safe_h - non_cover_h - 4.0).max(40.0);
        let cover_px = (win_w * 0.22).min(max_cover_h).clamp(40.0, 260.0);
        let cover_radius = (cover_px * 0.11).clamp(10.0, 18.0);
        let col_gap = lerp(18.0, 44.0, ((safe_w - 430.0) / 400.0).clamp(0.0, 1.0));
        let lyrics_showcase_w = (cover_px + 36.0)
            .clamp(140.0, 320.0)
            .min(safe_w * 0.44);
        let est_content_h = cover_px + non_cover_h;

        return AudioStageLayout {
            compact_horizontal: false,
            top_inset,
            bottom_inset,
            pad_x,
            safe_w,
            safe_h,
            cover_px,
            cover_radius,
            title_size,
            section_gap,
            col_gap,
            lyrics_showcase_w,
            show_meta_strip,
            est_content_h,
        };
    }

    // Without lyrics: switch to a balanced horizontal Hero row on short/compact windows
    // so cover art, metadata, and "Load Lyrics" never collide with the titlebar or bottom control bar.
    let compact_horizontal = safe_h < 236.0 && safe_w >= 300.0;
    if compact_horizontal {
        let t_c = ((safe_h - 120.0) / 110.0).clamp(0.0, 1.0);
        let cover_px = (safe_h - 14.0).min(safe_w * 0.30).clamp(64.0, 148.0);
        let cover_radius = (cover_px * 0.12).clamp(10.0, 18.0);
        let title_size = lerp(16.0, 19.0, t_c);
        let section_gap = lerp(6.0, 9.0, t_c);
        let show_meta_strip = safe_h >= 142.0;
        let col_gap = lerp(16.0, 24.0, ((safe_w - 400.0) / 260.0).clamp(0.0, 1.0));
        let action_h = if has_extra_action { 30.0 } else { 26.0 };
        let stack_h = title_size * 1.35
            + 4.0
            + 18.0
            + if show_meta_strip {
                16.0 + section_gap
            } else {
                0.0
            }
            + action_h
            + section_gap;
        let est_content_h = cover_px.max(stack_h);

        return AudioStageLayout {
            compact_horizontal: true,
            top_inset,
            bottom_inset,
            pad_x,
            safe_w,
            safe_h,
            cover_px,
            cover_radius,
            title_size,
            section_gap,
            col_gap,
            lyrics_showcase_w: 0.0,
            show_meta_strip,
            est_content_h,
        };
    }

    // Standard / tall centered vertical Hero showcase
    let show_meta_strip = safe_h >= 264.0;
    let t_v = ((safe_h - 236.0) / 160.0).clamp(0.0, 1.0);
    let section_gap = lerp(10.0, 14.0, t_v);
    let title_size = lerp(18.0, 20.0, t_v);
    let title_block_h = title_size * 1.35 + 5.0 + 18.0;
    let meta_h = if show_meta_strip {
        18.0 + section_gap
    } else {
        0.0
    };
    let action_h = 28.0 + section_gap;
    let non_cover_h = title_block_h + section_gap + meta_h + action_h;
    let max_cover_h = (safe_h - non_cover_h - 8.0).max(64.0);
    let cover_px = (win_w * 0.25).min(max_cover_h).clamp(64.0, 272.0);
    let cover_radius = (cover_px * 0.10).clamp(12.0, 18.0);
    let est_content_h = cover_px + non_cover_h;

    AudioStageLayout {
        compact_horizontal: false,
        top_inset,
        bottom_inset,
        pad_x,
        safe_w,
        safe_h,
        cover_px,
        cover_radius,
        title_size,
        section_gap,
        col_gap: 0.0,
        lyrics_showcase_w: 0.0,
        show_meta_strip,
        est_content_h,
    }
}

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
    let layout =
        compute_audio_stage_layout(win_w, win_h, has_lyrics, ctrl.snapshot.audio_only_mode);
    let cover_px = layout.cover_px;
    let cover_radius = layout.cover_radius;

    let fallback_kind = ctrl
        .snapshot
        .media_path
        .as_deref()
        .map(|p| CoverArtKind::from_path_and_kind(p, ctrl.snapshot.media_kind))
        .unwrap_or(CoverArtKind::StandardAudio);

    let cover_visual = match &ctrl.current_cover {
        CoverSource::CachedImage(p) | CoverSource::ExternalImage(p) => img(p.clone())
            .size_full()
            .rounded(px(cover_radius))
            .object_fit(ObjectFit::Cover)
            .into_any_element(),
        CoverSource::VinylVectorFallback => {
            render_default_cover(fallback_kind, (cover_radius - 1.0).max(8.0))
        }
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

    let shadow_scale = (cover_px / 220.0).clamp(0.45, 1.0);
    let cover_card = div()
        .w(px(cover_px))
        .h(px(cover_px))
        .flex_shrink_0()
        .rounded(px(cover_radius))
        .border_1()
        .border_color(tokens.border_glass)
        .bg(tokens.l2_popover)
        .shadow(vec![BoxShadow {
            color: hsla(0.0, 0.0, 0.0, 0.54),
            offset: point(px(0.0), px(20.0 * shadow_scale)),
            blur_radius: px(48.0 * shadow_scale),
            spread_radius: px(0.0),
            inset: false,
        }])
        .overflow_hidden()
        .flex()
        .items_center()
        .justify_center()
        .child(cover_visual);

    let meta_strip = layout.show_meta_strip.then(|| {
        div()
            .flex()
            .items_center()
            .gap(px(6.0))
            .min_w(px(0.0))
            .child(
                div()
                    .w(px(5.0))
                    .h(px(5.0))
                    .flex_shrink_0()
                    .rounded(px(999.0))
                    .bg(tokens.accent_ok),
            )
            .child(
                div()
                    .min_w(px(0.0))
                    .overflow_hidden()
                    .truncate()
                    .text_size(px(11.0))
                    .font_weight(gpui::FontWeight::MEDIUM)
                    .text_color(tokens.fg_secondary)
                    .child(format!("{spec_badge} · {engine_note}")),
            )
    });

    let subtle_actions = div()
        .pt(px(1.0))
        .flex()
        .items_center()
        .gap(px(8.0))
        .children((!has_lyrics).then(|| {
            let mut btn = div()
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
                .child("加载歌词");
            if layout.compact_horizontal {
                btn = btn.ml(px(-8.0));
            }
            btn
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
            .w(px(layout.lyrics_showcase_w))
            .flex_shrink_0()
            .flex()
            .flex_col()
            .gap(px(layout.section_gap))
            .child(cover_card)
            .child(
                div()
                    .w_full()
                    .min_w(px(0.0))
                    .flex()
                    .flex_col()
                    .gap(px(4.0))
                    .child(
                        div()
                            .w_full()
                            .overflow_hidden()
                            .truncate()
                            .text_size(px(layout.title_size))
                            .font_weight(gpui::FontWeight::SEMIBOLD)
                            .text_color(tokens.fg_primary)
                            .child(title),
                    )
                    .child(
                        div()
                            .w_full()
                            .overflow_hidden()
                            .truncate()
                            .text_size(px(13.0))
                            .text_color(tokens.fg_secondary)
                            .child(artist_line),
                    ),
            )
            .children(meta_strip)
            .children(ctrl.snapshot.audio_only_mode.then_some(subtle_actions))
            .into_any_element()
    } else if layout.compact_horizontal {
        // Compact horizontal Hero row for short windows (e.g. 480x270..720x385):
        // cover art on the left, truncated title/artist/spec/action stack on the right.
        // Hugs natural width so short track titles sit optically centered while long titles truncate cleanly.
        let right_max_w = (layout.safe_w.min(560.0) - cover_px - layout.col_gap).max(120.0);
        div()
            .max_w(px(560.0))
            .flex()
            .items_center()
            .justify_center()
            .gap(px(layout.col_gap))
            .child(cover_card)
            .child(
                div()
                    .min_w(px(0.0))
                    .max_w(px(right_max_w))
                    .flex()
                    .flex_col()
                    .gap(px(layout.section_gap))
                    .child(
                        div()
                            .w_full()
                            .min_w(px(0.0))
                            .flex()
                            .flex_col()
                            .gap(px(4.0))
                            .child(
                                div()
                                    .w_full()
                                    .overflow_hidden()
                                    .truncate()
                                    .text_size(px(layout.title_size))
                                    .font_weight(gpui::FontWeight::SEMIBOLD)
                                    .text_color(tokens.fg_primary)
                                    .child(title),
                            )
                            .child(
                                div()
                                    .w_full()
                                    .overflow_hidden()
                                    .truncate()
                                    .text_size(px(13.0))
                                    .text_color(tokens.fg_secondary)
                                    .child(artist_line),
                            ),
                    )
                    .children(meta_strip)
                    .child(subtle_actions),
            )
            .into_any_element()
    } else {
        // Intentional centered Hero stage when no lyrics are loaded (standard & tall windows)
        div()
            .w_full()
            .max_w(px(460.0))
            .flex()
            .flex_col()
            .items_center()
            .gap(px(layout.section_gap))
            .child(cover_card)
            .child(
                div()
                    .w_full()
                    .min_w(px(0.0))
                    .flex()
                    .flex_col()
                    .items_center()
                    .gap(px(5.0))
                    .child(
                        div()
                            .w_full()
                            .overflow_hidden()
                            .truncate()
                            .text_center()
                            .text_size(px(layout.title_size))
                            .font_weight(gpui::FontWeight::SEMIBOLD)
                            .text_color(tokens.fg_primary)
                            .child(title),
                    )
                    .child(
                        div()
                            .w_full()
                            .overflow_hidden()
                            .truncate()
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
            .gap(px(layout.col_gap))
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
                    Animation::new(crate::components::motion::motion_duration(
                        crate::audio_view::backdrop::AUDIO_BACKDROP_CROSSFADE_MS,
                    ))
                    .with_easing(|t| 0.5 - 0.5 * (std::f32::consts::PI * t).cos()),
                    |el, t| el.opacity(t),
                ),
        )
        .child(
            div()
                .relative()
                .size_full()
                .px(px(layout.pad_x))
                .pt(px(layout.top_inset))
                .pb(px(layout.bottom_inset))
                .flex()
                .items_center()
                .justify_center()
                .on_scroll(cx.listener(|this, ev: &ScrollEvent, _, cx| {
                    this.handle_stage_scroll(ev, cx);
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
