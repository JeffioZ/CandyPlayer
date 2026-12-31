//! Playlist queue management, FTS5 search refresh, persistence, and string formatting helpers for `AppController`.

use crate::controller::{ActivePopover, AppController, HudKind, PlaylistTab, UndoBanner};
use candy_core::associations::{ExtensionMediaRole, classify_path};
use candy_core::audio_meta::tags::{AudioMetadata, read_audio_metadata};
use candy_core::config::settings::ScreenshotFormat;
use candy_core::playlist::sort::sort_playlist_items;
use candy_core::state::media_state::{MediaState, compute_head_fingerprint};
use candy_core::state::persistence::prepare_exit_persistence;
use candy_core::state::{LoopMode, MediaKind, MediaOrigin};
use candy_core::storage::history_repo::HistoryEntry;
use candy_core::storage::playlist_repo::PlaylistItem;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

/// Resolved batch of grouped media paths ready to ingest into the playlist.
pub struct FolderIngestBatch {
    pub items: Vec<(PathBuf, String)>,
    pub play_first: bool,
    pub hud_message: String,
}

/// Result of resolving a scanned folder against `folder_drop_behavior`.
pub enum FolderScanAction {
    /// Already handled (empty-folder HUD shown, or `FolderImport` modal opened/queued).
    Handled,
    /// Ready to ingest grouped paths immediately or off the UI thread.
    Ingest(FolderIngestBatch),
}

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
        let scan = candy_core::playlist::scan_folder_media(dir);
        if let FolderScanAction::Ingest(batch) = self.resolve_folder_scan(scan, play_first) {
            self.enqueue_grouped_paths(&batch.items);
            if batch.play_first && let Some((first, _)) = batch.items.first() {
                self.start_single_media(first.clone());
            } else {
                self.show_hud(batch.hud_message, None, false);
            }
        }
    }

    /// Resolve a completed folder scan against `folder_drop_behavior`:
    /// either shows an empty-folder HUD, opens/queues the `FolderImport` modal,
    /// or returns the grouped items ready for immediate (or off-UI-thread) ingestion.
    pub fn resolve_folder_scan(
        &mut self,
        scan: candy_core::playlist::FolderMediaScan,
        play_first: bool,
    ) -> FolderScanAction {
        let direct_n = scan.direct_files.len();
        let sub_n = scan.subdir_files.len();

        if direct_n == 0 && sub_n == 0 {
            self.show_hud(
                format!(
                    "文件夹「{}」中未找到可播放的音视频文件",
                    file_name_str(&scan.root_dir)
                ),
                None,
                true,
            );
            return FolderScanAction::Handled;
        }

        if sub_n == 0 {
            return FolderScanAction::Ingest(FolderIngestBatch {
                items: scan.direct_files,
                play_first,
                hud_message: format!("已添加 {direct_n} 项到播放列表"),
            });
        }

        use candy_core::config::settings::FolderDropBehavior as B;
        match self.settings.playback.folder_drop_behavior {
            B::IncludeSubfolders => {
                let mut all = scan.direct_files;
                all.extend(scan.subdir_files);
                let total = all.len();
                FolderScanAction::Ingest(FolderIngestBatch {
                    items: all,
                    play_first,
                    hud_message: format!("已包含子目录添加 {total} 项"),
                })
            }
            B::CurrentOnly if direct_n > 0 => FolderScanAction::Ingest(FolderIngestBatch {
                items: scan.direct_files,
                play_first,
                hud_message: format!("已添加 {direct_n} 项到播放列表"),
            }),
            B::Ask | B::CurrentOnly => {
                self.queue_or_open_folder_import(crate::controller::PendingFolderImport {
                    scan,
                    play_first,
                    remember_choice: false,
                    confirmed: false,
                });
                FolderScanAction::Handled
            }
        }
    }

    /// Open `FolderImport` immediately if idle, or enqueue behind any active/closing prompt
    /// so dropping multiple folders never overwrites earlier ones.
    pub fn queue_or_open_folder_import(
        &mut self,
        pending: crate::controller::PendingFolderImport,
    ) {
        if self.pending_folder_import.is_none()
            && !self.is_child_window_open(crate::child_window::ChildWindowKind::FolderImport)
        {
            self.pending_folder_import = Some(pending);
            self.toggle_popover(ActivePopover::FolderImport);
        } else {
            self.queued_folder_imports.push_back(pending);
        }
    }

    /// Advance the multi-folder import queue once the previous `FolderImport` window finishes closing.
    /// Re-evaluates each queued scan against the current `folder_drop_behavior` so checking
    /// "Remember my choice" on folder #1 auto-ingests subsequent queued folders without re-prompting.
    /// Returns `(prompt_opened, auto_ingest_batches)`.
    pub fn advance_queued_folder_import(&mut self) -> (bool, Vec<FolderIngestBatch>) {
        if self.pending_folder_import.is_some()
            || self.is_child_window_open(crate::child_window::ChildWindowKind::FolderImport)
        {
            return (false, Vec::new());
        }
        let mut auto_batches = Vec::new();
        while let Some(next) = self.queued_folder_imports.pop_front() {
            match self.resolve_folder_scan(next.scan, next.play_first) {
                FolderScanAction::Ingest(batch) => auto_batches.push(batch),
                FolderScanAction::Handled => {
                    if self.pending_folder_import.is_some() {
                        return (true, auto_batches);
                    }
                }
            }
        }
        (false, auto_batches)
    }

    /// Lock and extract the folder import job while keeping `pending_folder_import` populated
    /// so the 140ms child-window close fade animates out with full content (no blank empty shell).
    pub fn take_folder_import_job(
        &mut self,
        include_subfolders: bool,
    ) -> Option<(Vec<(PathBuf, String)>, bool)> {
        let (remember_choice, play_first, items) = {
            let pending = self.pending_folder_import.as_mut()?;
            if pending.confirmed {
                return None;
            }
            pending.confirmed = true;
            let mut items = pending.scan.direct_files.clone();
            if include_subfolders {
                items.extend(pending.scan.subdir_files.iter().cloned());
            }
            (pending.remember_choice, pending.play_first, items)
        };
        if remember_choice {
            self.settings.playback.folder_drop_behavior = if include_subfolders {
                candy_core::config::settings::FolderDropBehavior::IncludeSubfolders
            } else {
                candy_core::config::settings::FolderDropBehavior::CurrentOnly
            };
            let _ = self.settings.save_atomic(&self.paths.config_toml);
        }
        self.close_child_window(crate::child_window::ChildWindowKind::FolderImport);
        Some((items, play_first))
    }

    pub fn confirm_folder_import(&mut self, include_subfolders: bool) {
        let Some((items, play_first)) = self.take_folder_import_job(include_subfolders) else {
            return;
        };
        if items.is_empty() {
            return;
        }
        let total = items.len();
        self.enqueue_grouped_paths(&items);
        if play_first && let Some((first, _)) = items.first() {
            self.start_single_media(first.clone());
        }
        self.show_hud(format!("已导入 {total} 个媒体文件"), None, false);
    }

    /// Universal handler for OS drag-and-drop (handles single/multiple files, folders, and mixed drops).
    pub fn handle_dropped_or_opened_paths(&mut self, paths: &[PathBuf], play_now: bool) {
        if paths.is_empty() {
            return;
        }
        let mut files = Vec::new();
        let mut dirs = Vec::new();
        for p in paths {
            if p.is_dir() {
                dirs.push(p.clone());
            } else {
                files.push(p.clone());
            }
        }
        let mut played_first = false;
        if !files.is_empty() {
            if play_now {
                self.open_path(files[0].clone(), true);
                played_first = true;
                if files.len() > 1 {
                    self.enqueue_paths(&files[1..], "");
                }
            } else {
                self.enqueue_paths(&files, "");
                self.show_hud(format!("已加入队列 ({} 项)", files.len()), None, false);
            }
        }
        for dir in dirs {
            self.enqueue_directory(&dir, play_now && !played_first);
            played_first = true;
        }
    }

    /// Pure background-safe builder that probes audio tags off the UI thread.
    pub fn build_playlist_items_from_grouped(items: &[(PathBuf, String)]) -> Vec<PlaylistItem> {
        let now = unix_now();
        let mut seen = std::collections::HashSet::with_capacity(items.len());
        let mut out = Vec::with_capacity(items.len());
        for (p, group) in items {
            if p.is_dir() {
                continue;
            }
            let p_str = p.to_string_lossy().into_owned();
            if !seen.insert(p_str.clone()) {
                continue;
            }
            out.push(build_single_playlist_item(p, p_str, group, now));
        }
        out
    }

    pub fn append_built_playlist_items(&mut self, built: Vec<PlaylistItem>) -> usize {
        let mut seen: std::collections::HashSet<String> =
            self.playlist_items.iter().map(|i| i.path.clone()).collect();
        let mut added = 0usize;
        for item in built {
            if seen.insert(item.path.clone()) {
                self.playlist_items.push(item);
                added += 1;
            }
        }
        if added > 0 {
            sort_playlist_items(&mut self.playlist_items, self.playlist_sort);
            let _ = self.playlist_repo.replace_all(&self.playlist_items);
        }
        added
    }

    fn enqueue_iter<'a>(&mut self, items: impl IntoIterator<Item = (&'a Path, &'a str)>) {
        let now = unix_now();
        let mut seen: std::collections::HashSet<String> =
            self.playlist_items.iter().map(|i| i.path.clone()).collect();
        let mut added = false;
        for (p, group) in items {
            if p.is_dir() {
                continue;
            }
            let p_str = p.to_string_lossy().into_owned();
            if !seen.insert(p_str.clone()) {
                continue;
            }
            self.playlist_items
                .push(build_single_playlist_item(p, p_str, group, now));
            added = true;
        }
        if added {
            sort_playlist_items(&mut self.playlist_items, self.playlist_sort);
            let _ = self.playlist_repo.replace_all(&self.playlist_items);
        }
    }

    pub fn enqueue_grouped_paths(&mut self, items: &[(PathBuf, String)]) {
        self.enqueue_iter(items.iter().map(|(p, g)| (p.as_path(), g.as_str())));
    }

    pub fn enqueue_paths(&mut self, paths: &[PathBuf], folder_group: &str) {
        self.enqueue_iter(paths.iter().map(|p| (p.as_path(), folder_group)));
    }

    pub(crate) fn active_playback_queue(&self) -> Vec<&PlaylistItem> {
        let mut filtered = self
            .playlist_filter
            .filter_items_with_watched(&self.playlist_items, &self.watched_paths);
        // Mini Music Mode stays strictly inside audio tracks and never kicks the user out to video mode.
        if self.snapshot.mini_audio_mode {
            filtered.retain(|it| it.media_kind == MediaKind::Audio);
        }
        filtered
    }

    pub fn step_playlist(&mut self, delta: isize) {
        let filtered = self.active_playback_queue();
        if filtered.is_empty() {
            return;
        }
        // Anchor on the currently displayed error target first so "Next" never loops back onto the same missing item.
        let cur_path = self
            .snapshot
            .active_error
            .as_ref()
            .map(|e| e.raw_path.to_string_lossy().into_owned())
            .or_else(|| {
                self.snapshot
                    .media_path
                    .as_ref()
                    .map(|p| p.to_string_lossy().into_owned())
            })
            .unwrap_or_default();
        let cur_idx = filtered
            .iter()
            .position(|i| i.path == cur_path)
            .unwrap_or(0);
        let next_idx = if self.loop_mode == LoopMode::Shuffle && filtered.len() > 1 {
            let seed = (unix_now() as usize)
                .wrapping_mul(6364136223846793005usize)
                .wrapping_add(cur_idx.wrapping_add(1));
            let pick = seed % (filtered.len() - 1);
            if pick >= cur_idx { pick + 1 } else { pick }
        } else {
            (cur_idx as isize + delta).rem_euclid(filtered.len() as isize) as usize
        };
        let target = PathBuf::from(&filtered[next_idx].path);
        self.start_single_media(target);
    }

    pub(crate) fn has_other_queue_item(&self, exclude_path: &str) -> bool {
        self.active_playback_queue()
            .into_iter()
            .any(|it| it.path != exclude_path)
    }

    pub(crate) fn has_removable_record(&self, raw_path: &str) -> bool {
        !raw_path.is_empty()
            && (self.playlist_items.iter().any(|i| i.path == raw_path)
                || self.watched_paths.contains(raw_path))
    }

    /// Dismiss the error recovery card; if the failed item is the current unloaded stage, return to Empty Stage.
    pub fn dismiss_active_error(&mut self) -> bool {
        let Some(err) = self.snapshot.active_error.take() else {
            return false;
        };
        let is_unloaded_current = self
            .snapshot
            .media_path
            .as_deref()
            .is_some_and(|p| p == err.raw_path.as_path())
            && self.snapshot.duration_sec <= 0.1
            && !self.snapshot.is_playing;
        if is_unloaded_current {
            self.stop_playback();
        }
        true
    }

    fn is_playlist_entry_playable(item: &PlaylistItem) -> bool {
        item.origin != MediaOrigin::Local
            || Self::is_remote_uri_path(Path::new(&item.path))
            || Path::new(&item.path).is_file()
    }

    fn advance_eof_to_next_playable(&mut self, wrap: bool) {
        let queue: Vec<(String, bool)> = self
            .active_playback_queue()
            .into_iter()
            .map(|it| (it.path.clone(), Self::is_playlist_entry_playable(it)))
            .collect();
        if queue.is_empty() {
            let _ = self.engine.set_paused(true);
            self.snapshot.is_playing = false;
            self.platform.set_keep_screen_awake(false);
            self.maybe_schedule_after_play_action();
            return;
        }
        let cur_path = self
            .snapshot
            .media_path
            .as_ref()
            .map(|p| p.to_string_lossy().into_owned())
            .unwrap_or_default();
        let cur_idx = queue.iter().position(|(p, _)| p == &cur_path);

        let mut candidate_indices: Vec<usize> = Vec::new();
        if self.loop_mode == LoopMode::Shuffle && queue.len() > 1 {
            let base = cur_idx.unwrap_or(0);
            let seed = (unix_now() as usize)
                .wrapping_mul(6364136223846793005usize)
                .wrapping_add(base.wrapping_add(1));
            let start = seed % queue.len();
            for offset in 0..queue.len() {
                let idx = (start + offset) % queue.len();
                if Some(idx) != cur_idx {
                    candidate_indices.push(idx);
                }
            }
            if let Some(ci) = cur_idx {
                candidate_indices.push(ci);
            }
        } else if let Some(ci) = cur_idx {
            for idx in (ci + 1)..queue.len() {
                candidate_indices.push(idx);
            }
            if wrap {
                for idx in 0..=ci {
                    candidate_indices.push(idx);
                }
            }
        } else if wrap {
            candidate_indices.extend(0..queue.len());
        }

        let mut skipped: Vec<PathBuf> = Vec::new();
        for idx in candidate_indices {
            let (ref path, playable) = queue[idx];
            if playable {
                self.start_single_media(PathBuf::from(path));
                if skipped.len() == 1 {
                    self.show_hud_typed(
                        HudKind::Warning,
                        format!("已跳过失效文件 · {}", file_name_str(&skipped[0])),
                        None,
                        true,
                    );
                } else if skipped.len() > 1 {
                    self.show_hud_typed(
                        HudKind::Warning,
                        format!("已跳过 {} 个失效文件", skipped.len()),
                        None,
                        true,
                    );
                }
                return;
            }
            skipped.push(PathBuf::from(path));
        }

        let _ = self.engine.set_paused(true);
        self.snapshot.is_playing = false;
        self.platform.set_keep_screen_awake(false);
        if let Some(first_missing) = skipped.into_iter().next() {
            self.report_missing_file(first_missing);
        } else {
            self.maybe_schedule_after_play_action();
        }
    }

    fn handle_media_eof(&mut self) {
        match self.loop_mode {
            LoopMode::LoopSingle => {
                let _ = self.engine.seek_absolute(0.0);
                let _ = self.engine.set_paused(false);
                self.snapshot.position_sec = 0.0;
                self.snapshot.is_playing = true;
                self.eof_handled_for_media = false;
            }
            LoopMode::PauseAfterCurrent => {
                let _ = self.engine.set_paused(true);
                self.snapshot.is_playing = false;
                self.platform.set_keep_screen_awake(false);
                self.maybe_schedule_after_play_action();
            }
            LoopMode::Sequential => {
                self.advance_eof_to_next_playable(false);
            }
            LoopMode::LoopPlaylist | LoopMode::Shuffle => {
                self.advance_eof_to_next_playable(true);
            }
        }
    }

    /// Remove an invalid media entry from playlist and/or recent history cleanly with accurate user feedback.
    pub fn remove_failed_media_entry(&mut self, raw_path: &str) {
        let is_current_media = self
            .snapshot
            .media_path
            .as_deref()
            .is_some_and(|p| p == Path::new(raw_path));
        if is_current_media {
            // Stop first so `persist_current_media_progress` inside `stop_playback` cannot resurrect the deleted record.
            self.stop_playback();
        }
        let removed_playlist = self
            .playlist_repo
            .remove_with_undo(raw_path)
            .unwrap_or(false);
        if removed_playlist {
            self.playlist_items = self.playlist_repo.list_all().unwrap_or_default();
        }
        let removed_history = self.history_repo.remove_entry(raw_path).unwrap_or(false);
        if removed_history {
            self.recent_cache_dirty = true;
            self.refresh_recent_groups_if_dirty();
        }
        self.snapshot.active_error = None;
        if removed_playlist {
            self.undo_banner = Some(crate::controller::UndoBanner {
                message: "已从播放列表移除".into(),
                expires_at: std::time::Instant::now() + std::time::Duration::from_millis(4500),
            });
        } else if removed_history {
            self.show_hud("已从最近播放移除", None, false);
        }
    }

    pub fn refresh_recent_groups_if_dirty(&mut self) {
        if !self.recent_cache_dirty {
            return;
        }
        self.cached_recent_groups = self
            .history_repo
            .list_grouped(unix_now())
            .unwrap_or_default();
        self.watched_paths = self
            .cached_recent_groups
            .iter()
            .flat_map(|(_, items)| items.iter().map(|e| e.path.clone()))
            .collect();
        self.recent_cache_dirty = false;
    }

    /// Resume the most recently played existing file from history (or playlist head), returning `true` if started.
    pub fn resume_last_played_media(&mut self) -> bool {
        self.refresh_recent_groups_if_dirty();
        for (_, entries) in &self.cached_recent_groups {
            for entry in entries {
                let p = PathBuf::from(&entry.path);
                if p.is_file() {
                    self.open_path(p, true);
                    self.show_hud("续播上次内容", None, false);
                    return true;
                }
            }
        }
        if let Some(first) = self
            .playlist_items
            .iter()
            .find(|i| Path::new(&i.path).is_file())
            .map(|i| PathBuf::from(&i.path))
        {
            self.open_path(first, true);
            return true;
        }
        false
    }

    /// Stop playback completely and return to the clean Empty Welcome Stage (preserving playlist).
    pub fn stop_playback(&mut self) {
        if self.snapshot.media_kind == MediaKind::Empty {
            return;
        }
        self.persist_current_media_progress();
        let _ = self.engine.stop();
        self.loading_latch.reset();
        self.snapshot = candy_core::state::PlaybackSnapshot {
            volume_percent: u16::from(self.settings.playback.volume_percent),
            muted: self.snapshot.muted,
            ..Default::default()
        };
        self.current_audio_meta = None;
        self.current_cover = candy_core::audio_meta::cover::CoverSource::VinylVectorFallback;
        if let Some(im) = self.current_cover_image.take() {
            self.pending_drop_images.push(im);
        }
        self.current_cover_hash = None;
        if let Some(im) = self.current_audio_backdrop.take() {
            self.pending_drop_images.push(im);
        }
        self.current_audio_backdrop_palette = None;
        if let Some(im) = self.prev_audio_backdrop.take() {
            self.pending_drop_images.push(im);
        }
        self.audio_backdrop_fade_started_at = None;
        self.current_lyrics = None;
        self.intro_skip_sec = None;
        self.intro_skipped_for_media = false;
        self.outro_skip_sec = None;
        self.scrub_thumb = None;
        self.scrub_thumb_pending_bucket = None;
        self.scrub_thumb_queued_bucket = None;
        self.specs_card_open = false;
        self.set_chrome_visible(true);
        self.platform.set_keep_screen_awake(false);
        self.platform.set_cursor_visible(true);
        self.show_hud("已停止播放", None, false);
    }

    /// Insert a playlist thumbnail with bounded LRU eviction (`cap = 256`), pinning currently
    /// visible+overscan items so on-screen covers are never evicted and never flicker.
    pub fn insert_playlist_thumb(
        &mut self,
        path: String,
        img: Option<std::sync::Arc<gpui::RenderImage>>,
    ) {
        const MAX_PLAYLIST_THUMBS: usize = 256;
        let already_present = self.playlist_thumbs.contains_key(&path);
        if let Some(Some(old)) = self.playlist_thumbs.insert(path.clone(), img) {
            self.pending_drop_images.push(old);
        }
        if !already_present {
            self.playlist_thumb_order.push_back(path);
        }
        let mut attempts = self.playlist_thumb_order.len();
        while self.playlist_thumbs.len() > MAX_PLAYLIST_THUMBS && attempts > 0 {
            attempts -= 1;
            let Some(oldest) = self.playlist_thumb_order.pop_front() else {
                break;
            };
            if self.playlist_visible_thumb_paths.contains(&oldest) {
                self.playlist_thumb_order.push_back(oldest);
                continue;
            }
            if let Some(Some(evicted)) = self.playlist_thumbs.remove(&oldest) {
                self.pending_drop_images.push(evicted);
            }
        }
    }

    /// Insert a scrub preview thumbnail with bounded LRU eviction (`cap = 64`) and GPU texture release queuing.
    pub fn insert_scrub_thumb(&mut self, key: (String, u32), img: std::sync::Arc<gpui::RenderImage>) {
        const MAX_SCRUB_THUMBS: usize = 64;
        if let Some(old) = self.scrub_thumb_cache.insert(key.clone(), img) {
            self.pending_drop_images.push(old);
        } else {
            self.scrub_thumb_order.push_back(key);
        }
        while self.scrub_thumb_cache.len() > MAX_SCRUB_THUMBS {
            let Some(oldest) = self.scrub_thumb_order.pop_front() else {
                break;
            };
            if let Some(evicted) = self.scrub_thumb_cache.remove(&oldest) {
                self.pending_drop_images.push(evicted);
            }
        }
    }

    /// Clear all cached thumbnail RenderImages and schedule them for GPU atlas release.
    pub fn clear_cached_thumb_images(&mut self) {
        for (_, maybe_im) in self.playlist_thumbs.drain() {
            if let Some(im) = maybe_im {
                self.pending_drop_images.push(im);
            }
        }
        self.playlist_thumb_order.clear();
        for (_, im) in self.scrub_thumb_cache.drain() {
            self.pending_drop_images.push(im);
        }
        self.scrub_thumb_order.clear();
        if let Some((_, im)) = self.scrub_thumb.take() {
            self.pending_drop_images.push(im);
        }
        self.scrub_thumb_pending_bucket = None;
        self.scrub_thumb_queued_bucket = None;
    }

    /// Schedule the 15-second safe countdown banner if an `AfterPlayAction` is armed.
    pub fn maybe_schedule_after_play_action(&mut self) {
        let act = self.after_play_action;
        if act != candy_core::state::AfterPlayAction::None {
            self.pending_power_countdown = Some((act, Instant::now() + Duration::from_secs(15)));
        }
    }

    /// Cycle playlist sort mode (`NaturalNameAsc -> NaturalNameDesc -> DurationDesc -> AddedOrder`) and re-sort immediately.
    pub fn cycle_playlist_sort(&mut self) {
        use candy_core::playlist::sort::PlaylistSortMode as M;
        self.playlist_sort = match self.playlist_sort {
            M::NaturalNameAsc => M::NaturalNameDesc,
            M::NaturalNameDesc => M::DurationDesc,
            M::DurationDesc => M::AddedOrder,
            M::AddedOrder => M::NaturalNameAsc,
        };
        sort_playlist_items(&mut self.playlist_items, self.playlist_sort);
        let _ = self.playlist_repo.replace_all(&self.playlist_items);
        let label = match self.playlist_sort {
            M::NaturalNameAsc => "按名称升序",
            M::NaturalNameDesc => "按名称降序",
            M::DurationDesc => "按时长降序",
            M::AddedOrder => "按添加顺序",
        };
        self.show_hud(format!("列表排序 · {label}"), None, false);
    }

    /// Add sibling episodes in the same directory as `item_path` to the playlist.
    pub fn enqueue_siblings_of(&mut self, item_path: &Path) {
        let siblings = candy_core::playlist::sibling_matcher::find_sibling_episodes(item_path);
        let before = self.playlist_items.len();
        let group = item_path
            .parent()
            .map(file_name_str)
            .unwrap_or_default();
        self.enqueue_paths(&siblings, &group);
        let added = self.playlist_items.len().saturating_sub(before);
        if added > 0 {
            self.show_hud(format!("已添加 {added} 个同目录相似文件"), None, false);
        } else {
            self.show_hud("同目录暂无新的相似文件", None, false);
        }
    }

    /// Pure read-only screenshot output directory path (safe to call during render with zero disk I/O).
    pub fn screenshot_dir_path(&self) -> PathBuf {
        self.settings
            .playback
            .screenshot_dir
            .clone()
            .unwrap_or_else(candy_core::config::settings::default_screenshot_dir)
    }

    /// Resolve the active screenshot output directory (creates it on disk if missing).
    pub fn resolved_screenshot_dir(&self) -> PathBuf {
        let dir = self.screenshot_dir_path();
        let _ = std::fs::create_dir_all(&dir);
        dir
    }

    pub fn refresh_advanced_caches(&mut self) {
        if self.cached_gpus.is_none() {
            self.cached_gpus = Some(self.platform.enumerate_gpus());
        }
        self.cached_cache_bytes = Some(self.cache.total_bytes());
    }

    pub fn toggle_mute(&mut self) {
        self.snapshot.muted = !self.snapshot.muted;
        let _ = self.engine.set_muted(self.snapshot.muted);
        if self.snapshot.muted {
            self.show_hud_typed(HudKind::Mute, "静音", None, false);
        } else {
            self.show_hud_typed(
                HudKind::Volume,
                format!("音量 {}%", self.snapshot.volume_percent),
                Some((self.snapshot.volume_percent as f32 / 100.0).min(1.0)),
                false,
            );
        }
    }

    pub fn capture_screenshot(&mut self, include_sub_override: Option<bool>) {
        if self.snapshot.media_kind == MediaKind::Empty {
            return;
        }
        let include_sub =
            include_sub_override.unwrap_or(self.settings.playback.screenshot_include_subtitles);
        let ext = match self.settings.playback.screenshot_format {
            ScreenshotFormat::PngLossless => "png",
            ScreenshotFormat::Jpeg => "jpg",
        };
        let out_dir = self.resolved_screenshot_dir();
        let ts = unix_now();
        let out = out_dir.join(format!("CandyPlayer_Capture_{ts}.{ext}"));
        match self.engine.take_screenshot(&out, include_sub) {
            Ok(()) => self.show_hud(
                format!("截图已保存：{}", file_name_str(&out)),
                None,
                false,
            ),
            Err(err) => self.show_hud(format!("截图失败：{err}"), None, true),
        }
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

    pub fn clear_playlist_selection(&mut self) {
        self.playlist_selected.clear();
        self.playlist_select_anchor = None;
        self.playlist_select_mode = false;
    }

    pub fn toggle_playlist_selection(
        &mut self,
        path: &str,
        shift_range: bool,
        visible_paths: &[String],
    ) {
        if shift_range
            && let Some(anchor) = self.playlist_select_anchor.as_deref()
            && let (Some(a_idx), Some(b_idx)) = (
                visible_paths.iter().position(|p| p == anchor),
                visible_paths.iter().position(|p| p == path),
            )
        {
            let (lo, hi) = if a_idx <= b_idx {
                (a_idx, b_idx)
            } else {
                (b_idx, a_idx)
            };
            for p in &visible_paths[lo..=hi] {
                self.playlist_selected.insert(p.clone());
            }
            return;
        }
        if !self.playlist_selected.remove(path) {
            self.playlist_selected.insert(path.to_string());
        }
        self.playlist_select_anchor = Some(path.to_string());
    }

    pub fn select_all_visible_playlist(&mut self) {
        let visible: Vec<String> = self
            .playlist_filter
            .filter_items_with_watched(&self.playlist_items, &self.watched_paths)
            .into_iter()
            .map(|i| i.path.clone())
            .collect();
        let all_selected = !visible.is_empty()
            && visible.iter().all(|p| self.playlist_selected.contains(p));
        if all_selected {
            self.playlist_selected.clear();
        } else {
            for p in visible {
                self.playlist_selected.insert(p);
            }
        }
    }

    pub fn remove_selected_playlist_items(&mut self) {
        if self.playlist_selected.is_empty() {
            return;
        }
        if let Ok(removed) = self
            .playlist_repo
            .remove_many_with_undo(&self.playlist_selected)
            && removed > 0
        {
            self.playlist_items = self.playlist_repo.list_all().unwrap_or_default();
            self.clear_playlist_selection();
            self.undo_banner = Some(UndoBanner {
                message: format!("已移除 {removed} 项"),
                expires_at: Instant::now() + Duration::from_millis(4500),
            });
        }
    }

    pub fn clear_entire_playlist(&mut self) {
        if let Ok(removed) = self.playlist_repo.clear_all_with_undo()
            && removed > 0
        {
            self.playlist_items.clear();
            self.clear_playlist_selection();
            self.playlist_clear_confirm_until = None;
            self.undo_banner = Some(UndoBanner {
                message: format!("已清空播放列表（{removed} 项）"),
                expires_at: Instant::now() + Duration::from_millis(4500),
            });
        }
    }

    /// Drag-and-drop reorder: moves `dragged_paths` (preserving their relative order) to the position of `target_path`.
    pub fn reorder_playlist_items(&mut self, dragged_paths: &[String], target_path: &str) {
        if dragged_paths.is_empty() || dragged_paths.iter().any(|p| p == target_path) {
            return;
        }
        let drag_set: std::collections::HashSet<&str> =
            dragged_paths.iter().map(String::as_str).collect();
        let moving: Vec<PlaylistItem> = self
            .playlist_items
            .iter()
            .filter(|i| drag_set.contains(i.path.as_str()))
            .cloned()
            .collect();
        if moving.is_empty() {
            return;
        }
        let mut remaining: Vec<PlaylistItem> = self
            .playlist_items
            .iter()
            .filter(|i| !drag_set.contains(i.path.as_str()))
            .cloned()
            .collect();
        let insert_idx = remaining
            .iter()
            .position(|i| i.path == target_path)
            .unwrap_or(remaining.len());
        remaining.splice(insert_idx..insert_idx, moving);
        self.playlist_items = remaining;
        let _ = self.playlist_repo.replace_all(&self.playlist_items);
    }

    /// Step-move all selected playlist items up (`delta = -1`) or down (`delta = 1`).
    pub fn move_selected_playlist_items(&mut self, delta: isize) {
        if self.playlist_selected.is_empty() || self.playlist_items.len() < 2 {
            return;
        }
        let len = self.playlist_items.len();
        let mut moved = false;
        if delta < 0 {
            for i in 1..len {
                if self.playlist_selected.contains(&self.playlist_items[i].path)
                    && !self.playlist_selected.contains(&self.playlist_items[i - 1].path)
                {
                    self.playlist_items.swap(i, i - 1);
                    moved = true;
                }
            }
        } else if delta > 0 {
            for i in (0..len - 1).rev() {
                if self.playlist_selected.contains(&self.playlist_items[i].path)
                    && !self.playlist_selected.contains(&self.playlist_items[i + 1].path)
                {
                    self.playlist_items.swap(i, i + 1);
                    moved = true;
                }
            }
        }
        if moved {
            let _ = self.playlist_repo.replace_all(&self.playlist_items);
        }
    }

    pub fn persist_current_media_progress(&mut self) {
        let Some(path) = self.snapshot.media_path.as_ref() else {
            return;
        };
        let path_str = path.to_string_lossy().into_owned();
        let prev_count = self
            .history_repo
            .load_media_state(&path_str)
            .ok()
            .flatten()
            .map_or(0, |s| s.play_count);
        let (file_size, head_hash) = compute_head_fingerprint(path);
        let _ = self.history_repo.save_media_state(MediaState {
            path: path_str,
            file_size,
            head_hash,
            resume_position_sec: self.snapshot.position_sec,
            duration_sec: self.snapshot.duration_sec,
            completed: false,
            audio_track_id: self.snapshot.active_audio_id,
            primary_sub_id: self.snapshot.active_sub_id,
            secondary_sub_id: self.snapshot.secondary_sub_id,
            intro_skip_sec: self.intro_skip_sec,
            outro_skip_sec: self.outro_skip_sec,
            play_count: prev_count.saturating_add(1),
            last_played_unix: unix_now(),
        });
        self.recent_cache_dirty = true;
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
    pub fn sync_from_engine(&mut self) -> bool {
        if self.snapshot.media_path.is_none() {
            return false;
        }
        let tel = self.engine.poll_telemetry();
        if let Some(err_detail) = tel.load_error {
            self.loading_latch.set_active(false);
            self.snapshot.is_playing = false;
            self.platform.set_keep_screen_awake(false);
            self.refresh_recent_groups_if_dirty();
            let cur_path = self.snapshot.media_path.clone().unwrap_or_default();
            let is_stream = self.snapshot.origin == MediaOrigin::Stream
                || Self::is_remote_uri_path(&cur_path);
            let (kind, title, detail, technical_detail) = if is_stream {
                (
                    candy_core::state::ErrorKind::NetworkDisconnected,
                    "无法连接流媒体",
                    "无法连接该流媒体，请检查网络或链接是否有效。",
                    Some(err_detail),
                )
            } else if !cur_path.as_os_str().is_empty() && !cur_path.is_file() {
                (
                    candy_core::state::ErrorKind::MissingFile,
                    "找不到该文件",
                    "文件可能已移动、删除，或外接存储设备已断开。",
                    None,
                )
            } else {
                (
                    candy_core::state::ErrorKind::CorruptOrUnsupported,
                    "无法播放该媒体",
                    "无法解码该文件，可能已损坏、无读取权限，或暂不支持此编码格式。",
                    Some(err_detail),
                )
            };
            self.snapshot.active_error = Some(candy_core::state::ErrorRecoveryState {
                kind,
                title: title.into(),
                display_path: middle_elide_path(&cur_path.to_string_lossy(), 54),
                detail: detail.into(),
                technical_detail,
                raw_path: cur_path,
            });
            return true;
        }

        let mut changed = false;
        if (tel.position_sec - self.snapshot.position_sec).abs() >= 0.04 {
            self.snapshot.position_sec = tel.position_sec;
            changed = true;
        }
        if tel.duration_sec > 0.1 && (tel.duration_sec - self.snapshot.duration_sec).abs() >= 0.05 {
            self.snapshot.duration_sec = tel.duration_sec;
            changed = true;
        }
        let next_playing = !tel.paused && !tel.idle_active;
        if self.snapshot.is_playing != next_playing {
            self.snapshot.is_playing = next_playing;
            changed = true;
        }
        if (self.snapshot.fps - tel.fps).abs() >= 0.1 {
            self.snapshot.fps = tel.fps;
            changed = true;
        }
        if self.snapshot.video_bitrate_kbps != tel.video_bitrate_kbps {
            self.snapshot.video_bitrate_kbps = tel.video_bitrate_kbps;
            changed = true;
        }
        if self.snapshot.dropped_frames != tel.dropped_frames {
            self.snapshot.dropped_frames = tel.dropped_frames;
            changed = true;
        }
        if self.snapshot.hwdec_current != tel.hwdec_current {
            self.snapshot.hwdec_current = tel.hwdec_current;
            changed = true;
        }
        if self.snapshot.video_codec != tel.video_codec {
            self.snapshot.video_codec = tel.video_codec;
            changed = true;
        }
        if self.snapshot.audio_codec != tel.audio_codec {
            self.snapshot.audio_codec = tel.audio_codec;
            changed = true;
        }
        if self.snapshot.audio_channels != tel.audio_channels {
            self.snapshot.audio_channels = tel.audio_channels;
            changed = true;
        }
        self.snapshot.av_sync_ms = tel.av_sync_ms;
        if self.snapshot.certification != tel.certification {
            let hdr_changed =
                self.snapshot.certification.is_hdr_active != tel.certification.is_hdr_active;
            self.snapshot.certification = tel.certification;
            if hdr_changed {
                self.apply_engine_smart_policy();
            }
            changed = true;
        }
        if tel.video_width > 0
            && tel.video_height > 0
            && self.video_source_size != (tel.video_width, tel.video_height)
        {
            self.video_source_size = (tel.video_width, tel.video_height);
            changed = true;
        }
        if !tel.audio_tracks.is_empty() && self.snapshot.audio_tracks != tel.audio_tracks {
            self.snapshot.audio_tracks = tel.audio_tracks;
            changed = true;
        }
        if tel.active_audio_id.is_some() && self.snapshot.active_audio_id != tel.active_audio_id {
            self.snapshot.active_audio_id = tel.active_audio_id;
            changed = true;
        }
        if self.snapshot.sub_tracks != tel.sub_tracks {
            self.snapshot.sub_tracks = tel.sub_tracks;
            changed = true;
        }
        if self.snapshot.active_sub_id != tel.active_sub_id {
            self.snapshot.active_sub_id = tel.active_sub_id;
            changed = true;
        }
        if self.snapshot.secondary_sub_id != tel.secondary_sub_id {
            self.snapshot.secondary_sub_id = tel.secondary_sub_id;
            changed = true;
        }
        if !tel.chapters.is_empty() && self.snapshot.chapters != tel.chapters {
            self.snapshot.chapters = tel.chapters;
            changed = true;
        }
        if self.playlist_tab == PlaylistTab::Chapters && self.snapshot.chapters.is_empty() {
            self.playlist_tab = PlaylistTab::Queue;
            changed = true;
        }
        let next_anchor = build_specs_anchor_text(
            &self.snapshot,
            self.current_audio_meta.as_ref(),
        );
        if self.snapshot.specs_anchor_label != next_anchor {
            self.snapshot.specs_anchor_label = next_anchor;
            changed = true;
        }

        if !self.intro_skipped_for_media
            && let Some(intro_end) = self.intro_skip_sec
            && intro_end > 1.0
            && self.snapshot.position_sec < intro_end - 0.4
            && self.snapshot.position_sec > 0.2
        {
            self.intro_skipped_for_media = true;
            let _ = self.engine.seek_absolute(intro_end);
            changed = true;
        }
        if !self.eof_handled_for_media
            && let Some(outro_start) = self.outro_skip_sec
            && self.snapshot.duration_sec > outro_start + 1.0
            && self.snapshot.position_sec >= outro_start
        {
            self.eof_handled_for_media = true;
            self.handle_media_eof();
            changed = true;
        }
        if let Some((a, Some(b))) = self.snapshot.ab_loop
            && b > a + 0.2
            && self.snapshot.position_sec >= b
        {
            let _ = self.engine.seek_absolute(a);
            changed = true;
        }
        if tel.eof_reached {
            if !self.eof_handled_for_media {
                self.eof_handled_for_media = true;
                self.handle_media_eof();
                changed = true;
            }
        } else if self
            .outro_skip_sec
            .is_none_or(|outro| self.snapshot.position_sec < outro)
        {
            self.eof_handled_for_media = false;
        }

        let is_video_waiting_frame = self.snapshot.media_kind == MediaKind::Video
            && !self.snapshot.audio_only_mode
            && self.video_source_size == (0, 0);
        let still_loading = self.snapshot.active_error.is_none()
            && self.snapshot.media_kind != MediaKind::Empty
            && self.snapshot.is_playing
            && (!self.engine.is_live_mpv()
                || self.snapshot.is_loading
                || is_video_waiting_frame);
        let was_vis = self.loading_latch.is_visible();
        self.loading_latch.set_active(still_loading);
        if self.loading_latch.is_visible() != was_vis {
            changed = true;
        }
        if let Some(notice) = tel.hardware_fallback_notice {
            self.show_hud_typed(HudKind::Warning, notice, None, true);
            changed = true;
        }
        changed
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
        self.show_hud_typed(
            if next_playing {
                HudKind::Play
            } else {
                HudKind::Pause
            },
            if next_playing { "播放" } else { "暂停" },
            None,
            false,
        );
    }

    pub fn adjust_volume(&mut self, delta: i32, allow_boost_above_100: bool) {
        let cur = i32::from(self.snapshot.volume_percent);
        let wants_boost = allow_boost_above_100 && (cur >= 100 || cur + delta > 100);
        let cap = if wants_boost { 500 } else { cur.max(100) };
        let next = (cur + delta).clamp(0, cap) as u16;
        self.snapshot.volume_percent = next;
        self.snapshot.muted = false;
        let _ = self.engine.set_muted(false);
        let _ = self.engine.set_volume(next);
        if next <= 100 {
            self.settings.playback.volume_percent = next as u8;
            // Debounce disk writes to avoid 20+ atomic renames/sec while scrolling/dragging volume.
            self.settings_dirty_save_at = Some(Instant::now() + Duration::from_millis(500));
        }
        let warn = next > 100;
        let label = if warn {
            format!("音量增益 {next}%")
        } else {
            format!("音量 {next}%")
        };
        self.show_hud_typed(
            if warn { HudKind::Warning } else { HudKind::Volume },
            label,
            Some((next as f32 / 100.0).min(1.0)),
            warn,
        );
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

pub fn is_hwdec_effectively_active(hwdec_current: &str, requested_hwdec: bool) -> bool {
    let cur = hwdec_current.trim();
    if cur.is_empty() {
        return requested_hwdec;
    }
    !cur.eq_ignore_ascii_case("no")
        && !cur.eq_ignore_ascii_case("none")
        && !cur.eq_ignore_ascii_case("auto")
}

fn format_codec_badge(raw: &str, table: &[(&[&str], &str)], prefix_pcm: bool) -> Option<String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return None;
    }
    let low = trimmed.to_ascii_lowercase();
    for (needles, label) in table {
        if needles.iter().any(|n| low.contains(n)) {
            return Some((*label).to_string());
        }
    }
    if prefix_pcm && low.starts_with("pcm") {
        return Some("PCM".to_string());
    }
    let token = trimmed
        .split(|c: char| c.is_whitespace() || c == '(' || c == '/')
        .next()
        .unwrap_or("")
        .trim();
    (!token.is_empty()).then(|| token.chars().take(8).collect::<String>().to_ascii_uppercase())
}

pub fn format_video_codec_badge(raw: &str) -> Option<String> {
    const VIDEO_CODECS: &[(&[&str], &str)] = &[
        (&["h264", "avc"], "AVC"),
        (&["hevc", "h265"], "HEVC"),
        (&["av1", "libdav1d", "av01"], "AV1"),
        (&["vp9"], "VP9"),
        (&["vp8"], "VP8"),
        (&["mpeg2"], "MPEG2"),
        (&["mpeg4"], "MPEG4"),
        (&["vc1"], "VC1"),
        (&["prores"], "ProRes"),
        (&["dnxhd"], "DNxHD"),
        (&["mjpeg"], "MJPEG"),
    ];
    format_codec_badge(raw, VIDEO_CODECS, false)
}

pub fn format_audio_codec_badge(raw: &str) -> Option<String> {
    const AUDIO_CODECS: &[(&[&str], &str)] = &[
        (&["truehd"], "TrueHD"),
        (&["eac3", "ec-3"], "EAC3"),
        (&["ac3"], "AC3"),
        (&["dts"], "DTS"),
        (&["flac"], "FLAC"),
        (&["alac"], "ALAC"),
        (&["opus"], "OPUS"),
        (&["aac"], "AAC"),
        (&["mp3"], "MP3"),
        (&["vorbis"], "Vorbis"),
        (&["dsd"], "DSD"),
    ];
    format_codec_badge(raw, AUDIO_CODECS, true)
}

pub fn format_channel_layout_badge(channels: u8) -> Option<String> {
    match channels {
        0 => None,
        1 => Some("1.0".into()),
        2 => Some("2.0".into()),
        3 => Some("2.1".into()),
        4 => Some("4.0".into()),
        5 => Some("5.0".into()),
        6 => Some("5.1".into()),
        7 => Some("6.1".into()),
        8 => Some("7.1".into()),
        n => Some(format!("{n}ch")),
    }
}

pub(crate) fn build_specs_anchor_text(
    snapshot: &candy_core::state::PlaybackSnapshot,
    audio_meta: Option<&AudioMetadata>,
) -> String {
    let cert = &snapshot.certification;
    let kind = snapshot.media_kind;
    let media_path = snapshot.media_path.as_deref();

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
        let ext = media_path
            .and_then(|p| p.extension())
            .and_then(|e| e.to_str())
            .map(str::to_ascii_lowercase);
        let is_lossless = matches!(
            ext.as_deref(),
            Some("flac" | "alac" | "wav" | "aif" | "aiff" | "ape" | "wv" | "dsf" | "dff" | "tak" | "tta" | "pcm")
        );
        if is_lossless {
            return "Lossless".into();
        }
        if let Some(e) = ext.filter(|s| !s.is_empty() && s.len() <= 5) {
            return e.to_ascii_uppercase();
        }
        return "Audio".into();
    }

    let mut parts: Vec<String> = Vec::with_capacity(3);
    let v_badge = format_video_codec_badge(&snapshot.video_codec);
    let a_badge = format_audio_codec_badge(&snapshot.audio_codec);
    let ch_badge = format_channel_layout_badge(snapshot.audio_channels);
    if v_badge.is_some() || a_badge.is_some() {
        let hw = if is_hwdec_effectively_active(&snapshot.hwdec_current, snapshot.hwdec_active) {
            "H/W"
        } else {
            "S/W"
        };
        parts.push(hw.into());
        if let Some(v) = v_badge {
            parts.push(v);
        }
        match (a_badge, ch_badge) {
            (Some(a), Some(ch)) => parts.push(format!("{a} {ch}")),
            (Some(a), None) => parts.push(a),
            (None, Some(ch)) => parts.push(ch),
            (None, None) => {}
        }
        return parts.join(" · ");
    }

    "SDR".into()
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
    let total = if sec.is_finite() {
        sec.max(0.0).round() as u64
    } else {
        0
    };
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

/// Parse flexible timecode text (`HH:MM:SS`, `MM:SS`, or raw seconds) into finite non-negative seconds.
pub fn parse_timecode_input(raw: &str) -> Option<f64> {
    let s = raw.trim().replace('：', ":");
    if s.is_empty() {
        return None;
    }
    let parse_fin = |part: &str| part.trim().parse::<f64>().ok().filter(|v| v.is_finite());
    let parts: Vec<&str> = s.split(':').collect();
    let total = match parts.len() {
        1 => {
            let sec = parse_fin(parts[0])?;
            (sec >= 0.0).then_some(sec)?
        }
        2 => {
            let m = parse_fin(parts[0])?;
            let sec = parse_fin(parts[1])?;
            (m >= 0.0 && (0.0..60.0).contains(&sec)).then_some(m * 60.0 + sec)?
        }
        3 => {
            let h = parse_fin(parts[0])?;
            let m = parse_fin(parts[1])?;
            let sec = parse_fin(parts[2])?;
            (h >= 0.0 && (0.0..60.0).contains(&m) && (0.0..60.0).contains(&sec))
                .then_some(h * 3600.0 + m * 60.0 + sec)?
        }
        _ => return None,
    };
    total.is_finite().then_some(total)
}

pub(crate) fn unix_now() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs() as i64
}

fn build_single_playlist_item(p: &Path, p_str: String, group: &str, now: i64) -> PlaylistItem {
    let kind = match classify_path(p) {
        Some(ExtensionMediaRole::Audio) => MediaKind::Audio,
        _ => MediaKind::Video,
    };
    let meta = (kind == MediaKind::Audio)
        .then(|| read_audio_metadata(p))
        .flatten();
    PlaylistItem {
        path: p_str,
        title: file_name_str(p),
        folder_group: group.to_string(),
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
    }
}

