//! Performance benchmark harness for CandyPlayer hot paths.
//! Run with: `cargo test -p candy-core --test perf_bench -- --nocapture --ignored`

use candy_core::associations::classify_path;
use candy_core::cache::lru_cache::DiskLruCache;
use candy_core::config::keymaps::{KeymapPreset, KeymapTable};
use candy_core::logging::redact_credentials;
use candy_core::playlist::filter::{PlaylistFilterSpec, PlaylistWatchFilter};
use candy_core::playlist::sort::{PlaylistSortMode, sort_playlist_items};
use candy_core::state::media_state::MediaState;
use candy_core::state::{MediaKind, MediaOrigin};
use candy_core::storage::db::LibraryDb;
use candy_core::storage::history_repo::{HistoryEntry, HistoryRepo};
use candy_core::storage::playlist_repo::{PlaylistItem, PlaylistRepo};
use std::collections::HashSet;
use std::hint::black_box;
use std::path::Path;
use std::time::Instant;

fn make_playlist_items(n: usize) -> Vec<PlaylistItem> {
    (0..n)
        .map(|i| PlaylistItem {
            path: format!("/media/SeriesA/Season01/Show.S01E{:04}.4K.HDR10.Atmos.mkv", n - i),
            title: format!("Show.S01E{}.4K.HDR10.Atmos.mkv", n - i),
            folder_group: "Season01".to_string(),
            media_kind: if i % 5 == 0 { MediaKind::Audio } else { MediaKind::Video },
            origin: MediaOrigin::Local,
            duration_sec: 1440.0 + (i % 300) as f64,
            format_tags: "4K HDR10 TrueHD Atmos".to_string(),
            artist: format!("Artist {}", i % 50),
            album: format!("Album {}", i % 20),
            added_unix: 1_700_000_000 + i as i64,
        })
        .collect()
}

#[test]
#[ignore]
fn benchmark_core_hot_paths() {
    // 1. KeymapTable::lookup_action (50,000 keypresses)
    let keymaps = KeymapTable::default();
    let t0 = Instant::now();
    for i in 0..50_000 {
        let chord = match i % 5 {
            0 => "Space",
            1 => "Ctrl+K",
            2 => "Alt+A",
            3 => "Right",
            _ => "Ctrl+Alt+E",
        };
        black_box(keymaps.lookup_action(KeymapPreset::Vlc, chord));
    }
    let dt_keymap = t0.elapsed();

    // 2. DiskLruCache::put under 1,000 cached files (200 puts)
    let tmp_cache = std::env::temp_dir().join(format!("candy_bench_cache_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&tmp_cache);
    let cache = DiskLruCache::new(tmp_cache.clone(), 50 * 1024 * 1024);
    for i in 0..1_000 {
        let _ = cache.put(&format!("seed_{i:04}.jpg"), b"0123456789abcdef");
    }
    let t0 = Instant::now();
    for i in 0..200 {
        black_box(cache.put(&format!("hot_{i:04}.jpg"), b"0123456789abcdef").unwrap());
    }
    let dt_cache = t0.elapsed();
    let _ = std::fs::remove_dir_all(&tmp_cache);

    // 3. PlaylistRepo::replace_all + remove_with_undo on 2,000 items
    let db = LibraryDb::open_in_memory().unwrap();
    let prepo = PlaylistRepo::new(db.clone());
    let items_2k = make_playlist_items(2_000);
    let t0 = Instant::now();
    prepo.replace_all(&items_2k).unwrap();
    let dt_replace_2k = t0.elapsed();

    let t0 = Instant::now();
    for item in items_2k.iter().take(20) {
        black_box(prepo.remove_with_undo(&item.path).unwrap());
    }
    let dt_remove_20 = t0.elapsed();

    // 4. HistoryRepo::upsert_history (200 upserts with 2,000 playlist items in FTS)
    let hrepo = HistoryRepo::new(db);
    let t0 = Instant::now();
    for i in 0..200 {
        hrepo
            .upsert_history(&HistoryEntry {
                path: format!("/media/hist_{i:04}.mkv"),
                title: format!("Movie {i} HDR10"),
                media_kind: MediaKind::Video,
                origin: MediaOrigin::Local,
                duration_sec: 7200.0,
                progress_ratio: 0.5,
                format_tags: "4K HDR10".into(),
                artist: String::new(),
                album: String::new(),
                last_played_at: 1_700_000_000 + i as i64,
            })
            .unwrap();
        hrepo
            .save_media_state(MediaState {
                path: format!("/media/hist_{i:04}.mkv"),
                file_size: 1024 * 1024,
                head_hash: i as u64,
                resume_position_sec: 1234.0,
                duration_sec: 7200.0,
                completed: false,
                audio_track_id: Some(1),
                primary_sub_id: Some(2),
                secondary_sub_id: None,
                intro_skip_sec: None,
                outro_skip_sec: None,
                play_count: 1,
                last_played_unix: 1_700_000_000 + i as i64,
            })
            .unwrap();
    }
    let dt_history_200 = t0.elapsed();

    // 5. natural_cmp sorting 5,000 items
    let mut items_5k = make_playlist_items(5_000);
    let t0 = Instant::now();
    sort_playlist_items(&mut items_5k, PlaylistSortMode::NaturalNameAsc);
    let dt_sort_5k = t0.elapsed();

    // 6. PlaylistFilterSpec::filter_items_with_watched (50 passes x 5,000 items)
    let watched: HashSet<String> = items_5k.iter().step_by(2).map(|i| i.path.clone()).collect();
    let filter = PlaylistFilterSpec {
        watch_status: PlaylistWatchFilter::Unwatched,
        query: "s01e12".to_string(),
        ..Default::default()
    };
    let t0 = Instant::now();
    for _ in 0..50 {
        black_box(filter.filter_items_with_watched(&items_5k, &watched));
    }
    let dt_filter = t0.elapsed();

    // 7. redact_credentials (50,000 log lines)
    let lines = [
        "2026-01-01 INFO playback started: /media/movies/Dune.mkv (4K HDR10)",
        "2026-01-01 DEBUG stream https://alice:s3cr3t@nas.local:8443/Movies/a.mkv?token=abcdef&x=1",
        "2026-01-01 DEBUG audio channels=6 rate=48000 codec=eac3",
    ];
    let t0 = Instant::now();
    for i in 0..50_000 {
        black_box(redact_credentials(lines[i % lines.len()]));
    }
    let dt_redact = t0.elapsed();

    // 8. classify_path (100,000 paths)
    let paths = [
        Path::new("/media/movie.MKV"),
        Path::new("/media/song.flac"),
        Path::new("/media/sub.ass"),
        Path::new("/media/list.m3u8"),
        Path::new("/media/readme.txt"),
    ];
    let t0 = Instant::now();
    for i in 0..100_000 {
        black_box(classify_path(paths[i % paths.len()]));
    }
    let dt_classify = t0.elapsed();

    println!("=== CANDY-CORE PERFORMANCE BENCHMARK ===");
    println!("1. keymap_lookup_50k:      {:?}", dt_keymap);
    println!("2. lru_cache_put_200@1k:   {:?}", dt_cache);
    println!("3. playlist_replace_2k:    {:?}", dt_replace_2k);
    println!("4. playlist_remove_20@2k:  {:?}", dt_remove_20);
    println!("5. history_upsert_200@2k:  {:?}", dt_history_200);
    println!("6. natural_sort_5k:        {:?}", dt_sort_5k);
    println!("7. playlist_filter_50x5k:  {:?}", dt_filter);
    println!("8. redact_creds_50k:       {:?}", dt_redact);
    println!("9. classify_path_100k:     {:?}", dt_classify);
}
