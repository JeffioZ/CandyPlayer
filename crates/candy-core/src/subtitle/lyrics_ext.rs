//! Extended lyric format parsers (YRC, Apple Music TTML, SRT/VTT, ASS Dialogue) for `lyrics.rs`.

use crate::subtitle::lyrics::{LyricDocument, LyricLine, LyricWordSpan};
use quick_xml::Reader;
use quick_xml::events::Event;

pub(crate) fn parse_yrc(text: &str) -> LyricDocument {
    let mut lines = Vec::new();
    for raw in text.lines().map(str::trim) {
        let Some(after_open) = raw.strip_prefix('[') else {
            continue;
        };
        let Some(close) = after_open.find(']') else {
            continue;
        };
        let mut head = after_open[..close].split(',');
        let (Some(s_ms), Some(d_ms)) = (
            head.next().and_then(|s| s.parse::<u64>().ok()),
            head.next().and_then(|s| s.parse::<u64>().ok()),
        ) else {
            continue;
        };
        let mut rem = &after_open[close + 1..];
        let mut words = Vec::new();
        let mut full_text = String::new();
        while let Some(p_open) = rem.find('(') {
            let after_p = &rem[p_open + 1..];
            let Some(p_close) = after_p.find(')') else {
                break;
            };
            let mut nums = after_p[..p_close].split(',');
            let ws = nums.next().and_then(|s| s.parse::<u64>().ok()).unwrap_or(s_ms);
            let wd = nums.next().and_then(|s| s.parse::<u64>().ok()).unwrap_or(200);
            let after_meta = &after_p[p_close + 1..];
            let next_paren = after_meta.find('(').unwrap_or(after_meta.len());
            let word = &after_meta[..next_paren];
            full_text.push_str(word);
            words.push(LyricWordSpan {
                start_ms: ws,
                duration_ms: wd,
                text: word.to_string(),
            });
            rem = &after_meta[next_paren..];
        }
        if !full_text.is_empty() {
            lines.push(LyricLine {
                start_ms: s_ms,
                end_ms: Some(s_ms.saturating_add(d_ms)),
                text: full_text,
                translation: None,
                words,
            });
        }
    }
    lines.sort_by_key(|l| l.start_ms);
    let has_word_sync = lines.iter().any(|l| !l.words.is_empty());
    LyricDocument {
        is_timed: !lines.is_empty(),
        has_word_sync,
        has_bilingual: false,
        lines,
    }
}

pub(crate) fn parse_ttml(xml: &str) -> LyricDocument {
    let mut reader = Reader::from_str(xml);
    let mut lines = Vec::new();
    let mut cur_line: Option<LyricLine> = None;
    let mut cur_word_timing: Option<(u64, u64)> = None;
    let mut in_translation_span = false;

    loop {
        match reader.read_event() {
            Ok(Event::Start(e)) => {
                let name = e.local_name();
                if name.as_ref().eq_ignore_ascii_case("p") {
                    let (mut b_ms, mut e_ms) = (0u64, None);
                    for a in e.attributes().flatten() {
                        let k = a.key.local_name();
                        let v = a.value.as_ref();
                        if k.as_ref().eq_ignore_ascii_case("begin") {
                            b_ms = parse_flexible_time_ms(v).unwrap_or(0);
                        } else if k.as_ref().eq_ignore_ascii_case("end") {
                            e_ms = parse_flexible_time_ms(v);
                        }
                    }
                    cur_line = Some(LyricLine {
                        start_ms: b_ms,
                        end_ms: e_ms,
                        text: String::new(),
                        translation: None,
                        words: Vec::new(),
                    });
                } else if name.as_ref().eq_ignore_ascii_case("span") && cur_line.is_some() {
                    let (mut b, mut end_t, mut is_trans) = (None, None, false);
                    for a in e.attributes().flatten() {
                        let k = a.key.local_name();
                        let v = a.value.as_ref();
                        if k.as_ref().eq_ignore_ascii_case("role") && v.contains("translation") {
                            is_trans = true;
                        } else if k.as_ref().eq_ignore_ascii_case("begin") {
                            b = parse_flexible_time_ms(v);
                        } else if k.as_ref().eq_ignore_ascii_case("end") {
                            end_t = parse_flexible_time_ms(v);
                        }
                    }
                    in_translation_span = is_trans;
                    if let Some(ws) = b {
                        let dur = end_t.unwrap_or_else(|| ws.saturating_add(250)).saturating_sub(ws);
                        cur_word_timing = Some((ws, dur));
                    }
                }
            }
            Ok(Event::Text(t)) => {
                if let Some(line) = cur_line.as_mut() {
                    let s = t.as_ref();
                    if in_translation_span {
                        match &mut line.translation {
                            Some(existing) => existing.push_str(s),
                            None => line.translation = Some(s.to_string()),
                        }
                    } else {
                        line.text.push_str(s);
                        if let Some((ws, wd)) = cur_word_timing {
                            line.words.push(LyricWordSpan {
                                start_ms: ws,
                                duration_ms: wd,
                                text: s.to_string(),
                            });
                        }
                    }
                }
            }
            Ok(Event::GeneralRef(g)) => {
                if let Some(line) = cur_line.as_mut() {
                    let resolved = match g.as_ref() {
                        "amp" => Some("&".to_string()),
                        "lt" => Some("<".to_string()),
                        "gt" => Some(">".to_string()),
                        "quot" => Some("\"".to_string()),
                        "apos" => Some("'".to_string()),
                        other => g
                            .resolve_char_ref()
                            .ok()
                            .flatten()
                            .map(|c| c.to_string())
                            .or_else(|| Some(format!("&{other};"))),
                    };
                    if let Some(s) = resolved {
                        if in_translation_span {
                            match &mut line.translation {
                                Some(existing) => existing.push_str(&s),
                                None => line.translation = Some(s),
                            }
                        } else {
                            line.text.push_str(&s);
                            if let Some((ws, wd)) = cur_word_timing {
                                line.words.push(LyricWordSpan {
                                    start_ms: ws,
                                    duration_ms: wd,
                                    text: s,
                                });
                            }
                        }
                    }
                }
            }
            Ok(Event::End(e)) => {
                let name = e.local_name();
                if name.as_ref().eq_ignore_ascii_case("span") {
                    cur_word_timing = None;
                    in_translation_span = false;
                } else if name.as_ref().eq_ignore_ascii_case("p")
                    && let Some(mut line) = cur_line.take()
                {
                    line.text = line.text.trim().to_string();
                    if let Some(tr) = line.translation.as_mut() {
                        *tr = tr.trim().to_string();
                        if tr.is_empty() {
                            line.translation = None;
                        }
                    }
                    if !line.text.is_empty() {
                        lines.push(line);
                    }
                }
            }
            Ok(Event::Eof) | Err(_) => break,
            _ => {}
        }
    }
    lines.sort_by_key(|l| l.start_ms);
    let has_word_sync = lines.iter().any(|l| !l.words.is_empty());
    let has_bilingual = lines.iter().any(|l| l.translation.is_some());
    LyricDocument {
        is_timed: !lines.is_empty(),
        has_word_sync,
        has_bilingual,
        lines,
    }
}

pub(crate) fn parse_srt_vtt(text: &str) -> LyricDocument {
    let mut lines = Vec::new();
    let mut lines_iter = text.lines().map(str::trim).peekable();
    while let Some(line) = lines_iter.next() {
        if let Some((lhs, rhs)) = line.split_once("-->") {
            let Some(start_ms) = parse_flexible_time_ms(lhs.trim()) else {
                continue;
            };
            let end_ms = parse_flexible_time_ms(rhs.split_whitespace().next().unwrap_or(""));
            let mut body_lines = Vec::new();
            while let Some(&next) = lines_iter.peek() {
                if next.is_empty() {
                    lines_iter.next();
                    break;
                }
                body_lines.push(lines_iter.next().unwrap_or(""));
            }
            if !body_lines.is_empty() {
                let main = body_lines[0].to_string();
                let trans = (body_lines.len() > 1).then(|| body_lines[1..].join(" "));
                lines.push(LyricLine {
                    start_ms,
                    end_ms,
                    text: main,
                    translation: trans,
                    words: Vec::new(),
                });
            }
        }
    }
    lines.sort_by_key(|l| l.start_ms);
    let has_bilingual = lines.iter().any(|l| l.translation.is_some());
    LyricDocument {
        is_timed: !lines.is_empty(),
        has_word_sync: false,
        has_bilingual,
        lines,
    }
}

pub(crate) fn parse_ass_dialogue(text: &str) -> LyricDocument {
    let mut lines = Vec::new();
    for raw in text.lines().map(str::trim) {
        let Some(rest) = raw.strip_prefix("Dialogue:") else {
            continue;
        };
        let parts: Vec<&str> = rest.splitn(10, ',').collect();
        if parts.len() < 10 {
            continue;
        }
        let Some(start_ms) = parse_flexible_time_ms(parts[1].trim()) else {
            continue;
        };
        let end_ms = parse_flexible_time_ms(parts[2].trim());
        let body = parts[9].replace("\\N", "\n").replace("\\n", "\n");
        let clean = strip_ass_tags(&body);
        let mut sub_lines = clean.lines().map(str::trim).filter(|s| !s.is_empty());
        if let Some(primary) = sub_lines.next() {
            let trans = sub_lines.next().map(str::to_string);
            lines.push(LyricLine {
                start_ms,
                end_ms,
                text: primary.to_string(),
                translation: trans,
                words: Vec::new(),
            });
        }
    }
    lines.sort_by_key(|l| l.start_ms);
    let has_bilingual = lines.iter().any(|l| l.translation.is_some());
    LyricDocument {
        is_timed: !lines.is_empty(),
        has_word_sync: false,
        has_bilingual,
        lines,
    }
}

fn strip_ass_tags(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut inside = false;
    for ch in s.chars() {
        match ch {
            '{' => inside = true,
            '}' => inside = false,
            _ if !inside => out.push(ch),
            _ => {}
        }
    }
    out
}

pub(crate) fn parse_flexible_time_ms(raw: &str) -> Option<u64> {
    let s = raw.trim().trim_end_matches('s').replace(',', ".");
    let parts: Vec<&str> = s.split(':').collect();
    match parts.as_slice() {
        [sec] => {
            let v: f64 = sec.parse().ok()?;
            if !v.is_finite() || !(0.0..=1e12).contains(&v) {
                return None;
            }
            Some((v * 1000.0).round() as u64)
        }
        [m, sec] => {
            let mm: u64 = m.parse().ok()?;
            let ss: f64 = sec.parse().ok()?;
            if !ss.is_finite() || !(0.0..=1e12).contains(&ss) {
                return None;
            }
            mm.checked_mul(60_000)?
                .checked_add((ss * 1000.0).round() as u64)
        }
        [h, m, sec] => {
            let hh: u64 = h.parse().ok()?;
            let mm: u64 = m.parse().ok()?;
            let ss: f64 = sec.parse().ok()?;
            if !ss.is_finite() || !(0.0..=1e12).contains(&ss) {
                return None;
            }
            hh.checked_mul(3_600_000)?
                .checked_add(mm.checked_mul(60_000)?)?
                .checked_add((ss * 1000.0).round() as u64)
        }
        _ => None,
    }
}
