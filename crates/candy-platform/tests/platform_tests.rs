use candy_platform::{RectPx, create_platform_services};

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
