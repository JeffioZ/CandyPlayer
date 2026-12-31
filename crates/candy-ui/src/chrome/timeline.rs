//! Interactive Timeline rail: spring hover track expansion (`3px -> 5.5px`), glowing playhead thumb,
//! drag-scrubbing, chapter tick markers, floating scrub timecode preview pill, and A-B loop highlight.

use crate::app_shell::PlayerShell;
use crate::components::motion::{elevated_popover_shadow, snappy_spring};
use crate::controller::{ActivePopover, format_timecode};
use candy_core::state::MediaKind;
use gpui::{
    Animation, AnimationExt as _, AnyElement, Bounds, Context, ImageSource, InteractiveElement,
    IntoElement, MouseButton, MouseDownEvent, MouseMoveEvent, ObjectFit, ParentElement, Pixels,
    StatefulInteractiveElement, Styled, StyledImage as _, Window, canvas, div, ease_out_quint, img,
    px, rgba,
};
use std::cell::Cell;
use std::rc::Rc;

fn compute_rail_ratio(
    mouse_x: f32,
    bounds: &Rc<Cell<Option<Bounds<Pixels>>>>,
    win: &Window,
) -> f32 {
    if let Some(b) = bounds.get() {
        let w = f32::from(b.size.width).max(1.0);
        return crate::components::slider::clamp_unit_f32((mouse_x - f32::from(b.origin.x)) / w);
    }
    let win_w = f32::from(win.viewport_size().width).max(320.0);
    let capsule_w = (win_w - 36.0).min(800.0);
    let capsule_left = (win_w - capsule_w) * 0.5;
    let right_reserved = if win_w >= 420.0 { 88.0 } else { 14.0 };
    let rail_left = capsule_left + 82.0;
    let rail_w = (capsule_w - 82.0 - right_reserved).max(80.0);
    crate::components::slider::clamp_unit_f32((mouse_x - rail_left) / rail_w)
}

pub fn render_timeline_row(
    shell: &PlayerShell,
    win_width: f32,
    cx: &mut Context<PlayerShell>,
) -> AnyElement {
    let ctrl = &shell.ctrl;
    let tokens = ctrl.tokens();
    let is_empty = ctrl.snapshot.media_kind == MediaKind::Empty;
    let dur = ctrl.snapshot.duration_sec;
    let pos = ctrl.snapshot.position_sec;
    let progress = if dur > 0.1 {
        (pos / dur).clamp(0.0, 1.0) as f32
    } else {
        0.0
    };
    let expanded = !is_empty && (ctrl.timeline_hovered || ctrl.timeline_dragging);

    let cur_label = format_timecode(pos, false);
    let right_label = if ctrl.show_remaining_time && dur > 0.1 {
        format_timecode((dur - pos).max(0.0), true)
    } else {
        format_timecode(dur, false)
    };

    let capture_bounds = Rc::clone(&ctrl.bounds_cache.timeline_rail);
    let mut rail = div()
        .id("timeline-rail")
        .flex_1()
        .h(px(18.0))
        .flex()
        .items_center()
        .relative()
        .child(
            canvas(
                move |bounds, _, _| {
                    capture_bounds.set(Some(bounds));
                },
                |_, _, _, _| {},
            )
            .absolute()
            .inset_0(),
        );

    if !is_empty {
        rail = rail
            .cursor_pointer()
            .on_hover(cx.listener(|this, hovered: &bool, _, cx| {
                this.ctrl.timeline_hovered = *hovered;
                if !*hovered && !this.ctrl.timeline_dragging {
                    this.ctrl.timeline_hover_ratio = None;
                }
                cx.notify();
            }))
            .on_mouse_move(cx.listener(|this, ev: &MouseMoveEvent, win, cx| {
                let ratio = compute_rail_ratio(
                    f32::from(ev.position.x),
                    &this.ctrl.bounds_cache.timeline_rail,
                    win,
                );
                let prev = this.ctrl.timeline_hover_ratio;
                let ratio_moved = prev.is_none_or(|p| (p - ratio).abs() >= 0.0015);
                if ratio_moved {
                    this.ctrl.timeline_hover_ratio = Some(ratio);
                }
                if this.ctrl.settings.playback.scrub_thumbnails
                    && this.ctrl.snapshot.media_kind == MediaKind::Video
                    && !this.ctrl.snapshot.audio_only_mode
                    && this.ctrl.snapshot.duration_sec > 1.0
                {
                    let hover_sec = f64::from(ratio) * this.ctrl.snapshot.duration_sec;
                    let bucket = ((hover_sec / 2.0).floor() as u32) * 2;
                    this.request_scrub_thumbnail_async(bucket, cx);
                }
                let mut dragged = false;
                if this.ctrl.timeline_dragging && ev.pressed_button == Some(MouseButton::Left) {
                    let target = f64::from(ratio) * this.ctrl.snapshot.duration_sec;
                    let _ = this.ctrl.engine.seek_absolute(target);
                    this.ctrl.snapshot.position_sec = target;
                    dragged = true;
                }
                if ratio_moved || dragged {
                    cx.notify();
                }
            }))
            .on_mouse_down(
                MouseButton::Right,
                cx.listener(|this, ev: &MouseDownEvent, win, cx| {
                    cx.stop_propagation();
                    let ratio = compute_rail_ratio(
                        f32::from(ev.position.x),
                        &this.ctrl.bounds_cache.timeline_rail,
                        win,
                    );
                    let target = f64::from(ratio) * this.ctrl.snapshot.duration_sec;
                    this.ctrl.context_menu_pos = None;
                    this.ctrl.playlist_row_menu = None;
                    this.ctrl.context_menu_seq = this.ctrl.context_menu_seq.wrapping_add(1);
                    this.ctrl.timeline_menu = Some((
                        target,
                        f32::from(ev.position.x),
                        f32::from(ev.position.y),
                    ));
                    cx.notify();
                }),
            )
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|this, ev: &MouseDownEvent, win, cx| {
                    let ratio = compute_rail_ratio(
                        f32::from(ev.position.x),
                        &this.ctrl.bounds_cache.timeline_rail,
                        win,
                    );
                    this.ctrl.timeline_dragging = true;
                    this.ctrl.timeline_hover_ratio = Some(ratio);
                    let target = f64::from(ratio) * this.ctrl.snapshot.duration_sec;
                    let _ = this.ctrl.engine.seek_absolute(target);
                    this.ctrl.snapshot.position_sec = target;
                    this.ctrl.show_hud_typed(
                        crate::controller::HudKind::Seek,
                        format!("跳转 {}", format_timecode(target, false)),
                        Some(ratio),
                        false,
                    );
                    cx.notify();
                }),
            )
            .on_mouse_up(
                MouseButton::Left,
                cx.listener(|this, _, _, cx| {
                    this.ctrl.timeline_dragging = false;
                    cx.notify();
                }),
            )
            .on_mouse_up_out(
                MouseButton::Left,
                cx.listener(|this, _, _, cx| {
                    if this.ctrl.timeline_dragging {
                        this.ctrl.timeline_dragging = false;
                        this.ctrl.timeline_hover_ratio = None;
                        cx.notify();
                    }
                }),
            );
    }

    let mut bar_track = div()
        .w_full()
        .rounded(px(999.0))
        .bg(rgba(0xffffff29))
        .relative()
        .overflow_hidden()
        .child(
            div()
                .h_full()
                .w(gpui::relative(progress))
                .rounded(px(999.0))
                .bg(tokens.accent_primary),
        );

    if let Some((a, Some(b))) = ctrl.snapshot.ab_loop
        && dur > 0.1
        && b > a
    {
        let start_r = (a / dur).clamp(0.0, 1.0) as f32;
        let span_r = ((b - a) / dur).clamp(0.01, 1.0) as f32;
        bar_track = bar_track.child(
            div()
                .absolute()
                .top_0()
                .bottom_0()
                .left(gpui::relative(start_r))
                .w(gpui::relative(span_r))
                .bg(tokens.accent_hdr),
        );
    }

    for chap in &ctrl.snapshot.chapters {
        if dur > 0.1 && chap.start_sec > 0.5 && chap.start_sec < dur {
            let cr = (chap.start_sec / dur).clamp(0.0, 1.0) as f32;
            bar_track = bar_track.child(
                div()
                    .absolute()
                    .top_0()
                    .bottom_0()
                    .left(gpui::relative(cr))
                    .w(px(2.0))
                    .bg(rgba(0xffffff70)),
            );
        }
    }

    let target_bar_h = if expanded { 5.5 } else { 3.0 };
    rail = rail.child(bar_track.with_spring(
        "timeline-bar-height",
        snappy_spring(target_bar_h),
        |el, h| el.h(px(h)),
    ));

    // Glowing 12x12 playhead thumb (HDR 120-nit dimmed when HDR active)
    let thumb_alpha = if expanded { 1.0 } else { 0.0 };
    rail = rail.child(
        div()
            .absolute()
            .left(gpui::relative(progress))
            .ml(px(-6.0))
            .w(px(12.0))
            .h(px(12.0))
            .rounded(px(999.0))
            .bg(tokens.playhead_thumb)
            .with_spring("timeline-thumb-fade", snappy_spring(thumb_alpha), |el, a| {
                el.opacity(a)
            }),
    );

    // Floating hover scrub preview (160x90 video frame thumbnail when enabled + timecode & chapter pill)
    if expanded
        && dur > 0.1
        && (ctrl.active_popover.is_none() || ctrl.active_popover == Some(ActivePopover::Playlist))
        && ctrl.timeline_menu.is_none()
        && let Some(hr) = ctrl.timeline_hover_ratio
    {
        let hover_sec = f64::from(hr) * dur;
        let chapter_hit = ctrl
            .snapshot
            .chapters
            .iter()
            .rfind(|c| hover_sec >= c.start_sec)
            .map(|c| c.title.as_str());
        let label = match chapter_hit {
            Some(ch) if !ch.is_empty() => format!("{} · {ch}", format_timecode(hover_sec, false)),
            _ => format_timecode(hover_sec, false),
        };
        let thumb_img = if ctrl.settings.playback.scrub_thumbnails
            && ctrl.snapshot.media_kind == MediaKind::Video
            && !ctrl.snapshot.audio_only_mode
        {
            ctrl.scrub_thumb.as_ref().map(|(_, im)| std::sync::Arc::clone(im))
        } else {
            None
        };
        let has_thumb = thumb_img.is_some();
        let ml_offset = if has_thumb { -86.0 } else { -36.0 };
        let clamp_range = if has_thumb { (0.14, 0.86) } else { (0.06, 0.92) };

        let preview_el = if let Some(frame) = thumb_img {
            // Unified cinema preview card: crisp rounded 16:9 frame (rounded directly on `img` so corners never bleed)
            // + integrated timecode/chapter footer docked cleanly inside the same glass card.
            div()
                .absolute()
                .bottom(px(32.0))
                .left(gpui::relative(hr.clamp(clamp_range.0, clamp_range.1)))
                .ml(px(ml_offset))
                .w(px(172.0))
                .p(px(3.0))
                .rounded(px(10.0))
                .border_1()
                .border_color(tokens.border_glass)
                .bg(tokens.l2_popover)
                .shadow(elevated_popover_shadow())
                .flex()
                .flex_col()
                .items_center()
                .gap(px(4.0))
                .child(
                    div()
                        .w(px(164.0))
                        .h(px(92.0))
                        .rounded(px(7.0))
                        .bg(tokens.l0_stage)
                        .overflow_hidden()
                        .child(
                            img(ImageSource::Render(frame))
                                .size_full()
                                .rounded(px(7.0))
                                .object_fit(ObjectFit::Cover),
                        ),
                )
                .child(
                    div()
                        .max_w(px(160.0))
                        .px(px(6.0))
                        .pb(px(2.0))
                        .overflow_hidden()
                        .whitespace_nowrap()
                        .text_ellipsis()
                        .text_size(px(11.0))
                        .line_height(px(14.0))
                        .font_weight(gpui::FontWeight::SEMIBOLD)
                        .text_color(tokens.fg_primary)
                        .child(label),
                )
        } else {
            // Compact pure-timecode pill for Audio mode or when scrub thumbnails are disabled.
            div()
                .absolute()
                .bottom(px(32.0))
                .left(gpui::relative(hr.clamp(clamp_range.0, clamp_range.1)))
                .ml(px(ml_offset))
                .h(px(24.0))
                .max_w(px(220.0))
                .px(px(9.0))
                .rounded(px(7.0))
                .border_1()
                .border_color(tokens.border_glass)
                .bg(tokens.l3_modal)
                .shadow(elevated_popover_shadow())
                .flex()
                .items_center()
                .justify_center()
                .child(
                    div()
                        .max_w(px(202.0))
                        .overflow_hidden()
                        .whitespace_nowrap()
                        .text_ellipsis()
                        .text_size(px(11.0))
                        .line_height(px(13.0))
                        .font_weight(gpui::FontWeight::SEMIBOLD)
                        .text_color(tokens.fg_primary)
                        .child(label),
                )
        };

        let reduced = crate::components::motion::is_reduced_motion();
        rail = rail.child(preview_el.with_animation(
            "timeline-scrub-preview-in",
            Animation::new(crate::components::motion::motion_duration(120))
                .with_easing(ease_out_quint()),
            move |el, t| {
                if reduced {
                    el.opacity(t)
                } else {
                    el.opacity(t).mb(px(-4.0 * (1.0 - t)))
                }
            },
        ));
    }

    let mut row = div()
        .w_full()
        .h(px(22.0))
        .opacity(if is_empty { 0.36 } else { 1.0 })
        .flex()
        .items_center()
        .gap(px(10.0))
        .child(
            div()
                .w(px(58.0))
                .flex_shrink_0()
                .whitespace_nowrap()
                .font_family(crate::theme::tokens::mono_font_family())
                .text_size(px(11.0))
                .text_color(tokens.fg_secondary)
                .child(cur_label),
        )
        .child(rail);

    if win_width >= 420.0 {
        let mut dur_el = div()
            .id("timeline-duration-toggle")
            .w(px(64.0))
            .flex_shrink_0()
            .whitespace_nowrap()
            .font_family(crate::theme::tokens::mono_font_family())
            .text_right()
            .text_size(px(11.0))
            .text_color(tokens.fg_muted)
            .child(right_label);
        if !is_empty {
            dur_el = dur_el
                .cursor_pointer()
                .hover(|s| s.text_color(tokens.fg_primary))
                .active(|s| s.opacity(0.75))
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(|this, _, _, cx| {
                        this.ctrl.show_remaining_time = !this.ctrl.show_remaining_time;
                        cx.notify();
                    }),
                );
        }
        row = row.child(dur_el);
    }

    row.into_any_element()
}
