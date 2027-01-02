//! End-to-end user-facing performance benchmark harness for CandyPlayer (whole project).
//! Measures Cold Start and Warm (p50, p95) latencies for every major path users actually wait on:
//! - Quick Search (`Ctrl+K`) frame rendering on 5,000-item playlist + 200 history
//! - Playlist Drawer frame rendering (5,000 items + Unwatched filter + live search)
//! - Playlist Recent Tab frame rendering (200 history items)
//! - Playlist operations (`visible_playlist_indices`, `sort_playlist` Duration Desc & Natural Asc)
//! - Pure-Audio stage backdrop rasterization (320x180 Gaussian), vinyl fallback (256x256), palette extraction (64x64)
//! - Pure-Audio synced lyrics panel frame rendering (500-line bilingual timed lyrics)
//! - Cold App Startup (`CandyApp::new` with persisted 5,000-item SQLite DB + 200 history)
//! - Core storage & domain hot paths (`PlaylistRepo::replace_all`, `QuickSearchIndex::search` CJK fallback,
//!   `PlaylistFilterSpec::filter_items_with_watched`, `parse_lyrics_str`)
//!
//! Run with: `cargo test -p candy-ui --test e2e_perf_bench -- --nocapture --ignored`

use candy_core::config::DataPaths;
use candy_core::config::keymaps::KeymapTable;
use candy_core::config::settings::{Settings, UiLanguage};
use candy_core::playlist::filter::{PlaylistFilterSpec, PlaylistWatchFilter};
use candy_core::state::{LoopMode, MediaKind, MediaOrigin, PinMode};
use candy_core::storage::db::LibraryDb;
use candy_core::storage::history_repo::{HistoryEntry, HistoryRepo};
use candy_core::storage::playlist_repo::{PlaylistItem, PlaylistRepo};
use candy_core::storage::search_fts::QuickSearchIndex;
use candy_core::subtitle::lyrics::parse_lyrics_str;
use candy_engine::backend::{EngineTelemetry, MockPlaybackEngine};
use candy_ui::app::CandyApp;
use candy_ui::audio_view::render_audio_stage;
use candy_ui::backdrop::{
    AudioBackdropPalette, build_backdrop_color_image, extract_palette_from_rgb_grid,
    synthesize_vinyl_fallback_cover,
};
use candy_ui::chrome::cadence_aura::CadenceAuraState;
use candy_ui::components::icons::IconAtlas;
use candy_ui::overlays::modals::render_quick_search_modal;
use candy_ui::overlays::playlist_drawer::render_playlist_drawer;
use candy_ui::renderer::RendererDiagnostics;
use candy_ui::state::{
    OverlayUiState, PlayerState, PlaylistEntry, PlaylistSource, PlaylistTab, SettingsTab,
    StageMode, VideoTuneState,
};
use candy_ui::theme::loader::I18nDict;
use candy_ui::theme::tokens::ThemeTokens;
use egui::{Pos2, RawInput, Rect, Vec2};
use std::collections::HashSet;
use std::hint::black_box;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::{Duration, Instant};

#[derive(Debug, Clone, Copy)]
struct BenchStats {
    name: &'static str,
    cold_us: f64,
    warm_p50_us: f64,
    warm_p95_us: f64,
}

fn percentile_us(sorted_samples: &[f64], pct: f64) -> f64 {
    if sorted_samples.is_empty() {
        return 0.0;
    }
    let idx = ((sorted_samples.len() as f64 - 1.0) * pct)
        .round()
        .clamp(0.0, (sorted_samples.len() - 1) as f64) as usize;
    sorted_samples[idx]
}

fn measure_cold_and_warm<F: FnMut()>(
    name: &'static str,
    warm_iters: usize,
    mut f: F,
) -> BenchStats {
    let t0 = Instant::now();
    f();
    let cold_us = t0.elapsed().as_secs_f64() * 1_000_000.0;

    let mut samples = Vec::with_capacity(warm_iters);
    for _ in 0..warm_iters {
        let s = Instant::now();
        f();
        samples.push(s.elapsed().as_secs_f64() * 1_000_000.0);
    }
    samples.sort_by(|a, b| a.total_cmp(b));
    let warm_p50_us = percentile_us(&samples, 0.50);
    let warm_p95_us = percentile_us(&samples, 0.95);
    BenchStats {
        name,
        cold_us,
        warm_p50_us,
        warm_p95_us,
    }
}

fn fmt_us(us: f64) -> String {
    if us >= 1_000_000.0 {
        format!("{:.2} s", us / 1_000_000.0)
    } else if us >= 1_000.0 {
        format!("{:.2} ms", us / 1_000.0)
    } else {
        format!("{:.1} us", us)
    }
}

fn make_ui_playlist(n: usize) -> Vec<PlaylistEntry> {
    (0..n)
        .map(|i| PlaylistEntry {
            source: PlaylistSource::LocalFile(PathBuf::from(format!(
                "/media/SeriesA/Season01/Show.S01E{:04}.4K.HDR10.Atmos.mkv",
                n - i
            ))),
            title: format!("Show.S01E{:04}.4K.HDR10.Atmos.DirectorCut", n - i),
            subtitle: format!("Season01 · Artist {}", i % 50),
            is_audio: i % 5 == 0,
            badge: if i % 5 == 0 {
                "FLAC 24-bit".to_string()
            } else {
                "4K HDR10".to_string()
            },
        })
        .collect()
}

fn make_history_entries(n: usize) -> Vec<HistoryEntry> {
    let now = 1_700_000_000i64;
    (0..n)
        .map(|i| HistoryEntry {
            path: format!(
                "/media/SeriesA/Season01/Show.S01E{:04}.4K.HDR10.Atmos.mkv",
                5000 - (i * 10)
            ),
            title: format!("Show.S01E{:04}.4K.HDR10.Atmos.DirectorCut", 5000 - (i * 10)),
            media_kind: if i % 5 == 0 {
                MediaKind::Audio
            } else {
                MediaKind::Video
            },
            origin: MediaOrigin::Local,
            duration_sec: 1440.0 + (i % 300) as f64,
            progress_ratio: if i % 2 == 0 { 0.95 } else { 0.35 },
            format_tags: "4K HDR10".to_string(),
            artist: format!("Artist {}", i % 50),
            album: format!("Album {}", i % 20),
            last_played_at: now - (i as i64) * 3600,
        })
        .collect()
}

fn make_core_playlist_items(n: usize) -> Vec<PlaylistItem> {
    (0..n)
        .map(|i| PlaylistItem {
            path: format!(
                "/media/SeriesA/Season01/Show.S01E{:04}.4K.HDR10.Atmos.mkv",
                n - i
            ),
            title: format!("星际穿越 Show.S01E{:04}.4K.HDR10.Atmos.mkv", n - i),
            folder_group: "Season01".to_string(),
            media_kind: if i % 5 == 0 {
                MediaKind::Audio
            } else {
                MediaKind::Video
            },
            origin: MediaOrigin::Local,
            duration_sec: 1440.0 + (i % 300) as f64,
            format_tags: "4K HDR10 TrueHD Atmos".to_string(),
            artist: format!("Artist {}", i % 50),
            album: format!("Album {}", i % 20),
            added_unix: 1_700_000_000 + i as i64,
        })
        .collect()
}

fn make_bilingual_elrc(line_count: usize) -> String {
    let mut s = String::with_capacity(line_count * 96);
    for i in 0..line_count {
        let total_ms = i as u64 * 2500;
        let m = total_ms / 60_000;
        let sec = (total_ms % 60_000) / 1000;
        let cs = (total_ms % 1000) / 10;
        s.push_str(&format!(
            "[{m:02}:{sec:02}.{cs:02}]<{m:02}:{sec:02}.{cs:02}>Line {i} <{m:02}:{sec:02}.{:02}>word-sync lyric text\n",
            (cs + 40).min(99)
        ));
        s.push_str(&format!(
            "[{m:02}:{sec:02}.{cs:02}]第 {i} 行双语翻译歌词内容\n"
        ));
    }
    s
}

fn build_bench_player_state(ctx: &egui::Context) -> PlayerState {
    let (bg_tx, bg_rx) = std::sync::mpsc::channel();
    let engine: Arc<dyn candy_engine::backend::PlaybackEngine> =
        Arc::new(MockPlaybackEngine::default());
    let platform = candy_platform::create_platform_services();
    PlayerState {
        egui_ctx: ctx.clone(),
        engine,
        mpv_opengl: None,
        has_d3d11_video: false,
        mpv_init_error: None,
        pending_mpv_reload: None,
        renderer_diag: RendererDiagnostics::default(),
        loaded_cjk_font: None,
        close_requested: false,
        data_dir: PathBuf::from("/tmp/candy_bench_data"),
        is_portable: false,
        config_path: PathBuf::from("/tmp/candy_bench_data/config.toml"),
        keymaps_path: PathBuf::from("/tmp/candy_bench_data/keymaps.toml"),
        cache_dir: PathBuf::from("/tmp/candy_bench_data/cache"),
        settings: Settings::default(),
        i18n: I18nDict::load(UiLanguage::ZhCn),
        history: None,
        recent_history: make_history_entries(200),
        icons: IconAtlas::default(),
        cadence: CadenceAuraState::default(),
        hdr_dimmed: false,
        display_hdr_enabled: false,
        force_sdr_map_override: false,
        cached_gpus: None,
        bg_tx,
        bg_rx,
        db_tx: None,
        db_worker: None,
        track_gen: 1,
        playlist_gen: 1,
        media_loaded: true,
        video_frame_ready: false,
        video_reveal_deadline: None,
        pending_video_surface_reset: false,
        last_persisted_pos_sec: 0.0,
        cached_fingerprint: None,
        playlist: make_ui_playlist(5_000),
        current_index: Some(0),
        stage_mode: StageMode::Audio,
        audio_only_mode: false,
        telemetry: EngineTelemetry {
            position_sec: 62.5,
            duration_sec: 1250.0,
            ..Default::default()
        },
        volume: 80,
        muted: false,
        speed: 1.0,
        loop_mode: LoopMode::Sequential,
        ab_loop_a: None,
        ab_loop_b: None,
        intro_skipped_for_track: false,
        outro_triggered_for_track: false,
        last_seek_instant: None,
        hardware_fallback_shown: false,
        video_tune: VideoTuneState::default(),
        sub_delay_sec: 0.0,
        sub_scale: 1.0,
        show_remaining_time: false,
        last_frame_instant: Instant::now(),
        track_title: "Interstellar Main Theme".into(),
        track_artist: "Hans Zimmer".into(),
        track_album: "Interstellar OST".into(),
        track_spec_badge: "FLAC 24-bit / 96kHz".into(),
        filename: "01. Interstellar.flac".into(),
        lyrics: Some(parse_lyrics_str(&make_bilingual_elrc(500), "lrc")),
        show_lyrics_panel: true,
        cover_tex: None,
        prev_cover_tex: None,
        cover_fade_started: None,
        cover_hash: None,
        vinyl_cover_cache: [None, None],
        current_palette: Some(AudioBackdropPalette::hi_res_amber()),
        backdrop_tex: None,
        prev_backdrop_tex: None,
        backdrop_rgba: None,
        prev_backdrop_rgba: None,
        backdrop_fade_started: None,
        backdrop_dirty_while_mini: false,
        active_popover: None,
        show_playlist: true,
        playlist_tab: PlaylistTab::Current,
        playlist_filter: "s01e".to_string(),
        show_specs_card: false,
        show_settings: false,
        settings_tab: SettingsTab::General,
        show_open_url: false,
        open_url_input: String::new(),
        show_goto_time: false,
        goto_time_input: String::new(),
        pending_folder_import: None,
        pending_folder_remaining: Vec::new(),
        pending_folder_auto_play: true,
        mini_mode: false,
        mini_show_playlist: false,
        mini_show_clock: false,
        pin_mode: PinMode::Off,
        last_applied_on_top: false,
        stealth_armed: false,
        stealth_hidden: false,
        saved_normal_size: Vec2::new(1280.0, 720.0),
        saved_was_maximized: false,
        is_maximized: false,
        is_fullscreen: false,
        hud_last_activity: Instant::now(),
        toast_message: None,
        last_saved_pos_at: Instant::now(),
        platform,
        logger: None,
        native_window_raw: None,
        window_center_px: None,
        edr_headroom: 1.0,
        keymaps: KeymapTable::default(),
        ui: OverlayUiState::default(),
    }
}

fn raw_input_frame(time_sec: f64) -> RawInput {
    RawInput {
        screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(1280.0, 720.0))),
        time: Some(time_sec),
        predicted_dt: 1.0 / 60.0,
        ..Default::default()
    }
}

#[test]
#[ignore]
fn benchmark_e2e_user_wait_paths() {
    let mut results: Vec<BenchStats> = Vec::new();
    let stage_rect = Rect::from_min_size(Pos2::ZERO, Vec2::new(1280.0, 720.0));
    let tokens = ThemeTokens::sdr_mineral_cobalt();

    // 1. UI Frame: Quick Search (Ctrl+K) with 5,000 playlist items + 200 history (query = "s01e")
    {
        let ctx = egui::Context::default();
        let mut state = build_bench_player_state(&ctx);
        state.ui.show_quick_search = true;
        state.ui.quick_search_query = "s01e".to_string();
        let mut frame_t = 0.0;
        let stats = measure_cold_and_warm("1. ui_quick_search_frame_5k", 10, || {
            frame_t += 0.016;
            let mut out = ctx.run_ui(raw_input_frame(frame_t), |ui| {
                render_quick_search_modal(&mut state, ui.ctx(), stage_rect, &tokens);
            });
            out.textures_delta.clear();
            black_box(out.shapes.len());
        });
        results.push(stats);
    }

    // 2. UI Frame: Playlist Drawer (5,000 items + Unwatched filter + search "s01e")
    {
        let ctx = egui::Context::default();
        let mut state = build_bench_player_state(&ctx);
        state.show_playlist = true;
        state.playlist_tab = PlaylistTab::Current;
        state.ui.playlist_watch_filter = 1; // Unwatched
        state.playlist_filter = "s01e".to_string();
        let mut frame_t = 0.0;
        let stats = measure_cold_and_warm("2. ui_playlist_drawer_frame_5k", 25, || {
            frame_t += 0.016;
            let mut out = ctx.run_ui(raw_input_frame(frame_t), |ui| {
                render_playlist_drawer(&mut state, ui.ctx(), stage_rect, &tokens, 1.0);
            });
            out.textures_delta.clear();
            black_box(out.shapes.len());
        });
        results.push(stats);
    }

    // 3. UI Frame: Playlist Recent Tab (200 history entries)
    {
        let ctx = egui::Context::default();
        let mut state = build_bench_player_state(&ctx);
        state.show_playlist = true;
        state.playlist_tab = PlaylistTab::Recent;
        let mut frame_t = 0.0;
        let stats = measure_cold_and_warm("3. ui_recent_tab_frame_200", 25, || {
            frame_t += 0.016;
            let mut out = ctx.run_ui(raw_input_frame(frame_t), |ui| {
                render_playlist_drawer(&mut state, ui.ctx(), stage_rect, &tokens, 1.0);
            });
            out.textures_delta.clear();
            black_box(out.shapes.len());
        });
        results.push(stats);
    }

    // 4. Playlist Operation: visible_playlist_indices (5,000 items + Unwatched + search)
    {
        let ctx = egui::Context::default();
        let mut state = build_bench_player_state(&ctx);
        state.ui.playlist_watch_filter = 1;
        state.playlist_filter = "s01e".to_string();
        let stats = measure_cold_and_warm("4. state_visible_indices_5k", 25, || {
            black_box(state.visible_playlist_indices());
        });
        results.push(stats);
    }

    // 5. Playlist Operation: sort_playlist(2) Duration Desc (5,000 items + 200 history)
    {
        let ctx = egui::Context::default();
        let mut state = build_bench_player_state(&ctx);
        let original = state.playlist.clone();
        let stats = measure_cold_and_warm("5. state_sort_duration_5k", 5, || {
            state.playlist = original.clone();
            state.sort_playlist(2);
            black_box(state.playlist.len());
        });
        results.push(stats);
    }

    // 6. Playlist Operation: sort_playlist(0) Natural Name Asc (5,000 items)
    {
        let ctx = egui::Context::default();
        let mut state = build_bench_player_state(&ctx);
        let original = state.playlist.clone();
        let stats = measure_cold_and_warm("6. state_sort_natural_5k", 15, || {
            state.playlist = original.clone();
            state.sort_playlist(0);
            black_box(state.playlist.len());
        });
        results.push(stats);
    }

    // 7. Audio Stage: build_backdrop_color_image (320x180 linear-light 4-cloud Gaussian)
    {
        let palettes = [
            AudioBackdropPalette::hi_res_amber(),
            AudioBackdropPalette::acoustic_indigo(),
            AudioBackdropPalette::mineral_cobalt(),
        ];
        let mut idx = 0usize;
        let stats = measure_cold_and_warm("7. audio_backdrop_320x180", 25, || {
            let p = palettes[idx % palettes.len()];
            idx += 1;
            black_box(build_backdrop_color_image(p));
        });
        results.push(stats);
    }

    // 8. Audio Stage: synthesize_vinyl_fallback_cover (256x256 procedural vinyl)
    {
        let stats = measure_cold_and_warm("8. audio_vinyl_fallback_256", 20, || {
            black_box(synthesize_vinyl_fallback_cover((214, 154, 72), (42, 29, 19)));
        });
        results.push(stats);
    }

    // 9. Audio Stage: extract_palette_from_rgb_grid (64x64 cover pixels)
    {
        let pixels: Vec<[u8; 3]> = (0..64 * 64)
            .map(|i| [((i * 7) % 256) as u8, ((i * 13) % 256) as u8, ((i * 29) % 256) as u8])
            .collect();
        let stats = measure_cold_and_warm("9. audio_palette_extract_64x64", 30, || {
            black_box(extract_palette_from_rgb_grid(&pixels, 64, 64));
        });
        results.push(stats);
    }

    // 10. UI Frame: Pure-Audio Stage with 500-line bilingual timed lyrics
    {
        let ctx = egui::Context::default();
        let mut state = build_bench_player_state(&ctx);
        state.show_playlist = false;
        let mut frame_t = 0.0;
        let stats = measure_cold_and_warm("10. ui_audio_lyrics_frame_500", 25, || {
            frame_t += 0.016;
            let mut out = ctx.run_ui(raw_input_frame(frame_t), |ui| {
                render_audio_stage(&mut state, ui, stage_rect);
            });
            out.textures_delta.clear();
            black_box(out.shapes.len());
        });
        results.push(stats);
    }

    // 11. Cold App Startup: CandyApp::new with persisted 5,000-item playlist + 200 history SQLite DB
    {
        let tmp_root = std::env::temp_dir().join(format!("candy_e2e_startup_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&tmp_root);
        let paths = DataPaths::from_root(tmp_root.clone(), true);
        let _ = std::fs::create_dir_all(&paths.root);
        let db = LibraryDb::open(&paths.library_db).expect("open bench db");
        let prepo = PlaylistRepo::new(db.clone());
        prepo.replace_all(&make_core_playlist_items(5_000)).expect("seed playlist");
        let hrepo = HistoryRepo::new(db);
        for h in make_history_entries(200) {
            hrepo.upsert_history(&h).expect("seed history");
        }
        drop(hrepo);
        drop(prepo);

        let stats = measure_cold_and_warm("11. app_startup_5k_db", 5, || {
            let ctx = egui::Context::default();
            let engine: Arc<dyn candy_engine::backend::PlaybackEngine> =
                Arc::new(MockPlaybackEngine::default());
            let mut app = CandyApp::new(
                &ctx,
                paths.clone(),
                Settings::default(),
                engine,
                None,
                false,
                None,
                RendererDiagnostics::default(),
                Vec::new(),
                1.0,
            );
            app.on_exit();
            black_box(app.is_mini_mode());
        });
        let _ = std::fs::remove_dir_all(&tmp_root);
        results.push(stats);
    }

    // 12. Core Storage: PlaylistRepo::replace_all (2,000 items + FTS5)
    {
        let db = LibraryDb::open_in_memory().unwrap();
        let prepo = PlaylistRepo::new(db);
        let items = make_core_playlist_items(2_000);
        let stats = measure_cold_and_warm("12. core_playlist_replace_2k", 5, || {
            prepo.replace_all(&items).unwrap();
        });
        results.push(stats);
    }

    // 13. Core Storage: QuickSearchIndex::search CJK substring fallback (2,000 items)
    {
        let db = LibraryDb::open_in_memory().unwrap();
        let prepo = PlaylistRepo::new(db.clone());
        prepo.replace_all(&make_core_playlist_items(2_000)).unwrap();
        let search = QuickSearchIndex::new(db);
        let stats = measure_cold_and_warm("13. core_fts_search_cjk_2k", 25, || {
            black_box(search.search("际穿", 50).unwrap());
        });
        results.push(stats);
    }

    // 14. Core Playlist: PlaylistFilterSpec::filter_items_with_watched (5,000 items)
    {
        let items = make_core_playlist_items(5_000);
        let watched: HashSet<String> = items.iter().step_by(2).map(|i| i.path.clone()).collect();
        let filter = PlaylistFilterSpec {
            watch_status: PlaylistWatchFilter::Unwatched,
            query: "s01e12".to_string(),
            ..Default::default()
        };
        let stats = measure_cold_and_warm("14. core_playlist_filter_5k", 30, || {
            black_box(filter.filter_items_with_watched(&items, &watched));
        });
        results.push(stats);
    }

    // 15. Core Lyrics: parse_lyrics_str on 500-line bilingual ELRC
    {
        let raw_elrc = make_bilingual_elrc(500);
        let stats = measure_cold_and_warm("15. core_lyrics_parse_500", 25, || {
            black_box(parse_lyrics_str(&raw_elrc, "lrc"));
        });
        results.push(stats);
    }

    println!("\n=== CANDYPLAYER E2E USER-WAIT BENCHMARK (Cold / Warm p50 / Warm p95) ===");
    println!(
        "{:<34} | {:>12} | {:>12} | {:>12}",
        "Benchmark", "Cold", "Warm p50", "Warm p95"
    );
    println!("{:-<34}-+-{:-<12}-+-{:-<12}-+-{:-<12}", "", "", "", "");
    let mut total_cold = 0.0;
    let mut total_p50 = 0.0;
    let mut total_p95 = 0.0;
    for r in &results {
        total_cold += r.cold_us;
        total_p50 += r.warm_p50_us;
        total_p95 += r.warm_p95_us;
        println!(
            "{:<34} | {:>12} | {:>12} | {:>12}",
            r.name,
            fmt_us(r.cold_us),
            fmt_us(r.warm_p50_us),
            fmt_us(r.warm_p95_us),
        );
    }
    println!("{:-<34}-+-{:-<12}-+-{:-<12}-+-{:-<12}", "", "", "", "");
    println!(
        "{:<34} | {:>12} | {:>12} | {:>12}",
        "TOTAL COMPOSITE (all 15 paths)",
        fmt_us(total_cold),
        fmt_us(total_p50),
        fmt_us(total_p95),
    );
    let _ = Duration::from_millis(0);
}
