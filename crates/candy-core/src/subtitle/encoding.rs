//! Automatic GBK / Big5 / Shift-JIS / UTF-16 / UTF-8 encoding detection & pseudo-Latin1 ID3 tag repair.

use chardetng::{EncodingDetector, Iso2022JpDetection, Utf8Detection};
use encoding_rs::{UTF_8, UTF_16BE, UTF_16LE};

/// Decode arbitrary subtitle, lyric, or playlist bytes into clean UTF-8 without mojibake.
pub fn decode_text_smart(bytes: &[u8]) -> String {
    if bytes.is_empty() {
        return String::new();
    }
    if let Some(stripped) = bytes.strip_prefix(&[0xEF, 0xBB, 0xBF]) {
        return String::from_utf8_lossy(stripped).into_owned();
    }
    if let Some(stripped) = bytes.strip_prefix(&[0xFF, 0xFE]) {
        return UTF_16LE.decode(stripped).0.into_owned();
    }
    if let Some(stripped) = bytes.strip_prefix(&[0xFE, 0xFF]) {
        return UTF_16BE.decode(stripped).0.into_owned();
    }
    if let Ok(valid) = std::str::from_utf8(bytes) {
        return valid.to_string();
    }

    let mut detector = EncodingDetector::new(Iso2022JpDetection::Allow);
    detector.feed(bytes, true);
    let enc = detector.guess(None, Utf8Detection::Allow);
    if enc == UTF_8 {
        let (gbk_cow, _, had_err) = encoding_rs::GB18030.decode(bytes);
        if !had_err {
            return gbk_cow.into_owned();
        }
    }
    enc.decode(bytes).0.into_owned()
}

fn is_cjk_or_kana_or_hangul(ch: char) -> bool {
    matches!(
        ch as u32,
        0x3000..=0x30FF | 0x3400..=0x4DBF | 0x4E00..=0x9FFF | 0xAC00..=0xD7AF | 0xF900..=0xFAFF | 0xFF00..=0xFFEF
    )
}

/// Repair legacy ID3v1 / ID3v2 pseudo-Latin1 strings where GBK/Big5/Shift-JIS bytes were stored as U+0080..U+00FF.
/// Preserves legitimate Western European Latin-1 strings (`Café`, `Björk`, `Über`) by requiring valid UTF-8 or a CJK decode.
pub fn repair_pseudo_latin1(input: &str) -> String {
    let mut has_high_latin1 = false;
    for c in input.chars() {
        let code = c as u32;
        if code > 0xFF {
            return input.to_string();
        }
        if code >= 0x80 {
            has_high_latin1 = true;
        }
    }
    if !has_high_latin1 {
        return input.to_string();
    }
    let raw_bytes: Vec<u8> = input.chars().map(|c| c as u8).collect();
    // 1. If raw bytes are valid multi-byte UTF-8 (UTF-8 stored as Latin-1), decode directly.
    if let Ok(utf8) = std::str::from_utf8(&raw_bytes) {
        return utf8.to_string();
    }
    // 2. Require high-byte pairs (`>= 0x81` consecutive bytes); isolated accented letters like "Café" / "Björk"
    //    have single high bytes surrounded by ASCII and must remain untouched.
    let has_adjacent_high = raw_bytes.windows(2).any(|w| w[0] >= 0x81 && w[1] >= 0x40 && (w[1] >= 0x80 || w[0] >= 0xA1));
    if !has_adjacent_high {
        return input.to_string();
    }
    let mut detector = EncodingDetector::new(Iso2022JpDetection::Allow);
    detector.feed(&raw_bytes, true);
    let enc = detector.guess(None, Utf8Detection::Allow);
    // Do not force-redecode if detector believes this is Western European Windows-1252.
    if enc == encoding_rs::WINDOWS_1252 || enc == encoding_rs::ISO_8859_2 || enc == encoding_rs::ISO_8859_15 {
        return input.to_string();
    }
    let decoded = decode_text_smart(&raw_bytes);
    if !decoded.contains('\u{FFFD}') && decoded.chars().any(is_cjk_or_kana_or_hangul) {
        decoded
    } else {
        input.to_string()
    }
}
