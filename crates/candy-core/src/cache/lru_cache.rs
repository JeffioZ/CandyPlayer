//! 200 MB disk LRU cache for keyframes, album art thumbnails, and MediaInfo reports (`mtime + size` validated).
//! Uses an in-memory LRU index so `put()` and `get()` run in O(1) without scanning the directory on every write.

use crate::util::{Fnv1a64, is_safe_single_segment};
use anyhow::{Result, bail};
use parking_lot::Mutex;
use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{SystemTime, UNIX_EPOCH};

pub const DEFAULT_CACHE_LIMIT_BYTES: u64 = 200 * 1024 * 1024;

#[derive(Debug, Default)]
struct LruState {
    initialized: bool,
    dir_created: bool,
    clock: u64,
    total_bytes: u64,
    /// `filename -> (size_bytes, last_access_tick)`
    entries: HashMap<String, (u64, u64)>,
}

impl LruState {
    fn ensure_loaded(&mut self, root: &Path) {
        if self.initialized {
            return;
        }
        self.initialized = true;
        self.entries.clear();
        self.total_bytes = 0;
        let Ok(read_dir) = fs::read_dir(root) else {
            return;
        };
        self.dir_created = true;
        let mut disk_entries: Vec<(String, u64, SystemTime)> = Vec::new();
        for entry in read_dir.flatten() {
            if let Ok(meta) = entry.metadata()
                && meta.is_file()
                && let Some(name) = entry.file_name().to_str()
            {
                let len = meta.len();
                let mtime = meta.modified().unwrap_or(UNIX_EPOCH);
                self.total_bytes = self.total_bytes.saturating_add(len);
                disk_entries.push((name.to_string(), len, mtime));
            }
        }
        // Assign monotonic ticks ordered by existing on-disk mtime so eviction respects LRU across restarts.
        disk_entries.sort_by_key(|(_, _, mt)| *mt);
        for (name, len, _) in disk_entries {
            self.clock += 1;
            self.entries.insert(name, (len, self.clock));
        }
    }

    fn touch(&mut self, key: &str, len: u64) {
        self.clock += 1;
        if let Some((old_len, tick)) = self.entries.get_mut(key) {
            self.total_bytes = self.total_bytes.saturating_sub(*old_len).saturating_add(len);
            *old_len = len;
            *tick = self.clock;
        } else {
            self.total_bytes = self.total_bytes.saturating_add(len);
            self.entries.insert(key.to_string(), (len, self.clock));
        }
    }
}

#[derive(Debug, Clone)]
pub struct DiskLruCache {
    root: PathBuf,
    max_bytes: u64,
    state: Arc<Mutex<LruState>>,
}

impl DiskLruCache {
    pub fn new(root: PathBuf, max_bytes: u64) -> Self {
        Self {
            root,
            max_bytes,
            state: Arc::new(Mutex::new(LruState::default())),
        }
    }

    pub fn with_default_limit(root: PathBuf) -> Self {
        Self::new(root, DEFAULT_CACHE_LIMIT_BYTES)
    }

    /// Build deterministic cache key incorporating source `path + mtime (ns) + size` so modified files auto-invalidate.
    pub fn make_key(namespace: &str, source_path: &Path, suffix: &str) -> String {
        let (size, mtime_ns) = fs::metadata(source_path)
            .map(|m| {
                let ts = m
                    .modified()
                    .ok()
                    .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
                    .map(|d| d.as_nanos())
                    .unwrap_or(0);
                (m.len(), ts)
            })
            .unwrap_or((0, 0));

        let mut h = Fnv1a64::default();
        h.update(source_path.to_string_lossy().as_bytes());
        h.update(&size.to_le_bytes());
        h.update(&mtime_ns.to_le_bytes());
        let clean_ns: String = namespace
            .chars()
            .filter(|c| c.is_ascii_alphanumeric() || *c == '_' || *c == '-')
            .collect();
        let clean_suf: String = suffix
            .chars()
            .filter(|c| c.is_ascii_alphanumeric() || matches!(*c, '_' | '-' | '.'))
            .collect();
        format!("{clean_ns}_{:016x}_{clean_suf}", h.finish())
    }

    fn safe_entry_path(&self, key: &str) -> Option<PathBuf> {
        is_safe_single_segment(key).then(|| self.root.join(key))
    }

    pub fn get_path(&self, key: &str) -> Option<PathBuf> {
        let path = self.safe_entry_path(key)?;
        let mut st = self.state.lock();
        if let Ok(meta) = fs::metadata(&path)
            && meta.is_file()
        {
            if st.initialized {
                st.touch(key, meta.len());
            }
            return Some(path);
        }
        if st.initialized
            && let Some((old_len, _)) = st.entries.remove(key)
        {
            st.total_bytes = st.total_bytes.saturating_sub(old_len);
        }
        None
    }

    pub fn get(&self, key: &str) -> Option<Vec<u8>> {
        let path = self.safe_entry_path(key)?;
        let mut st = self.state.lock();
        match fs::read(&path) {
            Ok(bytes) => {
                if st.initialized {
                    st.touch(key, bytes.len() as u64);
                }
                Some(bytes)
            }
            Err(_) => {
                if st.initialized
                    && let Some((old_len, _)) = st.entries.remove(key)
                {
                    st.total_bytes = st.total_bytes.saturating_sub(old_len);
                }
                None
            }
        }
    }

    pub fn put(&self, key: &str, data: &[u8]) -> Result<PathBuf> {
        let Some(path) = self.safe_entry_path(key) else {
            bail!("invalid cache key: {key:?}");
        };
        let mut st = self.state.lock();
        st.ensure_loaded(&self.root);
        if !st.dir_created {
            fs::create_dir_all(&self.root)?;
            st.dir_created = true;
        }
        // Ephemeral cache: atomic temp-file rename without costly fsync per thumbnail.
        crate::config::atomic_write_fast(&path, data)?;
        st.touch(key, data.len() as u64);
        if st.total_bytes > self.max_bytes {
            self.evict_locked(&mut st, key);
        }
        Ok(path)
    }

    pub fn total_bytes(&self) -> u64 {
        let mut st = self.state.lock();
        st.ensure_loaded(&self.root);
        st.total_bytes
    }

    pub fn clear_all(&self) -> Result<u64> {
        let mut st = self.state.lock();
        let mut freed = 0u64;
        if let Ok(read_dir) = fs::read_dir(&self.root) {
            for entry in read_dir.flatten() {
                let p = entry.path();
                if let Ok(meta) = entry.metadata()
                    && meta.is_file()
                    && fs::remove_file(&p).is_ok()
                {
                    freed = freed.saturating_add(meta.len());
                }
            }
        }
        st.entries.clear();
        st.total_bytes = 0;
        st.initialized = true;
        Ok(freed)
    }

    fn evict_locked(&self, st: &mut LruState, protect_key: &str) {
        let mut candidates: Vec<(String, u64, u64)> = st
            .entries
            .iter()
            .filter(|(k, _)| k.as_str() != protect_key)
            .map(|(k, &(len, tick))| (k.clone(), len, tick))
            .collect();
        candidates.sort_by_key(|(_, _, tick)| *tick);
        for (key, len, _) in candidates {
            if st.total_bytes <= self.max_bytes {
                break;
            }
            let p = self.root.join(&key);
            if fs::remove_file(&p).is_ok() || !p.exists() {
                st.entries.remove(&key);
                st.total_bytes = st.total_bytes.saturating_sub(len);
            }
        }
    }
}
