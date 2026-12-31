//! Versioned SQLite schema migrations (`history_items`, `media_state`, `playlist_items`, `media_fts`, `media_fts_map`, `remote_bookmarks`).

use anyhow::Result;
use rusqlite::Connection;

pub const CURRENT_SCHEMA_VERSION: i32 = 3;

pub fn apply_migrations(conn: &mut Connection) -> Result<()> {
    let version: i32 = conn.query_row("PRAGMA user_version;", [], |row| row.get(0))?;

    if version < 1 {
        let tx = conn.transaction()?;
        tx.execute_batch(
            r#"
            CREATE TABLE IF NOT EXISTS history_items (
                path            TEXT PRIMARY KEY,
                title           TEXT NOT NULL,
                media_kind      TEXT NOT NULL,
                origin          TEXT NOT NULL,
                duration_sec    REAL NOT NULL DEFAULT 0.0,
                progress_ratio  REAL NOT NULL DEFAULT 0.0,
                format_tags     TEXT NOT NULL DEFAULT '',
                artist          TEXT NOT NULL DEFAULT '',
                album           TEXT NOT NULL DEFAULT '',
                last_played_at  INTEGER NOT NULL
            );
            CREATE INDEX IF NOT EXISTS idx_history_last_played
                ON history_items(last_played_at DESC);

            CREATE TABLE IF NOT EXISTS media_state (
                path                TEXT PRIMARY KEY,
                file_size           INTEGER NOT NULL DEFAULT 0,
                head_hash           INTEGER NOT NULL DEFAULT 0,
                resume_position_sec REAL NOT NULL DEFAULT 0.0,
                duration_sec        REAL NOT NULL DEFAULT 0.0,
                completed           INTEGER NOT NULL DEFAULT 0,
                audio_track_id      INTEGER,
                primary_sub_id      INTEGER,
                secondary_sub_id    INTEGER,
                intro_skip_sec      REAL,
                outro_skip_sec      REAL,
                play_count          INTEGER NOT NULL DEFAULT 0,
                last_played_unix    INTEGER NOT NULL DEFAULT 0
            );
            CREATE INDEX IF NOT EXISTS idx_media_state_lru
                ON media_state(last_played_unix DESC);

            CREATE TABLE IF NOT EXISTS playlist_items (
                id              INTEGER PRIMARY KEY AUTOINCREMENT,
                sort_order      INTEGER NOT NULL,
                path            TEXT NOT NULL UNIQUE,
                title           TEXT NOT NULL,
                folder_group    TEXT NOT NULL DEFAULT '',
                media_kind      TEXT NOT NULL,
                origin          TEXT NOT NULL,
                duration_sec    REAL NOT NULL DEFAULT 0.0,
                format_tags     TEXT NOT NULL DEFAULT '',
                artist          TEXT NOT NULL DEFAULT '',
                album           TEXT NOT NULL DEFAULT '',
                added_unix      INTEGER NOT NULL
            );
            CREATE INDEX IF NOT EXISTS idx_playlist_order
                ON playlist_items(sort_order ASC);

            CREATE VIRTUAL TABLE IF NOT EXISTS media_fts USING fts5(
                path UNINDEXED,
                title,
                artist,
                album,
                format_tags,
                origin_label,
                tokenize = 'unicode61'
            );
            "#,
        )?;
        tx.pragma_update(None, "user_version", 1)?;
        tx.commit()?;
    }

    if version < 2 {
        let tx = conn.transaction()?;
        tx.execute_batch(
            r#"
            CREATE TABLE IF NOT EXISTS remote_bookmarks (
                id          TEXT PRIMARY KEY,
                label       TEXT NOT NULL,
                protocol    TEXT NOT NULL,
                endpoint    TEXT NOT NULL,
                username    TEXT,
                created_at  INTEGER NOT NULL DEFAULT 0,
                last_used   INTEGER NOT NULL DEFAULT 0
            );
            CREATE INDEX IF NOT EXISTS idx_remote_bookmarks_last_used
                ON remote_bookmarks(last_used DESC);
            "#,
        )?;
        tx.pragma_update(None, "user_version", 2)?;
        tx.commit()?;
    }

    if version < 3 {
        let tx = conn.transaction()?;
        tx.execute_batch(
            r#"
            CREATE TABLE IF NOT EXISTS media_fts_map (
                path      TEXT PRIMARY KEY,
                fts_rowid INTEGER NOT NULL
            );
            INSERT OR REPLACE INTO media_fts_map (path, fts_rowid)
                SELECT path, rowid FROM media_fts;
            DELETE FROM media_fts
                WHERE rowid NOT IN (SELECT fts_rowid FROM media_fts_map);
            "#,
        )?;
        tx.pragma_update(None, "user_version", CURRENT_SCHEMA_VERSION)?;
        tx.commit()?;
    }

    Ok(())
}
