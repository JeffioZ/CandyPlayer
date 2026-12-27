//! Blu-ray (`BDMV/` / `.bdmv` / `.mpls` / `.iso`) & DVD (`VIDEO_TS/` / `.ifo`) main-feature detection.

use serde::{Deserialize, Serialize};
use std::fs;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct BlurayTitleInfo {
    pub mpls_name: String,
    pub index: u32,
    pub estimated_size_bytes: u64,
}

/// Detect whether `path` is a Blu-ray (`BDMV/` / `.iso`) or DVD (`VIDEO_TS/` / `.ifo`) target and format mpv URI.
pub fn resolve_media_open_target(path: &Path) -> String {
    if let Some(bd_root) = detect_bdmv_root(path) {
        return format!("bd://longest/{}", bd_root.to_string_lossy());
    }
    if let Some(dvd_root) = detect_dvd_root(path) {
        return format!("dvd://longest/{}", dvd_root.to_string_lossy());
    }
    if path
        .extension()
        .and_then(|e| e.to_str())
        .is_some_and(|e| e.eq_ignore_ascii_case("iso"))
    {
        return format!("bd://longest/{}", path.to_string_lossy());
    }
    path.to_string_lossy().into_owned()
}

pub fn detect_bdmv_root(path: &Path) -> Option<PathBuf> {
    if path.is_dir() {
        if path.file_name().is_some_and(|n| n.eq_ignore_ascii_case("BDMV")) {
            return non_empty_parent(path);
        }
        if path.join("BDMV").is_dir() {
            return Some(path.to_path_buf());
        }
    }
    if path
        .extension()
        .and_then(|e| e.to_str())
        .is_some_and(|e| e.eq_ignore_ascii_case("bdmv"))
    {
        let parent = path.parent()?;
        if parent.file_name().is_some_and(|n| n.eq_ignore_ascii_case("BDMV")) {
            return non_empty_parent(parent);
        }
    }
    if path
        .extension()
        .and_then(|e| e.to_str())
        .is_some_and(|e| e.eq_ignore_ascii_case("mpls"))
    {
        let playlist_dir = path.parent()?;
        let bdmv_dir = playlist_dir.parent()?;
        if bdmv_dir.file_name().is_some_and(|n| n.eq_ignore_ascii_case("BDMV")) {
            return non_empty_parent(bdmv_dir);
        }
    }
    None
}

fn non_empty_parent(path: &Path) -> Option<PathBuf> {
    path.parent()
        .filter(|p| !p.as_os_str().is_empty())
        .map(Path::to_path_buf)
}

pub fn detect_dvd_root(path: &Path) -> Option<PathBuf> {
    if path.is_dir() {
        if path
            .file_name()
            .is_some_and(|n| n.eq_ignore_ascii_case("VIDEO_TS"))
        {
            return non_empty_parent(path);
        }
        if path.join("VIDEO_TS").is_dir() {
            return Some(path.to_path_buf());
        }
    }
    if path
        .extension()
        .and_then(|e| e.to_str())
        .is_some_and(|e| e.eq_ignore_ascii_case("ifo"))
    {
        let parent = path.parent()?;
        if parent
            .file_name()
            .is_some_and(|n| n.eq_ignore_ascii_case("VIDEO_TS"))
        {
            return non_empty_parent(parent);
        }
        return (!parent.as_os_str().is_empty()).then(|| parent.to_path_buf());
    }
    None
}

/// Enumerate `BDMV/PLAYLIST/*.mpls` playlists (Theatrical / Director's Cut / Extras) sorted by stream payload size.
pub fn list_bdmv_titles(disc_root: &Path) -> Vec<BlurayTitleInfo> {
    const MAX_MPLS_BYTES: u64 = 4 * 1024 * 1024;
    let playlist_dir = disc_root.join("BDMV").join("PLAYLIST");
    let Ok(entries) = fs::read_dir(playlist_dir) else {
        return Vec::new();
    };
    let mut titles: Vec<BlurayTitleInfo> = entries
        .flatten()
        .map(|e| e.path())
        .filter(|p| {
            p.extension()
                .and_then(|e| e.to_str())
                .is_some_and(|e| e.eq_ignore_ascii_case("mpls"))
        })
        .filter_map(|p| {
            let meta = fs::metadata(&p).ok()?;
            if meta.len() > MAX_MPLS_BYTES {
                return None;
            }
            let head = fs::read(&p).ok()?;
            if !head.starts_with(b"MPLS0") {
                return None;
            }
            let name = p.file_stem()?.to_string_lossy().into_owned();
            Some((name, head.len() as u64))
        })
        .enumerate()
        .map(|(i, (mpls_name, estimated_size_bytes))| BlurayTitleInfo {
            mpls_name,
            index: i as u32,
            estimated_size_bytes,
        })
        .collect();

    titles.sort_by_key(|a| std::cmp::Reverse(a.estimated_size_bytes));
    titles
}
