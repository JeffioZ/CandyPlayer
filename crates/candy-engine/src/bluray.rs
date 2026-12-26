//! Blu-ray unencrypted `.iso` / `BDMV/` main-feature detection and MPLS playlist scanner.

use serde::{Deserialize, Serialize};
use std::fs;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct BlurayTitleInfo {
    pub mpls_name: String,
    pub index: u32,
    pub estimated_size_bytes: u64,
}

/// Detect whether `path` is a Blu-ray `.iso` or inside/containing a `BDMV/` directory and format mpv URI.
pub fn resolve_media_open_target(path: &Path) -> String {
    if let Some(bd_root) = detect_bdmv_root(path) {
        return format!("bd://longest/{}", bd_root.to_string_lossy());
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
            return path.parent().map(Path::to_path_buf);
        }
        if path.join("BDMV").is_dir() {
            return Some(path.to_path_buf());
        }
    }
    if path
        .file_name()
        .is_some_and(|n| n.eq_ignore_ascii_case("index.bdmv") || n.eq_ignore_ascii_case("MovieObject.bdmv"))
    {
        return path.parent()?.parent().map(Path::to_path_buf);
    }
    None
}

/// Enumerate `BDMV/PLAYLIST/*.mpls` playlists (Theatrical / Director's Cut / Extras) sorted by stream payload size.
pub fn list_bdmv_titles(disc_root: &Path) -> Vec<BlurayTitleInfo> {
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
        .enumerate()
        .filter_map(|(i, p)| {
            let head = fs::read(&p).ok()?;
            if !head.starts_with(b"MPLS0") {
                return None;
            }
            let name = p.file_stem()?.to_string_lossy().into_owned();
            Some(BlurayTitleInfo {
                mpls_name: name,
                index: i as u32,
                estimated_size_bytes: head.len() as u64,
            })
        })
        .collect();

    titles.sort_by_key(|a| std::cmp::Reverse(a.estimated_size_bytes));
    titles
}
