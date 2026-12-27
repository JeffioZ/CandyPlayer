//! Playlist persistence (5,000 soft limit), folder grouping, invalid-item pruning, and Undo support.

use crate::state::{MediaKind, MediaOrigin};
use crate::storage::db::LibraryDb;
use crate::storage::search_fts;
use anyhow::Result;
use parking_lot::Mutex;
use rusqlite::params;
use serde::{Deserialize, Serialize};
use std::path::Path;

pub const PLAYLIST_SOFT_LIMIT: usize = 5_000;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PlaylistItem {
    pub path: String,
    pub title: String,
    pub folder_group: String,
    pub media_kind: MediaKind,
    pub origin: MediaOrigin,
    pub duration_sec: f64,
    pub format_tags: String,
    pub artist: String,
    pub album: String,
    pub added_unix: i64,
}

impl PlaylistItem {
    pub fn is_missing_local(&self) -> bool {
        self.origin == MediaOrigin::Local && !Path::new(&self.path).exists()
    }
}

pub struct PlaylistRepo {
    db: LibraryDb,
    undo_snapshot: Mutex<Option<Vec<PlaylistItem>>>,
}

impl PlaylistRepo {
    pub fn new(db: LibraryDb) -> Self {
        Self {
            db,
            undo_snapshot: Mutex::new(None),
        }
    }

    pub fn list_all(&self) -> Result<Vec<PlaylistItem>> {
        self.db.with_conn(|conn| {
            let mut stmt = conn.prepare(
                "SELECT path, title, folder_group, media_kind, origin, duration_sec, format_tags, artist, album, added_unix
                 FROM playlist_items ORDER BY sort_order ASC",
            )?;
            let rows = stmt.query_map([], |row| {
                let kind_s: String = row.get(3)?;
                let orig_s: String = row.get(4)?;
                Ok(PlaylistItem {
                    path: row.get(0)?,
                    title: row.get(1)?,
                    folder_group: row.get(2)?,
                    media_kind: serde_json::from_str(&kind_s).unwrap_or(MediaKind::Video),
                    origin: serde_json::from_str(&orig_s).unwrap_or(MediaOrigin::Local),
                    duration_sec: row.get(5)?,
                    format_tags: row.get(6)?,
                    artist: row.get(7)?,
                    album: row.get(8)?,
                    added_unix: row.get(9)?,
                })
            })?;
            Ok(rows.flatten().collect())
        })
    }

    pub fn replace_all(&self, items: &[PlaylistItem]) -> Result<()> {
        let mut seen = std::collections::HashSet::with_capacity(items.len().min(PLAYLIST_SOFT_LIMIT));
        let deduped: Vec<&PlaylistItem> = items
            .iter()
            .filter(|item| seen.insert(item.path.as_str()))
            .take(PLAYLIST_SOFT_LIMIT)
            .collect();
        self.db.with_conn(|conn| {
            let tx = conn.transaction()?;
            tx.execute("DELETE FROM playlist_items", [])?;
            for (idx, item) in deduped.iter().enumerate() {
                tx.execute(
                    r#"
                    INSERT OR REPLACE INTO playlist_items
                        (sort_order, path, title, folder_group, media_kind, origin, duration_sec, format_tags, artist, album, added_unix)
                    VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11)
                    "#,
                    params![
                        idx as i64,
                        item.path,
                        item.title,
                        item.folder_group,
                        serde_json::to_string(&item.media_kind)?,
                        serde_json::to_string(&item.origin)?,
                        item.duration_sec,
                        item.format_tags,
                        item.artist,
                        item.album,
                        item.added_unix,
                    ],
                )?;
                search_fts::upsert_fts_tx(
                    &tx,
                    &item.path,
                    &item.title,
                    &item.artist,
                    &item.album,
                    &item.format_tags,
                    item.origin,
                )?;
            }
            // Remove orphaned FTS entries that belong to neither playlist nor history
            tx.execute(
                "DELETE FROM media_fts
                 WHERE path NOT IN (SELECT path FROM playlist_items)
                   AND path NOT IN (SELECT path FROM history_items)",
                [],
            )?;
            tx.commit()?;
            Ok(())
        })
    }

    /// Remove a single path while stashing previous state for `4.5s` / `Ctrl+Z` Undo Toast.
    pub fn remove_with_undo(&self, target_path: &str) -> Result<bool> {
        let current = self.list_all()?;
        let next: Vec<PlaylistItem> = current
            .iter()
            .filter(|i| i.path != target_path)
            .cloned()
            .collect();
        if next.len() == current.len() {
            return Ok(false);
        }
        *self.undo_snapshot.lock() = Some(current);
        self.replace_all(&next)?;
        Ok(true)
    }

    /// Remove multiple selected paths atomically while stashing previous state for `4.5s` / `Ctrl+Z` Undo Toast.
    pub fn remove_many_with_undo(&self, targets: &std::collections::HashSet<String>) -> Result<usize> {
        if targets.is_empty() {
            return Ok(0);
        }
        let current = self.list_all()?;
        let next: Vec<PlaylistItem> = current
            .iter()
            .filter(|i| !targets.contains(&i.path))
            .cloned()
            .collect();
        let removed = current.len().saturating_sub(next.len());
        if removed > 0 {
            *self.undo_snapshot.lock() = Some(current);
            self.replace_all(&next)?;
        }
        Ok(removed)
    }

    /// Clear the entire playlist while stashing previous state for `4.5s` / `Ctrl+Z` Undo Toast.
    pub fn clear_all_with_undo(&self) -> Result<usize> {
        let current = self.list_all()?;
        let removed = current.len();
        if removed > 0 {
            *self.undo_snapshot.lock() = Some(current);
            self.replace_all(&[])?;
        }
        Ok(removed)
    }

    /// Remove all invalid local items while stashing previous state for Undo Toast.
    pub fn prune_missing_with_undo(&self) -> Result<usize> {
        let current = self.list_all()?;
        let next: Vec<PlaylistItem> = current
            .iter()
            .filter(|i| !i.is_missing_local())
            .cloned()
            .collect();
        let removed = current.len().saturating_sub(next.len());
        if removed > 0 {
            *self.undo_snapshot.lock() = Some(current);
            self.replace_all(&next)?;
        }
        Ok(removed)
    }

    /// Restore last destructive playlist action (`Ctrl+Z` / Undo button).
    pub fn undo_last_removal(&self) -> Result<bool> {
        let Some(prev) = self.undo_snapshot.lock().take() else {
            return Ok(false);
        };
        self.replace_all(&prev)?;
        Ok(true)
    }
}
