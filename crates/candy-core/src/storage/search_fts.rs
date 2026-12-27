//! Millisecond SQLite FTS5 quick search (`Ctrl+K`) over added local & NAS media only (never full-disk scan).

use crate::state::MediaOrigin;
use crate::storage::db::LibraryDb;
use anyhow::Result;
use rusqlite::{Transaction, params};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct QuickSearchHit {
    pub path: String,
    pub title: String,
    pub artist: String,
    pub album: String,
    pub format_tags: String,
    pub origin_label: String,
}

pub(crate) fn origin_label(origin: MediaOrigin) -> &'static str {
    match origin {
        MediaOrigin::Local => "本地",
        MediaOrigin::Nas => "NAS",
        MediaOrigin::Stream => "串流",
    }
}

pub(crate) fn upsert_fts_tx(
    tx: &Transaction<'_>,
    path: &str,
    title: &str,
    artist: &str,
    album: &str,
    format_tags: &str,
    origin: MediaOrigin,
) -> Result<()> {
    let origin_label = origin_label(origin);
    tx.execute("DELETE FROM media_fts WHERE path = ?1", params![path])?;
    tx.execute(
        "INSERT INTO media_fts (path, title, artist, album, format_tags, origin_label)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
        params![path, title, artist, album, format_tags, origin_label],
    )?;
    Ok(())
}

/// Rebuild `media_fts` from `playlist_items` + `history_items` in a single O(N) pass.
pub(crate) fn rebuild_fts_tx(tx: &Transaction<'_>) -> Result<()> {
    tx.execute("DELETE FROM media_fts", [])?;
    tx.execute(
        r#"
        INSERT INTO media_fts (path, title, artist, album, format_tags, origin_label)
        SELECT path, title, artist, album, format_tags,
               CASE origin
                   WHEN '"Nas"' THEN 'NAS'
                   WHEN '"Stream"' THEN '串流'
                   ELSE '本地'
               END
        FROM playlist_items
        UNION ALL
        SELECT h.path, h.title, h.artist, h.album, h.format_tags,
               CASE h.origin
                   WHEN '"Nas"' THEN 'NAS'
                   WHEN '"Stream"' THEN '串流'
                   ELSE '本地'
               END
        FROM history_items h
        WHERE h.path NOT IN (SELECT path FROM playlist_items)
        "#,
        [],
    )?;
    Ok(())
}

pub struct QuickSearchIndex {
    db: LibraryDb,
}

impl QuickSearchIndex {
    pub fn new(db: LibraryDb) -> Self {
        Self { db }
    }

    pub fn search(&self, raw_query: &str, limit: usize) -> Result<Vec<QuickSearchHit>> {
        let trimmed = raw_query.trim();
        self.db.with_conn(|conn| {
            if trimmed.is_empty() {
                let mut stmt = conn.prepare(
                    "SELECT path, title, artist, album, format_tags, origin_label
                     FROM media_fts LIMIT ?1",
                )?;
                let rows = stmt.query_map(params![limit as i64], map_hit_row)?;
                return Ok(rows.flatten().collect());
            }

            let fts_expr = build_fts_prefix_query(trimmed);
            if !fts_expr.is_empty()
                && let Ok(mut stmt) = conn.prepare(
                    "SELECT path, title, artist, album, format_tags, origin_label
                     FROM media_fts WHERE media_fts MATCH ?1 ORDER BY rank LIMIT ?2",
                )
                && let Ok(rows) = stmt.query_map(params![fts_expr, limit as i64], map_hit_row)
            {
                let hits: Vec<QuickSearchHit> = rows.flatten().collect();
                if !hits.is_empty() {
                    return Ok(hits);
                }
            }

            // Substring fallback for mid-token CJK / punctuation matches (e.g. "E02", "Atmos")
            let escaped = trimmed
                .replace('\\', "\\\\")
                .replace('%', "\\%")
                .replace('_', "\\_");
            let like = format!("%{escaped}%");
            let mut stmt = conn.prepare(
                "SELECT path, title, artist, album, format_tags, origin_label
                 FROM media_fts
                 WHERE title LIKE ?1 ESCAPE '\\'
                    OR artist LIKE ?1 ESCAPE '\\'
                    OR album LIKE ?1 ESCAPE '\\'
                    OR format_tags LIKE ?1 ESCAPE '\\'
                 LIMIT ?2",
            )?;
            let rows = stmt.query_map(params![like, limit as i64], map_hit_row)?;
            Ok(rows.flatten().collect())
        })
    }
}

fn map_hit_row(row: &rusqlite::Row<'_>) -> rusqlite::Result<QuickSearchHit> {
    Ok(QuickSearchHit {
        path: row.get(0)?,
        title: row.get(1)?,
        artist: row.get(2)?,
        album: row.get(3)?,
        format_tags: row.get(4)?,
        origin_label: row.get(5)?,
    })
}

fn build_fts_prefix_query(input: &str) -> String {
    input
        .split_whitespace()
        .map(|tok| {
            tok.chars()
                .filter(|c| c.is_alphanumeric() || *c == '_' || *c == '-')
                .collect::<String>()
        })
        .filter(|tok| !tok.is_empty())
        .map(|tok| format!("\"{tok}\"*"))
        .collect::<Vec<_>>()
        .join(" AND ")
}
