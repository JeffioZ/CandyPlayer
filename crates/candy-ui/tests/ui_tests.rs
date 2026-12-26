use candy_core::config::DataPaths;
use candy_core::config::keymaps::{KeymapTable, ShortcutAction};
use candy_core::config::settings::Settings;
use candy_core::logging::LogController;
use candy_core::storage::db::LibraryDb;
use candy_engine::backend::MockPlaybackEngine;
use candy_platform::{RectPx, create_platform_services};
use candy_ui::components::spinner::MinDisplayLatch;
use candy_ui::controller::{ActivePopover, AppController, CadenceAuraState};
use candy_ui::overlays::anchor::compute_workspace_anchored_bounds;
use candy_ui::theme::hdr_dimming::resolve_tokens;
use std::sync::Arc;

#[test]
fn escape_hierarchy_and_popover_mutual_exclusion() {
    let tmp = std::env::temp_dir().join("candyplayer_ui_test_data");
    let paths = DataPaths::from_root(tmp.clone(), true);
    let settings = Settings::default();
    let keymaps = KeymapTable::default();
    let logger = LogController::init(&paths.root, false).unwrap();
    let db = LibraryDb::open_in_memory().unwrap();
    let engine = Arc::new(MockPlaybackEngine::new());
    let platform = create_platform_services();

    let mut ctrl = AppController::new(paths, settings, keymaps, db, logger, engine, platform);

    // Mutual exclusion across popovers
    ctrl.toggle_popover(ActivePopover::Video);
    assert_eq!(ctrl.active_popover, Some(ActivePopover::Video));
    ctrl.toggle_popover(ActivePopover::Audio);
    assert_eq!(ctrl.active_popover, Some(ActivePopover::Audio));

    // 4-tier Esc order: 1. Hotkey recording -> 2. Context menu -> 3. Active popover -> 4. Specs card -> Fullscreen
    ctrl.active_popover = Some(ActivePopover::Settings);
    ctrl.recording_hotkey_action = Some(ShortcutAction::BossKey);
    ctrl.context_menu_pos = Some((120.0, 140.0));
    ctrl.specs_card_open = true;

    assert!(ctrl.handle_escape_hierarchy());
    assert!(ctrl.recording_hotkey_action.is_none());
    assert_eq!(ctrl.active_popover, Some(ActivePopover::Settings));

    assert!(ctrl.handle_escape_hierarchy());
    assert!(ctrl.context_menu_pos.is_none());

    assert!(ctrl.handle_escape_hierarchy());
    assert!(ctrl.active_popover.is_none());

    assert!(ctrl.handle_escape_hierarchy());
    assert!(!ctrl.specs_card_open);

    // Nothing left open -> returns false so caller exits fullscreen
    assert!(!ctrl.handle_escape_hierarchy());
    let _ = std::fs::remove_dir_all(tmp);
}

#[test]
fn popup_anchoring_allows_out_of_bounds_mini_window_and_flips_at_screen_top() {
    let work = RectPx {
        left: 0,
        top: 0,
        right: 2560,
        bottom: 1400,
    };

    // Mini 480x270 window docked near screen top (`y = 40`): 372x420 popover flips downward instead of clipping!
    let flipped = compute_workspace_anchored_bounds(240.0, 210.0, 246.0, 372.0, 420.0, work);
    assert!(flipped.flipped_below);
    assert!(flipped.y >= 246.0);

    // Normal bottom control bar (`y = 960`): popover anchors cleanly 12px above trigger
    let above = compute_workspace_anchored_bounds(600.0, 960.0, 996.0, 372.0, 420.0, work);
    assert!(!above.flipped_below);
    assert_eq!(above.y, 960.0 - 12.0 - 420.0);
}

#[test]
fn hdr_120nit_token_dimming_and_anti_flicker_latch_and_cadence_aura() {
    let sdr = resolve_tokens(false, true);
    let hdr_dim = resolve_tokens(true, true);
    assert!(!sdr.is_hdr_dimmed);
    assert!(hdr_dim.is_hdr_dimmed);
    // HDR 120nit dimmed foreground has softer luminance than SDR pure #EEF1F6
    assert!(hdr_dim.fg_primary.r < sdr.fg_primary.r);

    // >= 420ms minimum loading latch prevents 1-frame flash
    let mut latch = MinDisplayLatch::default();
    assert!(!latch.is_visible());
    latch.set_active(true);
    latch.set_active(false);
    assert!(latch.is_visible());

    // CadenceAura renders a complete 336x336 @2x static V3-B frame at t=0 and activates ripples on tap
    let mut cadence = CadenceAuraState::default();
    let (rest_img, waiting_intro) = cadence.render_frame();
    assert!(waiting_intro);
    assert_eq!(rest_img.size(0).width.0, 336);
    assert_eq!(rest_img.size(0).height.0, 336);
    cadence.set_pressed(true);
    cadence.trigger_tap();
    let (tap_img, active) = cadence.render_frame();
    assert!(active);
    assert_eq!(tap_img.size(0).width.0, 336);
}
