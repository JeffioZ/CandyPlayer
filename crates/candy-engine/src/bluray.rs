//! Blu-ray (`BDMV/` / `.bdmv` / `.mpls` / `.iso`) & DVD (`VIDEO_TS/` / `.ifo` / DVD `.iso`) main-feature detection.

use serde::{Deserialize, Serialize};
use std::fs::{self, File};
use std::io::Read;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct BlurayTitleInfo {
    pub mpls_name: String,
    pub index: u32,
    pub estimated_size_bytes: u64,
}

/// Detect whether `path` is a Blu-ray (`BDMV/` / BD `.iso`) or DVD (`VIDEO_TS/` / `.ifo` / DVD `.iso`) target and format mpv URI.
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
        let scheme = if is_dvd_iso(path) { "dvd" } else { "bd" };
        return format!("{scheme}://longest/{}", path.to_string_lossy());
    }
    path.to_string_lossy().into_owned()
}

/// Sniff ISO9660/UDF header region (first 1 MiB) to distinguish DVD-Video (`VIDEO_TS` without `BDMV`) from Blu-ray ISOs.
fn is_dvd_iso(path: &Path) -> bool {
    let Ok(mut f) = File::open(path) else {
        return false;
    };
    let mut buf = vec![0u8; 256 * 1024];
    let mut filled = 0;
    while filled < buf.len() {
        match f.read(&mut buf[filled..]) {
            Ok(0) => break,
            Ok(n) => filled += n,
            Err(e) if e.kind() == std::io::ErrorKind::Interrupted => continue,
            Err(_) => break,
        }
    }
    let slice = &buf[..filled];
    let has_bdmv = slice.windows(4).any(|w| w == b"BDMV");
    let has_video_ts = slice.windows(8).any(|w| w == b"VIDEO_TS");
    has_video_ts && !has_bdmv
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
        let bdmv_dir = path.parent()?.parent()?;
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

/// Enumerate `BDMV/PLAYLIST/*.mpls` playlists sorted descending by size, reading only 5-byte magic header.
pub fn list_bdmv_titles(disc_root: &Path) -> Vec<BlurayTitleInfo> {
    const MAX_MPLS_BYTES: u64 = 4 * 1024 * 1024;
    let playlist_dir = disc_root.join("BDMV").join("PLAYLIST");
    let Ok(entries) = fs::read_dir(playlist_dir) else {
        return Vec::new();
    };
    let mut raw: Vec<(String, u64)> = entries
        .flatten()
        .map(|e| e.path())
        .filter(|p| {
            p.extension()
                .and_then(|e| e.to_str())
                .is_some_and(|e| e.eq_ignore_ascii_case("mpls"))
        })
        .filter_map(|p| {
            let meta = fs::metadata(&p).ok()?;
            if meta.len() > MAX_MPLS_BYTES || meta.len() < 5 {
                return None;
            }
            let mut magic = [0u8; 5];
            File::open(&p).ok()?.read_exact(&mut magic).ok()?;
            if &magic != b"MPLS0" {
                return None;
            }
            let name = p.file_stem()?.to_string_lossy().into_owned();
            Some((name, meta.len()))
        })
        .collect();

    raw.sort_by_key(|(_, sz)| std::cmp::Reverse(*sz));
    raw.into_iter()
        .enumerate()
        .map(|(i, (mpls_name, estimated_size_bytes))| BlurayTitleInfo {
            mpls_name,
            index: i as u32,
            estimated_size_bytes,
        })
        .collect()
}
