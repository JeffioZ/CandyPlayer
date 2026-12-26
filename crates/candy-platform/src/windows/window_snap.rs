//! Screen work-area `14px` DPI-scaled magnetic edge/corner snap with multi-monitor velocity pass-through and `Alt` bypass.

use crate::RectPx;

pub const BASE_SNAP_THRESHOLD_PX: f32 = 14.0;
pub const CROSS_MONITOR_FAST_PX_PER_EVENT: i32 = 28;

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
