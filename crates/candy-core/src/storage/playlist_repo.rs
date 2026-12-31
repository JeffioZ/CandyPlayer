//! Playlist persistence (5,000 soft limit), folder grouping, invalid-item pruning, and O(log N) atomic Undo support.

use crate::state::{MediaKind, MediaOrigin};
use crate::storage::db::LibraryDb;
use crate::storage::search_fts;
use anyhow::Result;
use parking_lot::Mutex;
use rusqlite::{Connection, OptionalExtension, Row, params};
use serde::{Deserialize, Serialize};
use std::collections::HashSet;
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

enum UndoRecord {
    /// Surgical delta: `(original_sort_order, item)` for O(K log N) remove & restore.
    RemovedRows(Vec<(i64, PlaylistItem)>),
    FullSnapshot(Vec<PlaylistItem>),
}

pub struct PlaylistRepo {
    db: LibraryDb,
    undo_snapshot: Mutex<Option<UndoRecord>>,
}

fn map_playlist_row(row: &Row<'_>, col_offset: usize) -> rusqlite::Result<PlaylistItem> {
    let kind_s: String = row.get(col_offset + 3)?;
    let orig_s: String = row.get(col_offset + 4)?;
    Ok(PlaylistItem {
        path: row.get(col_offset)?,
        title: row.get(col_offset + 1)?,
        folder_group: row.get(col_offset + 2)?,
        media_kind: MediaKind::from_db_str(&kind_s, MediaKind::Video),
        origin: MediaOrigin::from_db_str(&orig_s),
        duration_sec: row.get(col_offset + 5)?,
        format_tags: row.get(col_offset + 6)?,
        artist: row.get(col_offset + 7)?,
        album: row.get(col_offset + 8)?,
        added_unix: row.get(col_offset + 9)?,
    })
}

const INSERT_SQL: &str = r#"
    INSERT OR REPLACE INTO playlist_items
        (sort_order, path, title, folder_group, media_kind, origin, duration_sec, format_tags, artist, album, added_unix)
    VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11)
"#;

impl PlaylistRepo {
    pub fn new(db: LibraryDb) -> Self {
        Self {
            db,
            undo_snapshot: Mutex::new(None),
        }
    }

    fn list_all_with_order(conn: &Connection) -> Result<Vec<(i64, PlaylistItem)>> {
        let mut stmt = conn.prepare_cached(
            "SELECT sort_order, path, title, folder_group, media_kind, origin, duration_sec, format_tags, artist, album, added_unix
             FROM playlist_items ORDER BY sort_order ASC",
        )?;
        let rows = stmt.query_map([], |row| Ok((row.get(0)?, map_playlist_row(row, 1)?)))?;
        rows.collect::<rusqlite::Result<Vec<_>>>().map_err(Into::into)
    }

    pub fn list_all(&self) -> Result<Vec<PlaylistItem>> {
        self.db.with_conn(|conn| {
            let mut stmt = conn.prepare_cached(
                "SELECT path, title, folder_group, media_kind, origin, duration_sec, format_tags, artist, album, added_unix
                 FROM playlist_items ORDER BY sort_order ASC",
            )?;
            let rows = stmt.query_map([], |row| map_playlist_row(row, 0))?;
            rows.collect::<rusqlite::Result<Vec<_>>>().map_err(Into::into)
        })
    }

    pub fn replace_all(&self, items: &[PlaylistItem]) -> Result<()> {
        let mut seen = HashSet::with_capacity(items.len().min(PLAYLIST_SOFT_LIMIT));
        let deduped: Vec<&PlaylistItem> = items
            .iter()
            .filter(|item| seen.insert(item.path.as_str()))
            .take(PLAYLIST_SOFT_LIMIT)
            .collect();
        self.db.with_conn(|conn| {
            let tx = conn.transaction()?;
            tx.execute("DELETE FROM playlist_items", [])?;
            {
                let mut ins = tx.prepare_cached(INSERT_SQL)?;
                for (idx, item) in deduped.iter().enumerate() {
                    ins.execute(params![
                        idx as i64,
                        item.path,
                        item.title,
                        item.folder_group,
                        item.media_kind.as_db_str(),
                        item.origin.as_db_str(),
                        item.duration_sec,
                        item.format_tags,
                        item.artist,
                        item.album,
                        item.added_unix,
                    ])?;
                }
            }
            search_fts::rebuild_fts_tx(&tx)?;
            tx.commit()?;
            Ok(())
        })
    }

    /// O(log N) single-path removal storing only the removed row delta for instant Undo.
    pub fn remove_with_undo(&self, target_path: &str) -> Result<bool> {
        let removed_row = self.db.with_conn(|conn| {
            let tx = conn.transaction()?;
            let found: Option<(i64, PlaylistItem)> = {
                let mut sel = tx.prepare_cached(
                    "SELECT sort_order, path, title, folder_group, media_kind, origin, duration_sec, format_tags, artist, album, added_unix
                     FROM playlist_items WHERE path = ?1",
                )?;
                sel.query_row(params![target_path], |row| {
                    Ok((row.get(0)?, map_playlist_row(row, 1)?))
                })
                .optional()?
            };
            let Some(row) = found else {
                return Ok(None);
            };
            {
                let mut del = tx.prepare_cached("DELETE FROM playlist_items WHERE path = ?1")?;
                del.execute(params![target_path])?;
            }
            search_fts::delete_fts_if_orphan_tx(&tx, target_path)?;
            tx.commit()?;
            Ok(Some(row))
        })?;

        if let Some(row) = removed_row {
            *self.undo_snapshot.lock() = Some(UndoRecord::RemovedRows(vec![row]));
            Ok(true)
        } else {
            Ok(false)
        }
    }

    /// Remove multiple selected paths atomically in O(K log N) while stashing only removed rows for Undo.
    pub fn remove_many_with_undo(&self, targets: &HashSet<String>) -> Result<usize> {
        if targets.is_empty() {
            return Ok(0);
        }
        let removed = self.db.with_conn(|conn| {
            let tx = conn.transaction()?;
            let mut rows = Vec::with_capacity(targets.len());
            {
                let mut sel = tx.prepare_cached(
                    "SELECT sort_order, path, title, folder_group, media_kind, origin, duration_sec, format_tags, artist, album, added_unix
                     FROM playlist_items WHERE path = ?1",
                )?;
                let mut del = tx.prepare_cached("DELETE FROM playlist_items WHERE path = ?1")?;
                for path in targets {
                    if let Some(row) = sel
                        .query_row(params![path], |r| Ok((r.get(0)?, map_playlist_row(r, 1)?)))
                        .optional()?
                    {
                        del.execute(params![path])?;
                        rows.push(row);
                    }
                }
            }
            for (_, item) in &rows {
                search_fts::delete_fts_if_orphan_tx(&tx, &item.path)?;
            }
            tx.commit()?;
            Ok(rows)
        })?;

        let count = removed.len();
        if count > 0 {
            *self.undo_snapshot.lock() = Some(UndoRecord::RemovedRows(removed));
        }
        Ok(count)
    }

    /// Clear the entire playlist while stashing previous state for `4.5s` / `Ctrl+Z` Undo Toast.
    pub fn clear_all_with_undo(&self) -> Result<usize> {
        let prev = self.db.with_conn(|conn| {
            let current = Self::list_all_with_order(conn)?;
            if current.is_empty() {
                return Ok(Vec::new());
            }
            let tx = conn.transaction()?;
            tx.execute("DELETE FROM playlist_items", [])?;
            search_fts::rebuild_fts_tx(&tx)?;
            tx.commit()?;
            Ok(current.into_iter().map(|(_, item)| item).collect())
        })?;
        let count = prev.len();
        if count > 0 {
            *self.undo_snapshot.lock() = Some(UndoRecord::FullSnapshot(prev));
        }
        Ok(count)
    }

    /// Remove all invalid local items while stashing removed rows for Undo Toast.
    pub fn prune_missing_with_undo(&self) -> Result<usize> {
        let removed = self.db.with_conn(|conn| {
            let current = Self::list_all_with_order(conn)?;
            let missing: Vec<(i64, PlaylistItem)> = current
                .into_iter()
                .filter(|(_, item)| item.is_missing_local())
                .collect();
            if missing.is_empty() {
                return Ok(Vec::new());
            }
            let tx = conn.transaction()?;
            {
                let mut del = tx.prepare_cached("DELETE FROM playlist_items WHERE path = ?1")?;
                for (_, item) in &missing {
                    del.execute(params![item.path])?;
                }
            }
            for (_, item) in &missing {
                search_fts::delete_fts_if_orphan_tx(&tx, &item.path)?;
            }
            tx.commit()?;
            Ok(missing)
        })?;
        let count = removed.len();
        if count > 0 {
            *self.undo_snapshot.lock() = Some(UndoRecord::RemovedRows(removed));
        }
        Ok(count)
    }

    /// Restore last destructive playlist action (`Ctrl+Z` / Undo button), retaining snapshot if restore fails.
    pub fn undo_last_removal(&self) -> Result<bool> {
        let mut guard = self.undo_snapshot.lock();
        let Some(record) = guard.as_ref() else {
            return Ok(false);
        };
        match record {
            UndoRecord::FullSnapshot(prev) => self.replace_all(prev)?,
            UndoRecord::RemovedRows(rows) => {
                self.db.with_conn(|conn| {
                    let tx = conn.transaction()?;
                    {
                        let mut ins = tx.prepare_cached(INSERT_SQL)?;
                        for (order, item) in rows {
                            ins.execute(params![
                                order,
                                item.path,
                                item.title,
                                item.folder_group,
                                item.media_kind.as_db_str(),
                                item.origin.as_db_str(),
                                item.duration_sec,
                                item.format_tags,
                                item.artist,
                                item.album,
                                item.added_unix,
                            ])?;
                        }
                    }
                    for (_, item) in rows {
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
                    tx.commit()?;
                    Ok(())
                })?;
            }
        }
        *guard = None;
        Ok(true)
    }
}
