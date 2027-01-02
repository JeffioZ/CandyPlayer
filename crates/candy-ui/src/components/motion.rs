//! Restrained, zero-idle-cost micro-motion primitives for CandyPlayer UI surfaces.
//!
//! Design principles:
//! - Uses `ease_out_quint` (`1 - (1 - t)^5`) for overlays/drawers/popovers/modals and `ease_out_cubic`
//!   for tactile micro-controls (switches, timeline hover rail) — crisp, calm, zero bouncy overshoot.
//! - Honors OS reduced-motion preferences (`candy_platform::prefers_reduced_motion()`): clamps durations
//!   to `<= 70ms` and disables spatial travel (`0px`).
//! - **Strict 0-FPS idle**: only calls `request_repaint()` while an active animation is in progress
//!   (`0 < t < 1`), dropping immediately to 0 FPS once settled.

use egui::{Color32, Id};
use std::collections::hash_map::DefaultHasher;
use std::hash::{Hash, Hasher};
use std::sync::OnceLock;
use std::time::{Duration, Instant};

/// Exponential-like `ease_out_quint` curve (`1 - (1 - t)^5`).
#[inline]
pub fn ease_out_quint(t: f32) -> f32 {
    let u = 1.0 - t.clamp(0.0, 1.0);
    1.0 - u * u * u * u * u
}

/// Crisp cubic ease-out (`1 - (1 - t)^3`) for micro-controls like switches and timeline rails.
#[inline]
pub fn ease_out_cubic(t: f32) -> f32 {
    let u = 1.0 - t.clamp(0.0, 1.0);
    1.0 - u * u * u
}

/// Cached OS reduced-motion query (checked once per process to avoid Win32 syscall every frame).
#[inline]
pub fn is_reduced_motion() -> bool {
    static REDUCED: OnceLock<bool> = OnceLock::new();
    *REDUCED.get_or_init(candy_platform::prefers_reduced_motion)
}

/// Convert nominal millisecond duration into seconds, clamped when reduced-motion is active.
#[inline]
pub fn motion_secs(ms: f32) -> f32 {
    let clamped_ms = if is_reduced_motion() {
        ms.min(70.0)
    } else {
        ms
    };
    (clamped_ms / 1000.0).max(0.001)
}

/// Spatial travel distance in logical pixels (`0.0` under OS reduced-motion).
#[inline]
pub fn travel_px(px: f32) -> f32 {
    if is_reduced_motion() { 0.0 } else { px }
}

#[derive(Clone, Copy)]
struct PresenceTrack {
    from: f32,
    target: f32,
    started_at: Instant,
    duration_secs: f32,
}

impl Default for PresenceTrack {
    fn default() -> Self {
        Self {
            from: 0.0,
            target: 0.0,
            started_at: Instant::now(),
            duration_secs: 0.001,
        }
    }
}

fn animate_presence_inner(
    ctx: &egui::Context,
    id: Id,
    open: bool,
    open_ms: f32,
    close_ms: f32,
    ease: fn(f32) -> f32,
) -> f32 {
    let desired = if open { 1.0 } else { 0.0 };
    let now = Instant::now();
    let (value, animating) = ctx.data_mut(|d| {
        let track = d.get_temp_mut_or_insert_with(id, || PresenceTrack {
            from: desired,
            target: desired,
            started_at: now - Duration::from_secs(10),
            duration_secs: 0.001,
        });

        let eval = |tr: &PresenceTrack| -> (f32, f32) {
            let raw = (now.saturating_duration_since(tr.started_at).as_secs_f32()
                / tr.duration_secs.max(0.001))
            .clamp(0.0, 1.0);
            let eased = ease(raw);
            (tr.from + (tr.target - tr.from) * eased, raw)
        };

        if (track.target - desired).abs() > 0.001 {
            let (cur, _) = eval(track);
            let full_dur = motion_secs(if open { open_ms } else { close_ms });
            let remain_frac = (desired - cur).abs().clamp(0.25, 1.0);
            track.from = cur;
            track.target = desired;
            track.started_at = now;
            track.duration_secs = (full_dur * remain_frac).max(0.001);
            return (cur, true);
        }

        let (val, raw) = eval(track);
        (val, raw < 1.0)
    });

    if animating {
        ctx.request_repaint();
    }
    value.clamp(0.0, 1.0)
}

/// Smooth two-way presence animation (`0.0 = hidden`, `1.0 = visible`) with distinct open/close timings.
/// Uses exact wall-clock `Instant` tracking so waking from 0-FPS idle or 4-FPS playback never jumps
/// on Frame 1 (`egui`'s `AnimationManager` clamps elapsed time to `stable_dt`, completing 99% in 1 frame).
/// Drops strictly to 0 FPS once settled at `0.0` or `1.0`.
pub fn animate_presence(
    ctx: &egui::Context,
    key: &str,
    open: bool,
    open_ms: f32,
    close_ms: f32,
) -> f32 {
    animate_presence_inner(ctx, Id::unique(key), open, open_ms, close_ms, ease_out_quint)
}

/// Immediately clear a named `animate_presence` track so hidden overlays cannot ghost-flash
/// when re-entering normal mode from Mini Mode.
pub fn reset_presence(ctx: &egui::Context, key: &str) {
    ctx.data_mut(|d| {
        d.remove_temp::<PresenceTrack>(Id::unique(key));
    });
}

/// Crisp `ease_out_cubic` two-way presence animation for tactile micro-controls (timeline hover rail, etc.).
pub fn animate_presence_cubic(
    ctx: &egui::Context,
    key: &str,
    open: bool,
    open_ms: f32,
    close_ms: f32,
) -> f32 {
    animate_presence_inner(ctx, Id::unique(key), open, open_ms, close_ms, ease_out_cubic)
}

/// Crisp `ease_out_cubic` two-way presence animation keyed by an arbitrary `egui::Id` (e.g. `toggle_switch_ex`).
pub fn animate_presence_id_cubic(
    ctx: &egui::Context,
    id: Id,
    open: bool,
    open_ms: f32,
    close_ms: f32,
) -> f32 {
    animate_presence_inner(ctx, id, open, open_ms, close_ms, ease_out_cubic)
}

#[derive(Clone, Copy)]
struct ScalarTrack {
    from: f32,
    target: f32,
    started_at: Instant,
    duration_secs: f32,
}

impl Default for ScalarTrack {
    fn default() -> Self {
        Self {
            from: 0.0,
            target: 0.0,
            started_at: Instant::now(),
            duration_secs: 0.001,
        }
    }
}

/// Smooth wall-clock scalar animation (e.g. sliding segmented tab thumb or active sidebar pill).
/// Replaces `egui`'s `animate_value_with_time` so waking from 0-FPS idle never jumps on Frame 1.
pub fn animate_scalar(
    ctx: &egui::Context,
    id: Id,
    target: f32,
    duration_ms: f32,
) -> f32 {
    let now = Instant::now();
    let dur = motion_secs(duration_ms);
    let (value, animating) = ctx.data_mut(|d| {
        let track = d.get_temp_mut_or_insert_with(id, || ScalarTrack {
            from: target,
            target,
            started_at: now - Duration::from_secs(10),
            duration_secs: dur,
        });
        let eval = |tr: &ScalarTrack| -> (f32, f32) {
            let raw = (now.saturating_duration_since(tr.started_at).as_secs_f32()
                / tr.duration_secs.max(0.001))
            .clamp(0.0, 1.0);
            let eased = ease_out_quint(raw);
            (tr.from + (tr.target - tr.from) * eased, raw)
        };
        if (track.target - target).abs() > 0.5 {
            let (cur, _) = eval(track);
            track.from = cur;
            track.target = target;
            track.started_at = now;
            track.duration_secs = dur;
            return (cur, true);
        }
        let (val, raw) = eval(track);
        (val, raw < 1.0 && (track.from - track.target).abs() > 0.5)
    });
    if animating {
        ctx.request_repaint();
    }
    value
}

/// Clear a `ScalarTrack` (e.g. when a segmented pill group enters `active = None`) so the next
/// selection snaps cleanly into place instead of phantom-sliding from a stale slot.
pub fn reset_scalar(ctx: &egui::Context, id: Id) {
    ctx.data_mut(|d| {
        d.remove_temp::<ScalarTrack>(id);
    });
}

/// Effective audio backdrop crossfade duration in seconds (honors OS reduced-motion).
#[inline]
pub fn backdrop_fade_secs() -> f32 {
    motion_secs(crate::backdrop::BACKDROP_CROSSFADE_SECS * 1000.0)
}

#[derive(Clone, Copy)]
struct TabRevealTrack {
    key: u64,
    last_frame: u64,
    started_at: Instant,
}

impl Default for TabRevealTrack {
    fn default() -> Self {
        Self {
            key: 0,
            last_frame: 0,
            started_at: Instant::now() - Duration::from_secs(10),
        }
    }
}

/// Smooth tab-content reveal animation (`0.18 -> 1.0` over `duration_ms` `ease_out_quint`):
/// - Returns `1.0` immediately on initial mount or after the parent overlay was closed and reopened
///   (detected via `ctx.cumulative_frame_nr() > last_frame + 1` so waking from 0-FPS idle NEVER
///   suppresses a real tab click, while closing & reopening NEVER double-fades with the modal enter!).
/// - Triggers only when `tab_key` changes while the overlay stays open, dropping to 0 FPS once settled.
pub fn animate_tab_reveal(
    ctx: &egui::Context,
    id_name: &str,
    tab_key: u64,
    duration_ms: f32,
) -> f32 {
    let id = Id::unique(id_name);
    let now = Instant::now();
    let frame_nr = ctx.cumulative_frame_nr();
    let started_at = ctx.data_mut(|d| {
        let track = d.get_temp_mut_or_insert_with(id, || TabRevealTrack {
            key: tab_key,
            last_frame: frame_nr,
            started_at: now - Duration::from_secs(10),
        });
        let was_closed = frame_nr > track.last_frame.saturating_add(1);
        track.last_frame = frame_nr;
        if was_closed {
            track.key = tab_key;
            track.started_at = now - Duration::from_secs(10);
        } else if track.key != tab_key {
            track.key = tab_key;
            track.started_at = now;
        }
        track.started_at
    });
    let dur = motion_secs(duration_ms);
    let raw = (now.saturating_duration_since(started_at).as_secs_f32() / dur).clamp(0.0, 1.0);
    if raw < 1.0 {
        ctx.request_repaint();
    }
    if raw >= 1.0 {
        1.0
    } else {
        0.18 + 0.82 * ease_out_quint(raw)
    }
}

#[derive(Clone, Copy)]
struct EnterTrack {
    key: u64,
    started_at: Instant,
}

impl Default for EnterTrack {
    fn default() -> Self {
        Self {
            key: 0,
            started_at: Instant::now(),
        }
    }
}

/// One-shot entrance animation triggered whenever `trigger_key` changes (or after `reset_enter`).
/// Uses native VSync `request_repaint()` (no 12ms timer cap on 120/144/240Hz displays) and starts
/// at a subtle non-zero floor (`0.08`) so Frame 1 is never completely invisible.
pub fn animate_enter(
    ctx: &egui::Context,
    id_name: &str,
    trigger_key: u64,
    duration_ms: f32,
) -> f32 {
    let id = Id::unique(id_name);
    let now = Instant::now();
    let started_at = ctx.data_mut(|d| {
        let state = d.get_temp_mut_or_insert_with(id, || EnterTrack {
            key: trigger_key,
            started_at: now,
        });
        if state.key != trigger_key {
            state.key = trigger_key;
            state.started_at = now;
        }
        state.started_at
    });
    let dur = motion_secs(duration_ms);
    let raw = (now.saturating_duration_since(started_at).as_secs_f32() / dur).clamp(0.0, 1.0);
    if raw < 1.0 {
        ctx.request_repaint();
    }
    let eased = ease_out_quint(raw);
    if raw >= 1.0 { 1.0 } else { 0.08 + 0.92 * eased }
}

/// Reset a one-shot entrance tracker when a surface closes so the next open replays cleanly from start.
pub fn reset_enter(ctx: &egui::Context, id_name: &str) {
    let id = Id::unique(id_name);
    ctx.data_mut(|d| d.remove_temp::<EnterTrack>(id));
}

#[derive(Clone, Copy)]
struct GlideTrack {
    from_x: f32,
    to_x: f32,
    started_at: Instant,
}

/// Horizontal glide for bottom control-bar sibling popover switching:
/// - `fresh_open`: snaps immediately to `target_x` without horizontal travel.
/// - `switched`: captures current interpolated X and glides smoothly to `target_x` over `170ms`.
/// - Subsequent frames while settled/gliding: continues advancing any in-flight glide until `raw >= 1.0`.
pub fn animate_popover_glide_x(
    ctx: &egui::Context,
    fresh_open: bool,
    switched: bool,
    target_x: f32,
) -> f32 {
    let id = Id::unique("candy_bottom_popover_glide_x");
    if is_reduced_motion() {
        ctx.data_mut(|d| {
            d.insert_temp(
                id,
                GlideTrack {
                    from_x: target_x,
                    to_x: target_x,
                    started_at: Instant::now() - Duration::from_secs(1),
                },
            );
        });
        return target_x;
    }

    let now = Instant::now();
    let dur = motion_secs(170.0);
    let (current_x, animating) = ctx.data_mut(|d| {
        let track = d.get_temp_mut_or_insert_with(id, || GlideTrack {
            from_x: target_x,
            to_x: target_x,
            started_at: now - Duration::from_secs(1),
        });
        if fresh_open {
            track.from_x = target_x;
            track.to_x = target_x;
            track.started_at = now - Duration::from_secs(1);
            return (target_x, false);
        }
        let prev_raw = (now.saturating_duration_since(track.started_at).as_secs_f32() / dur)
            .clamp(0.0, 1.0);
        let prev_x = track.from_x + (track.to_x - track.from_x) * ease_out_quint(prev_raw);
        if switched {
            track.from_x = prev_x;
            track.to_x = target_x;
            track.started_at = now;
        } else if (track.to_x - target_x).abs() > 0.5 {
            // Viewport resized while popover remained open: keep endpoint accurate.
            if prev_raw >= 1.0 {
                track.from_x = target_x;
            }
            track.to_x = target_x;
        }
        let raw = (now.saturating_duration_since(track.started_at).as_secs_f32() / dur)
            .clamp(0.0, 1.0);
        let x = track.from_x + (track.to_x - track.from_x) * ease_out_quint(raw);
        (x, raw < 1.0 && (track.from_x - track.to_x).abs() > 0.5)
    });

    if animating {
        ctx.request_repaint();
    }
    current_x
}

const TOOLTIP_ACTIVE_FLAG_ID: &str = "candy_tooltip_shown_this_frame";
const TOOLTIP_INTENT_ID: &str = "candy_tooltip_hover_intent";

#[derive(Clone, Copy)]
struct TooltipIntentTrack {
    key: u64,
    hovered_since: Instant,
    warm_instant: bool,
}

const TOOLTIP_LAST_VISIBLE_ID: &str = "candy_tooltip_last_visible_at";

/// Returns `Some(alpha)` once the pointer has hovered a tooltip target for `160ms` (or immediately
/// if another tooltip was already visible within the last `350ms`), keeping 0-FPS idle once faded in.
pub fn tooltip_hover_alpha(ctx: &egui::Context, key_hash: u64) -> Option<f32> {
    mark_tooltip_shown(ctx);
    let now = Instant::now();
    let delay_ms = if is_reduced_motion() { 60.0 } else { 160.0 };
    let (started, warm_instant) = ctx.data_mut(|d| {
        let last_vis = d.get_temp::<Instant>(Id::unique(TOOLTIP_LAST_VISIBLE_ID));
        let warm_handoff = last_vis.is_some_and(|t| now.saturating_duration_since(t) <= Duration::from_millis(350));
        let slot = d.get_temp_mut_or_insert_with(Id::unique(TOOLTIP_INTENT_ID), || {
            Some(TooltipIntentTrack {
                key: key_hash,
                hovered_since: now,
                warm_instant: warm_handoff,
            })
        });
        match slot {
            Some(track) if track.key == key_hash => (track.hovered_since, track.warm_instant),
            _ => {
                *slot = Some(TooltipIntentTrack {
                    key: key_hash,
                    hovered_since: now,
                    warm_instant: warm_handoff,
                });
                (now, warm_handoff)
            }
        }
    });
    let eff_delay_ms = if warm_instant { 0.0 } else { delay_ms };
    let elapsed_ms = now.saturating_duration_since(started).as_secs_f32() * 1000.0;
    if elapsed_ms < eff_delay_ms {
        let rem = ((eff_delay_ms - elapsed_ms).max(8.0)) as u64;
        ctx.request_repaint_after(Duration::from_millis(rem));
        return None;
    }
    ctx.data_mut(|d| d.insert_temp(Id::unique(TOOLTIP_LAST_VISIBLE_ID), now));
    let fade_ms = motion_secs(if warm_instant { 75.0 } else { 115.0 }) * 1000.0;
    let raw = ((elapsed_ms - eff_delay_ms) / fade_ms).clamp(0.0, 1.0);
    if raw < 1.0 {
        ctx.request_repaint();
    }
    Some(ease_out_quint(raw))
}

/// Mark that a hover tooltip pill was rendered on this frame.
pub fn mark_tooltip_shown(ctx: &egui::Context) {
    ctx.data_mut(|d| d.insert_temp(Id::unique(TOOLTIP_ACTIVE_FLAG_ID), true));
}

/// Reset tooltip hover intent when a frame finishes with no hovered tooltip trigger.
pub fn reset_tooltip_if_unused(ctx: &egui::Context) {
    let was_shown = ctx.data_mut(|d| {
        let id = Id::unique(TOOLTIP_ACTIVE_FLAG_ID);
        let v = d.get_temp::<bool>(id).unwrap_or(false);
        d.insert_temp(id, false);
        v
    });
    if !was_shown {
        ctx.data_mut(|d| {
            d.insert_temp::<Option<TooltipIntentTrack>>(Id::unique(TOOLTIP_INTENT_ID), None);
        });
    }
}

/// Hash any string/tuple into a compact trigger key for `animate_enter`.
#[inline]
pub fn hash_key<T: Hash>(value: &T) -> u64 {
    let mut h = DefaultHasher::new();
    value.hash(&mut h);
    h.finish()
}

/// Fast premultiplied RGBA linear interpolation for smooth switch & pill color transitions.
/// `egui::Color32` stores premultiplied channels, so component-wise lerp is exact without double-premultiplying!
#[inline]
pub fn lerp_color(a: Color32, b: Color32, t: f32) -> Color32 {
    let t = t.clamp(0.0, 1.0);
    let inv = 1.0 - t;
    Color32::from_rgba_premultiplied(
        (f32::from(a.r()) * inv + f32::from(b.r()) * t).round() as u8,
        (f32::from(a.g()) * inv + f32::from(b.g()) * t).round() as u8,
        (f32::from(a.b()) * inv + f32::from(b.b()) * t).round() as u8,
        (f32::from(a.a()) * inv + f32::from(b.a()) * t).round() as u8,
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn easing_curves_are_monotonic_and_bounded() {
        let mut prev_q = 0.0;
        let mut prev_c = 0.0;
        for i in 0..=20 {
            let t = i as f32 / 20.0;
            let q = ease_out_quint(t);
            let c = ease_out_cubic(t);
            assert!(q >= prev_q && q <= 1.0001);
            assert!(c >= prev_c && c <= 1.0001);
            prev_q = q;
            prev_c = c;
        }
        assert!((ease_out_quint(0.0)).abs() < 1e-6);
        assert!((ease_out_quint(1.0) - 1.0).abs() < 1e-6);
        assert!((ease_out_cubic(0.0)).abs() < 1e-6);
        assert!((ease_out_cubic(1.0) - 1.0).abs() < 1e-6);
    }

    #[test]
    fn lerp_color_blends_endpoints_cleanly() {
        let a = Color32::from_rgba_premultiplied(10, 20, 30, 100);
        let b = Color32::from_rgba_premultiplied(110, 220, 230, 200);
        assert_eq!(lerp_color(a, b, 0.0), a);
        assert_eq!(lerp_color(a, b, 1.0), b);
        let mid = lerp_color(a, b, 0.5);
        assert_eq!(mid, Color32::from_rgba_premultiplied(60, 120, 130, 150));
    }

    #[test]
    fn animate_tab_reveal_triggers_on_switch_and_skips_double_fade_on_reopen() {
        let ctx = egui::Context::default();
        let run_frame = |f: &mut dyn FnMut()| {
            let mut out = ctx.run_ui(egui::RawInput::default(), |_| f());
            out.textures_delta.clear();
        };

        // Frame 1: initial mount of tab 0 returns 1.0 (no double-fade with modal entrance).
        let mut a1 = 0.0;
        run_frame(&mut || {
            a1 = animate_tab_reveal(&ctx, "test_tab_reveal", 0, 150.0);
        });
        assert!((a1 - 1.0).abs() < 1e-4, "initial mount should be 1.0, got {a1}");

        // Frame 2 (contiguous): switching tab 0 -> tab 1 triggers reveal (< 1.0, >= 0.18).
        let mut a2 = 0.0;
        run_frame(&mut || {
            a2 = animate_tab_reveal(&ctx, "test_tab_reveal", 1, 150.0);
        });
        assert!(
            (0.18..1.0).contains(&a2),
            "contiguous tab switch should fade in from 0.18, got {a2}"
        );

        // Frames 3 & 4: simulate closing the overlay (no call to animate_tab_reveal).
        run_frame(&mut || {});
        run_frame(&mut || {});

        // Frame 5: reopening directly on tab 2 returns 1.0 immediately (no double-fade).
        let mut a5 = 0.0;
        run_frame(&mut || {
            a5 = animate_tab_reveal(&ctx, "test_tab_reveal", 2, 150.0);
        });
        assert!(
            (a5 - 1.0).abs() < 1e-4,
            "reopening after close should start at 1.0, got {a5}"
        );
    }

    #[test]
    fn reset_scalar_clears_stale_position_so_next_target_snaps() {
        let ctx = egui::Context::default();
        let id = Id::unique("test_scalar_reset");
        let v1 = animate_scalar(&ctx, id, 10.0, 150.0);
        assert!((v1 - 10.0).abs() < 1e-4);
        // Without reset, jumping to 100 starts animating from 10.
        let v2 = animate_scalar(&ctx, id, 100.0, 150.0);
        assert!(v2 < 50.0, "expected animation from 10 toward 100, got {v2}");
        // After reset_scalar, jumping to 220 snaps immediately to 220.
        reset_scalar(&ctx, id);
        let v3 = animate_scalar(&ctx, id, 220.0, 150.0);
        assert!((v3 - 220.0).abs() < 1e-4, "expected snap to 220 after reset, got {v3}");
    }
}
