//! Recent history (200 LRU cap + date grouping) and per-file `media_state` (2,000 LRU cap).

use crate::state::media_state::MediaState;
use crate::state::{MediaKind, MediaOrigin};
use crate::storage::db::LibraryDb;
use crate::storage::search_fts;
use anyhow::Result;
use rusqlite::{OptionalExtension, params};
use serde::{Deserialize, Serialize};

pub const MAX_HISTORY_ITEMS: usize = 200;
pub const MAX_MEDIA_STATES: usize = 2_000;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum HistoryDateGroup {
    Today,
    Yesterday,
    ThisWeek,
    Earlier,
}

impl HistoryDateGroup {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Today => "今天",
            Self::Yesterday => "昨天",
            Self::ThisWeek => "本周",
            Self::Earlier => "更早",
        }
    }

    pub fn classify(item_unix: i64, now_unix: i64) -> Self {
        Self::classify_with_offset(item_unix, now_unix, 0)
    }

    pub fn classify_with_offset(item_unix: i64, now_unix: i64, tz_offset_sec: i64) -> Self {
        let now_day = now_unix.saturating_add(tz_offset_sec).div_euclid(86_400);
        let item_day = item_unix.saturating_add(tz_offset_sec).div_euclid(86_400);
        let diff_days = now_day.saturating_sub(item_day);
        match diff_days {
            ..=0 => Self::Today,
            1 => Self::Yesterday,
            2..=6 => Self::ThisWeek,
            _ => Self::Earlier,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct HistoryEntry {
    pub path: String,
    pub title: String,
    pub media_kind: MediaKind,
    pub origin: MediaOrigin,
    pub duration_sec: f64,
    pub progress_ratio: f32,
    pub format_tags: String,
    pub artist: String,
    pub album: String,
    pub last_played_at: i64,
}

pub struct HistoryRepo {
    db: LibraryDb,
}

impl HistoryRepo {
    pub fn new(db: LibraryDb) -> Self {
        Self { db }
    }

    pub fn upsert_history(&self, entry: &HistoryEntry) -> Result<()> {
        self.db.with_conn(|conn| {
            let tx = conn.transaction()?;
            {
                let mut stmt = tx.prepare_cached(
                    r#"
                    INSERT INTO history_items
                        (path, title, media_kind, origin, duration_sec, progress_ratio, format_tags, artist, album, last_played_at)
                    VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)
                    ON CONFLICT(path) DO UPDATE SET
                        title = excluded.title,
                        media_kind = excluded.media_kind,
                        origin = excluded.origin,
                        duration_sec = excluded.duration_sec,
                        progress_ratio = excluded.progress_ratio,
                        format_tags = excluded.format_tags,
                        artist = excluded.artist,
                        album = excluded.album,
                        last_played_at = excluded.last_played_at
                    "#,
                )?;
                stmt.execute(params![
                    entry.path,
                    entry.title,
                    entry.media_kind.as_db_str(),
                    entry.origin.as_db_str(),
                    entry.duration_sec,
                    f64::from(entry.progress_ratio),
                    entry.format_tags,
                    entry.artist,
                    entry.album,
                    entry.last_played_at,
                ])?;
            }
            search_fts::upsert_fts_tx(
                &tx,
                &entry.path,
                &entry.title,
                &entry.artist,
                &entry.album,
                &entry.format_tags,
                entry.origin,
            )?;

            // Only prune history + orphan FTS rows when history actually exceeds cap.
            let count: i64 = {
                let mut cnt = tx.prepare_cached("SELECT COUNT(*) FROM history_items")?;
                cnt.query_row([], |r| r.get(0))?
            };
            if count > MAX_HISTORY_ITEMS as i64 {
                let evicted: Vec<String> = {
                    let mut sel = tx.prepare_cached(
                        "SELECT path FROM history_items ORDER BY last_played_at DESC LIMIT -1 OFFSET ?1",
                    )?;
                    let rows = sel.query_map(params![MAX_HISTORY_ITEMS as i64], |r| r.get(0))?;
                    rows.collect::<rusqlite::Result<_>>()?
                };
                if !evicted.is_empty() {
                    let mut del = tx.prepare_cached("DELETE FROM history_items WHERE path = ?1")?;
                    for p in &evicted {
                        del.execute(params![p])?;
                    }
                    drop(del);
                    for p in &evicted {
                        search_fts::delete_fts_if_orphan_tx(&tx, p)?;
                    }
                }
            }
            tx.commit()?;
            Ok(())
        })
    }

    pub fn list_grouped(&self, now_unix: i64) -> Result<Vec<(HistoryDateGroup, Vec<HistoryEntry>)>> {
        self.list_grouped_with_offset(now_unix, 0)
    }

    pub fn list_grouped_with_offset(
        &self,
        now_unix: i64,
        tz_offset_sec: i64,
    ) -> Result<Vec<(HistoryDateGroup, Vec<HistoryEntry>)>> {
        let items = self.list_all()?;
        let mut buckets: [Vec<HistoryEntry>; 4] = Default::default();
        for item in items {
            let idx = match HistoryDateGroup::classify_with_offset(
                item.last_played_at,
                now_unix,
                tz_offset_sec,
            ) {
                HistoryDateGroup::Today => 0,
                HistoryDateGroup::Yesterday => 1,
                HistoryDateGroup::ThisWeek => 2,
                HistoryDateGroup::Earlier => 3,
            };
            buckets[idx].push(item);
        }
        const GROUPS: [HistoryDateGroup; 4] = [
            HistoryDateGroup::Today,
            HistoryDateGroup::Yesterday,
            HistoryDateGroup::ThisWeek,
            HistoryDateGroup::Earlier,
        ];
        Ok(GROUPS
            .into_iter()
            .zip(buckets)
            .filter(|(_, list)| !list.is_empty())
            .collect())
    }

    pub fn list_all(&self) -> Result<Vec<HistoryEntry>> {
        self.db.with_conn(|conn| {
            let mut stmt = conn.prepare_cached(
                "SELECT path, title, media_kind, origin, duration_sec, progress_ratio, format_tags, artist, album, last_played_at
                 FROM history_items ORDER BY last_played_at DESC",
            )?;
            let rows = stmt.query_map([], |row| {
                let kind_s = row.get_ref(2)?.as_str()?;
                let orig_s = row.get_ref(3)?.as_str()?;
                let ratio: f64 = row.get(5)?;
                Ok(HistoryEntry {
                    path: row.get(0)?,
                    title: row.get(1)?,
                    media_kind: MediaKind::from_db_str(kind_s, MediaKind::default()),
                    origin: MediaOrigin::from_db_str(orig_s),
                    duration_sec: row.get(4)?,
                    progress_ratio: ratio as f32,
                    format_tags: row.get(6)?,
                    artist: row.get(7)?,
                    album: row.get(8)?,
                    last_played_at: row.get(9)?,
                })
            })?;
            rows.collect::<rusqlite::Result<Vec<_>>>().map_err(Into::into)
        })
    }

    pub fn save_media_state(&self, mut state: MediaState) -> Result<()> {
        if !state.duration_sec.is_finite() || state.duration_sec < 0.0 {
            state.duration_sec = 0.0;
        }
        let was_completed = state.completed;
        let (norm_pos, norm_completed) =
            MediaState::normalize_resume(state.resume_position_sec, state.duration_sec);
        state.resume_position_sec = norm_pos;
        // Preserve `completed = true` when saving track/skip metadata on an already-finished item at position 0.
        state.completed = norm_completed || (was_completed && norm_pos == 0.0);

        self.db.with_conn(|conn| {
            let tx = conn.transaction()?;
            {
                let mut stmt = tx.prepare_cached(
                    r#"
                    INSERT INTO media_state
                        (path, file_size, head_hash, resume_position_sec, duration_sec, completed,
                         audio_track_id, primary_sub_id, secondary_sub_id, intro_skip_sec, outro_skip_sec,
                         play_count, last_played_unix)
                    VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13)
                    ON CONFLICT(path) DO UPDATE SET
                        file_size = excluded.file_size,
                        head_hash = excluded.head_hash,
                        resume_position_sec = excluded.resume_position_sec,
                        duration_sec = CASE
                            WHEN excluded.duration_sec > 0.1 THEN excluded.duration_sec
                            ELSE media_state.duration_sec
                        END,
                        completed = CASE
                            WHEN excluded.completed = 1 THEN 1
                            WHEN excluded.duration_sec <= 0.1 AND excluded.resume_position_sec = 0.0 THEN media_state.completed
                            ELSE excluded.completed
                        END,
                        audio_track_id = excluded.audio_track_id,
                        primary_sub_id = excluded.primary_sub_id,
                        secondary_sub_id = excluded.secondary_sub_id,
                        intro_skip_sec = excluded.intro_skip_sec,
                        outro_skip_sec = excluded.outro_skip_sec,
                        play_count = excluded.play_count,
                        last_played_unix = excluded.last_played_unix
                    "#,
                )?;
                stmt.execute(params![
                    state.path,
                    state.file_size as i64,
                    state.head_hash as i64,
                    state.resume_position_sec,
                    state.duration_sec,
                    i32::from(state.completed),
                    state.audio_track_id,
                    state.primary_sub_id,
                    state.secondary_sub_id,
                    state.intro_skip_sec,
                    state.outro_skip_sec,
                    i64::from(state.play_count),
                    state.last_played_unix,
                ])?;
            }
            let count: i64 = {
                let mut cnt = tx.prepare_cached("SELECT COUNT(*) FROM media_state")?;
                cnt.query_row([], |r| r.get(0))?
            };
            if count > MAX_MEDIA_STATES as i64 {
                let mut prune = tx.prepare_cached(
                    r#"
                    DELETE FROM media_state
                    WHERE path IN (
                        SELECT path FROM media_state
                        ORDER BY last_played_unix DESC
                        LIMIT -1 OFFSET ?1
                    )
                    "#,
                )?;
                prune.execute(params![MAX_MEDIA_STATES as i64])?;
            }
            tx.commit()?;
            Ok(())
        })
    }

    pub fn load_media_state(&self, path: &str) -> Result<Option<MediaState>> {
        self.db.with_conn(|conn| {
            let mut stmt = conn.prepare_cached(
                r#"
                SELECT path, file_size, head_hash, resume_position_sec, duration_sec, completed,
                       audio_track_id, primary_sub_id, secondary_sub_id, intro_skip_sec, outro_skip_sec,
                       play_count, last_played_unix
                FROM media_state WHERE path = ?1
                "#,
            )?;
            let item = stmt
                .query_row(params![path], |row| {
                    Ok(MediaState {
                        path: row.get(0)?,
                        file_size: row.get::<_, i64>(1)? as u64,
                        head_hash: row.get::<_, i64>(2)? as u64,
                        resume_position_sec: row.get(3)?,
                        duration_sec: row.get(4)?,
                        completed: row.get::<_, i32>(5)? != 0,
                        audio_track_id: row.get(6)?,
                        primary_sub_id: row.get(7)?,
                        secondary_sub_id: row.get(8)?,
                        intro_skip_sec: row.get(9)?,
                        outro_skip_sec: row.get(10)?,
                        play_count: row.get::<_, i64>(11)? as u32,
                        last_played_unix: row.get(12)?,
                    })
                })
                .optional()?;
            Ok(item)
        })
    }

    pub fn remove_entry(&self, path: &str) -> Result<bool> {
        self.db.with_conn(|conn| {
            let tx = conn.transaction()?;
            let removed_hist = {
                let mut stmt = tx.prepare_cached("DELETE FROM history_items WHERE path = ?1")?;
                stmt.execute(params![path])?
            };
            let removed_state = {
                let mut stmt = tx.prepare_cached("DELETE FROM media_state WHERE path = ?1")?;
                stmt.execute(params![path])?
            };
            search_fts::delete_fts_if_orphan_tx(&tx, path)?;
            tx.commit()?;
            Ok(removed_hist > 0 || removed_state > 0)
        })
    }

    pub fn clear_all(&self) -> Result<()> {
        self.db.with_conn(|conn| {
            let tx = conn.transaction()?;
            tx.execute_batch(
                "DELETE FROM history_items;
                 DELETE FROM media_state;",
            )?;
            search_fts::rebuild_fts_tx(&tx)?;
            tx.commit()?;
            Ok(())
        })
    }
}
