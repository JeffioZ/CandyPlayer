//! Screen work-area `14px` DPI-scaled magnetic edge/corner snap with multi-monitor velocity pass-through and `Alt` bypass.

use crate::RectPx;

pub const BASE_SNAP_THRESHOLD_PX: f32 = 14.0;
pub const CROSS_MONITOR_FAST_PX_PER_EVENT: i32 = 28;

/// Logical padding/slot constants matching `candy-ui/src/audio_view/mini_bar.rs` (`416x286` fixed canvas):
/// `2dp` outer padding, `44dp` lyrics slot + `6dp` gap (`52dp` top when closed), `54dp` main bar (`106dp`),
/// `6dp` gap + `172dp` playlist dock + `2dp` bottom padding (`180dp` bottom when closed).
pub const MINI_OUTER_PAD_DP: f32 = 2.0;
pub const MINI_CLOSED_TOP_INSET_DP: f32 = 52.0;
pub const MINI_CLOSED_BOTTOM_INSET_DP: f32 = 180.0;

/// Physical `(left, top, right, bottom)` insets from the fixed `416x286` Mini Audio OS window
/// to the actually visible, unclipped capsule edges.
pub fn mini_visible_insets_px(
    scale_factor: f32,
    lyrics_open: bool,
    playlist_open: bool,
) -> (i32, i32, i32, i32) {
    let s = scale_factor.max(1.0);
    let pad = (MINI_OUTER_PAD_DP * s).round() as i32;
    let top = if lyrics_open {
        pad
    } else {
        (MINI_CLOSED_TOP_INSET_DP * s).round() as i32
    };
    let bottom = if playlist_open {
        pad
    } else {
        (MINI_CLOSED_BOTTOM_INSET_DP * s).round() as i32
    };
    (pad, top, pad, bottom)
}

/// Clamp an outer window's `(left, top)` so its visible region (shrunk by `insets`) stays inside `work_area`
/// with optional `margin` on each edge.
pub fn clamp_outer_origin_for_visible_insets(
    outer: RectPx,
    work_area: RectPx,
    insets: (i32, i32, i32, i32),
    margin: i32,
) -> (i32, i32) {
    let (il, it, ir, ib) = insets;
    let vis_w = (outer.width() - il - ir).max(1);
    let vis_h = (outer.height() - it - ib).max(1);
    let min_vis_l = work_area.left + margin;
    let max_vis_l = (work_area.right - vis_w - margin).max(min_vis_l);
    let min_vis_t = work_area.top + margin;
    let max_vis_t = (work_area.bottom - vis_h - margin).max(min_vis_t);
    let clamped_vis_l = (outer.left + il).clamp(min_vis_l, max_vis_l);
    let clamped_vis_t = (outer.top + it).clamp(min_vis_t, max_vis_t);
    (clamped_vis_l - il, clamped_vis_t - it)
}

/// Compute snapped window rectangle against `work_area` (`MONITORINFO.rcWork`), bypassing when `alt_pressed` or high-velocity cross-screen drag.
pub fn compute_magnetic_snap(
    proposed: RectPx,
    work_area: RectPx,
    scale_factor: f32,
    delta_x: i32,
    delta_y: i32,
    has_adjacent_monitor_on_edge: bool,
    alt_pressed: bool,
) -> RectPx {
    if alt_pressed {
        return proposed;
    }
    // Velocity-aware pass-through across multi-monitor seams so dragging rapidly between displays never sticks
    if has_adjacent_monitor_on_edge
        && (delta_x.abs() >= CROSS_MONITOR_FAST_PX_PER_EVENT
            || delta_y.abs() >= CROSS_MONITOR_FAST_PX_PER_EVENT)
    {
        return proposed;
    }

    let threshold = (BASE_SNAP_THRESHOLD_PX * scale_factor.max(1.0)).round() as i32;
    let w = proposed.width();
    let h = proposed.height();
    let mut left = proposed.left;
    let mut top = proposed.top;

    if (proposed.left - work_area.left).abs() <= threshold {
        left = work_area.left;
    } else if (proposed.right - work_area.right).abs() <= threshold {
        left = work_area.right - w;
    }

    if (proposed.top - work_area.top).abs() <= threshold {
        top = work_area.top;
    } else if (proposed.bottom - work_area.bottom).abs() <= threshold {
        top = work_area.bottom - h;
    }

    RectPx {
        left,
        top,
        right: left + w,
        bottom: top + h,
    }
}
