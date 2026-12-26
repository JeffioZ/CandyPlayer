//! Automatic GBK / Big5 / Shift-JIS / UTF-16 / UTF-8 encoding detection & pseudo-Latin1 ID3 tag repair.

use chardetng::EncodingDetector;
use encoding_rs::{UTF_8, UTF_16BE, UTF_16LE};

/// Decode arbitrary subtitle, lyric, or playlist bytes into clean UTF-8 without mojibake.
pub fn decode_text_smart(bytes: &[u8]) -> String {
    if bytes.is_empty() {
        return String::new();
    }
    // 1. Explicit BOM checks
    if let Some(stripped) = bytes.strip_prefix(&[0xEF, 0xBB, 0xBF]) {
        return String::from_utf8_lossy(stripped).into_owned();
    }
    if let Some(stripped) = bytes.strip_prefix(&[0xFF, 0xFE]) {
        let (cow, _, _) = UTF_16LE.decode(stripped);
        return cow.into_owned();
    }
    if let Some(stripped) = bytes.strip_prefix(&[0xFE, 0xFF]) {
        let (cow, _, _) = UTF_16BE.decode(stripped);
        return cow.into_owned();
    }

    // 2. Valid UTF-8 fast path
    if let Ok(valid) = std::str::from_utf8(bytes) {
        return valid.to_string();
    }

    // 3. Statistical CJK detector (GB18030/GBK, Big5, Shift-JIS, EUC-KR, Windows-1252)
    let mut detector = EncodingDetector::new();
    detector.feed(bytes, true);
    let enc = detector.guess(None, true);
    let (cow, _, _) = enc.decode(bytes);
    if enc == UTF_8 {
        let (gbk_cow, _, had_err) = encoding_rs::GB18030.decode(bytes);
        if !had_err {
            return gbk_cow.into_owned();
        }
    }
    cow.into_owned()
}

/// Repair legacy ID3v1 / ID3v2 pseudo-Latin1 strings where GBK/Big5/Shift-JIS bytes were stored as U+0080..U+00FF.
pub fn repair_pseudo_latin1(input: &str) -> String {
    let has_high_latin1 = input.chars().any(|c| ('\u{0080}'..='\u{00FF}').contains(&c));
    let all_within_u8 = input.chars().all(|c| (c as u32) <= 0xFF);
    if !has_high_latin1 || !all_within_u8 {
        return input.to_string();
    }
    let raw_bytes: Vec<u8> = input.chars().map(|c| c as u8).collect();
    let decoded = decode_text_smart(&raw_bytes);
    if decoded.contains('\u{FFFD}') {
        input.to_string()
    } else {
        decoded
    }
}
