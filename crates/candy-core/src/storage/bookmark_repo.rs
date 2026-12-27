//! Persistent CRUD repository for remote/NAS bookmarks (credentials live strictly in OS Keychain / Credential Manager).

use crate::storage::db::LibraryDb;
use anyhow::Result;
use rusqlite::params;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct StoredRemoteBookmark {
    pub id: String,
    pub label: String,
    pub protocol: String,
    pub endpoint: String,
    pub username: Option<String>,
    pub created_at: i64,
    pub last_used: i64,
}

impl LibraryDb {
    pub fn upsert_remote_bookmark(&self, bookmark: &StoredRemoteBookmark) -> Result<()> {
        self.with_conn(|conn| {
            conn.execute(
                r#"
                INSERT INTO remote_bookmarks (id, label, protocol, endpoint, username, created_at, last_used)
                VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)
                ON CONFLICT(id) DO UPDATE SET
                    label = excluded.label,
                    protocol = excluded.protocol,
                    endpoint = excluded.endpoint,
                    username = excluded.username,
                    last_used = excluded.last_used
                "#,
                params![
                    bookmark.id,
                    bookmark.label,
                    bookmark.protocol,
                    bookmark.endpoint,
                    bookmark.username,
                    bookmark.created_at,
                    bookmark.last_used,
                ],
            )?;
            Ok(())
        })
    }

    pub fn list_remote_bookmarks(&self) -> Result<Vec<StoredRemoteBookmark>> {
        self.with_conn(|conn| {
            let mut stmt = conn.prepare(
                "SELECT id, label, protocol, endpoint, username, created_at, last_used \
                 FROM remote_bookmarks ORDER BY last_used DESC, label ASC",
            )?;
            let rows = stmt.query_map([], |row| {
                Ok(StoredRemoteBookmark {
                    id: row.get(0)?,
                    label: row.get(1)?,
                    protocol: row.get(2)?,
                    endpoint: row.get(3)?,
                    username: row.get(4)?,
                    created_at: row.get(5)?,
                    last_used: row.get(6)?,
                })
            })?;
            let mut out = Vec::new();
            for row in rows {
                out.push(row?);
            }
            Ok(out)
        })
    }

    pub fn delete_remote_bookmark(&self, id: &str) -> Result<bool> {
        self.with_conn(|conn| {
            let affected = conn.execute("DELETE FROM remote_bookmarks WHERE id = ?1", params![id])?;
            Ok(affected > 0)
        })
    }

    pub fn touch_remote_bookmark(&self, id: &str, unix_ts: i64) -> Result<()> {
        self.with_conn(|conn| {
            conn.execute(
                "UPDATE remote_bookmarks SET last_used = ?2 WHERE id = ?1",
                params![id, unix_ts],
            )?;
            Ok(())
        })
    }
}
