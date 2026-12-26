//! Interactive Timeline rail: spring hover track expansion (`3px -> 5.5px`), glowing playhead thumb,
//! drag-scrubbing, chapter tick markers, floating scrub timecode preview pill, and A-B loop highlight.

use crate::app_shell::PlayerShell;
use crate::components::motion::{elevated_popover_shadow, snappy_spring};
use crate::controller::format_timecode;
use candy_core::state::MediaKind;
use gpui::{
    AnimationExt as _, AnyElement, Context, InteractiveElement, IntoElement, MouseButton,
    MouseDownEvent, MouseMoveEvent, ParentElement, StatefulInteractiveElement, Styled, Window, div,
    px, rgba,
};

fn compute_rail_ratio(mouse_x: f32, win: &Window) -> f32 {
    let win_w = f32::from(win.viewport_size().width).max(320.0);
    let capsule_w = (win_w - 36.0).min(800.0);
    let capsule_left = (win_w - capsule_w) * 0.5;
    let right_reserved = if win_w >= 640.0 { 82.0 } else { 14.0 };
    let rail_left = capsule_left + 78.0;
    let rail_w = (capsule_w - 78.0 - right_reserved).max(80.0);
    ((mouse_x - rail_left) / rail_w).clamp(0.0, 1.0)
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

    let mut rail = div()
        .id("timeline-rail")
        .flex_1()
        .h(px(18.0))
        .flex()
        .items_center()
        .relative();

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
                let ratio = compute_rail_ratio(f32::from(ev.position.x), win);
                this.ctrl.timeline_hover_ratio = Some(ratio);
                if this.ctrl.timeline_dragging && ev.pressed_button == Some(MouseButton::Left) {
                    let target = f64::from(ratio) * this.ctrl.snapshot.duration_sec;
                    let _ = this.ctrl.engine.seek_absolute(target);
                    this.ctrl.snapshot.position_sec = target;
                }
                cx.notify();
            }))
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|this, ev: &MouseDownEvent, win, cx| {
                    let ratio = compute_rail_ratio(f32::from(ev.position.x), win);
                    this.ctrl.timeline_dragging = true;
                    this.ctrl.timeline_hover_ratio = Some(ratio);
                    let target = f64::from(ratio) * this.ctrl.snapshot.duration_sec;
                    let _ = this.ctrl.engine.seek_absolute(target);
                    this.ctrl.snapshot.position_sec = target;
                    this.ctrl.show_hud(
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

    // Glowing 12x12 white playhead thumb revealed smoothly on hover/drag
    let thumb_alpha = if expanded { 1.0 } else { 0.0 };
    rail = rail.child(
        div()
            .absolute()
            .left(gpui::relative(progress))
            .ml(px(-6.0))
            .w(px(12.0))
            .h(px(12.0))
            .rounded(px(999.0))
            .bg(rgba(0xffffffff))
            .with_spring("timeline-thumb-fade", snappy_spring(thumb_alpha), |el, a| {
                el.opacity(a)
            }),
    );

    // Floating hover scrub preview timecode + chapter pill (`proto/styles.css` `.scrub-preview`)
    if expanded
        && dur > 0.1
        && ctrl.active_popover.is_none()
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
        rail = rail.child(
            div()
                .absolute()
                .bottom(px(24.0))
                .left(gpui::relative(hr.clamp(0.06, 0.94)))
                .ml(px(-36.0))
                .px(px(10.0))
                .py(px(4.0))
                .rounded(px(8.0))
                .border_1()
                .border_color(tokens.border_glass)
                .bg(tokens.l3_modal)
                .shadow(elevated_popover_shadow())
                .text_size(px(11.0))
                .font_weight(gpui::FontWeight::SEMIBOLD)
                .text_color(tokens.fg_primary)
                .child(label),
        );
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
                .w(px(54.0))
                .text_size(px(11.0))
                .text_color(tokens.fg_secondary)
                .child(cur_label),
        )
        .child(rail);

    if win_width >= 640.0 {
        let mut dur_el = div()
            .id("timeline-duration-toggle")
            .w(px(58.0))
            .text_right()
            .text_size(px(11.0))
            .text_color(tokens.fg_muted)
            .child(right_label);
        if !is_empty {
            dur_el = dur_el
                .cursor_pointer()
                .hover(|s| s.text_color(tokens.fg_primary))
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
