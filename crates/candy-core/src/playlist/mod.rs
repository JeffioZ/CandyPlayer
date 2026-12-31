pub mod filter;
pub mod io;
pub mod sibling_matcher;
pub mod sort;

use crate::associations::{ExtensionMediaRole, classify_path};
use std::path::{Path, PathBuf};

/// Result of bounded recursive media scanning for a dropped or opened folder.
#[derive(Debug, Clone, Default)]
pub struct FolderMediaScan {
    pub root_dir: PathBuf,
    /// `(file_path, folder_group)` directly inside `root_dir`.
    pub direct_files: Vec<(PathBuf, String)>,
    /// `(file_path, folder_group)` inside nested subdirectories of `root_dir`.
    pub subdir_files: Vec<(PathBuf, String)>,
    /// Number of distinct subdirectories that contained at least one playable media file.
    pub subdir_count: usize,
}

const MAX_SCAN_DEPTH: usize = 6;
const MAX_SCAN_FILES: usize = 5000;

/// Scan `dir` for playable video/audio files, separating direct children from nested subdirectories.
/// Bounded to depth 6 and 5000 files; skips symlinks and hidden/system folders.
pub fn scan_folder_media(dir: &Path) -> FolderMediaScan {
    let mut scan = FolderMediaScan {
        root_dir: dir.to_path_buf(),
        ..Default::default()
    };
    let root_group = dir
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default();
    scan_dir_inner(dir, &root_group, 0, &mut scan);
    scan.direct_files
        .sort_by(|a, b| sort::natural_cmp(&a.0.to_string_lossy(), &b.0.to_string_lossy()));
    scan.subdir_files
        .sort_by(|a, b| sort::natural_cmp(&a.0.to_string_lossy(), &b.0.to_string_lossy()));
    scan
}

fn scan_dir_inner(dir: &Path, group_name: &str, depth: usize, out: &mut FolderMediaScan) {
    if depth > MAX_SCAN_DEPTH || out.direct_files.len() + out.subdir_files.len() >= MAX_SCAN_FILES {
        return;
    }
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    let mut subdirs = Vec::new();
    let mut found_in_this_subdir = false;

    for entry in entries.flatten() {
        let Ok(ft) = entry.file_type() else {
            continue;
        };
        let p = entry.path();
        // Never follow directory symlinks to prevent cyclic traversal loops.
        if ft.is_dir() {
            let name = entry.file_name().to_string_lossy().into_owned();
            if !name.starts_with('.')
                && !name.starts_with('$')
                && !name.eq_ignore_ascii_case("node_modules")
                && !name.eq_ignore_ascii_case("System Volume Information")
            {
                subdirs.push((p, name));
            }
        } else if (ft.is_file() || (ft.is_symlink() && p.is_file()))
            && matches!(
                classify_path(&p),
                Some(ExtensionMediaRole::Video | ExtensionMediaRole::Audio)
            )
        {
            if out.direct_files.len() + out.subdir_files.len() >= MAX_SCAN_FILES {
                break;
            }
            if depth == 0 {
                out.direct_files.push((p, group_name.to_string()));
            } else {
                out.subdir_files.push((p, group_name.to_string()));
                found_in_this_subdir = true;
            }
        }
    }
    if depth > 0 && found_in_this_subdir {
        out.subdir_count += 1;
    }
    subdirs.sort_by(|a, b| sort::natural_cmp(&a.1, &b.1));
    for (sub_path, sub_name) in subdirs {
        if out.direct_files.len() + out.subdir_files.len() >= MAX_SCAN_FILES {
            break;
        }
        scan_dir_inner(&sub_path, &sub_name, depth + 1, out);
    }
}
