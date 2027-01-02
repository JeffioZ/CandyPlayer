//! Universal normalized lyrics engine: LRC (bilingual merge & `[offset:]`), ELRC, TTML, YRC, QRC (zlib), SRT/VTT, ASS, and untimed text.

use crate::subtitle::encoding::decode_text_smart;
use crate::subtitle::lyrics_ext::{
    parse_ass_dialogue, parse_flexible_time_ms, parse_srt_vtt, parse_ttml, parse_yrc,
};
use flate2::read::ZlibDecoder;
use serde::{Deserialize, Serialize};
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
    "ttml", "elrc", "yrc", "qrc", "krc", "trc", "lrc", "ass", "srt", "vtt", "txt",
];

pub fn find_companion_lyric_file(audio_path: &Path) -> Option<PathBuf> {
    let parent = audio_path.parent()?;
    let stem = audio_path.file_stem()?.to_str()?;
    let mut best: Option<(usize, PathBuf)> = None;
    if let Ok(entries) = fs::read_dir(parent) {
        for entry in entries.flatten() {
            let p = entry.path();
            if !p.is_file() {
                continue;
            }
            let Some(f_stem) = p.file_stem().and_then(|s| s.to_str()) else {
                continue;
            };
            if !f_stem.eq_ignore_ascii_case(stem) {
                continue;
            }
            let Some(ext) = p.extension().and_then(|e| e.to_str()) else {
                continue;
            };
            if let Some(rank) = LYRIC_EXT_PRIORITY
                .iter()
                .position(|c| c.eq_ignore_ascii_case(ext))
                && best.as_ref().is_none_or(|(best_rank, _)| rank < *best_rank)
            {
                best = Some((rank, p));
            }
        }
    }
    best.map(|(_, p)| p)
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
    if ext == "qrc" || ext == "krc" {
        if let Some(decompressed) = try_decompress_zlib_payload(&raw) {
            return Some(parse_lyrics_str(&decompressed, &ext));
        }
        // Reject raw binary/encrypted KRC/QRC payloads instead of showing mojibake garbage.
        if raw.iter().take(256).any(|&b| b == 0) {
            return None;
        }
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
    let is_explicit_lrc = (hint == "lrc" || hint == "elrc") && !trimmed.starts_with("<?xml");
    if !is_explicit_lrc {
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
        if hint == "ass"
            || hint == "ssa"
            || trimmed
                .lines()
                .any(|l| l.trim_start().get(..9).is_some_and(|p| p.eq_ignore_ascii_case("dialogue:")))
        {
            let doc = parse_ass_dialogue(trimmed);
            if !doc.lines.is_empty() {
                return doc;
            }
        }
    }

    let lrc_doc = parse_lrc_or_elrc(trimmed);
    if !lrc_doc.lines.is_empty() {
        return lrc_doc;
    }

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
        let active = idx.checked_sub(1)?;
        // Respect explicit instrumental-break clear markers (`end_ms`) when next line hasn't started yet.
        if let Some(end_ms) = self.lines[active].end_ms
            && position_ms >= end_ms
            && self.lines.get(active + 1).is_some_and(|next| next.start_ms > end_ms)
        {
            return None;
        }
        Some(active)
    }
}

#[inline]
fn apply_offset_ms(ms: u64, offset_ms: i64) -> u64 {
    if offset_ms >= 0 {
        ms.saturating_add(offset_ms as u64)
    } else {
        ms.saturating_sub(offset_ms.unsigned_abs())
    }
}

fn parse_lrc_or_elrc(text: &str) -> LyricDocument {
    let mut lines: Vec<LyricLine> = Vec::with_capacity(64);
    let mut clear_markers: Vec<u64> = Vec::new();
    let mut has_word_sync = false;
    let mut has_bilingual = false;
    let mut global_offset_ms: i64 = 0;
    let mut is_sorted = true;
    let mut stamps: Vec<u64> = Vec::with_capacity(4);

    for raw_line in text.lines().map(str::trim) {
        if !raw_line.starts_with('[') {
            continue;
        }
        // Parse `[offset:+/-ms]` LRC header tag (positive shifts timestamps earlier per spec, or apply as signed offset).
        if let Some(inner) = raw_line.strip_prefix('[').and_then(|s| s.strip_suffix(']'))
            && let Some((k, v)) = inner.split_once(':')
            && k.trim().eq_ignore_ascii_case("offset")
            && let Ok(off) = v.trim().parse::<i64>()
        {
            global_offset_ms = off.clamp(-60_000, 60_000);
            continue;
        }

        let mut rest = raw_line;
        stamps.clear();
        while let Some(after_open) = rest.strip_prefix('[') {
            let Some(close_idx) = after_open.find(']') else {
                break;
            };
            let tag = &after_open[..close_idx];
            if tag.contains(':')
                && let Some(ms) = parse_flexible_time_ms(tag)
            {
                stamps.push(apply_offset_ms(ms, -global_offset_ms));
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
            clear_markers.extend_from_slice(&stamps);
            continue;
        }
        let first_stamp = stamps[0];
        let (clean_text, base_words) = parse_elrc_words(body, first_stamp, -global_offset_ms);
        if !base_words.is_empty() {
            has_word_sync = true;
        }

        if stamps.len() == 1 {
            let ms = first_stamp;
            if let Some(last) = lines.last_mut() {
                if last.start_ms == ms {
                    if last.translation.is_none() && clean_text != last.text {
                        last.translation = Some(clean_text);
                        has_bilingual = true;
                    }
                    continue;
                }
                if ms < last.start_ms {
                    is_sorted = false;
                }
            }
            lines.push(LyricLine {
                start_ms: ms,
                end_ms: None,
                text: clean_text,
                translation: None,
                words: base_words,
            });
        } else {
            for &ms in &stamps {
                let shifted_words = if base_words.is_empty() || ms == first_stamp {
                    base_words.clone()
                } else {
                    let delta = ms as i128 - first_stamp as i128;
                    base_words
                        .iter()
                        .map(|w| LyricWordSpan {
                            start_ms: (w.start_ms as i128 + delta).max(0) as u64,
                            duration_ms: w.duration_ms,
                            text: w.text.clone(),
                        })
                        .collect()
                };
                if let Some(last) = lines.last_mut() {
                    if last.start_ms == ms {
                        if last.translation.is_none() && clean_text != last.text {
                            last.translation = Some(clean_text.clone());
                            has_bilingual = true;
                        }
                        continue;
                    }
                    if ms < last.start_ms {
                        is_sorted = false;
                    }
                }
                lines.push(LyricLine {
                    start_ms: ms,
                    end_ms: None,
                    text: clean_text.clone(),
                    translation: None,
                    words: shifted_words,
                });
            }
        }
    }

    if !is_sorted {
        // Stable sort preserves first-seen order for identical timestamps so bilingual merge matches BTreeMap.
        lines.sort_by_key(|l| l.start_ms);
        let mut merged: Vec<LyricLine> = Vec::with_capacity(lines.len());
        for line in lines {
            if let Some(last) = merged.last_mut()
                && last.start_ms == line.start_ms
            {
                if last.translation.is_none() && line.text != last.text {
                    last.translation = Some(line.text);
                    has_bilingual = true;
                }
                continue;
            }
            merged.push(line);
        }
        lines = merged;
    }

    if !clear_markers.is_empty() {
        clear_markers.sort_unstable();
    }
    for i in 0..lines.len() {
        let start = lines[i].start_ms;
        let next_start = lines.get(i + 1).map(|n| n.start_ms);
        let clear_after = if clear_markers.is_empty() {
            None
        } else {
            let pos = clear_markers.partition_point(|&m| m <= start);
            clear_markers
                .get(pos)
                .copied()
                .filter(|&m| next_start.is_none_or(|ns| m < ns))
        };
        if lines[i].end_ms.is_none() {
            lines[i].end_ms = clear_after.or(next_start);
        }
    }
    LyricDocument {
        is_timed: !lines.is_empty(),
        has_word_sync,
        has_bilingual,
        lines,
    }
}

fn parse_elrc_words(body: &str, line_start_ms: u64, offset_ms: i64) -> (String, Vec<LyricWordSpan>) {
    if !body.contains('<') || !body.contains('>') {
        return (body.to_string(), Vec::new());
    }
    let mut marks: Vec<(u64, String)> = Vec::new();
    let mut rem = body;
    let mut current_ts = line_start_ms;
    let mut saw_elrc_tag = false;
    let mut trailing_end_ts: Option<u64> = None;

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
            if tag.contains(':')
                && let Some(raw_ts) = parse_flexible_time_ms(tag)
            {
                current_ts = apply_offset_ms(raw_ts, offset_ms);
                saw_elrc_tag = true;
                let rest_after = &after[close + 1..];
                if rest_after.is_empty() {
                    trailing_end_ts = Some(current_ts);
                } else {
                    marks.push((current_ts, String::new()));
                }
                rem = rest_after;
                continue;
            }
        }
        // Literal `<` not starting a valid `<mm:ss.xx>` tag: keep `<` and continue scanning.
        if let Some(last) = marks.last_mut() {
            last.1.push('<');
        } else {
            marks.push((current_ts, "<".to_string()));
        }
        rem = after;
    }
    if !rem.is_empty() {
        if let Some(last) = marks.last_mut() {
            last.1.push_str(rem);
        } else {
            marks.push((current_ts, rem.to_string()));
        }
    }
    marks.retain(|(_, w)| !w.is_empty());
    if !saw_elrc_tag || marks.is_empty() {
        return (body.to_string(), Vec::new());
    }

    let total_plain_len: usize = marks.iter().map(|(_, w)| w.len()).sum();
    let mut plain = String::with_capacity(total_plain_len);
    for (_, w) in &marks {
        plain.push_str(w);
    }
    let mut spans = Vec::with_capacity(marks.len());
    let mut iter = marks.into_iter().peekable();
    while let Some((start_ms, text)) = iter.next() {
        let next_ts = iter
            .peek()
            .map(|(t, _)| *t)
            .or(trailing_end_ts)
            .unwrap_or_else(|| start_ms.saturating_add(350));
        spans.push(LyricWordSpan {
            start_ms,
            duration_ms: next_ts.saturating_sub(start_ms).max(40),
            text,
        });
    }
    (plain, spans)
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
