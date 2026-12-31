//! SQLite WAL database initialization, `quick_check` integrity verification, and corrupt-DB self-healing.

use crate::storage::migrations::apply_migrations;
use anyhow::Result;
use parking_lot::Mutex;
use rusqlite::{Connection, ErrorCode};
use std::ffi::OsString;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{SystemTime, UNIX_EPOCH};

#[derive(Clone)]
pub struct LibraryDb {
    conn: Arc<Mutex<Connection>>,
    path: Option<PathBuf>,
    recovered_from_corruption: bool,
}

impl LibraryDb {
    /// Open SQLite database with WAL + `synchronous=NORMAL`. Automatically backs up & rebuilds if corrupted.
    pub fn open(path: &Path) -> Result<Self> {
        if let Some(parent) = path.parent()
            && !parent.as_os_str().is_empty()
        {
            fs::create_dir_all(parent)?;
        }

        match Self::try_open_healthy(path) {
            Ok(conn) => Ok(Self {
                conn: Arc::new(Mutex::new(conn)),
                path: Some(path.to_path_buf()),
                recovered_from_corruption: false,
            }),
            Err(err) if is_sqlite_corruption(&err) => {
                tracing::warn!("SQLite integrity check failed ({err}), backing up and self-healing");
                backup_corrupt_files(path);
                let conn = Self::try_open_healthy(path)?;
                Ok(Self {
                    conn: Arc::new(Mutex::new(conn)),
                    path: Some(path.to_path_buf()),
                    recovered_from_corruption: true,
                })
            }
            Err(err) => Err(err),
        }
    }

    pub fn open_in_memory() -> Result<Self> {
        let mut conn = Connection::open_in_memory()?;
        conn.pragma_update(None, "foreign_keys", "ON")?;
        conn.pragma_update(None, "temp_store", "MEMORY")?;
        apply_migrations(&mut conn)?;
        Ok(Self {
            conn: Arc::new(Mutex::new(conn)),
            path: None,
            recovered_from_corruption: false,
        })
    }

    fn try_open_healthy(path: &Path) -> Result<Connection> {
        let existed = fs::metadata(path).is_ok_and(|m| m.len() > 0);
        if existed {
            use std::io::Read;
            let mut hdr = [0u8; 16];
            let valid_magic = fs::File::open(path)
                .and_then(|mut f| f.read_exact(&mut hdr))
                .is_ok()
                && &hdr == b"SQLite format 3\0";
            if !valid_magic {
                anyhow::bail!("SQLite quick_check reported: invalid SQLite file header");
            }
        }
        let wal_dirty = append_path_suffix(path, "-wal")
            .metadata()
            .is_ok_and(|m| m.len() > 0);
        let mut conn = Connection::open(path)?;
        conn.pragma_update(None, "busy_timeout", 5_000)?;
        conn.pragma_update(None, "journal_mode", "WAL")?;
        conn.pragma_update(None, "synchronous", "NORMAL")?;
        conn.pragma_update(None, "foreign_keys", "ON")?;
        conn.pragma_update(None, "temp_store", "MEMORY")?;
        conn.pragma_update(None, "cache_size", -16_000)?;

        if existed && (wal_dirty || fs::metadata(path).is_ok_and(|m| m.len() < 4096)) {
            let check: String = conn.query_row("PRAGMA quick_check(1);", [], |r| r.get(0))?;
            if !check.eq_ignore_ascii_case("ok") {
                anyhow::bail!("SQLite quick_check reported: {check}");
            }
        } else if existed {
            let _: i64 = conn.query_row("PRAGMA schema_version;", [], |r| r.get(0))?;
        }
        apply_migrations(&mut conn)?;
        Ok(conn)
    }

    pub fn with_conn<T>(&self, f: impl FnOnce(&mut Connection) -> Result<T>) -> Result<T> {
        let mut guard = self.conn.lock();
        f(&mut guard)
    }

    pub fn recovered_from_corruption(&self) -> bool {
        self.recovered_from_corruption
    }

    pub fn path(&self) -> Option<&Path> {
        self.path.as_deref()
    }
}

fn append_path_suffix(path: &Path, suffix: &str) -> PathBuf {
    let mut os = OsString::from(path.as_os_str());
    os.push(suffix);
    PathBuf::from(os)
}

fn is_sqlite_corruption(err: &anyhow::Error) -> bool {
    if err.to_string().contains("SQLite quick_check reported:") {
        return true;
    }
    err.chain().any(|cause| {
        cause
            .downcast_ref::<rusqlite::Error>()
            .and_then(|e| e.sqlite_error_code())
            .is_some_and(|code| {
                matches!(code, ErrorCode::DatabaseCorrupt | ErrorCode::NotADatabase)
            })
    })
}

fn backup_corrupt_files(path: &Path) {
    let ts = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs();
    for suffix in ["", "-wal", "-shm"] {
        let candidate = append_path_suffix(path, suffix);
        if candidate.exists() {
            let backup = append_path_suffix(&candidate, &format!(".corrupt.{ts}"));
            let _ = fs::rename(&candidate, backup).or_else(|_| fs::remove_file(&candidate));
        }
    }
}
