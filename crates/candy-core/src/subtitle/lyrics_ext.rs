//! Extended lyric format parsers (YRC, Apple Music TTML, SRT/VTT, ASS Dialogue) for `lyrics.rs`.

use crate::subtitle::lyrics::{LyricDocument, LyricLine, LyricWordSpan};
use crate::util::resolve_xml_general_ref;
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
        let mut words: Vec<LyricWordSpan> = Vec::new();
        let mut full_text = String::new();
        while !rem.is_empty() {
            if let Some((ws, wd, after_meta)) = parse_yrc_token_header(rem) {
                let mut end = 0;
                while end < after_meta.len() {
                    if after_meta.as_bytes()[end] == b'('
                        && parse_yrc_token_header(&after_meta[end..]).is_some()
                    {
                        break;
                    }
                    end += after_meta[end..].chars().next().map_or(1, char::len_utf8);
                }
                let word = &after_meta[..end];
                full_text.push_str(word);
                words.push(LyricWordSpan {
                    start_ms: ws,
                    duration_ms: wd,
                    text: word.to_string(),
                });
                rem = &after_meta[end..];
            } else {
                let next_p = rem[1..].find('(').map(|o| o + 1).unwrap_or(rem.len());
                full_text.push_str(&rem[..next_p]);
                rem = &rem[next_p..];
            }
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

/// Match YRC `(start_ms,dur_ms[,0])` token header without consuming literal `(yeah)` text.
fn parse_yrc_token_header(s: &str) -> Option<(u64, u64, &str)> {
    let after_p = s.strip_prefix('(')?;
    let p_close = after_p.find(')')?;
    let mut nums = after_p[..p_close].split(',');
    let ws = nums.next()?.parse::<u64>().ok()?;
    let wd = nums.next()?.parse::<u64>().ok()?;
    if let Some(third) = nums.next()
        && third.parse::<u64>().is_err()
    {
        return None;
    }
    if nums.next().is_some() {
        return None;
    }
    Some((ws, wd, &after_p[p_close + 1..]))
}

#[derive(Clone, Copy)]
struct SpanFrame {
    is_translation: bool,
    word_timing: Option<(u64, u64)>,
}

fn push_ttml_text(line: &mut LyricLine, span_stack: &[SpanFrame], s: &str) {
    let in_trans = span_stack.iter().any(|f| f.is_translation);
    let timing = span_stack.iter().rev().find_map(|f| f.word_timing);
    if in_trans {
        match &mut line.translation {
            Some(existing) => existing.push_str(s),
            None => line.translation = Some(s.to_string()),
        }
    } else {
        line.text.push_str(s);
        if let Some((ws, wd)) = timing {
            // Merge adjacent Text + GeneralRef chunks inside the same timed span.
            if let Some(last) = line.words.last_mut()
                && last.start_ms == ws
                && last.duration_ms == wd
            {
                last.text.push_str(s);
            } else {
                line.words.push(LyricWordSpan {
                    start_ms: ws,
                    duration_ms: wd,
                    text: s.to_string(),
                });
            }
        }
    }
}

pub(crate) fn parse_ttml(xml: &str) -> LyricDocument {
    let mut reader = Reader::from_str(xml);
    let mut lines = Vec::new();
    let mut cur_line: Option<LyricLine> = None;
    let mut span_stack: Vec<SpanFrame> = Vec::new();

    loop {
        match reader.read_event() {
            Ok(Event::Start(e)) => {
                let name = e.local_name();
                if name.as_ref().eq_ignore_ascii_case("p") {
                    let (mut b_ms, mut e_ms) = (None, None);
                    for a in e.attributes().flatten() {
                        let k = a.key.local_name();
                        let v = a.value.as_ref();
                        if k.as_ref().eq_ignore_ascii_case("begin") {
                            b_ms = parse_flexible_time_ms(v);
                        } else if k.as_ref().eq_ignore_ascii_case("end") {
                            e_ms = parse_flexible_time_ms(v);
                        }
                    }
                    span_stack.clear();
                    cur_line = b_ms.map(|start_ms| LyricLine {
                        start_ms,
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
                    let word_timing = b.map(|ws| {
                        let dur = end_t.unwrap_or_else(|| ws.saturating_add(250)).saturating_sub(ws);
                        (ws, dur)
                    });
                    span_stack.push(SpanFrame {
                        is_translation: is_trans,
                        word_timing,
                    });
                }
            }
            Ok(Event::Empty(e)) => {
                if e.local_name().as_ref().eq_ignore_ascii_case("br")
                    && let Some(line) = cur_line.as_mut()
                {
                    push_ttml_text(line, &span_stack, " ");
                }
            }
            Ok(Event::Text(t)) => {
                if let Some(line) = cur_line.as_mut() {
                    push_ttml_text(line, &span_stack, t.as_ref());
                }
            }
            Ok(Event::CData(c)) => {
                if let Some(line) = cur_line.as_mut() {
                    push_ttml_text(line, &span_stack, c.as_ref());
                }
            }
            Ok(Event::GeneralRef(g)) => {
                if let Some(line) = cur_line.as_mut()
                    && let Some(s) = resolve_xml_general_ref(&g)
                {
                    push_ttml_text(line, &span_stack, &s);
                }
            }
            Ok(Event::End(e)) => {
                let name = e.local_name();
                if name.as_ref().eq_ignore_ascii_case("span") {
                    span_stack.pop();
                } else if name.as_ref().eq_ignore_ascii_case("p")
                    && let Some(mut line) = cur_line.take()
                {
                    span_stack.clear();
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
                let cleaned = strip_html_tags(lines_iter.next().unwrap_or(""));
                if !cleaned.is_empty() {
                    body_lines.push(cleaned);
                }
            }
            if !body_lines.is_empty() {
                let main = body_lines[0].clone();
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

fn strip_html_tags(s: &str) -> String {
    if !s.contains('<') {
        return s.trim().to_string();
    }
    let mut out = String::with_capacity(s.len());
    let mut rest = s;
    while let Some(open) = rest.find('<') {
        out.push_str(&rest[..open]);
        let after = &rest[open + 1..];
        if let Some(close) = after.find('>') {
            rest = &after[close + 1..];
        } else {
            out.push_str(&rest[open..]);
            return out.trim().to_string();
        }
    }
    out.push_str(rest);
    out.trim().to_string()
}

pub(crate) fn parse_ass_dialogue(text: &str) -> LyricDocument {
    let mut lines = Vec::new();
    for raw in text.lines().map(str::trim) {
        let Some(rest) = raw
            .get(..9)
            .filter(|p| p.eq_ignore_ascii_case("dialogue:"))
            .map(|_| &raw[9..])
        else {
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
        let body = parts[9]
            .replace("\\N", "\n")
            .replace("\\n", "\n")
            .replace("\\h", " ");
        let clean = strip_ass_tags(&body);
        let sub_lines: Vec<&str> = clean.lines().map(str::trim).filter(|s| !s.is_empty()).collect();
        if let Some(&primary) = sub_lines.first() {
            let trans = (sub_lines.len() > 1).then(|| sub_lines[1..].join(" "));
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
    if !s.contains('{') {
        return s.to_string();
    }
    let mut out = String::with_capacity(s.len());
    let mut rest = s;
    while let Some(open) = rest.find('{') {
        out.push_str(&rest[..open]);
        let after = &rest[open + 1..];
        if let Some(close) = after.find('}') {
            rest = &after[close + 1..];
        } else {
            out.push_str(&rest[open..]);
            return out;
        }
    }
    out.push_str(rest);
    out
}

pub(crate) fn parse_flexible_time_ms(raw: &str) -> Option<u64> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return None;
    }
    // Handle TTML metric suffixes (`1500ms`, `2.5s`, `1.5m`, `1h`).
    if let Some(num) = trimmed.strip_suffix("ms") {
        let v: f64 = num.trim().replace(',', ".").parse().ok()?;
        return (v.is_finite() && (0.0..=1e15).contains(&v)).then(|| v.round() as u64);
    }
    if let Some(num) = trimmed.strip_suffix('m')
        && !num.contains(':')
    {
        let v: f64 = num.trim().replace(',', ".").parse().ok()?;
        return (v.is_finite() && (0.0..=1e10).contains(&v)).then(|| (v * 60_000.0).round() as u64);
    }
    if let Some(num) = trimmed.strip_suffix('h')
        && !num.contains(':')
    {
        let v: f64 = num.trim().replace(',', ".").parse().ok()?;
        return (v.is_finite() && (0.0..=1e8).contains(&v))
            .then(|| (v * 3_600_000.0).round() as u64);
    }

    let s = trimmed.trim_end_matches('s').replace(',', ".");
    let parts: Vec<&str> = s.split(':').collect();
    match parts.as_slice() {
        [sec] => {
            let v: f64 = sec.parse().ok()?;
            (v.is_finite() && (0.0..=1e12).contains(&v)).then(|| (v * 1000.0).round() as u64)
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
