//! 200 MB disk LRU cache for keyframes, album art thumbnails, and MediaInfo reports (`mtime + size` validated).

use anyhow::{Result, bail};
use parking_lot::Mutex;
use std::fs;
use std::path::{Component, Path, PathBuf};
use std::sync::Arc;
use std::time::{SystemTime, UNIX_EPOCH};

pub const DEFAULT_CACHE_LIMIT_BYTES: u64 = 200 * 1024 * 1024;

#[derive(Debug, Clone)]
pub struct DiskLruCache {
    root: PathBuf,
    max_bytes: u64,
    io_lock: Arc<Mutex<()>>,
}

impl DiskLruCache {
    pub fn new(root: PathBuf, max_bytes: u64) -> Self {
        Self {
            root,
            max_bytes,
            io_lock: Arc::new(Mutex::new(())),
        }
    }

    pub fn with_default_limit(root: PathBuf) -> Self {
        Self::new(root, DEFAULT_CACHE_LIMIT_BYTES)
    }

    /// Build deterministic cache key incorporating source `path + mtime + size` so modified files auto-invalidate.
    pub fn make_key(namespace: &str, source_path: &Path, suffix: &str) -> String {
        let (size, mtime) = fs::metadata(source_path)
            .map(|m| {
                let sz = m.len();
                let ts = m
                    .modified()
                    .ok()
                    .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
                    .map(|d| d.as_secs())
                    .unwrap_or(0);
                (sz, ts)
            })
            .unwrap_or((0, 0));

        let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
        for b in source_path.to_string_lossy().as_bytes() {
            hash ^= u64::from(*b);
            hash = hash.wrapping_mul(0x0100_0000_01b3);
        }
        for b in size.to_le_bytes().into_iter().chain(mtime.to_le_bytes()) {
            hash ^= u64::from(b);
            hash = hash.wrapping_mul(0x0100_0000_01b3);
        }
        format!("{namespace}_{hash:016x}_{suffix}")
    }

    fn safe_entry_path(&self, key: &str) -> Option<PathBuf> {
        if key.is_empty() || key.contains(['/', '\\', '\0']) {
            return None;
        }
        let mut comps = Path::new(key).components();
        match (comps.next(), comps.next()) {
            (Some(Component::Normal(seg)), None) => Some(self.root.join(seg)),
            _ => None,
        }
    }

    pub fn get_path(&self, key: &str) -> Option<PathBuf> {
        let path = self.safe_entry_path(key)?;
        let _guard = self.io_lock.lock();
        if !path.is_file() {
            return None;
        }
        if let Ok(file) = fs::OpenOptions::new().write(true).open(&path) {
            let _ = file.set_modified(SystemTime::now());
        }
        Some(path)
    }

    pub fn get(&self, key: &str) -> Option<Vec<u8>> {
        let path = self.safe_entry_path(key)?;
        let _guard = self.io_lock.lock();
        let bytes = fs::read(&path).ok()?;
        // Touch mtime to record recent LRU access
        if let Ok(file) = fs::OpenOptions::new().write(true).open(&path) {
            let _ = file.set_modified(SystemTime::now());
        }
        Some(bytes)
    }

    pub fn put(&self, key: &str, data: &[u8]) -> Result<PathBuf> {
        let Some(path) = self.safe_entry_path(key) else {
            bail!("invalid cache key: {key:?}");
        };
        let _guard = self.io_lock.lock();
        fs::create_dir_all(&self.root)?;
        crate::config::atomic_write_bytes(&path, data)?;
        self.evict_if_needed(Some(&path))?;
        Ok(path)
    }

    pub fn total_bytes(&self) -> u64 {
        let Ok(entries) = fs::read_dir(&self.root) else {
            return 0;
        };
        entries
            .flatten()
            .filter_map(|e| e.metadata().ok())
            .filter(|m| m.is_file())
            .map(|m| m.len())
            .sum()
    }

    pub fn clear_all(&self) -> Result<u64> {
        let _guard = self.io_lock.lock();
        let freed = self.total_bytes();
        if self.root.exists() {
            for entry in fs::read_dir(&self.root)?.flatten() {
                if entry.path().is_file() {
                    let _ = fs::remove_file(entry.path());
                }
            }
        }
        Ok(freed)
    }

    fn evict_if_needed(&self, protect_path: Option<&Path>) -> Result<()> {
        let Ok(entries) = fs::read_dir(&self.root) else {
            return Ok(());
        };
        let mut files: Vec<(PathBuf, u64, SystemTime)> = Vec::new();
        let mut total = 0u64;
        for entry in entries.flatten() {
            if let Ok(meta) = entry.metadata()
                && meta.is_file()
            {
                let len = meta.len();
                let mtime = meta.modified().unwrap_or(UNIX_EPOCH);
                total += len;
                files.push((entry.path(), len, mtime));
            }
        }
        if total <= self.max_bytes {
            return Ok(());
        }
        files.sort_by_key(|(_, _, mtime)| *mtime);
        for (path, len, _) in files {
            if total <= self.max_bytes {
                break;
            }
            if protect_path.is_some_and(|p| p == path) {
                continue;
            }
            if fs::remove_file(&path).is_ok() {
                total = total.saturating_sub(len);
            }
        }
        Ok(())
    }
}
