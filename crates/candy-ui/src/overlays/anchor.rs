//! Screen workspace (`MONITORINFO.rcWork` / `visibleFrame`) dynamic popover anchoring, top-edge auto-flip,
//! and independent `WindowKind::PopUp` child window options (never clipped by `480x270` / `640x360` mini windows).

use candy_platform::RectPx;
use gpui::{Bounds, Pixels, WindowBackgroundAppearance, WindowBounds, WindowKind, WindowOptions, point, px, size};

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct AnchoredPopupBounds {
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub height: f32,
    pub flipped_below: bool,
}

/// Compute screen-space popover bounds centered above `trigger_rect` (`12px` visual gap), flipping below if hitting `work_area.top`.
pub fn compute_workspace_anchored_bounds(
    trigger_center_x: f32,
    trigger_top_y: f32,
    trigger_bottom_y: f32,
    popup_w: f32,
    popup_h: f32,
    work_area: RectPx,
) -> AnchoredPopupBounds {
    let margin = 8.0f32;
    let gap = 12.0f32;
    let min_x = work_area.left as f32 + margin;
    let max_x = (work_area.right as f32 - popup_w - margin).max(min_x);
    let x = (trigger_center_x - popup_w * 0.5).clamp(min_x, max_x);

    let min_y = work_area.top as f32 + margin;
    let max_y = (work_area.bottom as f32 - popup_h - margin).max(min_y);
    let above_y = trigger_top_y - gap - popup_h;

    if above_y >= min_y {
        AnchoredPopupBounds {
            x,
            y: above_y.min(max_y),
            width: popup_w,
            height: popup_h,
            flipped_below: false,
        }
    } else {
        let below_y = (trigger_bottom_y + gap).clamp(min_y, max_y);
        AnchoredPopupBounds {
            x,
            y: below_y,
            width: popup_w,
            height: popup_h,
            flipped_below: true,
        }
    }
}

/// Build `gpui::WindowOptions` for an out-of-bounds `WindowKind::PopUp` surface with transparent hardware composition.
pub fn build_out_of_bounds_popup_options(anchored: AnchoredPopupBounds) -> WindowOptions {
    let bounds: Bounds<Pixels> = Bounds {
        origin: point(px(anchored.x), px(anchored.y)),
        size: size(px(anchored.width), px(anchored.height)),
    };
    WindowOptions {
        window_bounds: Some(WindowBounds::Windowed(bounds)),
        titlebar: None,
        focus: true,
        show: true,
        kind: WindowKind::PopUp,
        is_movable: false,
        window_background: WindowBackgroundAppearance::Transparent,
        ..Default::default()
    }
}
