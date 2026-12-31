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
    // (on headless CI runners with OS reduced-motion enabled, animation ticks are intentionally skipped).
    let reduced = candy_platform::prefers_reduced_motion();
    let mut cadence = CadenceAuraState::default();
    let (rest_img, waiting_intro) = cadence.render_frame();
    assert_eq!(waiting_intro, !reduced);
    assert_eq!(rest_img.size(0).width.0, 336);
    assert_eq!(rest_img.size(0).height.0, 336);
    cadence.set_pressed(true);
    cadence.trigger_tap();
    let (tap_img, active) = cadence.render_frame();
    assert_eq!(active, !reduced);
    assert_eq!(tap_img.size(0).width.0, 336);
    assert!(hdr_dim.playhead_thumb.r < sdr.playhead_thumb.r);
}

#[test]
fn i18n_four_languages_have_identical_keys_and_polished_terms() {
    use std::collections::BTreeMap;
    let files = [
        ("zh-CN", include_str!("../../../assets/i18n/zh-CN.json")),
        ("zh-TW", include_str!("../../../assets/i18n/zh-TW.json")),
        ("en", include_str!("../../../assets/i18n/en.json")),
        ("ja", include_str!("../../../assets/i18n/ja.json")),
    ];
    let parsed: Vec<(&str, BTreeMap<String, String>)> = files
        .into_iter()
        .map(|(lang, raw)| {
            let map: BTreeMap<String, String> =
                serde_json::from_str(raw).expect("valid i18n json");
            (lang, map)
        })
        .collect();
    let base_keys: Vec<&String> = parsed[0].1.keys().collect();
    for (lang, map) in &parsed[1..] {
        let keys: Vec<&String> = map.keys().collect();
        assert_eq!(base_keys, keys, "i18n key mismatch for {lang}");
    }
    assert_eq!(parsed[1].1["set_hdmi_pass"], "HDMI 位元流直通");
    assert!(!parsed[3].1["set_grp_keymap_list"].contains("録音"));
    assert_eq!(parsed[2].1["mini_mode"], "Mini Mode");
    for (lang, map) in &parsed {
        assert!(
            !map["set_cur_version"].contains("0.1.0"),
            "set_cur_version in {lang} should not hardcode version"
        );
    }
}

#[test]
fn keymap_lookup_fts_privacy_subtitle_boundaries_and_smart_policy() {
    use candy_core::config::keymaps::KeymapPreset;
    use candy_core::state::{
        AudioScene, ChannelMode, MediaKind, MediaOrigin, VideoMode,
    };
    use candy_core::storage::history_repo::{HistoryEntry, HistoryRepo};
    use candy_core::storage::search_fts::QuickSearchIndex;
    use candy_core::subtitle::matcher::score_subtitle_priority;
    use candy_engine::smart_policy::{DisplayCapabilities, build_smart_policy};

    // 1. Keymap lookup & custom overrides + modifier normalization
    let mut km = KeymapTable::default();
    assert_eq!(
        km.lookup_action(KeymapPreset::PotPlayer, "Space"),
        Some(ShortcutAction::PlayPause)
    );
    assert_eq!(
        km.lookup_action(KeymapPreset::Vlc, "Ctrl+L"),
        Some(ShortcutAction::PlaylistToggle)
    );
    km.bind_custom("play", "Shift+Ctrl+P");
    assert_eq!(
        km.lookup_action(KeymapPreset::PotPlayer, "ctrl+shift+p"),
        Some(ShortcutAction::PlayPause)
    );

    // 2. Privacy: HistoryRepo::clear_all() also clears FTS index
    let db = LibraryDb::open_in_memory().unwrap();
    let hist = HistoryRepo::new(db.clone());
    let fts = QuickSearchIndex::new(db);
    hist.upsert_history(&HistoryEntry {
        path: "C:/secret/private_clip.mkv".into(),
        title: "SecretClip".into(),
        media_kind: MediaKind::Video,
        origin: MediaOrigin::Local,
        duration_sec: 120.0,
        progress_ratio: 0.5,
        format_tags: "MKV".into(),
        artist: String::new(),
        album: String::new(),
        last_played_at: 1_700_000_000,
    })
    .unwrap();
    assert!(!fts.search("SecretClip", 10).unwrap().is_empty());
    hist.clear_all().unwrap();
    assert!(fts.search("SecretClip", 10).unwrap().is_empty());

    // 3. Subtitle matcher token boundaries (Deutsch/Disc/French must not false-positive as tc/sc/en)
    assert_eq!(score_subtitle_priority("Deutsch", Some("deu"), false), 10);
    assert_eq!(score_subtitle_priority("Disc 1 Commentary", Some("jpn"), false), 10);
    assert_eq!(score_subtitle_priority("French", Some("fra"), false), 10);
    assert!(score_subtitle_priority("Movie.chs.ass", Some("zh-cn"), true) >= 300);

    // 4. SmartPolicy HDR -> SDR resets target-peak and wires sub-ass-override
    let mut settings = Settings::default();
    assert_eq!(
        settings.general.language,
        candy_core::config::settings::UiLanguage::System
    );
    assert_eq!(
        candy_core::config::settings::UiLanguage::System.resolve_with_locale("zh-TW"),
        candy_core::config::settings::UiLanguage::ZhTw
    );
    assert_eq!(
        candy_core::config::settings::UiLanguage::System.resolve_with_locale("zh-CN"),
        candy_core::config::settings::UiLanguage::ZhCn
    );
    assert_eq!(
        candy_core::config::settings::UiLanguage::System.resolve_with_locale("ja-JP"),
        candy_core::config::settings::UiLanguage::Ja
    );
    assert_eq!(
        candy_core::config::settings::UiLanguage::System.resolve_with_locale("en-US"),
        candy_core::config::settings::UiLanguage::En
    );
    settings.av.ass_override_default = true;
    let plan = build_smart_policy(
        &settings,
        DisplayCapabilities {
            display_hdr_enabled: false,
            max_luminance_nits: Some(1000),
            ..Default::default()
        },
        true,
        2,
        false,
        false,
        false,
        VideoMode::Anime4K,
        AudioScene::Original,
        ChannelMode::Auto,
    );
    assert!(plan
        .mpv_properties
        .iter()
        .any(|(k, v)| k == "target-peak" && v == "203"));
    assert!(plan
        .mpv_properties
        .iter()
        .any(|(k, v)| k == "sub-ass-override" && v == "force"));
    assert!(plan
        .mpv_properties
        .iter()
        .any(|(k, v)| k == "scale" && v == "ewa_lanczossharp"));
}

#[test]
fn playlist_multi_select_reorder_batch_delete_and_clear_with_undo() {
    use candy_core::state::{MediaKind, MediaOrigin};
    use candy_core::storage::playlist_repo::PlaylistItem;

    let tmp = std::env::temp_dir().join("candyplayer_ui_pl_ops_test");
    let paths = DataPaths::from_root(tmp.clone(), true);
    let logger = LogController::init(&paths.root, false).unwrap();
    let db = LibraryDb::open_in_memory().unwrap();
    let engine = Arc::new(MockPlaybackEngine::new());
    let platform = create_platform_services();
    let mut ctrl = AppController::new(
        paths,
        Settings::default(),
        KeymapTable::default(),
        db,
        logger,
        engine,
        platform,
    );

    let make_item = |name: &str| PlaylistItem {
        path: format!("C:/media/{name}.mkv"),
        title: name.into(),
        folder_group: String::new(),
        media_kind: MediaKind::Video,
        origin: MediaOrigin::Local,
        duration_sec: 120.0,
        format_tags: "MKV".into(),
        artist: String::new(),
        album: String::new(),
        added_unix: 1_700_000_000,
    };
    ctrl.playlist_items = vec![
        make_item("ep01"),
        make_item("ep02"),
        make_item("ep03"),
        make_item("ep04"),
    ];
    ctrl.playlist_repo.replace_all(&ctrl.playlist_items).unwrap();

    // 1. Shift-range multi-select ep02..=ep04
    let vis: Vec<String> = ctrl.playlist_items.iter().map(|i| i.path.clone()).collect();
    ctrl.toggle_playlist_selection(&vis[1], false, &vis);
    ctrl.toggle_playlist_selection(&vis[3], true, &vis);
    assert_eq!(ctrl.playlist_selected.len(), 3);

    // 2. Drag-reorder multi-block (ep03, ep04) before ep01
    ctrl.reorder_playlist_items(&[vis[2].clone(), vis[3].clone()], &vis[0]);
    let titles: Vec<&str> = ctrl.playlist_items.iter().map(|i| i.title.as_str()).collect();
    assert_eq!(titles, vec!["ep03", "ep04", "ep01", "ep02"]);

    // 3. Step-move selected item up
    ctrl.clear_playlist_selection();
    ctrl.playlist_selected.insert("C:/media/ep02.mkv".into());
    ctrl.move_selected_playlist_items(-1);
    let titles: Vec<&str> = ctrl.playlist_items.iter().map(|i| i.title.as_str()).collect();
    assert_eq!(titles, vec!["ep03", "ep04", "ep02", "ep01"]);

    // 4. Batch remove + Ctrl+Z undo
    ctrl.playlist_selected.insert("C:/media/ep04.mkv".into());
    ctrl.remove_selected_playlist_items();
    assert_eq!(ctrl.playlist_items.len(), 2);
    ctrl.undo_last_playlist_removal();
    assert_eq!(ctrl.playlist_items.len(), 4);

    // 5. Clear entire playlist + Ctrl+Z undo
    ctrl.clear_entire_playlist();
    assert!(ctrl.playlist_items.is_empty());
    ctrl.undo_last_playlist_removal();
    assert_eq!(ctrl.playlist_items.len(), 4);

    // 6. Regression: stepping volume down from >100% boost decrements smoothly,
    // and stepping up without boost never drops volume below current boosted level.
    ctrl.snapshot.volume_percent = 180;
    ctrl.adjust_volume(-5, false);
    assert_eq!(ctrl.snapshot.volume_percent, 175);
    ctrl.adjust_volume(5, false);
    assert_eq!(ctrl.snapshot.volume_percent, 175);

    let _ = std::fs::remove_dir_all(tmp);
}

#[test]
fn multi_monitor_hdr_resolution_and_format_osd_sub_labels() {
    use candy_core::state::FormatCertification;
    use candy_platform::{MonitorDescriptor, RectPx};
    use candy_ui::controller::resolve_active_monitor;
    use candy_ui::overlays::format_osd::resolve_video_sub_label;

    let monitors = vec![
        MonitorDescriptor {
            id: "DISPLAY1".into(),
            name: "Primary SDR".into(),
            bounds: RectPx {
                left: 0,
                top: 0,
                right: 1920,
                bottom: 1080,
            },
            work_area: RectPx {
                left: 0,
                top: 0,
                right: 1920,
                bottom: 1040,
            },
            scale_factor: 1.0,
            hdr_active: false,
            max_luminance_nits: None,
            sdr_white_level_nits: None,
            is_primary: true,
        },
        MonitorDescriptor {
            id: "DISPLAY2".into(),
            name: "Secondary HDR".into(),
            bounds: RectPx {
                left: 1920,
                top: 0,
                right: 5760,
                bottom: 2160,
            },
            work_area: RectPx {
                left: 1920,
                top: 0,
                right: 5760,
                bottom: 2120,
            },
            scale_factor: 1.5,
            hdr_active: true,
            max_luminance_nits: Some(1000),
            sdr_white_level_nits: Some(200),
            is_primary: false,
        },
    ];

    // No window center yet -> primary SDR monitor
    assert!(!resolve_active_monitor(&monitors, None).unwrap().hdr_active);
    // Window dragged onto secondary HDR monitor -> HDR monitor selected
    let sec = resolve_active_monitor(&monitors, Some((2800, 900))).unwrap();
    assert!(sec.hdr_active);
    assert_eq!(sec.max_luminance_nits, Some(1000));
    // Out-of-bounds coordinates -> safely fall back to primary monitor
    assert_eq!(
        resolve_active_monitor(&monitors, Some((-500, -500)))
            .unwrap()
            .id,
        "DISPLAY1"
    );

    // Format OSD video_sub labels: concise & consistent for HDR passthrough vs SDR mapping
    let dovi = FormatCertification {
        video_badge: Some("DOLBY VISION".into()),
        video_sub: Some("Profile 8".into()),
        is_hdr_active: true,
        is_dual_dolby: true,
        ..Default::default()
    };
    assert_eq!(resolve_video_sub_label(&dovi, true), "Profile 8 · HDR 直通");
    assert_eq!(resolve_video_sub_label(&dovi, false), "Profile 8 · SDR 映射");

    let hdr10 = FormatCertification {
        video_badge: Some("HDR10".into()),
        video_sub: None,
        is_hdr_active: true,
        ..Default::default()
    };
    assert_eq!(resolve_video_sub_label(&hdr10, true), "HDR 直通");
    assert_eq!(resolve_video_sub_label(&hdr10, false), "SDR 映射");

    let sdr = FormatCertification::default();
    assert_eq!(resolve_video_sub_label(&sdr, false), "SDR");
}

#[test]
fn codec_and_channel_badges_format_cleanly_for_specs_and_titlebar() {
    use candy_ui::{
        format_audio_codec_badge, format_channel_layout_badge, format_video_codec_badge,
        is_hwdec_effectively_active,
    };

    assert_eq!(format_video_codec_badge("h264").as_deref(), Some("AVC"));
    assert_eq!(
        format_video_codec_badge("H.264 / AVC / MPEG-4 AVC").as_deref(),
        Some("AVC")
    );
    assert_eq!(format_video_codec_badge("hevc").as_deref(), Some("HEVC"));
    assert_eq!(format_video_codec_badge("av1").as_deref(), Some("AV1"));
    assert_eq!(format_video_codec_badge("vp9").as_deref(), Some("VP9"));
    assert_eq!(format_video_codec_badge(""), None);

    assert_eq!(format_audio_codec_badge("aac").as_deref(), Some("AAC"));
    assert_eq!(format_audio_codec_badge("eac3").as_deref(), Some("EAC3"));
    assert_eq!(format_audio_codec_badge("truehd").as_deref(), Some("TrueHD"));
    assert_eq!(format_audio_codec_badge("flac").as_deref(), Some("FLAC"));
    assert_eq!(format_audio_codec_badge("pcm_s24le").as_deref(), Some("PCM"));

    assert_eq!(format_channel_layout_badge(0), None);
    assert_eq!(format_channel_layout_badge(2).as_deref(), Some("2.0"));
    assert_eq!(format_channel_layout_badge(6).as_deref(), Some("5.1"));
    assert_eq!(format_channel_layout_badge(8).as_deref(), Some("7.1"));

    assert!(is_hwdec_effectively_active("d3d11va", true));
    assert!(!is_hwdec_effectively_active("no", true));
    assert!(is_hwdec_effectively_active("", true));
    assert!(!is_hwdec_effectively_active("", false));
}

#[test]
fn regression_overhaul_ui_edge_cases() {
    use candy_core::playlist::filter::PlaylistWatchFilter;
    use candy_core::state::{MediaKind, MediaOrigin};
    use candy_core::storage::playlist_repo::PlaylistItem;
    use candy_ui::components::slider::clamp_unit_f32;
    use candy_ui::parse_timecode_input;

    // 1. parse_timecode_input rejects inf/NaN and accepts valid formats
    assert_eq!(parse_timecode_input("inf:10"), None);
    assert_eq!(parse_timecode_input("inf:00:00"), None);
    assert_eq!(parse_timecode_input("NaN"), None);
    assert_eq!(parse_timecode_input("01:02:03"), Some(3723.0));
    assert_eq!(parse_timecode_input("12:34.5"), Some(754.5));
    assert_eq!(parse_timecode_input("90"), Some(90.0));

    // 2. clamp_unit_f32 handles NaN/Inf safely
    assert_eq!(clamp_unit_f32(f32::NAN), 0.0);
    assert_eq!(clamp_unit_f32(f32::INFINITY), 0.0);
    assert_eq!(clamp_unit_f32(-0.5), 0.0);
    assert_eq!(clamp_unit_f32(1.5), 1.0);
    assert_eq!(clamp_unit_f32(0.42), 0.42);

    // 3. select_all_visible_playlist honors watched/unwatched filter
    let tmp = std::env::temp_dir().join(format!("candy_ui_watch_sel_{}", std::process::id()));
    let paths = DataPaths::from_root(tmp.clone(), true);
    let logger = LogController::init(&paths.root, false).unwrap();
    let db = LibraryDb::open_in_memory().unwrap();
    let engine = Arc::new(MockPlaybackEngine::new());
    let platform = create_platform_services();
    let mut ctrl = AppController::new(
        paths,
        Settings::default(),
        KeymapTable::default(),
        db,
        logger,
        engine,
        platform,
    );
    let mk = |name: &str| PlaylistItem {
        path: format!("C:/v/{name}.mkv"),
        title: name.into(),
        folder_group: String::new(),
        media_kind: MediaKind::Video,
        origin: MediaOrigin::Local,
        duration_sec: 120.0,
        format_tags: "MKV".into(),
        artist: String::new(),
        album: String::new(),
        added_unix: 100,
    };
    ctrl.playlist_items = vec![mk("seen"), mk("fresh")];
    ctrl.watched_paths.insert("C:/v/seen.mkv".into());
    ctrl.playlist_filter.watch_status = PlaylistWatchFilter::Unwatched;
    ctrl.select_all_visible_playlist();
    assert_eq!(ctrl.playlist_selected.len(), 1);
    assert!(ctrl.playlist_selected.contains("C:/v/fresh.mkv"));

    // 4. Visible playlist thumbnails are pinned against LRU eviction (zero cover flicker on >256 items)
    for i in 0..20 {
        ctrl.playlist_visible_thumb_paths
            .insert(format!("C:/v/track_{i}.mkv"));
    }
    for i in 0..300 {
        ctrl.insert_playlist_thumb(format!("C:/v/track_{i}.mkv"), None);
    }
    // Re-inserting an existing None entry must not create duplicate order queue entries
    let order_len_before = ctrl.playlist_thumb_order.len();
    ctrl.insert_playlist_thumb("C:/v/track_0.mkv".into(), None);
    assert_eq!(ctrl.playlist_thumb_order.len(), order_len_before);
    assert!(ctrl.playlist_thumbs.len() <= 256);
    for i in 0..20 {
        assert!(
            ctrl.playlist_thumbs
                .contains_key(&format!("C:/v/track_{i}.mkv")),
            "visible thumbnail {i} must never be evicted"
        );
    }

    // 5. Folder import confirmation keeps pending_folder_import intact for the 140ms close fade
    //    (prevents blank empty dialog shell) and blocks duplicate clicks.
    ctrl.pending_folder_import = Some(candy_ui::controller::PendingFolderImport {
        scan: candy_core::playlist::FolderMediaScan {
            root_dir: std::path::PathBuf::from("C:/Media"),
            direct_files: vec![(std::path::PathBuf::from("C:/Media/a.mkv"), String::new())],
            subdir_files: vec![(
                std::path::PathBuf::from("C:/Media/Sub/b.mkv"),
                "Sub".into(),
            )],
            subdir_count: 1,
        },
        play_first: true,
        remember_choice: false,
        confirmed: false,
    });
    let job = ctrl.take_folder_import_job(true).expect("first confirm must succeed");
    assert_eq!(job.0.len(), 2);
    assert!(job.1);
    assert!(
        ctrl.pending_folder_import.as_ref().is_some_and(|p| p.confirmed),
        "pending_folder_import must stay intact during close fade to avoid empty shell"
    );
    assert!(
        ctrl.take_folder_import_job(true).is_none(),
        "duplicate confirm click during close fade must be ignored"
    );

    // 6. Multi-folder drops under Ask queue sequentially instead of overwriting, and remember_choice
    //    auto-resolves remaining queued folders without re-prompting.
    ctrl.pending_folder_import = None;
    ctrl.queued_folder_imports.clear();
    ctrl.settings.playback.folder_drop_behavior =
        candy_core::config::settings::FolderDropBehavior::Ask;
    let mk_scan = |root: &str, direct: &str, sub: &str| candy_core::playlist::FolderMediaScan {
        root_dir: std::path::PathBuf::from(root),
        direct_files: vec![(std::path::PathBuf::from(direct), String::new())],
        subdir_files: vec![(std::path::PathBuf::from(sub), "Sub".into())],
        subdir_count: 1,
    };
    ctrl.resolve_folder_scan(mk_scan("C:/F1", "C:/F1/a.mkv", "C:/F1/Sub/b.mkv"), true);
    ctrl.resolve_folder_scan(mk_scan("C:/F2", "C:/F2/c.mkv", "C:/F2/Sub/d.mkv"), false);
    ctrl.resolve_folder_scan(mk_scan("C:/F3", "C:/F3/e.mkv", "C:/F3/Sub/f.mkv"), false);
    assert_eq!(
        ctrl.pending_folder_import
            .as_ref()
            .map(|p| p.scan.root_dir.clone()),
        Some(std::path::PathBuf::from("C:/F1")),
        "first folder must remain active, never overwritten by later folders"
    );
    assert_eq!(ctrl.queued_folder_imports.len(), 2);

    // Confirm F1 without remembering -> close fade completes -> F2 opens next prompt
    assert!(ctrl.take_folder_import_job(true).is_some());
    ctrl.pending_folder_import = None;
    let (opened_f2, auto_batches) = ctrl.advance_queued_folder_import();
    assert!(opened_f2);
    assert!(auto_batches.is_empty());
    assert_eq!(
        ctrl.pending_folder_import
            .as_ref()
            .map(|p| p.scan.root_dir.clone()),
        Some(std::path::PathBuf::from("C:/F2"))
    );

    // Confirm F2 WITH remember_choice = true -> close fade completes -> F3 auto-ingests without prompt
    ctrl.pending_folder_import.as_mut().unwrap().remember_choice = true;
    assert!(ctrl.take_folder_import_job(true).is_some());
    ctrl.pending_folder_import = None;
    let (opened_f3, auto_batches) = ctrl.advance_queued_folder_import();
    assert!(!opened_f3);
    assert_eq!(auto_batches.len(), 1);
    assert_eq!(auto_batches[0].items.len(), 2);
    assert!(ctrl.queued_folder_imports.is_empty());

    // 7. Pure-Audio stage layout stays strictly inside [top_inset, win_h - bottom_inset] safe area
    //    across all window sizes from 480x270 mini corner window up to 4K, with or without lyrics.
    for (w, h) in [
        (480.0_f32, 270.0_f32),
        (520.0, 292.0),
        (600.0, 340.0),
        (640.0, 360.0),
        (730.0, 410.0),
        (960.0, 540.0),
        (1280.0, 720.0),
        (2560.0, 1440.0),
    ] {
        for has_lyrics in [false, true] {
            for audio_only in [false, true] {
                let lay = candy_ui::audio_view::album_stage::compute_audio_stage_layout(
                    w, h, has_lyrics, audio_only,
                );
                assert!(
                    lay.top_inset >= 44.0,
                    "top_inset must clear 40px titlebar at {w}x{h}"
                );
                assert!(
                    lay.bottom_inset >= 90.0,
                    "bottom_inset must clear 84px floating control capsule at {w}x{h}"
                );
                assert!(
                    lay.est_content_h <= lay.safe_h + 0.5,
                    "audio stage content ({}) must fit inside safe_h ({}) at {w}x{h} (lyrics={has_lyrics}, audio_only={audio_only})",
                    lay.est_content_h,
                    lay.safe_h
                );
            }
        }
    }
    let compact = candy_ui::audio_view::album_stage::compute_audio_stage_layout(520.0, 292.0, false, false);
    assert!(compact.compact_horizontal, "short window without lyrics should use compact horizontal Hero layout");
    let desktop = candy_ui::audio_view::album_stage::compute_audio_stage_layout(1280.0, 720.0, false, false);
    assert!(!desktop.compact_horizontal, "desktop window should preserve centered vertical Hero layout");
    assert!(desktop.cover_px >= 240.0);

    // 8. Audio backdrop caches identical palettes across same-album track switches (zero flicker)
    //    and triggers a clean crossfade (retaining prev_audio_backdrop) when palette changes.
    let a1 = tmp.join("01_track.flac");
    let a2 = tmp.join("02_track.flac");
    let a3 = tmp.join("03_track.mp3");
    let _ = std::fs::create_dir_all(&tmp);
    let _ = std::fs::write(&a1, b"");
    let _ = std::fs::write(&a2, b"");
    let _ = std::fs::write(&a3, b"");
    ctrl.open_path(a1, true);
    let seq_after_a1 = ctrl.audio_backdrop_seq;
    assert!(ctrl.current_audio_backdrop.is_some());
    assert!(ctrl.current_audio_backdrop_palette.is_some());
    // Same HiResAudio fallback palette -> zero rebuild / zero re-fade
    ctrl.open_path(a2, true);
    assert_eq!(ctrl.audio_backdrop_seq, seq_after_a1);
    // Different StandardAudio fallback palette (.mp3) -> increments seq and preserves prev backdrop for crossfade
    ctrl.open_path(a3, true);
    assert_eq!(ctrl.audio_backdrop_seq, seq_after_a1 + 1);
    assert!(ctrl.prev_audio_backdrop.is_some());
    assert!(ctrl.audio_backdrop_fade_started_at.is_some());

    // 9. Album cover pre-decoding + content-hash deduplication eliminates track-switch cover flicker:
    //    different paths with identical cover bytes reuse the exact same Arc<RenderImage>, while
    //    different albums pre-decode synchronously before first paint and queue the old GPU image for drop.
    let alb1 = tmp.join("alb1");
    let alb2 = tmp.join("alb2");
    let alb3 = tmp.join("alb3");
    let _ = std::fs::create_dir_all(&alb1);
    let _ = std::fs::create_dir_all(&alb2);
    let _ = std::fs::create_dir_all(&alb3);
    let write_solid_png = |path: &std::path::Path, rgb: [u8; 3]| {
        let img = image::RgbImage::from_pixel(32, 32, image::Rgb(rgb));
        let mut bytes = std::io::Cursor::new(Vec::new());
        img.write_to(&mut bytes, image::ImageFormat::Png).unwrap();
        std::fs::write(path, bytes.into_inner()).unwrap();
    };
    write_solid_png(&alb1.join("cover.png"), [210, 48, 64]);
    write_solid_png(&alb2.join("cover.png"), [210, 48, 64]); // identical bytes, different path
    write_solid_png(&alb3.join("cover.png"), [40, 110, 220]); // different album art
    let t1 = alb1.join("01.flac");
    let t2 = alb2.join("02.flac");
    let t3 = alb3.join("03.flac");
    let _ = std::fs::write(&t1, b"");
    let _ = std::fs::write(&t2, b"");
    let _ = std::fs::write(&t3, b"");

    ctrl.open_path(t1, true);
    let img_t1 = ctrl
        .current_cover_image
        .as_ref()
        .expect("cover must be pre-decoded on Frame 0")
        .clone();
    let seq_t1 = ctrl.audio_backdrop_seq;

    ctrl.open_path(t2, true);
    let img_t2 = ctrl.current_cover_image.as_ref().expect("cover stays decoded");
    assert!(
        Arc::ptr_eq(&img_t1, img_t2),
        "identical cover bytes across different paths must reuse the exact same GPU RenderImage"
    );
    assert_eq!(ctrl.audio_backdrop_seq, seq_t1);

    let drops_before = ctrl.pending_drop_images.len();
    ctrl.open_path(t3, true);
    let img_t3 = ctrl
        .current_cover_image
        .as_ref()
        .expect("different album cover must be pre-decoded on Frame 0");
    assert!(!Arc::ptr_eq(&img_t1, img_t3));
    assert!(ctrl.pending_drop_images.len() > drops_before);
    assert_eq!(ctrl.audio_backdrop_seq, seq_t1 + 1);

    // 10. Mini audio & main-window tooltips pin flush to the right edge (`Right(margin)`)
    //     when hovering right-edge controls like "返回主窗口" on the 364px mini capsule.
    let tip_w = candy_ui::components::tooltip::estimate_tooltip_width("返回主窗口", None, 260.0);
    assert!(tip_w >= 80.0);
    assert_eq!(
        candy_ui::components::tooltip::resolve_tooltip_horizontal_anchor(340.0, tip_w, 364.0, 6.0),
        candy_ui::components::tooltip::TooltipHorizontalAnchor::Right(6.0),
        "rightmost mini-bar button tooltip must pin to right edge instead of clipping past 364px"
    );
    assert_eq!(
        candy_ui::components::tooltip::resolve_tooltip_horizontal_anchor(16.0, tip_w, 364.0, 6.0),
        candy_ui::components::tooltip::TooltipHorizontalAnchor::Left(6.0)
    );
    assert_eq!(
        candy_ui::components::tooltip::resolve_tooltip_horizontal_anchor(180.0, tip_w, 364.0, 6.0),
        candy_ui::components::tooltip::TooltipHorizontalAnchor::Left(180.0 - tip_w * 0.5)
    );

    // 11. Mini Mode virtualized playlist renders O(1) rows even on 5,000-track libraries
    //     with exact pixel-preserving top/bottom spacers.
    use candy_ui::audio_view::mini_bar::{
        MINI_ROW_STRIDE_PX, MINI_WINDOW_W, compute_mini_virtual_window,
        desired_mini_window_logical_size,
    };
    assert_eq!(desired_mini_window_logical_size(false, false), (MINI_WINDOW_W, 58.0));
    assert_eq!(desired_mini_window_logical_size(true, true), (MINI_WINDOW_W, 286.0));
    assert_eq!(compute_mini_virtual_window(0, 0.0, 126.0), (0, 0, 0.0, 0.0));
    let (s, e, top, bot) = compute_mini_virtual_window(5000, 2800.0, 126.0);
    assert!(e - s <= 14, "virtualized mini playlist must render O(1) rows, got {}", e - s);
    let total_h = top + ((e - s) as f32) * MINI_ROW_STRIDE_PX + bot;
    assert!(
        (total_h - 5000.0 * MINI_ROW_STRIDE_PX).abs() < 0.1,
        "virtualized spacers must preserve exact scroll height"
    );

    let _ = std::fs::remove_dir_all(&tmp);
}

