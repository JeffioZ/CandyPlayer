//! Multi-format playlist import & export (`.m3u/.m3u8`, PotPlayer `.dpl`, VLC `.xspf`, `.pls`, `.cue`, `.wpl/.asx`).

use crate::subtitle::encoding::decode_text_smart;
use anyhow::Result;
use quick_xml::Reader;
use quick_xml::events::Event;
use std::fs;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, PartialEq)]
pub struct ImportedEntry {
    pub path_or_url: String,
    pub title: Option<String>,
    pub duration_sec: Option<f64>,
}

const MAX_PLAYLIST_FILE_BYTES: u64 = 16 * 1024 * 1024;

pub fn import_playlist_file(path: &Path) -> Result<Vec<ImportedEntry>> {
    let meta = fs::metadata(path)?;
    if meta.len() > MAX_PLAYLIST_FILE_BYTES {
        anyhow::bail!(
            "playlist file exceeds {} MiB limit",
            MAX_PLAYLIST_FILE_BYTES / (1024 * 1024)
        );
    }
    let raw_bytes = fs::read(path)?;
    let content = decode_text_smart(&raw_bytes);
    let base_dir = path.parent().unwrap_or_else(|| Path::new("."));
    let ext = path
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("")
        .to_ascii_lowercase();

    let entries = match ext.as_str() {
        "dpl" => parse_dpl(&content, base_dir),
        "pls" => parse_pls(&content, base_dir),
        "xspf" => parse_xspf(&content, base_dir),
        "wpl" | "asx" => parse_wpl_asx(&content, base_dir),
        "cue" => parse_cue(&content, base_dir),
        _ => parse_m3u(&content, base_dir),
    };
    Ok(entries)
}

pub fn export_m3u8(entries: &[ImportedEntry]) -> String {
    let mut out = String::from("#EXTM3U\n");
    for item in entries {
        let dur = item
            .duration_sec
            .filter(|d| d.is_finite() && *d >= 0.0)
            .map(|d| d.round() as i64)
            .unwrap_or(-1);
        let clean_path = item.path_or_url.replace(['\r', '\n'], "");
        let title = item
            .title
            .as_deref()
            .unwrap_or(&clean_path)
            .replace(['\r', '\n'], " ");
        out.push_str(&format!("#EXTINF:{dur},{title}\n{clean_path}\n"));
    }
    out
}

pub fn export_dpl(entries: &[ImportedEntry]) -> String {
    let mut out = String::from("DAUMPLAYLIST\ntopindex=0\n");
    for (i, item) in entries.iter().enumerate() {
        let idx = i + 1;
        let clean_path = item.path_or_url.replace(['\r', '\n'], "");
        out.push_str(&format!("{idx}*file*{clean_path}\n"));
        if let Some(title) = &item.title {
            let clean_title = title.replace(['\r', '\n'], " ");
            out.push_str(&format!("{idx}*title*{clean_title}\n"));
        }
        if let Some(dur) = item.duration_sec.filter(|d| d.is_finite() && *d >= 0.0) {
            out.push_str(&format!("{idx}*duration2*{}\n", (dur * 1000.0) as i64));
        }
    }
    out
}

pub fn export_xspf(entries: &[ImportedEntry]) -> String {
    let mut out = String::from(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<playlist version=\"1\" xmlns=\"http://xspf.org/ns/0/\">\n  <trackList>\n",
    );
    for item in entries {
        out.push_str("    <track>\n");
        out.push_str(&format!("      <location>{}</location>\n", xml_escape(&item.path_or_url)));
        if let Some(t) = &item.title {
            out.push_str(&format!("      <title>{}</title>\n", xml_escape(t)));
        }
        out.push_str("    </track>\n");
    }
    out.push_str("  </trackList>\n</playlist>\n");
    out
}

fn resolve_entry_path(raw: &str, base_dir: &Path) -> String {
    let trimmed = raw.trim().trim_matches('"');
    if trimmed.contains("://") && !trimmed.starts_with("file://") {
        return trimmed.to_string();
    }
    let cleaned = if let Some(rest) = trimmed.strip_prefix("file:///") {
        let decoded = percent_decode(rest);
        // On Windows `file:///C:/foo` -> `C:/foo`; on Unix `file:///Users/foo` -> `/Users/foo`.
        if decoded.as_bytes().get(1) == Some(&b':') {
            decoded
        } else {
            format!("/{decoded}")
        }
    } else if let Some(rest) = trimmed.strip_prefix("file://") {
        percent_decode(rest)
    } else {
        trimmed.to_string()
    };
    let p = PathBuf::from(&cleaned);
    if p.is_absolute() {
        p.to_string_lossy().into_owned()
    } else {
        base_dir.join(p).to_string_lossy().into_owned()
    }
}

fn percent_decode(input: &str) -> String {
    let bytes = input.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%'
            && i + 2 < bytes.len()
            && let (Some(hi), Some(lo)) = (hex_val(bytes[i + 1]), hex_val(bytes[i + 2]))
        {
            out.push((hi << 4) | lo);
            i += 3;
            continue;
        }
        out.push(bytes[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

fn hex_val(b: u8) -> Option<u8> {
    match b {
        b'0'..=b'9' => Some(b - b'0'),
        b'a'..=b'f' => Some(b - b'a' + 10),
        b'A'..=b'F' => Some(b - b'A' + 10),
        _ => None,
    }
}

fn parse_m3u(text: &str, base_dir: &Path) -> Vec<ImportedEntry> {
    let mut out = Vec::new();
    let mut pending_meta: Option<(Option<f64>, Option<String>)> = None;
    for line in text.lines().map(str::trim).filter(|l| !l.is_empty()) {
        if let Some(rest) = line.strip_prefix("#EXTINF:") {
            let (dur_s, title_s) = rest.split_once(',').unwrap_or((rest, ""));
            let dur = dur_s
                .trim()
                .parse::<f64>()
                .ok()
                .filter(|&d| d.is_finite() && d >= 0.0);
            let title = (!title_s.trim().is_empty()).then(|| title_s.trim().to_string());
            pending_meta = Some((dur, title));
        } else if !line.starts_with('#') {
            let (duration_sec, title) = pending_meta.take().unwrap_or((None, None));
            out.push(ImportedEntry {
                path_or_url: resolve_entry_path(line, base_dir),
                title,
                duration_sec,
            });
        }
    }
    out
}

fn parse_dpl(text: &str, base_dir: &Path) -> Vec<ImportedEntry> {
    let mut map: std::collections::BTreeMap<usize, ImportedEntry> = Default::default();
    for line in text.lines().map(str::trim) {
        let mut parts = line.splitn(3, '*');
        let (Some(idx_s), Some(key), Some(val)) = (parts.next(), parts.next(), parts.next()) else {
            continue;
        };
        let Ok(idx) = idx_s.parse::<usize>() else {
            continue;
        };
        let entry = map.entry(idx).or_insert_with(|| ImportedEntry {
            path_or_url: String::new(),
            title: None,
            duration_sec: None,
        });
        match key {
            "file" => entry.path_or_url = resolve_entry_path(val, base_dir),
            "title" => entry.title = Some(val.to_string()),
            "duration2" => {
                entry.duration_sec = val
                    .parse::<f64>()
                    .ok()
                    .filter(|&ms| ms.is_finite() && ms >= 0.0)
                    .map(|ms| ms / 1000.0);
            }
            _ => {}
        }
    }
    map.into_values()
        .filter(|e| !e.path_or_url.is_empty())
        .collect()
}

fn parse_pls(text: &str, base_dir: &Path) -> Vec<ImportedEntry> {
    let mut files: std::collections::BTreeMap<usize, String> = Default::default();
    let mut titles: std::collections::BTreeMap<usize, String> = Default::default();
    for line in text.lines().map(str::trim) {
        if let Some((k, v)) = line.split_once('=') {
            let kl = k.trim().to_ascii_lowercase();
            if let Some(num) = kl.strip_prefix("file").and_then(|n| n.parse().ok()) {
                files.insert(num, resolve_entry_path(v, base_dir));
            } else if let Some(num) = kl.strip_prefix("title").and_then(|n| n.parse().ok()) {
                titles.insert(num, v.trim().to_string());
            }
        }
    }
    files
        .into_iter()
        .map(|(idx, path_or_url)| ImportedEntry {
            path_or_url,
            title: titles.remove(&idx),
            duration_sec: None,
        })
        .collect()
}

fn parse_xspf(text: &str, base_dir: &Path) -> Vec<ImportedEntry> {
    let mut reader = Reader::from_str(text);
    reader.config_mut().trim_text(true);
    let mut out = Vec::new();
    let mut current_tag = String::new();
    let mut loc: Option<String> = None;
    let mut title: Option<String> = None;

    loop {
        match reader.read_event() {
            Ok(Event::Start(e)) => {
                let name = e.local_name().as_ref().to_ascii_lowercase();
                if name == "track" {
                    loc = None;
                    title = None;
                }
                current_tag = name;
            }
            Ok(Event::Text(t)) => {
                let val = xml_unescape(t.as_ref());
                if current_tag == "location" {
                    loc = Some(resolve_entry_path(&val, base_dir));
                } else if current_tag == "title" {
                    title = Some(val);
                }
            }
            Ok(Event::End(e)) => {
                if e.local_name().as_ref().eq_ignore_ascii_case("track")
                    && let Some(path_or_url) = loc.take()
                {
                    out.push(ImportedEntry {
                        path_or_url,
                        title: title.take(),
                        duration_sec: None,
                    });
                }
                current_tag.clear();
            }
            Ok(Event::Eof) | Err(_) => break,
            _ => {}
        }
    }
    out
}

fn parse_wpl_asx(text: &str, base_dir: &Path) -> Vec<ImportedEntry> {
    let mut reader = Reader::from_str(text);
    let mut out = Vec::new();
    loop {
        match reader.read_event() {
            Ok(Event::Empty(e) | Event::Start(e)) => {
                let tag = e.local_name();
                if tag.as_ref().eq_ignore_ascii_case("media")
                    || tag.as_ref().eq_ignore_ascii_case("ref")
                {
                    for attr in e.attributes().flatten() {
                        let k = attr.key.local_name();
                        if k.as_ref().eq_ignore_ascii_case("src")
                            || k.as_ref().eq_ignore_ascii_case("href")
                        {
                            let val = xml_unescape(&attr.value);
                            out.push(ImportedEntry {
                                path_or_url: resolve_entry_path(&val, base_dir),
                                title: None,
                                duration_sec: None,
                            });
                        }
                    }
                }
            }
            Ok(Event::Eof) | Err(_) => break,
            _ => {}
        }
    }
    out
}

fn parse_cue(text: &str, base_dir: &Path) -> Vec<ImportedEntry> {
    let mut out = Vec::new();
    for line in text.lines().map(str::trim) {
        if line
            .get(..4)
            .is_some_and(|prefix| prefix.eq_ignore_ascii_case("FILE"))
            && line.as_bytes().get(4).is_some_and(u8::is_ascii_whitespace)
        {
            let rest = line[4..].trim();
            let file_part = if let Some(stripped) = rest.strip_prefix('"') {
                stripped.split('"').next().unwrap_or("")
            } else {
                rest.split_whitespace().next().unwrap_or("")
            };
            if !file_part.is_empty() {
                out.push(ImportedEntry {
                    path_or_url: resolve_entry_path(file_part, base_dir),
                    title: None,
                    duration_sec: None,
                });
            }
        }
    }
    out
}

fn xml_escape(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

fn xml_unescape(s: &str) -> String {
    s.replace("&quot;", "\"")
        .replace("&apos;", "'")
        .replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&amp;", "&")
}
