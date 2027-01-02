//! 3-tier album cover resolver: Embedded FrontCover -> Sibling cover/folder/album art -> Vinyl vector fallback.

use crate::cache::lru_cache::DiskLruCache;
use crate::playlist::sort::natural_cmp;
use lofty::config::ParseOptions;
use lofty::file::TaggedFileExt;
use lofty::picture::PictureType;
use lofty::probe::Probe;
use std::fs;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CoverSource {
    CachedImage(PathBuf),
    ExternalImage(PathBuf),
    VinylVectorFallback,
}

const SIBLING_COVER_STEMS: &[&str] = &["cover", "folder", "album", "front", "artwork"];
const IMAGE_EXTS: &[&str] = &["jpg", "jpeg", "png", "webp"];

pub fn resolve_album_cover(audio_path: &Path, cache: Option<&DiskLruCache>) -> CoverSource {
    // 1. Check LRU cache first if available (direct cache hit without re-parsing audio!)
    if let Some(lru) = cache {
        let key = DiskLruCache::make_key("cover", audio_path, "art.img");
        if let Some(cached_path) = lru.get_path(&key) {
            return CoverSource::CachedImage(cached_path);
        }
        if let Some(bytes) = extract_embedded_cover_bytes(audio_path)
            && let Ok(p) = lru.put(&key, &bytes)
        {
            return CoverSource::CachedImage(p);
        }
    }

    // 2. Sibling directory external cover (`cover/folder/album/front`, same stem, or `Artwork/` first image)
    if let Some(ext_img) = find_sibling_cover(audio_path) {
        return CoverSource::ExternalImage(ext_img);
    }

    // 3. Crisp dark vector vinyl record fallback (never broken image placeholder)
    CoverSource::VinylVectorFallback
}

pub fn extract_embedded_cover_bytes(audio_path: &Path) -> Option<Vec<u8>> {
    let tagged = Probe::open(audio_path)
        .ok()?
        .options(ParseOptions::new().read_properties(false).read_cover_art(true))
        .read()
        .ok()?;
    let tag = tagged.primary_tag().or_else(|| tagged.first_tag())?;
    let pic = tag
        .pictures()
        .iter()
        .find(|p| p.pic_type() == PictureType::CoverFront)
        .or_else(|| tag.pictures().first())?;
    Some(pic.data().to_vec())
}

/// Single-pass case-insensitive sibling cover search (replaces up to 24 `stat()` calls + sorts `Artwork/`).
pub fn find_sibling_cover(audio_path: &Path) -> Option<PathBuf> {
    let parent = audio_path.parent()?;
    let track_stem = audio_path.file_stem().and_then(|s| s.to_str()).unwrap_or("");

    let mut best_sibling: Option<(usize, PathBuf)> = None;
    let mut artwork_dirs: Vec<PathBuf> = Vec::new();

    if let Ok(entries) = fs::read_dir(parent) {
        for entry in entries.flatten() {
            let Ok(ft) = entry.file_type() else {
                continue;
            };
            let p = entry.path();
            if ft.is_dir() {
                let name = entry.file_name();
                if ["Artwork", "Covers", "Scans"]
                    .iter()
                    .any(|d| name.eq_ignore_ascii_case(d))
                {
                    artwork_dirs.push(p);
                }
                continue;
            }
            if !ft.is_file() && !(ft.is_symlink() && p.is_file()) {
                continue;
            }
            let Some(ext) = p.extension().and_then(|e| e.to_str()) else {
                continue;
            };
            if !IMAGE_EXTS.iter().any(|e| e.eq_ignore_ascii_case(ext)) {
                continue;
            }
            let Some(stem) = p.file_stem().and_then(|s| s.to_str()) else {
                continue;
            };
            let rank = SIBLING_COVER_STEMS
                .iter()
                .position(|c| c.eq_ignore_ascii_case(stem))
                .or_else(|| (!track_stem.is_empty() && stem.eq_ignore_ascii_case(track_stem)).then_some(SIBLING_COVER_STEMS.len()));
            if let Some(r) = rank
                && best_sibling.as_ref().is_none_or(|(br, _)| r < *br)
            {
                best_sibling = Some((r, p));
            }
        }
    }

    if let Some((_, p)) = best_sibling {
        return Some(p);
    }

    artwork_dirs.sort_by(|a, b| natural_cmp(&a.to_string_lossy(), &b.to_string_lossy()));
    for sub in artwork_dirs {
        let Ok(entries) = fs::read_dir(sub) else {
            continue;
        };
        let mut imgs: Vec<PathBuf> = entries
            .flatten()
            .map(|e| e.path())
            .filter(|p| {
                p.is_file()
                    && p.extension()
                        .and_then(|e| e.to_str())
                        .is_some_and(|e| IMAGE_EXTS.iter().any(|c| c.eq_ignore_ascii_case(e)))
            })
            .collect();
        if !imgs.is_empty() {
            imgs.sort_by(|a, b| natural_cmp(&a.to_string_lossy(), &b.to_string_lossy()));
            return imgs.into_iter().next();
        }
    }
    None
}
