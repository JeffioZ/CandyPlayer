//! Millisecond SQLite FTS5 quick search (`Ctrl+K`) over added local & NAS media only (never full-disk scan).

use crate::state::MediaOrigin;
use crate::storage::db::LibraryDb;
use anyhow::Result;
use rusqlite::{OptionalExtension, Transaction, params};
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

/// O(log N) single-path FTS5 upsert using `media_fts_map` rowid lookup (never scans `media_fts`).
pub(crate) fn upsert_fts_tx(
    tx: &Transaction<'_>,
    path: &str,
    title: &str,
    artist: &str,
    album: &str,
    format_tags: &str,
    origin: MediaOrigin,
) -> Result<()> {
    delete_fts_path_tx(tx, path)?;
    let origin_label = origin_label(origin);
    {
        let mut ins = tx.prepare_cached(
            "INSERT INTO media_fts (path, title, artist, album, format_tags, origin_label)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
        )?;
        ins.execute(params![path, title, artist, album, format_tags, origin_label])?;
    }
    let rowid = tx.last_insert_rowid();
    {
        let mut map_ins = tx.prepare_cached(
            "INSERT OR REPLACE INTO media_fts_map (path, fts_rowid) VALUES (?1, ?2)",
        )?;
        map_ins.execute(params![path, rowid])?;
    }
    Ok(())
}

/// O(log N) single-path FTS5 removal via `media_fts_map`.
pub(crate) fn delete_fts_path_tx(tx: &Transaction<'_>, path: &str) -> Result<()> {
    let existing: Option<i64> = {
        let mut sel =
            tx.prepare_cached("SELECT fts_rowid FROM media_fts_map WHERE path = ?1")?;
        sel.query_row(params![path], |r| r.get(0)).optional()?
    };
    if let Some(rowid) = existing {
        let mut del_fts = tx.prepare_cached("DELETE FROM media_fts WHERE rowid = ?1")?;
        del_fts.execute(params![rowid])?;
        let mut del_map = tx.prepare_cached("DELETE FROM media_fts_map WHERE path = ?1")?;
        del_map.execute(params![path])?;
    }
    Ok(())
}

/// Remove `path` from FTS5 only if it does not exist in either `playlist_items` or `history_items`.
pub(crate) fn delete_fts_if_orphan_tx(tx: &Transaction<'_>, path: &str) -> Result<()> {
    let still_present: bool = {
        let mut stmt = tx.prepare_cached(
            "SELECT EXISTS(SELECT 1 FROM playlist_items WHERE path = ?1)
                 OR EXISTS(SELECT 1 FROM history_items WHERE path = ?1)",
        )?;
        stmt.query_row(params![path], |r| r.get::<_, i32>(0))? != 0
    };
    if !still_present {
        delete_fts_path_tx(tx, path)?;
    }
    Ok(())
}

/// Rebuild `media_fts` and `media_fts_map` from `playlist_items` + `history_items` in a single O(N) pass.
pub(crate) fn rebuild_fts_tx(tx: &Transaction<'_>) -> Result<()> {
    tx.execute_batch(
        r#"
        DELETE FROM media_fts;
        DELETE FROM media_fts_map;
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
        WHERE h.path NOT IN (SELECT path FROM playlist_items);
        INSERT OR REPLACE INTO media_fts_map (path, fts_rowid)
        SELECT path, rowid FROM media_fts;
        "#,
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
                let mut stmt = conn.prepare_cached(
                    "SELECT path, title, artist, album, format_tags, origin_label
                     FROM media_fts LIMIT ?1",
                )?;
                let rows = stmt.query_map(params![limit as i64], map_hit_row)?;
                return rows.collect::<rusqlite::Result<Vec<_>>>().map_err(Into::into);
            }

            let fts_expr = build_fts_prefix_query(trimmed);
            if !fts_expr.is_empty() {
                let mut stmt = conn.prepare_cached(
                    "SELECT path, title, artist, album, format_tags, origin_label
                     FROM media_fts WHERE media_fts MATCH ?1 ORDER BY rank LIMIT ?2",
                )?;
                if let Ok(rows) = stmt.query_map(params![fts_expr, limit as i64], map_hit_row) {
                    let hits: Vec<QuickSearchHit> = rows.collect::<rusqlite::Result<_>>()?;
                    if !hits.is_empty() {
                        return Ok(hits);
                    }
                }
            }

            // Multi-word substring fallback for mid-token CJK / punctuation matches across all columns.
            let tokens: Vec<String> = trimmed
                .split_whitespace()
                .take(8)
                .map(|t| {
                    let escaped = t
                        .replace('\\', "\\\\")
                        .replace('%', "\\%")
                        .replace('_', "\\_");
                    format!("%{escaped}%")
                })
                .collect();
            let mut sql = String::from(
                "SELECT path, title, artist, album, format_tags, origin_label FROM media_fts WHERE ",
            );
            for i in 0..tokens.len() {
                if i > 0 {
                    sql.push_str(" AND ");
                }
                let p = i + 1;
                sql.push_str(&format!(
                    "(title LIKE ?{p} ESCAPE '\\' OR artist LIKE ?{p} ESCAPE '\\' \
                      OR album LIKE ?{p} ESCAPE '\\' OR format_tags LIKE ?{p} ESCAPE '\\' \
                      OR origin_label LIKE ?{p} ESCAPE '\\')"
                ));
            }
            let limit_param = tokens.len() + 1;
            sql.push_str(&format!(" LIMIT ?{limit_param}"));

            let limit_val = limit as i64;
            let mut dyn_params: Vec<&dyn rusqlite::ToSql> = Vec::with_capacity(tokens.len() + 1);
            for t in &tokens {
                dyn_params.push(t);
            }
            dyn_params.push(&limit_val);

            let mut stmt = conn.prepare_cached(&sql)?;
            let rows = stmt.query_map(dyn_params.as_slice(), map_hit_row)?;
            rows.collect::<rusqlite::Result<Vec<_>>>().map_err(Into::into)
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
        .filter(|tok| tok.chars().any(char::is_alphanumeric))
        .map(|tok| format!("\"{tok}\"*"))
        .collect::<Vec<_>>()
        .join(" AND ")
}
