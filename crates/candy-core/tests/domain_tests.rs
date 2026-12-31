use candy_core::associations::{ExtensionMediaRole, FORMAT_CATALOG, classify_path};
use candy_core::config::keymaps::{KeymapPreset, KeymapTable, SHORTCUT_ACTIONS, ShortcutAction};
use candy_core::config::settings::Settings;
use candy_core::logging::redact_credentials;
use candy_core::playlist::sibling_matcher::find_sibling_episodes;
use candy_core::playlist::sort::natural_cmp;
use candy_core::state::media_state::MediaState;
use candy_core::state::persistence::{apply_media_switch_reset, clamp_persistent_volume};
use candy_core::state::{MediaKind, MediaOrigin, PlaybackSnapshot};
use candy_core::storage::db::LibraryDb;
use candy_core::storage::history_repo::{HistoryDateGroup, HistoryEntry, HistoryRepo};
use candy_core::storage::playlist_repo::{PlaylistItem, PlaylistRepo};
use candy_core::storage::search_fts::QuickSearchIndex;
use candy_core::subtitle::encoding::{decode_text_smart, repair_pseudo_latin1};
use candy_core::subtitle::lyrics::parse_lyrics_str;
use candy_core::subtitle::matcher::score_subtitle_priority;
use std::cmp::Ordering;
use std::fs;

#[test]
fn format_catalog_has_exact_94_formats_and_68_recommended_defaults() {
    assert_eq!(FORMAT_CATALOG.len(), 94);
    let defaults = Settings::default();
    assert_eq!(defaults.associations.selected_extensions.len(), 68);
    assert!(!defaults.associations.keep_on_startup);
    assert!(!defaults.advanced.debug_logging);
    assert!(!defaults.av.exclusive_bit_perfect);
    assert!(defaults.av.hdmi_passthrough);
    assert!(defaults.av.replay_gain);

    assert_eq!(classify_path(std::path::Path::new("BDMV")), Some(ExtensionMediaRole::Video));
    assert_eq!(classify_path(std::path::Path::new("VIDEO_TS")), Some(ExtensionMediaRole::Video));
    assert_eq!(classify_path(std::path::Path::new("index.bdmv")), Some(ExtensionMediaRole::Video));
    assert_eq!(classify_path(std::path::Path::new("00001.mpls")), Some(ExtensionMediaRole::Video));
    assert_eq!(classify_path(std::path::Path::new("filter.vpy")), Some(ExtensionMediaRole::Video));
    assert_eq!(classify_path(std::path::Path::new("atmos.thd")), Some(ExtensionMediaRole::Audio));
    assert_eq!(classify_path(std::path::Path::new("master.dtshd")), Some(ExtensionMediaRole::Audio));
    assert_eq!(classify_path(std::path::Path::new("movie.smi")), Some(ExtensionMediaRole::Subtitle));
}

#[test]
fn resume_resets_at_or_above_96_percent() {
    let (pos_mid, done_mid) = MediaState::normalize_resume(950.0, 1000.0);
    assert_eq!(pos_mid, 950.0);
    assert!(!done_mid);

    let (pos_end, done_end) = MediaState::normalize_resume(960.0, 1000.0);
    assert_eq!(pos_end, 0.0);
    assert!(done_end);
}

#[test]
fn ephemeral_volume_boost_above_100_resets_on_media_switch_and_exit() {
    assert_eq!(clamp_persistent_volume(320), 100);
    assert_eq!(clamp_persistent_volume(80), 80);

    let mut snap = PlaybackSnapshot {
        volume_percent: 260,
        speed: 1.75,
        audio_delay_ms: 200,
        ..Default::default()
    };
    let mut settings = Settings::default();
    settings.playback.keep_speed_across_episodes = true;

    // Audio tracks must always force 1.0x even when keep_speed_across_episodes is true
    apply_media_switch_reset(&mut snap, MediaKind::Audio, &settings);
    assert_eq!(snap.volume_percent, 100);
    assert_eq!(snap.speed, 1.0);
    assert_eq!(snap.audio_delay_ms, 0);
}

#[test]
fn keymap_presets_are_isomorphic_and_detect_conflicts() {
    let mut table = KeymapTable::default();
    let pot = table.resolve_all(KeymapPreset::PotPlayer);
    let iina = table.resolve_all(KeymapPreset::Iina);
    let vlc = table.resolve_all(KeymapPreset::Vlc);

    assert_eq!(pot.len(), SHORTCUT_ACTIONS.len());
    assert_eq!(iina.len(), SHORTCUT_ACTIONS.len());
    assert_eq!(vlc.len(), SHORTCUT_ACTIONS.len());

    // VLC inherits Ctrl+K for QuickSearch without conflict
    let vlc_search = vlc
        .iter()
        .find(|(s, _)| s.action == ShortcutAction::QuickSearch)
        .unwrap();
    assert!(!vlc_search.1.is_empty());

    assert_eq!(
        table.find_conflict(KeymapPreset::PotPlayer, ShortcutAction::BossKey, "Space"),
        Some("播放 / 暂停")
    );
    table.bind_custom("boss", "Ctrl+Shift+B");
    assert_eq!(
        table.find_conflict(KeymapPreset::PotPlayer, ShortcutAction::BossKey, "Ctrl+Shift+B"),
        None
    );
}

#[test]
fn natural_sort_and_smart_sibling_episode_matcher() {
    assert_eq!(natural_cmp("Show.EP2.mkv", "Show.EP10.mkv"), Ordering::Less);

    let dir = std::env::temp_dir().join("candyplayer_test_siblings");
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();

    let ep1 = dir.join("Seaside.S01E01.mkv");
    let ep2 = dir.join("Seaside.S01E02.mkv");
    let ep10 = dir.join("Seaside.S01E10.mkv");
    let random_clip = dir.join("Random_Download_Clip_2026.mp4");
    let other_show = dir.join("OtherShow.S01E03.mkv");
    for p in [&ep1, &ep2, &ep10, &random_clip, &other_show] {
        fs::write(p, b"test").unwrap();
    }

    let matched = find_sibling_episodes(&ep2);
    assert_eq!(matched, vec![ep1, ep2, ep10]);
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn sqlite_fts5_lru_history_corrupt_self_heal_and_undo() {
    let db_path = std::env::temp_dir().join("candyplayer_corrupt_test.db");
    fs::write(&db_path, b"NOT_A_VALID_SQLITE_HEADER_GARBAGE_BYTES").unwrap();

    // Corrupt DB must self-heal transparently without error
    let healed = LibraryDb::open(&db_path).unwrap();
    assert!(healed.recovered_from_corruption());

    let db = LibraryDb::open_in_memory().unwrap();
    let hist = HistoryRepo::new(db.clone());
    for idx in 0..205 {
        hist.upsert_history(&HistoryEntry {
            path: format!("E:/Media/Ep{idx}.mkv"),
            title: format!("Solaris Episode {idx}"),
            media_kind: MediaKind::Video,
            origin: MediaOrigin::Local,
            duration_sec: 1400.0,
            progress_ratio: 0.5,
            format_tags: "DV Atmos".to_string(),
            artist: String::new(),
            album: String::new(),
            last_played_at: 1_700_000_000 + idx,
        })
        .unwrap();
    }
    // Enforces 200-item LRU cap
    assert_eq!(hist.list_all().unwrap().len(), 200);
    assert_eq!(
        HistoryDateGroup::classify(1_700_086_400, 1_700_086_400),
        HistoryDateGroup::Today
    );

    let pl = PlaylistRepo::new(db.clone());
    pl.replace_all(&[PlaylistItem {
        path: "E:/Music/Night.flac".to_string(),
        title: "Night Observatory".to_string(),
        folder_group: "Album".to_string(),
        media_kind: MediaKind::Audio,
        origin: MediaOrigin::Local,
        duration_sec: 268.0,
        format_tags: "FLAC Hi-Res".to_string(),
        artist: "Acoustic Ensemble".to_string(),
        album: "Fjord Dome".to_string(),
        added_unix: 100,
    }])
    .unwrap();

    let fts = QuickSearchIndex::new(db);
    let hits = fts.search("Acoustic", 10).unwrap();
    assert_eq!(hits.len(), 1);
    assert_eq!(hits[0].title, "Night Observatory");

    assert!(pl.remove_with_undo("E:/Music/Night.flac").unwrap());
    assert!(pl.list_all().unwrap().is_empty());
    assert!(pl.undo_last_removal().unwrap());
    assert_eq!(pl.list_all().unwrap().len(), 1);

    let _ = fs::remove_file(db_path);
}

#[test]
fn encoding_repair_subtitle_priority_and_universal_lyrics() {
    // GBK bytes for "观测站极光"
    let (gbk_bytes, _, _) = encoding_rs::GB18030.encode("观测站极光");
    assert_eq!(decode_text_smart(&gbk_bytes), "观测站极光");
    let pseudo: String = gbk_bytes.iter().map(|&b| b as char).collect();
    assert_eq!(repair_pseudo_latin1(&pseudo), "观测站极光");

    let s_bi = score_subtitle_priority("简英双语特效", Some("zh"), true);
    let s_chs = score_subtitle_priority("简体中文", Some("chs"), true);
    let s_cht = score_subtitle_priority("繁體中文", Some("cht"), true);
    let s_en = score_subtitle_priority("English", Some("eng"), true);
    assert!(s_bi > s_chs && s_chs > s_cht && s_cht > s_en);

    // Bilingual merged LRC + ELRC word sync
    let lrc = "[00:18.00]<00:18.00>Night <00:18.60>falls\n[00:18.00]夜色落下\n[00:38.00]Warm light";
    let doc = parse_lyrics_str(lrc, "elrc");
    assert!(doc.is_timed && doc.has_word_sync && doc.has_bilingual);
    assert_eq!(doc.lines[0].text, "Night falls");
    assert_eq!(doc.lines[0].translation.as_deref(), Some("夜色落下"));
    assert_eq!(doc.active_line_index(25_000), Some(0));

    // TTML word sync + bilingual translation
    let ttml = r#"<tt><body><div><p begin="00:01:00.000" end="00:01:05.000"><span begin="00:01:00.000" end="00:01:02.000">Star </span><span begin="00:01:02.000" end="00:01:05.000">trails</span><span ttm:role="x-translation">星轨</span></p></div></body></tt>"#;
    let tdoc = parse_lyrics_str(ttml, "ttml");
    assert!(tdoc.is_timed && tdoc.has_word_sync && tdoc.has_bilingual);
    assert_eq!(tdoc.lines[0].start_ms, 60_000);

    // Untimed plain text degrades safely to is_timed = false
    let plain = parse_lyrics_str("第一行纯文本歌词\n第二行无时间戳", "txt");
    assert!(!plain.is_timed);
    assert_eq!(plain.active_line_index(5_000), None);

    // Credential redaction
    let dirty = "Opening smb://nasuser:MySecret123@192.168.1.10/Movies/a.mkv?token=abc999";
    let clean = redact_credentials(dirty);
    assert!(!clean.contains("MySecret123"));
    assert!(!clean.contains("abc999"));
}

#[test]
fn window_sizing_three_modes_preserve_zero_black_bars_and_clamp_oversized_4k_8k() {
    use candy_core::config::settings::{
        OpenWindowBehavior, Settings, compute_auto_video_client_px, compute_manual_scaled_client_px,
    };

    // 1. Legacy `RestoreLast` in existing config.toml deserializes cleanly into `KeepWindow`
    let parsed: Settings = toml::from_str("[general]\nopen_window_behavior = \"RestoreLast\"\n").unwrap();
    assert_eq!(parsed.general.open_window_behavior, OpenWindowBehavior::KeepWindow);

    // 2. `KeepWindow` never jumps window size on media open/switch
    assert_eq!(
        compute_auto_video_client_px(OpenWindowBehavior::KeepWindow, 3840, 2160, 1680, 3836, 2076, 1.5),
        None
    );

    // 3. `FitVideo` on 8K (7680x4320) & 4K (3840x2160) caps to <= 85% work area while keeping exact 16:9 (0px black bars)
    let (w8k, h8k) =
        compute_auto_video_client_px(OpenWindowBehavior::FitVideo, 7680, 4320, 1680, 3836, 2076, 1.5).unwrap();
    assert!(w8k <= (3836.0 * 0.855) as i32 && h8k <= (2076.0 * 0.855) as i32);
    assert!(((w8k as f64 / h8k as f64) - (16.0 / 9.0)).abs() < 0.01);

    // 4. `FitVideo` on narrow vertical short (360x640) proportionally upscales above 480dp*1.5=720px without side black bars
    let (wv, hv) =
        compute_auto_video_client_px(OpenWindowBehavior::FitVideo, 360, 640, 1680, 3836, 2076, 1.5).unwrap();
    assert_eq!(wv, 720);
    assert_eq!(hv, 1280);

    // 5. `FitAspect` keeps current window width (1680) and adjusts only height for 2.40:1 scope movie (700px)
    let (wa, ha) =
        compute_auto_video_client_px(OpenWindowBehavior::FitAspect, 3840, 1600, 1680, 3836, 2076, 1.5).unwrap();
    assert_eq!(wa, 1680);
    assert_eq!(ha, 700);

    // 6. Explicit manual `0.5x` vs `2.0x` on 4K video
    let (s05_w, s05_h, c05) = compute_manual_scaled_client_px(0.5, 3840, 2160, 3836, 2076, 1.5);
    assert_eq!((s05_w, s05_h, c05), (1920, 1080, false));
    let (s20_w, s20_h, c20) = compute_manual_scaled_client_px(2.0, 3840, 2160, 3836, 2076, 1.5);
    assert!(c20 && ((s20_w as f64 / s20_h as f64) - (16.0 / 9.0)).abs() < 0.01);
}

#[test]
fn adaptive_default_window_size_scales_cleanly_across_resolutions_and_dpi() {
    use candy_core::config::settings::compute_default_window_logical_size;

    let cases = [
        // (name, work_w, work_h, expected_w, expected_h)
        ("1366x768@100%", 1366.0, 728.0, 896.0, 504.0),
        ("1080p@150%", 1280.0, 680.0, 896.0, 504.0),
        ("1080p@125%", 1536.0, 824.0, 928.0, 522.0),
        ("1080p@100%", 1920.0, 1032.0, 1184.0, 666.0),
        ("2K/4K@150%", 2560.0, 1392.0, 1440.0, 810.0),
        ("4K@100%", 3840.0, 2112.0, 1440.0, 810.0),
        ("Portrait 1080x1920", 1080.0, 1872.0, 864.0, 486.0),
    ];
    for (name, ww, wh, ew, eh) in cases {
        let (w, h) = compute_default_window_logical_size(ww, wh);
        assert_eq!((w, h), (ew, eh), "mismatch for {name}");
        assert!(((w / h) - (16.0 / 9.0)).abs() < 0.001, "16:9 violated for {name}");
        assert!(w <= ww * 0.81 && h <= wh * 0.83, "overflowed work area for {name}");
    }
}

#[test]
fn regression_cue_cjk_nan_guards_lru_traversal_and_lyric_sorting() {
    use candy_core::cache::lru_cache::DiskLruCache;
    use candy_core::config::settings::{
        OpenWindowBehavior, compute_auto_video_client_px, compute_manual_scaled_client_px,
    };
    use candy_core::playlist::io::import_playlist_file;
    use candy_core::state::media_state::MediaState;
    use candy_core::subtitle::lyrics::parse_lyrics_str;

    // 1. `.cue` file with CJK lines (byte index 4 inside multi-byte UTF-8) must never panic
    let tmp = std::env::temp_dir().join(format!("candy_core_reg_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&tmp);
    std::fs::create_dir_all(&tmp).unwrap();
    let cue_path = tmp.join("album.cue");
    std::fs::write(
        &cue_path,
        "中文标题行\nREM GENRE 流行\nFILE \"disc1.flac\" WAVE\n  TRACK 01 AUDIO\n",
    )
    .unwrap();
    let entries = import_playlist_file(&cue_path).unwrap();
    assert_eq!(entries.len(), 1);
    assert!(entries[0].path_or_url.ends_with("disc1.flac"));

    // 2. DiskLruCache rejects path traversal keys & never evicts the just-written entry
    let cache = DiskLruCache::new(tmp.join("cache"), 8);
    assert!(cache.put("../escape.bin", b"bad").is_err());
    assert!(cache.put("sub/escape.bin", b"bad").is_err());
    assert!(cache.get("../escape.bin").is_none());
    let big_path = cache.put("large_item.bin", &[42u8; 32]).unwrap();
    assert!(big_path.is_file(), "just-written item must not be self-evicted");

    // 3. NaN/Inf safety in MediaState and settings sizing
    assert_eq!(MediaState::normalize_resume(f64::NAN, 100.0), (0.0, false));
    assert_eq!(MediaState::normalize_resume(10.0, f64::INFINITY), (0.0, false));
    let _ = compute_auto_video_client_px(
        OpenWindowBehavior::FitVideo,
        1920,
        1080,
        1280,
        1920,
        1080,
        f32::NAN,
    );
    let _ = compute_manual_scaled_client_px(f32::NAN, 1920, 1080, 1920, 1080, f32::NAN);
    let _ = compute_manual_scaled_client_px(0.0, 1920, 1080, 1920, 1080, 1.0);

    // 4. Out-of-order SRT/TTML lyrics sort cleanly for binary search & handle XML entities
    let ttml = r#"<?xml version="1.0"?><tt><body><div><p begin="00:00:05.000">Second &amp; Two</p><p begin="00:00:01.000">First &lt;One&gt;</p></div></body></tt>"#;
    let doc = parse_lyrics_str(ttml, "ttml");
    assert_eq!(doc.lines.len(), 2);
    assert_eq!(doc.lines[0].text, "First <One>");
    assert_eq!(doc.lines[1].text, "Second & Two");
    assert_eq!(doc.active_line_index(2_000), Some(0));
    assert_eq!(doc.active_line_index(6_000), Some(1));

    // Overflowing LRC timestamp must not panic
    let bad_lrc = "[9999999999999999999:00.00]overflow\n[00:02.00]valid";
    let lrc_doc = parse_lyrics_str(bad_lrc, "lrc");
    assert_eq!(lrc_doc.lines.len(), 1);
    assert_eq!(lrc_doc.lines[0].text, "valid");

    let _ = std::fs::remove_dir_all(&tmp);
}

#[test]
fn media_switch_reset_clears_stale_duration_tracks_and_certification() {
    use candy_core::config::settings::Settings;
    use candy_core::state::persistence::apply_media_switch_reset;
    use candy_core::state::{
        ChapterInfo, FormatCertification, MediaKind, PlaybackSnapshot, TrackInfo,
    };

    let mut snap = PlaybackSnapshot {
        position_sec: 42.5,
        duration_sec: 239.0,
        buffered_ratio: 0.75,
        fps: 23.976,
        video_bitrate_kbps: 12_000,
        dropped_frames: 5,
        av_sync_ms: 1.5,
        specs_anchor_label: "HDR10 · Atmos".into(),
        certification: FormatCertification {
            video_badge: Some("HDR10".into()),
            is_hdr_active: true,
            ..Default::default()
        },
        audio_tracks: vec![TrackInfo {
            id: 1,
            title: "Main".into(),
            lang: Some("eng".into()),
            codec: "aac".into(),
            meta_summary: "AAC".into(),
            short_tag: "EN".into(),
            is_external: false,
            sub_kind: None,
        }],
        active_audio_id: Some(1),
        chapters: vec![ChapterInfo {
            index: 0,
            title: "Intro".into(),
            start_sec: 0.0,
        }],
        ..Default::default()
    };

    apply_media_switch_reset(&mut snap, MediaKind::Video, &Settings::default());

    assert_eq!(snap.position_sec, 0.0);
    assert_eq!(snap.duration_sec, 0.0);
    assert_eq!(snap.buffered_ratio, 0.0);
    assert_eq!(snap.fps, 0.0);
    assert_eq!(snap.video_bitrate_kbps, 0);
    assert_eq!(snap.dropped_frames, 0);
    assert_eq!(snap.av_sync_ms, 0.0);
    assert!(snap.audio_tracks.is_empty());
    assert!(snap.sub_tracks.is_empty());
    assert_eq!(snap.active_audio_id, None);
    assert_eq!(snap.active_sub_id, None);
    assert_eq!(snap.secondary_sub_id, None);
    assert!(snap.chapters.is_empty());
    assert_eq!(snap.certification, FormatCertification::default());
    assert!(snap.specs_anchor_label.is_empty());
}

#[test]
fn history_repo_remove_entry_deletes_only_target_entry_and_media_state() {
    use candy_core::state::media_state::MediaState;
    use candy_core::state::{MediaKind, MediaOrigin};
    use candy_core::storage::db::LibraryDb;
    use candy_core::storage::history_repo::{HistoryEntry, HistoryRepo};

    let tmp = std::env::temp_dir().join(format!("candy_hist_rm_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&tmp);
    std::fs::create_dir_all(&tmp).unwrap();
    let db = LibraryDb::open(&tmp.join("library.db")).unwrap();
    let repo = HistoryRepo::new(db);

    for (path, title) in [("D:/missing.mp4", "missing.mp4"), ("D:/keep.mp4", "keep.mp4")] {
        repo.upsert_history(&HistoryEntry {
            path: path.into(),
            title: title.into(),
            media_kind: MediaKind::Video,
            origin: MediaOrigin::Local,
            duration_sec: 239.0,
            progress_ratio: 0.2,
            format_tags: "MP4".into(),
            artist: String::new(),
            album: String::new(),
            last_played_at: 1_700_000_000,
        })
        .unwrap();
        repo.save_media_state(MediaState {
            path: path.into(),
            file_size: 0,
            head_hash: 0,
            resume_position_sec: 50.0,
            duration_sec: 239.0,
            completed: false,
            audio_track_id: None,
            primary_sub_id: None,
            secondary_sub_id: None,
            intro_skip_sec: None,
            outro_skip_sec: None,
            play_count: 1,
            last_played_unix: 1_700_000_000,
        })
        .unwrap();
    }

    assert!(repo.remove_entry("D:/missing.mp4").unwrap());
    assert!(!repo.remove_entry("D:/missing.mp4").unwrap());
    assert!(repo.load_media_state("D:/missing.mp4").unwrap().is_none());
    assert!(repo.load_media_state("D:/keep.mp4").unwrap().is_some());
    let remaining = repo.list_all().unwrap();
    assert_eq!(remaining.len(), 1);
    assert_eq!(remaining[0].path, "D:/keep.mp4");

    let _ = std::fs::remove_dir_all(&tmp);
}

#[test]
fn regression_overhaul_core_edge_cases() {
    use candy_core::config::keymaps::normalize_chord;
    use candy_core::playlist::io::import_playlist_file;
    use candy_core::playlist::sort::{PlaylistSortMode, sort_playlist_items};

    let tmp = std::env::temp_dir().join(format!("candy_overhaul_core_{}", std::process::id()));
    let _ = fs::remove_dir_all(&tmp);
    fs::create_dir_all(&tmp).unwrap();

    // 1. XSPF &amp; GeneralRef + CData accumulation
    let xspf = tmp.join("list.xspf");
    fs::write(
        &xspf,
        r#"<?xml version="1.0" encoding="UTF-8"?>
<playlist version="1"><trackList>
  <track><location>file:///media/Tom%20&amp;%20Jerry.mkv</location><title><![CDATA[Tom & Jerry]]></title></track>
</trackList></playlist>"#,
    )
    .unwrap();
    let entries = import_playlist_file(&xspf).unwrap();
    assert_eq!(entries.len(), 1);
    #[cfg(windows)]
    assert!(
        entries[0].path_or_url.ends_with(":/media/Tom & Jerry.mkv")
            || entries[0].path_or_url == "/media/Tom & Jerry.mkv",
        "unexpected decoded XSPF path on Windows: {}",
        entries[0].path_or_url
    );
    #[cfg(not(windows))]
    assert_eq!(entries[0].path_or_url, "/media/Tom & Jerry.mkv");
    assert_eq!(entries[0].title.as_deref(), Some("Tom & Jerry"));

    // 2. NaN-safe DurationDesc sorting
    let mut items = vec![
        PlaylistItem {
            path: "a.mkv".into(),
            title: "a".into(),
            folder_group: String::new(),
            media_kind: MediaKind::Video,
            origin: MediaOrigin::Local,
            duration_sec: f64::NAN,
            format_tags: String::new(),
            artist: String::new(),
            album: String::new(),
            added_unix: 1,
        },
        PlaylistItem {
            path: "b.mkv".into(),
            title: "b".into(),
            folder_group: String::new(),
            media_kind: MediaKind::Video,
            origin: MediaOrigin::Local,
            duration_sec: 120.0,
            format_tags: String::new(),
            artist: String::new(),
            album: String::new(),
            added_unix: 2,
        },
        PlaylistItem {
            path: "c.mkv".into(),
            title: "c".into(),
            folder_group: String::new(),
            media_kind: MediaKind::Video,
            origin: MediaOrigin::Local,
            duration_sec: 60.0,
            format_tags: String::new(),
            artist: String::new(),
            album: String::new(),
            added_unix: 3,
        },
    ];
    sort_playlist_items(&mut items, PlaylistSortMode::DurationDesc);
    assert_eq!(items.len(), 3);

    // 3. >200 sibling episodes windowing preserves opened file (ep225 of 250)
    let sib_dir = tmp.join("big_series");
    fs::create_dir_all(&sib_dir).unwrap();
    for i in 1..=250 {
        fs::write(sib_dir.join(format!("Anime.S01E{i:03}.mkv")), b"x").unwrap();
    }
    let opened = sib_dir.join("Anime.S01E225.mkv");
    let matched = find_sibling_episodes(&opened);
    assert_eq!(matched.len(), 200);
    assert!(matched.contains(&opened), "window must contain opened episode 225");

    // 4. repair_pseudo_latin1 preserves genuine Western European Latin-1 strings
    assert_eq!(repair_pseudo_latin1("Café"), "Café");
    assert_eq!(repair_pseudo_latin1("Björk"), "Björk");

    // 5. normalize_chord handles space, ⌘F, and rejects malformed chords
    assert_eq!(normalize_chord(" "), "space");
    assert_eq!(normalize_chord("⌘F"), "cmd+f");
    assert_eq!(normalize_chord("Ctrl+"), "");
    assert_eq!(normalize_chord("Ctrl+A+B"), "");

    // 6. HistoryDateGroup handles future clock skew + save_media_state preserves completed=true
    assert_eq!(
        HistoryDateGroup::classify(1_700_086_400 + 3600, 1_700_086_400),
        HistoryDateGroup::Today
    );
    let db = LibraryDb::open_in_memory().unwrap();
    let hist = HistoryRepo::new(db.clone());
    hist.save_media_state(MediaState {
        path: "ep.mkv".into(),
        file_size: 100,
        head_hash: 42,
        resume_position_sec: 980.0,
        duration_sec: 1000.0,
        completed: false,
        audio_track_id: Some(1),
        primary_sub_id: None,
        secondary_sub_id: None,
        intro_skip_sec: None,
        outro_skip_sec: None,
        play_count: 1,
        last_played_unix: 100,
    })
    .unwrap();
    assert!(hist.load_media_state("ep.mkv").unwrap().unwrap().completed);
    // Metadata-only save (duration=0) must NOT clobber completed=true
    hist.save_media_state(MediaState {
        path: "ep.mkv".into(),
        file_size: 100,
        head_hash: 42,
        resume_position_sec: 0.0,
        duration_sec: 0.0,
        completed: false,
        audio_track_id: Some(2),
        primary_sub_id: None,
        secondary_sub_id: None,
        intro_skip_sec: None,
        outro_skip_sec: None,
        play_count: 2,
        last_played_unix: 200,
    })
    .unwrap();
    assert!(hist.load_media_state("ep.mkv").unwrap().unwrap().completed);

    // 7. PlaylistRepo surgical O(log N) undo restores exact original position
    let pl = PlaylistRepo::new(db);
    let seed: Vec<PlaylistItem> = (0..5)
        .map(|i| PlaylistItem {
            path: format!("p{i}.mkv"),
            title: format!("Item {i}"),
            folder_group: String::new(),
            media_kind: MediaKind::Video,
            origin: MediaOrigin::Local,
            duration_sec: 100.0,
            format_tags: "MKV".into(),
            artist: String::new(),
            album: String::new(),
            added_unix: i,
        })
        .collect();
    pl.replace_all(&seed).unwrap();
    assert!(pl.remove_with_undo("p2.mkv").unwrap());
    let after_rm: Vec<String> = pl.list_all().unwrap().into_iter().map(|i| i.path).collect();
    assert_eq!(after_rm, vec!["p0.mkv", "p1.mkv", "p3.mkv", "p4.mkv"]);
    assert!(pl.undo_last_removal().unwrap());
    let after_undo: Vec<String> = pl.list_all().unwrap().into_iter().map(|i| i.path).collect();
    assert_eq!(after_undo, vec!["p0.mkv", "p1.mkv", "p2.mkv", "p3.mkv", "p4.mkv"]);

    // 8. LRC [offset:] + clear-line end_ms + ELRC literal '<' + TTML nested spans & GeneralRef
    let lrc = "[offset:500]\n[00:02.00]Hello <world>\n[00:04.00]";
    let ldoc = parse_lyrics_str(lrc, "lrc");
    assert_eq!(ldoc.lines.len(), 1);
    assert_eq!(ldoc.lines[0].start_ms, 1500);
    assert_eq!(ldoc.lines[0].end_ms, Some(3500));
    assert_eq!(ldoc.lines[0].text, "Hello <world>");

    let ttml = r#"<tt><body><div><p begin="1000ms" end="5s"><span begin="1s" end="3s">Rock &amp; <span>Roll</span></span></p></div></body></tt>"#;
    let tdoc = parse_lyrics_str(ttml, "ttml");
    assert_eq!(tdoc.lines.len(), 1);
    assert_eq!(tdoc.lines[0].start_ms, 1000);
    assert_eq!(tdoc.lines[0].end_ms, Some(5000));
    assert_eq!(tdoc.lines[0].text, "Rock & Roll");

    let _ = fs::remove_dir_all(&tmp);
}

#[test]
fn window_geometry_restoration_clamps_unplugged_oversized_and_maximized_states() {
    use candy_core::config::settings::{
        GeneralSettings, LogicalWorkArea, resolve_restored_window_geometry,
    };

    let laptop = LogicalWorkArea {
        left: 0.0,
        top: 0.0,
        width: 1280.0,
        height: 680.0,
        is_primary: true,
    };
    let external_right = LogicalWorkArea {
        left: 1280.0,
        top: 0.0,
        width: 1920.0,
        height: 1040.0,
        is_primary: false,
    };

    // 1. Saved on unplugged 4K external monitor (which was primary at 0,0) with oversized dimensions 1800x1050:
    //    must shrink proportionally to fit inside 1280x680 laptop work area with ALL 4 edges on screen.
    let g1 = GeneralSettings {
        remember_window_geometry: true,
        saved_window_size: (1800, 1050),
        saved_window_pos: Some((200, 100)),
        saved_window_maximized: false,
        ..Default::default()
    };
    let r1 = resolve_restored_window_geometry(&g1, &[laptop]);
    assert!(r1.clamped);
    assert!(r1.left >= laptop.left && r1.left + r1.width <= laptop.left + laptop.width);
    assert!(r1.top >= laptop.top && r1.top + r1.height <= laptop.top + laptop.height);
    assert!(r1.width <= laptop.width && r1.height <= laptop.height);

    // 2. Saved partially off-screen right/bottom (only top-left 380x230 corner inside laptop screen):
    //    must clamp completely inside 1280x680 rather than leaving the right/bottom off-screen.
    let g2 = GeneralSettings {
        remember_window_geometry: true,
        saved_window_size: (1152, 648),
        saved_window_pos: Some((900, 450)),
        saved_window_maximized: false,
        ..Default::default()
    };
    let r2 = resolve_restored_window_geometry(&g2, &[laptop]);
    assert!(r2.clamped);
    assert!(r2.left >= laptop.left && r2.left + r2.width <= laptop.left + laptop.width);
    assert!(r2.top >= laptop.top && r2.top + r2.height <= laptop.top + laptop.height);

    // 3. Saved completely on unplugged right external monitor -> rescued & centered on laptop primary.
    let g3 = GeneralSettings {
        remember_window_geometry: true,
        saved_window_size: (1152, 648),
        saved_window_pos: Some((1500, 120)),
        saved_window_maximized: false,
        ..Default::default()
    };
    let r3 = resolve_restored_window_geometry(&g3, &[laptop]);
    assert!(r3.centered);
    assert!(r3.clamped);
    assert_eq!(r3.monitor_index, Some(0));
    assert_eq!((r3.left, r3.top, r3.width, r3.height), (64.0, 16.0, 1152.0, 648.0));

    // 4. Saved maximized state is preserved while still clamping normal restore bounds onto laptop.
    let g4 = GeneralSettings {
        remember_window_geometry: true,
        saved_window_size: (1920, 1080),
        saved_window_pos: Some((1600, 100)),
        saved_window_maximized: true,
        ..Default::default()
    };
    let r4 = resolve_restored_window_geometry(&g4, &[laptop]);
    assert!(r4.restore_maximized);
    assert!(r4.clamped);
    assert!(r4.left >= laptop.left && r4.left + r4.width <= laptop.left + laptop.width);
    assert!(r4.top >= laptop.top && r4.top + r4.height <= laptop.top + laptop.height);

    // 5. External monitor still connected -> restores exact coordinates on secondary monitor index 1.
    let g5 = GeneralSettings {
        remember_window_geometry: true,
        saved_window_size: (1280, 720),
        saved_window_pos: Some((1500, 120)),
        saved_window_maximized: false,
        ..Default::default()
    };
    let r5 = resolve_restored_window_geometry(&g5, &[laptop, external_right]);
    assert_eq!(r5.monitor_index, Some(1));
    assert!(!r5.clamped);
    assert_eq!((r5.left, r5.top, r5.width, r5.height), (1500.0, 120.0, 1280.0, 720.0));
}


