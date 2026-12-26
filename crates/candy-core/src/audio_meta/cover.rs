//! 3-tier album cover resolver: Embedded FrontCover -> Sibling cover/folder/album art -> Vinyl vector fallback.

use crate::cache::lru_cache::DiskLruCache;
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
    // 1. Check LRU cache first if available
    if let Some(lru) = cache {
        let key = DiskLruCache::make_key("cover", audio_path, "art.img");
        if lru.get(&key).is_some() {
            // Re-put or return direct cache path
            let cached_file = extract_embedded_cover_bytes(audio_path)
                .and_then(|bytes| lru.put(&key, &bytes).ok());
            if let Some(p) = cached_file {
                return CoverSource::CachedImage(p);
            }
        } else if let Some(bytes) = extract_embedded_cover_bytes(audio_path)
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
        .options(ParseOptions::new().read_cover_art(true))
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

pub fn find_sibling_cover(audio_path: &Path) -> Option<PathBuf> {
    let parent = audio_path.parent()?;
    let track_stem = audio_path
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("");

    for stem in SIBLING_COVER_STEMS
        .iter()
        .copied()
        .chain(std::iter::once(track_stem))
    {
        if stem.is_empty() {
            continue;
        }
        for ext in IMAGE_EXTS {
            let candidate = parent.join(format!("{stem}.{ext}"));
            if candidate.is_file() {
                return Some(candidate);
            }
        }
    }

    for subdir_name in ["Artwork", "artwork", "Covers", "Scans"] {
        let sub = parent.join(subdir_name);
        if let Ok(entries) = fs::read_dir(sub) {
            for entry in entries.flatten() {
                let p = entry.path();
                if p.is_file()
                    && p.extension()
                        .and_then(|e| e.to_str())
                        .is_some_and(|e| IMAGE_EXTS.contains(&e.to_ascii_lowercase().as_str()))
                {
                    return Some(p);
                }
            }
        }
    }

    None
}
