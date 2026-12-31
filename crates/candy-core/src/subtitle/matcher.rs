//! Subtitle auto-matching priority: Bilingual > Simplified Chinese > Traditional Chinese > English.

use crate::associations::SUBTITLE_EXTENSIONS;
use crate::playlist::sort::natural_cmp;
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
    let has_token = |codes: &[&str]| {
        hay.split(|c: char| !c.is_alphanumeric() && c != '-' && c != '&')
            .filter(|t| !t.is_empty())
            .any(|t| codes.contains(&t))
    };

    let is_chs = hay.contains('简')
        || hay.contains('簡')
        || has_token(&["chs", "sc", "zh", "zh-cn", "zh-hans", "chi", "zho", "gb"]);
    let is_cht = hay.contains('繁')
        || has_token(&["cht", "tc", "zh-tw", "zh-hk", "zh-mo", "zh-hant", "big5"]);
    let is_en = hay.contains('英') || has_token(&["eng", "en", "en-us", "en-gb", "english"]);
    let is_bilingual = [
        "双语", "雙語", "简英", "簡英", "繁英", "中英", "chs&eng", "cht&eng", "bilingual",
    ]
    .iter()
    .any(|k| hay.contains(k))
        || ((is_chs || is_cht) && is_en);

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

    lang_score + if is_external { 25 } else { 0 }
}

pub fn pick_best_primary_subtitle(tracks: &[TrackInfo]) -> Option<i64> {
    // Keep the earliest track on equal score (unlike Iterator::max_by_key which keeps the last).
    tracks
        .iter()
        .enumerate()
        .max_by_key(|(idx, t)| {
            (
                score_subtitle_priority(&t.title, t.lang.as_deref(), t.is_external),
                std::cmp::Reverse(*idx),
            )
        })
        .map(|(_, t)| t.id)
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
    let mut dirs = vec![parent.to_path_buf()];
    if let Ok(entries) = fs::read_dir(parent) {
        for entry in entries.flatten() {
            if entry.file_type().is_ok_and(|ft| ft.is_dir()) {
                let name = entry.file_name();
                if name.eq_ignore_ascii_case("Subs") || name.eq_ignore_ascii_case("Subtitles") {
                    dirs.push(entry.path());
                }
            }
        }
    }

    let mut out = Vec::new();
    for dir in dirs {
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
            if !SUBTITLE_EXTENSIONS.iter().any(|e| e.eq_ignore_ascii_case(ext)) {
                continue;
            }
            let Some(stem) = p.file_stem().and_then(|s| s.to_str()) else {
                continue;
            };
            let name_low = stem.to_ascii_lowercase();
            let matches_stem = name_low == stem_low
                || (name_low.starts_with(&stem_low)
                    && name_low
                        .as_bytes()
                        .get(stem_low.len())
                        .is_some_and(|b| matches!(b, b'.' | b'_' | b'-')));
            if matches_stem {
                out.push(p);
            }
        }
    }
    out.sort_by(|a, b| natural_cmp(&a.to_string_lossy(), &b.to_string_lossy()));
    out
}

pub fn infer_subtitle_kind_from_codec_or_ext(hint: &str) -> SubtitleTrackKind {
    let low = hint.to_ascii_lowercase();
    if low == "sub"
        || low.contains("pgs")
        || low.contains("sup")
        || low.contains("dvd_subtitle")
        || low.contains("dvb_subtitle")
        || low.contains("vobsub")
    {
        SubtitleTrackKind::PgsOrVobSub
    } else if low.contains("ass") || low.contains("ssa") {
        SubtitleTrackKind::AssOrSsa
    } else {
        SubtitleTrackKind::SrtOrVtt
    }
}
