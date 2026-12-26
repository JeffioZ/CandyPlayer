//! Playlist queue management, FTS5 search refresh, persistence, and string formatting helpers for `AppController`.

use crate::controller::{ActivePopover, AppController, UndoBanner};
use candy_core::associations::{ExtensionMediaRole, classify_path};
use candy_core::audio_meta::tags::{AudioMetadata, read_audio_metadata};
use candy_core::playlist::sort::sort_playlist_items;
use candy_core::state::media_state::{MediaState, compute_head_fingerprint};
use candy_core::state::persistence::prepare_exit_persistence;
use candy_core::state::{FormatCertification, MediaKind, MediaOrigin};
use candy_core::storage::history_repo::HistoryEntry;
use candy_core::storage::playlist_repo::PlaylistItem;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

impl AppController {
    pub fn close_active_popover(&mut self) -> bool {
        if let Some(prev) = self.active_popover.take() {
            self.closing_popover = Some((prev, Instant::now()));
            true
        } else {
            false
        }
    }

    pub fn close_specs_card(&mut self) {
        if self.specs_card_open {
            self.specs_card_open = false;
            self.closing_specs_until = Some(Instant::now() + Duration::from_millis(145));
        }
    }

    pub fn is_popover_closing(&self, target: ActivePopover) -> bool {
        self.active_popover != Some(target)
            && self.closing_popover.is_some_and(|(p, t)| {
                p == target && t.elapsed() < Duration::from_millis(150)
            })
    }

    pub fn is_specs_closing(&self) -> bool {
        !self.specs_card_open
            && self.closing_specs_until.is_some_and(|u| Instant::now() < u)
    }

    pub fn enqueue_directory(&mut self, dir: &Path, play_first: bool) {
        let Ok(entries) = std::fs::read_dir(dir) else {
            return;
        };
        let group = file_name_str(dir);
        let mut files: Vec<PathBuf> = entries
            .flatten()
            .map(|e| e.path())
            .filter(|p| {
                p.is_file()
                    && matches!(
                        classify_path(p),
                        Some(ExtensionMediaRole::Video | ExtensionMediaRole::Audio)
                    )
            })
            .collect();
        files.sort_by(|a, b| {
            candy_core::playlist::sort::natural_cmp(&file_name_str(a), &file_name_str(b))
        });
        self.enqueue_paths(&files, &group);
        if play_first && let Some(first) = files.first() {
            self.start_single_media(first.clone());
        }
    }

    pub fn enqueue_paths(&mut self, paths: &[PathBuf], folder_group: &str) {
        let now = unix_now();
        for p in paths {
            let p_str = p.to_string_lossy().into_owned();
            if self.playlist_items.iter().any(|i| i.path == p_str) {
                continue;
            }
            let kind = match classify_path(p) {
                Some(ExtensionMediaRole::Audio) => MediaKind::Audio,
                _ => MediaKind::Video,
            };
            let meta = (kind == MediaKind::Audio)
                .then(|| read_audio_metadata(p))
                .flatten();
            self.playlist_items.push(PlaylistItem {
                path: p_str,
                title: file_name_str(p),
                folder_group: folder_group.to_string(),
                media_kind: kind,
                origin: MediaOrigin::Local,
                duration_sec: meta.as_ref().map_or(0.0, |m| m.duration_sec),
                format_tags: p
                    .extension()
                    .and_then(|e| e.to_str())
                    .unwrap_or("")
                    .to_ascii_uppercase(),
                artist: meta
                    .as_ref()
                    .and_then(|m| m.artist.clone())
                    .unwrap_or_default(),
                album: meta
                    .as_ref()
                    .and_then(|m| m.album.clone())
                    .unwrap_or_default(),
                added_unix: now,
            });
        }
        sort_playlist_items(&mut self.playlist_items, self.playlist_sort);
        let _ = self.playlist_repo.replace_all(&self.playlist_items);
    }

    pub fn step_playlist(&mut self, delta: isize) {
        let filtered = self.playlist_filter.filter_items(&self.playlist_items);
        if filtered.is_empty() {
            return;
        }
        let cur_path = self
            .snapshot
            .media_path
            .as_ref()
            .map(|p| p.to_string_lossy().into_owned())
            .unwrap_or_default();
        let cur_idx = filtered
            .iter()
            .position(|i| i.path == cur_path)
            .unwrap_or(0);
        let next_idx = (cur_idx as isize + delta).rem_euclid(filtered.len() as isize) as usize;
        let target = PathBuf::from(&filtered[next_idx].path);
        self.start_single_media(target);
    }

    pub fn refresh_quick_search(&mut self) {
        self.quick_search_hits = self
            .search_index
            .search(&self.quick_search_query, 30)
            .unwrap_or_default();
    }

    pub fn prune_invalid_playlist_items(&mut self) {
        if let Ok(removed) = self.playlist_repo.prune_missing_with_undo()
            && removed > 0
        {
            self.playlist_items = self.playlist_repo.list_all().unwrap_or_default();
            self.undo_banner = Some(UndoBanner {
                message: format!("已清理 {removed} 项失效文件"),
                expires_at: Instant::now() + Duration::from_millis(4500),
            });
        } else {
            self.show_hud("列表中没有失效文件", None, false);
        }
    }

    pub fn undo_last_playlist_removal(&mut self) {
        if self.playlist_repo.undo_last_removal().unwrap_or(false) {
            self.playlist_items = self.playlist_repo.list_all().unwrap_or_default();
            self.undo_banner = None;
            self.show_hud("已撤销移除", None, false);
        }
    }

    pub fn persist_current_media_progress(&mut self) {
        let Some(path) = self.snapshot.media_path.as_ref() else {
            return;
        };
        let (file_size, head_hash) = compute_head_fingerprint(path);
        let _ = self.history_repo.save_media_state(MediaState {
            path: path.to_string_lossy().into_owned(),
            file_size,
            head_hash,
            resume_position_sec: self.snapshot.position_sec,
            duration_sec: self.snapshot.duration_sec,
            completed: false,
            audio_track_id: self.snapshot.active_audio_id,
            primary_sub_id: self.snapshot.active_sub_id,
            secondary_sub_id: self.snapshot.secondary_sub_id,
            intro_skip_sec: None,
            outro_skip_sec: None,
            play_count: 1,
            last_played_unix: unix_now(),
        });
    }

    pub fn on_app_shutdown(&mut self) {
        if self.shutdown_done {
            return;
        }
        self.shutdown_done = true;
        self.persist_current_media_progress();
        prepare_exit_persistence(
            &self.snapshot,
            &mut self.settings,
            &mut self.after_play_action,
        );
        if self.settings.general.clear_history_on_exit {
            let _ = self.history_repo.clear_all();
            let _ = self.playlist_repo.replace_all(&[]);
        }
        let _ = self.settings.save_atomic(&self.paths.config_toml);
        self.platform.set_keep_screen_awake(false);
        self.platform.set_cursor_visible(true);
    }
}

impl Drop for AppController {
    fn drop(&mut self) {
        self.on_app_shutdown();
    }
}

impl AppController {
    pub fn sync_from_engine(&mut self) {
        if self.snapshot.media_path.is_none() {
            return;
        }
        let tel = self.engine.poll_telemetry();
        self.snapshot.position_sec = tel.position_sec;
        if tel.duration_sec > 0.1 {
            self.snapshot.duration_sec = tel.duration_sec;
        }
        self.snapshot.is_playing = !tel.paused;
        self.snapshot.fps = tel.fps;
        self.snapshot.video_bitrate_kbps = tel.video_bitrate_kbps;
        self.snapshot.dropped_frames = tel.dropped_frames;
        self.snapshot.av_sync_ms = tel.av_sync_ms;
        self.snapshot.certification = tel.certification;
        if tel.video_width > 0 && tel.video_height > 0 {
            self.video_source_size = (tel.video_width, tel.video_height);
        }
        if !tel.audio_tracks.is_empty() {
            self.snapshot.audio_tracks = tel.audio_tracks;
        }
        if tel.active_audio_id.is_some() {
            self.snapshot.active_audio_id = tel.active_audio_id;
        }
        self.snapshot.sub_tracks = tel.sub_tracks;
        self.snapshot.active_sub_id = tel.active_sub_id;
        self.snapshot.secondary_sub_id = tel.secondary_sub_id;
        if !tel.chapters.is_empty() {
            self.snapshot.chapters = tel.chapters;
        }
        self.snapshot.specs_anchor_label = build_specs_anchor_text(
            &self.snapshot.certification,
            self.snapshot.media_kind,
            self.current_audio_meta.as_ref(),
        );

        if let Some(intro_end) = self.intro_skip_sec
            && intro_end > 1.0
            && self.snapshot.position_sec < intro_end - 0.4
            && self.snapshot.position_sec > 0.2
        {
            let _ = self.engine.seek_absolute(intro_end);
        }
        if let Some(outro_start) = self.outro_skip_sec
            && self.snapshot.duration_sec > outro_start + 1.0
            && self.snapshot.position_sec >= outro_start
        {
            self.step_playlist(1);
        }
        if let Some((a, Some(b))) = self.snapshot.ab_loop
            && b > a + 0.2
            && self.snapshot.position_sec >= b
        {
            let _ = self.engine.seek_absolute(a);
        }
        if let Some(notice) = tel.hardware_fallback_notice {
            self.show_hud(notice, None, true);
        }
    }

    pub fn toggle_play_pause(&mut self) {
        if self.snapshot.media_path.is_none() {
            return;
        }
        let next_playing = !self.snapshot.is_playing;
        let _ = self.engine.set_paused(!next_playing);
        self.snapshot.is_playing = next_playing;
        self.platform.set_keep_screen_awake(
            next_playing
                && self.snapshot.media_kind != MediaKind::Audio
                && !self.snapshot.audio_only_mode,
        );
        self.show_hud(if next_playing { "播放" } else { "暂停" }, None, false);
    }

    pub fn adjust_volume(&mut self, delta: i32, allow_boost_above_100: bool) {
        let wants_boost = allow_boost_above_100
            && (self.snapshot.volume_percent >= 100
                || i32::from(self.snapshot.volume_percent) + delta > 100);
        let cap = if wants_boost { 500 } else { 100 };
        let next = (i32::from(self.snapshot.volume_percent) + delta).clamp(0, cap) as u16;
        self.snapshot.volume_percent = next;
        self.snapshot.muted = false;
        let _ = self.engine.set_muted(false);
        let _ = self.engine.set_volume(next);
        if next <= 100 {
            self.settings.playback.volume_percent = next as u8;
            let _ = self.settings.save_atomic(&self.paths.config_toml);
        }
        let warn = next > 100;
        let label = if warn {
            format!("音量增益 {next}%")
        } else {
            format!("音量 {next}%")
        };
        self.show_hud(label, Some((next as f32 / 100.0).min(1.0)), warn);
    }

    pub(crate) fn record_history_entry(&self, path: &Path) {
        let _ = self.history_repo.upsert_history(&HistoryEntry {
            path: path.to_string_lossy().into_owned(),
            title: file_name_str(path),
            media_kind: self.snapshot.media_kind,
            origin: self.snapshot.origin,
            duration_sec: self.snapshot.duration_sec,
            progress_ratio: if self.snapshot.duration_sec > 0.5 {
                (self.snapshot.position_sec / self.snapshot.duration_sec) as f32
            } else {
                0.0
            },
            format_tags: self.snapshot.specs_anchor_label.clone(),
            artist: self
                .current_audio_meta
                .as_ref()
                .and_then(|m| m.artist.clone())
                .unwrap_or_default(),
            album: self
                .current_audio_meta
                .as_ref()
                .and_then(|m| m.album.clone())
                .unwrap_or_default(),
            last_played_at: unix_now(),
        });
    }
}

pub(crate) fn build_specs_anchor_text(
    cert: &FormatCertification,
    kind: MediaKind,
    audio_meta: Option<&AudioMetadata>,
) -> String {
    if cert.is_dual_dolby {
        return "DV · Atmos".into();
    }
    if let (Some(v), Some(a)) = (&cert.video_badge, &cert.audio_badge) {
        return format!("{v} · {a}");
    }
    if let Some(v) = &cert.video_badge {
        return v.clone();
    }
    if kind == MediaKind::Audio {
        if let Some(m) = audio_meta
            && m.is_hires()
        {
            return "Hi-Res".into();
        }
        return "Lossless".into();
    }
    "GPU-Next".into()
}

pub fn file_name_str(path: &Path) -> String {
    path.file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_else(|| path.to_string_lossy().into_owned())
}

pub fn middle_elide_path(s: &str, max_chars: usize) -> String {
    let chars: Vec<char> = s.chars().collect();
    if chars.len() <= max_chars || max_chars < 12 {
        return s.to_string();
    }
    let head = (max_chars - 3) / 2;
    let tail = max_chars - 3 - head;
    let left: String = chars[..head].iter().collect();
    let right: String = chars[chars.len() - tail..].iter().collect();
    format!("{left}...{right}")
}

pub fn format_timecode(sec: f64, negative_prefix: bool) -> String {
    let total = sec.max(0.0).round() as u64;
    let h = total / 3600;
    let m = (total % 3600) / 60;
    let s = total % 60;
    let sign = if negative_prefix { "-" } else { "" };
    if h > 0 {
        format!("{sign}{h:02}:{m:02}:{s:02}")
    } else {
        format!("{sign}{m:02}:{s:02}")
    }
}

pub(crate) fn unix_now() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs() as i64
}
