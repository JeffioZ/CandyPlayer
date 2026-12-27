//! Subtitle auto-matching priority: Bilingual > Simplified Chinese > Traditional Chinese > English.

use crate::associations::SUBTITLE_EXTENSIONS;
use crate::state::{SubtitleTrackKind, TrackInfo};
use std::fs;
use std::path::{Path, PathBuf};

/// Score a subtitle track for auto-selection (`higher = higher priority`).
pub fn score_subtitle_priority(title: &str, lang: Option<&str>, is_external: bool) -> i32 {
    let hay = format!(
        "{} {}",
        title.to_ascii_lowercase(),
        lang.unwrap_or("").to_ascii_lowercase()
    );
    let tokens: Vec<&str> = hay
        .split(|c: char| !c.is_alphanumeric() && c != '-' && c != '&')
        .filter(|t| !t.is_empty())
        .collect();
    let has_token = |codes: &[&str]| tokens.iter().any(|t| codes.contains(t));

    let is_bilingual = ["双语", "简英", "繁英", "中英", "chs&eng", "cht&eng", "bilingual"]
        .iter()
        .any(|k| hay.contains(k));
    let is_chs = hay.contains('简')
        || has_token(&["chs", "sc", "zh-cn", "zh-hans", "chi", "zho", "gb"]);
    let is_cht = hay.contains('繁')
        || has_token(&["cht", "tc", "zh-tw", "zh-hk", "zh-hant", "big5"]);
    let is_en = hay.contains('英')
        || has_token(&["eng", "en", "en-us", "en-gb", "english"]);

    let lang_score = if is_bilingual {
        400
    } else if is_chs {
        300
    } else if is_cht {
        200
    } else if is_en {
        100
    } else {
        10
    };

    let ext_bonus = if is_external { 25 } else { 0 };
    lang_score + ext_bonus
}

pub fn pick_best_primary_subtitle(tracks: &[TrackInfo]) -> Option<i64> {
    tracks
        .iter()
        .max_by_key(|t| score_subtitle_priority(&t.title, t.lang.as_deref(), t.is_external))
        .map(|t| t.id)
}

/// Discover external companion subtitles matching the video stem (e.g. `Movie.chs.ass`, `Movie.srt`).
pub fn find_companion_subtitles(video_path: &Path) -> Vec<PathBuf> {
    let Some(parent) = video_path.parent() else {
        return Vec::new();
    };
    let Some(video_stem) = video_path.file_stem().and_then(|s| s.to_str()) else {
        return Vec::new();
    };
    let stem_low = video_stem.to_ascii_lowercase();
    let mut out = Vec::new();

    for dir in [parent.to_path_buf(), parent.join("Subs"), parent.join("Subtitles")] {
        let Ok(entries) = fs::read_dir(&dir) else {
            continue;
        };
        for entry in entries.flatten() {
            let p = entry.path();
            if !p.is_file() {
                continue;
            }
            let Some(ext) = p.extension().and_then(|e| e.to_str()) else {
                continue;
            };
            if !SUBTITLE_EXTENSIONS.contains(&ext.to_ascii_lowercase().as_str()) {
                continue;
            }
            let name_low = p
                .file_stem()
                .and_then(|s| s.to_str())
                .unwrap_or("")
                .to_ascii_lowercase();
            if name_low == stem_low || name_low.starts_with(&format!("{stem_low}.")) {
                out.push(p);
            }
        }
    }
    out
}

pub fn infer_subtitle_kind_from_codec_or_ext(hint: &str) -> SubtitleTrackKind {
    let low = hint.to_ascii_lowercase();
    if low.contains("pgs") || low.contains("sup") || low.contains("dvd_subtitle") || low.contains("vobsub") {
        SubtitleTrackKind::PgsOrVobSub
    } else if low.contains("ass") || low.contains("ssa") {
        SubtitleTrackKind::AssOrSsa
    } else {
        SubtitleTrackKind::SrtOrVtt
    }
}
