//! Portable `data/` directory resolution, TOML backup loader, and crash-safe atomic file writers.

pub mod keymaps;
pub mod settings;

use anyhow::{Context, Result};
use serde::de::DeserializeOwned;
use std::env;
use std::fs::{self, File};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

#[derive(Debug, Clone)]
pub struct DataPaths {
    pub root: PathBuf,
    pub is_portable: bool,
    pub config_toml: PathBuf,
    pub keymaps_toml: PathBuf,
    pub engine_conf: PathBuf,
    pub library_db: PathBuf,
    pub cache_dir: PathBuf,
    pub logs_dir: PathBuf,
}

impl DataPaths {
    /// Detect portable `exe_dir/data/` mode first; otherwise fall back to OS standard app-data dir.
    pub fn resolve() -> Self {
        if let Ok(exe) = env::current_exe()
            && let Some(exe_dir) = exe.parent()
        {
            let portable_dir = exe_dir.join("data");
            if portable_dir.is_dir() {
                return Self::from_root(portable_dir, true);
            }
        }
        Self::from_root(default_os_app_data_dir(), false)
    }

    pub fn from_root(root: PathBuf, is_portable: bool) -> Self {
        Self {
            config_toml: root.join("config.toml"),
            keymaps_toml: root.join("keymaps.toml"),
            engine_conf: root.join("engine.conf"),
            library_db: root.join("library.db"),
            cache_dir: root.join("cache"),
            logs_dir: root.join("logs"),
            root,
            is_portable,
        }
    }
}

fn default_os_app_data_dir() -> PathBuf {
    #[cfg(target_os = "windows")]
    if let Some(local) = env::var_os("LOCALAPPDATA") {
        return PathBuf::from(local).join("CandyPlayer");
    }
    #[cfg(target_os = "macos")]
    if let Some(home) = env::var_os("HOME") {
        return PathBuf::from(home)
            .join("Library")
            .join("Application Support")
            .join("CandyPlayer");
    }
    if let Some(xdg) = env::var_os("XDG_DATA_HOME")
        && !xdg.is_empty()
    {
        return PathBuf::from(xdg).join("CandyPlayer");
    }
    if let Some(home) = env::var_os("HOME")
        && !home.is_empty()
    {
        return PathBuf::from(home)
            .join(".local")
            .join("share")
            .join("CandyPlayer");
    }
    env::temp_dir().join("CandyPlayer")
}

/// Shared resilient TOML loader: backs up corrupt files to `.toml.bak` and falls back to `T::default()`.
pub(crate) fn load_toml_or_backup_default<T: DeserializeOwned + Default>(path: &Path, label: &str) -> T {
    let Ok(raw) = fs::read_to_string(path) else {
        return T::default();
    };
    match toml::from_str(&raw) {
        Ok(val) => val,
        Err(err) => {
            tracing::warn!(
                "Failed to parse {label} ({}): {err}; backing up corrupt file",
                path.display()
            );
            let _ = fs::copy(path, path.with_extension("toml.bak"));
            T::default()
        }
    }
}

fn atomic_write_impl(target: &Path, bytes: &[u8], fsync: bool) -> Result<()> {
    static COUNTER: AtomicU64 = AtomicU64::new(0);

    if let Some(parent) = target.parent()
        && !parent.as_os_str().is_empty()
    {
        fs::create_dir_all(parent)
            .with_context(|| format!("failed to create directory {}", parent.display()))?;
    }
    let tmp_name = format!(
        ".{}.{}.{}.tmp",
        target.file_name().and_then(|s| s.to_str()).unwrap_or("config"),
        std::process::id(),
        COUNTER.fetch_add(1, Ordering::Relaxed)
    );
    let tmp_path = target.with_file_name(tmp_name);
    let write_res = (|| -> Result<()> {
        let mut file = File::create(&tmp_path)
            .with_context(|| format!("failed to create temp file {}", tmp_path.display()))?;
        file.write_all(bytes)?;
        if fsync {
            file.sync_all()?;
        }
        Ok(())
    })();
    if let Err(err) = write_res {
        let _ = fs::remove_file(&tmp_path);
        return Err(err);
    }
    if let Err(err) = fs::rename(&tmp_path, target) {
        let _ = fs::remove_file(&tmp_path);
        return Err(err).with_context(|| format!("failed to atomically replace {}", target.display()));
    }
    Ok(())
}

/// Crash-safe atomic write: write unique temporary sibling -> `sync_all()` -> atomic `fs::rename`.
pub fn atomic_write_bytes(target: &Path, bytes: &[u8]) -> Result<()> {
    atomic_write_impl(target, bytes, true)
}

/// Atomic write without `fsync` for ephemeral derived cache entries (thumbnails, album covers).
pub(crate) fn atomic_write_fast(target: &Path, bytes: &[u8]) -> Result<()> {
    atomic_write_impl(target, bytes, false)
}
