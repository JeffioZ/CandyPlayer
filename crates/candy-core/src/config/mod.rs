//! Portable `data/` directory resolution and crash-safe atomic file writer.

pub mod keymaps;
pub mod settings;

use anyhow::{Context, Result};
use std::env;
use std::fs::{self, File};
use std::io::Write;
use std::path::{Path, PathBuf};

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
    {
        if let Some(local) = env::var_os("LOCALAPPDATA") {
            return PathBuf::from(local).join("CandyPlayer");
        }
    }
    #[cfg(target_os = "macos")]
    {
        if let Some(home) = env::var_os("HOME") {
            return PathBuf::from(home)
                .join("Library")
                .join("Application Support")
                .join("CandyPlayer");
        }
    }
    if let Some(xdg) = env::var_os("XDG_DATA_HOME") {
        return PathBuf::from(xdg).join("CandyPlayer");
    }
    env::temp_dir().join("CandyPlayer")
}

/// Crash-safe atomic write: write unique temporary sibling -> `sync_all()` -> atomic `fs::rename`.
pub fn atomic_write_bytes(target: &Path, bytes: &[u8]) -> Result<()> {
    use std::sync::atomic::{AtomicU64, Ordering};
    static COUNTER: AtomicU64 = AtomicU64::new(0);

    if let Some(parent) = target.parent() {
        fs::create_dir_all(parent)
            .with_context(|| format!("failed to create directory {}", parent.display()))?;
    }
    let pid = std::process::id();
    let seq = COUNTER.fetch_add(1, Ordering::Relaxed);
    let tmp_name = format!(
        ".{}.{}.{}.tmp",
        target
            .file_name()
            .and_then(|s| s.to_str())
            .unwrap_or("config"),
        pid,
        seq
    );
    let tmp_path = target.with_file_name(tmp_name);
    let write_res = (|| -> Result<()> {
        let mut file = File::create(&tmp_path)
            .with_context(|| format!("failed to create temp file {}", tmp_path.display()))?;
        file.write_all(bytes)?;
        file.sync_all()?;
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
