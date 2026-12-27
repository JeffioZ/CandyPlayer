use candy_platform::video_host::{FallbackVideoHost, VideoHost};
use candy_platform::{RectPx, create_platform_services};

#[test]
fn fallback_video_host_contract() {
    let host = FallbackVideoHost;
    assert_eq!(host.video_wid(), None);
    assert_eq!(host.ui_window_raw(), None);
    assert!(host.is_cursor_inside_window());
    assert!(!host.is_iconic());
    assert!(!host.is_maximized());
    host.set_video_layer_active(true);
    host.set_fullscreen_chrome(true);
}

#[test]
fn platform_services_enumerate_monitors_and_filtered_fonts() {
    let svc = create_platform_services();
    let monitors = svc.enumerate_monitors();
    assert!(!monitors.is_empty());
    assert!(monitors[0].work_area.width() >= 320);

    let fonts = svc.enumerate_system_ui_fonts();
    // On Windows DirectWrite, vertical `@` fonts and Wingdings symbol fonts must be filtered out
    assert!(!fonts.iter().any(|f| f.starts_with('@')));
    assert!(!fonts.iter().any(|f| f.eq_ignore_ascii_case("Wingdings")));
}

#[cfg(target_os = "windows")]
#[test]
fn magnetic_snap_alt_bypass_and_cursor_deadzone() {
    use candy_platform::windows::touch::exceeds_wake_deadzone;
    use candy_platform::windows::window_snap::compute_magnetic_snap;

    let work = RectPx {
        left: 0,
        top: 0,
        right: 2560,
        bottom: 1400,
    };
    let near_top_left = RectPx {
        left: 9,
        top: 11,
        right: 649,
        bottom: 371,
    };
    let snapped = compute_magnetic_snap(near_top_left, work, 1.0, 2, 2, false, false);
    assert_eq!(snapped.left, 0);
    assert_eq!(snapped.top, 0);

    // Holding Alt bypasses snapping
    let bypassed = compute_magnetic_snap(near_top_left, work, 1.0, 2, 2, false, true);
    assert_eq!(bypassed.left, 9);
    assert_eq!(bypassed.top, 11);

    // High-velocity cross-monitor drag passes straight through without sticking
    let fast_cross = compute_magnetic_snap(near_top_left, work, 1.0, -45, 0, true, false);
    assert_eq!(fast_cross.left, 9);

    // 1.5px sensor jitter must not wake hidden chrome/cursor, >=4px wakes immediately
    assert!(!exceeds_wake_deadzone(100.0, 100.0, 101.5, 101.0));
    assert!(exceeds_wake_deadzone(100.0, 100.0, 104.2, 100.0));
}

#[cfg(target_os = "windows")]
#[test]
fn mini_mode_visible_insets_snap_and_dock_expand_clamp() {
    use candy_platform::windows::window_snap::{
        clamp_outer_origin_for_visible_insets, compute_magnetic_snap, mini_visible_insets_px,
    };

    let work = RectPx {
        left: 0,
        top: 0,
        right: 1920,
        bottom: 1040,
    };

    // At 150% DPI with both docks closed, top inset = 78px, bottom inset = 270px, side = 3px
    let insets_closed = mini_visible_insets_px(1.5, false, false);
    assert_eq!(insets_closed, (3, 78, 3, 270));

    // Dragging visible mini bar near bottom edge (10px away from taskbar) must snap its VISIBLE bottom to 1040
    let outer_w = (416.0_f32 * 1.5).round() as i32; // 624
    let outer_h = (286.0_f32 * 1.5).round() as i32; // 429
    let (il, it, ir, ib) = insets_closed;
    let vis_bottom_near_taskbar = 1030;
    let rc_top = vis_bottom_near_taskbar - (outer_h - ib);
    let vis_rect = RectPx {
        left: 500 + il,
        top: rc_top + it,
        right: 500 + outer_w - ir,
        bottom: rc_top + outer_h - ib,
    };
    let snapped = compute_magnetic_snap(vis_rect, work, 1.5, 0, 4, false, false);
    assert_eq!(snapped.bottom, work.bottom);

    // Expanding the playlist dock while snapped flush to the taskbar must nudge the window upward so the dock stays on-screen
    let snapped_outer_top = snapped.top - it;
    let insets_pl_open = mini_visible_insets_px(1.5, false, true);
    let (clamped_l, clamped_t) = clamp_outer_origin_for_visible_insets(
        RectPx {
            left: 500,
            top: snapped_outer_top,
            right: 500 + outer_w,
            bottom: snapped_outer_top + outer_h,
        },
        work,
        insets_pl_open,
        0,
    );
    assert_eq!(clamped_l, 500);
    assert_eq!(clamped_t + outer_h - insets_pl_open.3, work.bottom);
}

#[cfg(target_os = "windows")]
#[test]
fn association_icon_categories_and_default_icon_resource_ids() {
    use candy_platform::windows::assoc::{
        AssocIconKind, classify_extension_icon_kind, resolve_default_icon_spec,
    };
    use std::path::Path;

    assert_eq!(classify_extension_icon_kind("mkv"), AssocIconKind::Video);
    assert_eq!(classify_extension_icon_kind(".MP4"), AssocIconKind::Video);
    assert_eq!(classify_extension_icon_kind("flac"), AssocIconKind::Audio);
    assert_eq!(classify_extension_icon_kind("dsf"), AssocIconKind::Audio);
    assert_eq!(classify_extension_icon_kind("iso"), AssocIconKind::Disc);
    assert_eq!(classify_extension_icon_kind("bdmv"), AssocIconKind::Disc);
    assert_eq!(classify_extension_icon_kind("m3u8"), AssocIconKind::Playlist);
    assert_eq!(classify_extension_icon_kind("dpl"), AssocIconKind::Playlist);
    assert_eq!(classify_extension_icon_kind("ass"), AssocIconKind::Subtitle);
    assert_eq!(classify_extension_icon_kind("lrc"), AssocIconKind::Subtitle);

    let exe = Path::new(r"C:\Apps\CandyPlayer\CandyPlayer.exe");
    assert_eq!(
        resolve_default_icon_spec(exe, AssocIconKind::Video, None),
        r#""C:\Apps\CandyPlayer\CandyPlayer.exe",-101"#
    );
    assert_eq!(
        resolve_default_icon_spec(exe, AssocIconKind::Audio, None),
        r#""C:\Apps\CandyPlayer\CandyPlayer.exe",-102"#
    );
    assert_eq!(
        resolve_default_icon_spec(exe, AssocIconKind::Disc, None),
        r#""C:\Apps\CandyPlayer\CandyPlayer.exe",-103"#
    );
    assert_eq!(
        resolve_default_icon_spec(exe, AssocIconKind::Playlist, None),
        r#""C:\Apps\CandyPlayer\CandyPlayer.exe",-104"#
    );
    assert_eq!(
        resolve_default_icon_spec(exe, AssocIconKind::Subtitle, None),
        r#""C:\Apps\CandyPlayer\CandyPlayer.exe",-105"#
    );
}
