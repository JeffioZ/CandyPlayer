//! Universal normalized lyrics engine: LRC (bilingual merge), ELRC, TTML, YRC, QRC (zlib), SRT/VTT, ASS, and untimed text.

use crate::subtitle::encoding::decode_text_smart;
use crate::subtitle::lyrics_ext::{parse_ass_dialogue, parse_srt_vtt, parse_ttml, parse_yrc};
use flate2::read::ZlibDecoder;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::fs;
use std::io::Read;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LyricWordSpan {
    pub start_ms: u64,
    pub duration_ms: u64,
    pub text: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LyricLine {
    pub start_ms: u64,
    pub end_ms: Option<u64>,
    pub text: String,
    pub translation: Option<String>,
    pub words: Vec<LyricWordSpan>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LyricDocument {
    pub is_timed: bool,
    pub has_word_sync: bool,
    pub has_bilingual: bool,
    pub lines: Vec<LyricLine>,
}

const LYRIC_EXT_PRIORITY: &[&str] = &[
    "ttml", "elrc", "yrc", "qrc", "lrc", "ass", "srt", "vtt", "txt",
];

pub fn find_companion_lyric_file(audio_path: &Path) -> Option<PathBuf> {
    let parent = audio_path.parent()?;
    let stem = audio_path.file_stem()?.to_str()?;
    for ext in LYRIC_EXT_PRIORITY {
        let candidate = parent.join(format!("{stem}.{ext}"));
        if candidate.is_file() {
            return Some(candidate);
        }
    }
    None
}

const MAX_LYRIC_FILE_BYTES: u64 = 4 * 1024 * 1024;
const MAX_DECOMPRESSED_LYRIC_BYTES: u64 = 4 * 1024 * 1024;

pub fn load_lyrics_from_file(path: &Path) -> Option<LyricDocument> {
    let meta = fs::metadata(path).ok()?;
    if meta.len() > MAX_LYRIC_FILE_BYTES {
        return None;
    }
    let raw = fs::read(path).ok()?;
    let ext = path
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("")
        .to_ascii_lowercase();
    if (ext == "qrc" || ext == "krc")
        && let Some(decompressed) = try_decompress_zlib_payload(&raw)
    {
        return Some(parse_lyrics_str(&decompressed, &ext));
    }
    let text = decode_text_smart(&raw);
    Some(parse_lyrics_str(&text, &ext))
}

pub fn parse_lyrics_str(raw: &str, format_hint: &str) -> LyricDocument {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return LyricDocument {
            is_timed: false,
            has_word_sync: false,
            has_bilingual: false,
            lines: Vec::new(),
        };
    }

    let hint = format_hint.to_ascii_lowercase();
    if hint == "ttml" || trimmed.starts_with("<?xml") || trimmed.contains("<tt") {
        let doc = parse_ttml(trimmed);
        if !doc.lines.is_empty() {
            return doc;
        }
    }
    if hint == "yrc"
        || trimmed
            .lines()
            .any(|l| l.trim_start().starts_with('[') && l.contains("]("))
    {
        let doc = parse_yrc(trimmed);
        if !doc.lines.is_empty() {
            return doc;
        }
    }
    if hint == "srt" || hint == "vtt" || trimmed.contains("-->") {
        let doc = parse_srt_vtt(trimmed);
        if !doc.lines.is_empty() {
            return doc;
        }
    }
    if hint == "ass" || hint == "ssa" || trimmed.contains("Dialogue:") {
        let doc = parse_ass_dialogue(trimmed);
        if !doc.lines.is_empty() {
            return doc;
        }
    }

    let lrc_doc = parse_lrc_or_elrc(trimmed);
    if !lrc_doc.lines.is_empty() {
        return lrc_doc;
    }

    // Graceful untimed plain-text fallback (never guess fake timestamps by line index!)
    let lines = trimmed
        .lines()
        .map(str::trim)
        .filter(|l| !l.is_empty())
        .map(|l| LyricLine {
            start_ms: 0,
            end_ms: None,
            text: l.to_string(),
            translation: None,
            words: Vec::new(),
        })
        .collect();
    LyricDocument {
        is_timed: false,
        has_word_sync: false,
        has_bilingual: false,
        lines,
    }
}

impl LyricDocument {
    pub fn active_line_index(&self, position_ms: u64) -> Option<usize> {
        if !self.is_timed || self.lines.is_empty() {
            return None;
        }
        let idx = self.lines.partition_point(|l| l.start_ms <= position_ms);
        idx.checked_sub(1)
    }
}

fn parse_lrc_or_elrc(text: &str) -> LyricDocument {
    let mut map: BTreeMap<u64, LyricLine> = BTreeMap::new();
    let mut has_word_sync = false;
    let mut has_bilingual = false;

    for raw_line in text.lines().map(str::trim) {
        if !raw_line.starts_with('[') {
            continue;
        }
        let mut rest = raw_line;
        let mut stamps = Vec::new();
        while let Some(after_open) = rest.strip_prefix('[') {
            let Some(close_idx) = after_open.find(']') else {
                break;
            };
            let tag = &after_open[..close_idx];
            if let Some(ms) = parse_mm_ss_ms(tag) {
                stamps.push(ms);
                rest = &after_open[close_idx + 1..];
            } else {
                break;
            }
        }
        if stamps.is_empty() {
            continue;
        }
        let body = rest.trim();
        if body.is_empty() {
            continue;
        }
        let (clean_text, words) = parse_elrc_words(body, stamps[0]);
        if !words.is_empty() {
            has_word_sync = true;
        }

        for ms in stamps {
            if let Some(existing) = map.get_mut(&ms) {
                if existing.translation.is_none() && clean_text != existing.text {
                    existing.translation = Some(clean_text.clone());
                    has_bilingual = true;
                }
            } else {
                map.insert(
                    ms,
                    LyricLine {
                        start_ms: ms,
                        end_ms: None,
                        text: clean_text.clone(),
                        translation: None,
                        words: words.clone(),
                    },
                );
            }
        }
    }

    let mut lines: Vec<LyricLine> = map.into_values().collect();
    for i in 0..lines.len() {
        if lines[i].end_ms.is_none() {
            lines[i].end_ms = lines.get(i + 1).map(|n| n.start_ms);
        }
    }
    LyricDocument {
        is_timed: !lines.is_empty(),
        has_word_sync,
        has_bilingual,
        lines,
    }
}

fn parse_elrc_words(body: &str, line_start_ms: u64) -> (String, Vec<LyricWordSpan>) {
    if !body.contains('<') || !body.contains('>') {
        return (body.to_string(), Vec::new());
    }
    let mut marks: Vec<(u64, String)> = Vec::new();
    let mut rem = body;
    let mut current_ts = line_start_ms;

    while let Some(open) = rem.find('<') {
        let prefix = &rem[..open];
        if !prefix.is_empty() {
            if let Some(last) = marks.last_mut() {
                last.1.push_str(prefix);
            } else {
                marks.push((current_ts, prefix.to_string()));
            }
        }
        let after = &rem[open + 1..];
        if let Some(close) = after.find('>') {
            let tag = &after[..close];
            if let Some(ts) = parse_mm_ss_ms(tag) {
                current_ts = ts;
                marks.push((current_ts, String::new()));
                rem = &after[close + 1..];
                continue;
            }
        }
        break;
    }
    if !rem.is_empty()
        && let Some(last) = marks.last_mut()
    {
        last.1.push_str(rem);
    }
    marks.retain(|(_, w)| !w.is_empty());
    if marks.len() < 2 {
        return (body.to_string(), Vec::new());
    }

    let plain: String = marks.iter().map(|(_, w)| w.as_str()).collect();
    let mut spans = Vec::with_capacity(marks.len());
    for i in 0..marks.len() {
        let next_ts = marks
            .get(i + 1)
            .map(|(t, _)| *t)
            .unwrap_or_else(|| marks[i].0.saturating_add(350));
        spans.push(LyricWordSpan {
            start_ms: marks[i].0,
            duration_ms: next_ts.saturating_sub(marks[i].0).max(40),
            text: marks[i].1.clone(),
        });
    }
    (plain, spans)
}

fn parse_mm_ss_ms(tag: &str) -> Option<u64> {
    let (m_str, sec_str) = tag.trim().split_once(':')?;
    let mins: u64 = m_str.parse().ok()?;
    let secs: f64 = sec_str.replace(',', ".").parse().ok()?;
    if !secs.is_finite() || !(0.0..=1e12).contains(&secs) {
        return None;
    }
    let min_ms = mins.checked_mul(60_000)?;
    min_ms.checked_add((secs * 1000.0).round() as u64)
}

fn try_decompress_zlib_payload(raw: &[u8]) -> Option<String> {
    for offset in [0usize, 4, 11] {
        if raw.len() > offset + 2 {
            let dec = ZlibDecoder::new(&raw[offset..]);
            let mut bounded = dec.take(MAX_DECOMPRESSED_LYRIC_BYTES + 1);
            let mut buf = Vec::new();
            if bounded.read_to_end(&mut buf).is_ok()
                && !buf.is_empty()
                && (buf.len() as u64) <= MAX_DECOMPRESSED_LYRIC_BYTES
            {
                return Some(decode_text_smart(&buf));
            }
        }
    }
    None
}
