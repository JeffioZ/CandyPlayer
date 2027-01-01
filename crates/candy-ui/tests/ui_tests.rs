//! Integration tests for `candy-ui` covering URL decoding, multi-monitor HDR resolution,
//! 120-nit HDR UI dimming tokens, keymap/FTS5/subtitle/smart-policy contracts, widget clamping,
//! and renderer backend selection.

use candy_core::config::keymaps::{KeymapPreset, KeymapTable, normalize_chord};
use candy_core::config::settings::{Settings, UiLanguage};
use candy_core::state::{AudioScene, ChannelMode, MediaKind, MediaOrigin, VideoMode};
use candy_core::storage::db::LibraryDb;
use candy_core::storage::history_repo::{HistoryEntry, HistoryRepo};
use candy_core::storage::search_fts::QuickSearchIndex;
use candy_core::subtitle::matcher::score_subtitle_priority;
use candy_engine::smart_policy::{DisplayCapabilities, build_smart_policy};
use candy_platform::{MonitorDescriptor, RectPx};
use candy_ui::components::motion::{ease_out_cubic, ease_out_quint};
use candy_ui::components::widgets::compute_control_popover_left;
use candy_ui::renderer::RendererPreference;
use candy_ui::state::{decode_file_url_to_path, parse_time_input, resolve_active_monitor};
use candy_ui::theme::tokens::{ThemeTokens, format_timecode, platform_chord};
use std::path::PathBuf;

#[test]
fn decode_file_url_to_path_handles_utf8_percent_encoding_and_rejects_network_urls() {
    let plain = decode_file_url_to_path("/tmp/movie.mkv").expect("plain path");
    assert_eq!(plain, PathBuf::from("/tmp/movie.mkv"));

    let decoded =
        decode_file_url_to_path("file:///Users/demo/My%20Videos/%E7%94%B5%E5%BD%B1.mkv")
            .expect("decoded file URL");
    assert!(decoded.to_string_lossy().contains("My Videos/电影.mkv"));

    let localhost = decode_file_url_to_path("file://localhost/tmp/test%20clip.mp4")
        .expect("localhost file URL");
    assert!(localhost.to_string_lossy().ends_with("test clip.mp4"));

    // Network protocols must return None so they route to open_remote_uri.
    assert!(decode_file_url_to_path("https://example.com/video.mp4").is_none());
    assert!(decode_file_url_to_path("smb://nas.local/media/movie.mkv").is_none());
    assert!(decode_file_url_to_path("davs://cloud.example/film.mkv").is_none());
}

#[test]
fn multi_monitor_hdr_resolution_hits_secondary_hdr_and_falls_back_cleanly() {
    let monitors = vec![
        MonitorDescriptor {
            id: "mon-sdr".into(),
            name: "Primary SDR".into(),
            is_primary: true,
            scale_factor: 1.0,
            hdr_active: false,
            max_luminance_nits: Some(250),
            sdr_white_level_nits: Some(203),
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
        },
        MonitorDescriptor {
            id: "mon-hdr".into(),
            name: "Secondary OLED HDR".into(),
            is_primary: false,
            scale_factor: 1.5,
            hdr_active: true,
            max_luminance_nits: Some(1000),
            sdr_white_level_nits: Some(203),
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
        },
    ];

    let hit_primary = resolve_active_monitor(&monitors, Some((960, 540))).expect("primary");
    assert_eq!(hit_primary.id, "mon-sdr");
    assert!(!hit_primary.hdr_active);

    let hit_hdr = resolve_active_monitor(&monitors, Some((2800, 900))).expect("secondary hdr");
    assert_eq!(hit_hdr.id, "mon-hdr");
    assert!(hit_hdr.hdr_active);
    assert_eq!(hit_hdr.max_luminance_nits, Some(1000));

    // Out-of-bounds coordinates (e.g. unplugged external monitor) safely fall back to primary.
    let fallback = resolve_active_monitor(&monitors, Some((-4000, -2000))).expect("fallback");
    assert_eq!(fallback.id, "mon-sdr");
    assert!(resolve_active_monitor(&[], Some((100, 100))).is_none());
}

#[test]
fn hdr_120nit_token_dimming_reduces_foreground_luminance_relative_to_sdr() {
    let sdr = ThemeTokens::sdr_mineral_cobalt();
    let hdr = ThemeTokens::hdr_dimmed_120nit();

    assert!(!sdr.is_hdr_dimmed);
    assert!(hdr.is_hdr_dimmed);

    let luma = |c: egui::Color32| {
        0.2126 * f32::from(c.r()) + 0.7152 * f32::from(c.g()) + 0.0722 * f32::from(c.b())
    };
    assert!(
        luma(hdr.fg_primary) < luma(sdr.fg_primary),
        "HDR dimmed fg_primary must have lower luminance than SDR"
    );
    assert!(
        luma(hdr.playhead_thumb) < luma(sdr.playhead_thumb),
        "HDR dimmed playhead thumb must not clip at pure white"
    );
    assert!(
        luma(hdr.accent_hdr) < luma(sdr.accent_hdr),
        "HDR dimmed amber badge accent must be softened in HDR mode"
    );

    assert!(ease_out_quint(0.5) > 0.9);
    assert!(ease_out_cubic(0.5) > 0.8);
    assert_eq!(ease_out_quint(0.0), 0.0);
    assert_eq!(ease_out_quint(1.0), 1.0);
}

#[test]
fn keymap_lookup_fts_privacy_subtitle_boundaries_and_smart_policy() {
    // 1. Keymap preset normalization & lookup.
    let km = KeymapTable::default();
    let bindings = km.resolve_all(KeymapPreset::PotPlayer);
    assert!(
        bindings
            .iter()
            .any(|(spec, chord)| spec.id == "play" && normalize_chord(chord) == "space"),
        "PotPlayer preset must map Space to play"
    );

    // 2. HistoryRepo::clear_all() must wipe FTS5 index too (zero privacy leak).
    let db = LibraryDb::open_in_memory().expect("in-memory sqlite");
    let repo = HistoryRepo::new(db.clone());
    let fts = QuickSearchIndex::new(db);
    repo.upsert_history(&HistoryEntry {
        path: "/movies/Secret_Film_4K.mkv".into(),
        title: "Secret Film 4K".into(),
        media_kind: MediaKind::Video,
        origin: MediaOrigin::Local,
        duration_sec: 7200.0,
        progress_ratio: 0.25,
        format_tags: "4K HDR10".into(),
        artist: String::new(),
        album: String::new(),
        last_played_at: 1_700_000_000,
    })
    .expect("upsert");
    assert_eq!(fts.search("Secret", 10).expect("fts before").len(), 1);
    repo.clear_all().expect("clear_all");
    assert!(fts.search("Secret", 10).expect("fts after").is_empty());

    // 3. Subtitle matcher token boundaries: "Deutsch" / "Disc" must not false-match "sc" (Simplified Chinese),
    //    and "French" must not false-match "en".
    assert_eq!(score_subtitle_priority("Movie.Deutsch", Some("deu"), false), 10);
    assert_eq!(score_subtitle_priority("Movie.Disc1", None, false), 10);
    assert_eq!(score_subtitle_priority("Movie.French", Some("fre"), false), 10);
    assert!(
        score_subtitle_priority("Movie.zh-Hans", Some("chi"), false)
            > score_subtitle_priority("Movie.French", Some("fre"), false)
    );

    // 4. Locale resolution + smart policy HDR peak, subtitle dimming & high-quality scaling.
    assert_eq!(UiLanguage::System.resolve_with_locale("zh-TW"), UiLanguage::ZhTw);
    assert_eq!(UiLanguage::System.resolve_with_locale("zh-CN"), UiLanguage::ZhCn);
    assert_eq!(UiLanguage::System.resolve_with_locale("ja-JP"), UiLanguage::Ja);
    assert_eq!(UiLanguage::System.resolve_with_locale("en-US"), UiLanguage::En);

    let settings = Settings::default();
    let caps = DisplayCapabilities {
        display_hdr_enabled: false,
        max_luminance_nits: Some(203),
        sdr_white_level_nits: Some(203),
        has_avr_passthrough_sink: false,
        is_on_battery: false,
        has_multiple_gpus: false,
    };
    let policy = build_smart_policy(
        &settings,
        caps,
        true,
        6,
        false,
        false,
        false,
        VideoMode::default(),
        AudioScene::default(),
        ChannelMode::Auto,
    );
    assert!(
        policy
            .mpv_properties
            .iter()
            .any(|(k, v)| k == "target-peak" && v == "203"),
        "SDR display playing HDR must clamp target-peak=203"
    );
    assert!(
        policy
            .mpv_properties
            .iter()
            .any(|(k, v)| k == "tone-mapping" && v == "bt.2446a"),
        "SDR display playing HDR must engage bt.2446a tone mapping"
    );
}

#[test]
fn parse_timecode_and_widget_clamping_and_renderer_preferences() {
    assert!(parse_time_input("").is_none());
    assert!(parse_time_input("NaN").is_none());
    assert!(parse_time_input("inf").is_none());
    assert!(parse_time_input("-10").is_none());
    assert_eq!(parse_time_input("90"), Some(90.0));
    assert_eq!(parse_time_input("01:30"), Some(90.0));
    assert_eq!(parse_time_input("1:02:03"), Some(3723.0));

    let narrow_stage = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(300.0, 200.0));
    let left_narrow = compute_control_popover_left(narrow_stage, 260.0, 20.0);
    assert!(left_narrow >= 12.0 && left_narrow + 260.0 <= 288.0);

    let wide_stage = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1280.0, 720.0));
    let left_wide = compute_control_popover_left(wide_stage, 320.0, 120.0);
    assert!(left_wide >= 12.0 && left_wide + 320.0 <= 1268.0);

    assert_eq!(format_timecode(f64::INFINITY, false), "00:00");
    assert_eq!(format_timecode(3665.0, false), "1:01:05");
    assert_eq!(format_timecode(65.0, true), "-01:05");

    let chord = platform_chord("Ctrl+O", "⌘O");
    #[cfg(target_os = "macos")]
    assert_eq!(chord, "⌘O");
    #[cfg(not(target_os = "macos"))]
    assert_eq!(chord, "Ctrl+O");

    assert_eq!(
        RendererPreference::from_env_or_str(Some("auto")),
        RendererPreference::Auto
    );
    assert_eq!(
        RendererPreference::from_env_or_str(Some("d3d11")),
        RendererPreference::D3d11
    );
    assert_eq!(
        RendererPreference::from_env_or_str(Some("metal")),
        RendererPreference::Metal
    );
    assert_eq!(
        RendererPreference::from_env_or_str(Some("opengl")),
        RendererPreference::OpenGl
    );
}
