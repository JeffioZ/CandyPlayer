//! Shared pure-Rust utilities: FNV-1a hashing, URI percent coding, XML escaping/entities, path safety, and fast case-insensitive search.

use quick_xml::events::BytesRef;
use std::path::{Component, Path};

/// Incremental 64-bit FNV-1a hasher (zero external dependency).
#[derive(Debug, Clone, Copy)]
pub struct Fnv1a64(u64);

impl Default for Fnv1a64 {
    fn default() -> Self {
        Self(0xcbf2_9ce4_8422_2325)
    }
}

impl Fnv1a64 {
    #[inline]
    pub fn update(&mut self, bytes: &[u8]) {
        for &b in bytes {
            self.0 ^= u64::from(b);
            self.0 = self.0.wrapping_mul(0x0100_0000_01b3);
        }
    }

    #[inline]
    pub fn finish(self) -> u64 {
        self.0
    }
}

#[inline]
pub fn fnv1a_64(bytes: &[u8]) -> u64 {
    let mut h = Fnv1a64::default();
    h.update(bytes);
    h.finish()
}

/// Validate that `seg` is a single normal path segment (rejects empty, `.`, `..`, `/`, `\`, NUL).
#[inline]
pub fn is_safe_single_segment(seg: &str) -> bool {
    if seg.is_empty() || seg.contains(['/', '\\', '\0']) {
        return false;
    }
    let mut comps = Path::new(seg).components();
    matches!((comps.next(), comps.next()), (Some(Component::Normal(_)), None))
}

#[inline]
fn hex_val(b: u8) -> Option<u8> {
    match b {
        b'0'..=b'9' => Some(b - b'0'),
        b'a'..=b'f' => Some(b - b'a' + 10),
        b'A'..=b'F' => Some(b - b'A' + 10),
        _ => None,
    }
}

/// Percent-decode a URI component (`%XX` -> byte), preserving invalid sequences literally.
pub fn percent_decode(input: &str) -> String {
    if !input.as_bytes().contains(&b'%') {
        return input.to_string();
    }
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

/// Percent-encode a single URI path segment (encodes `%`, `?`, `#`, spaces, controls, and `/` / `\`).
pub fn percent_encode_segment(input: &str) -> String {
    const HEX: &[u8; 16] = b"0123456789ABCDEF";
    let mut out = String::with_capacity(input.len());
    for &b in input.as_bytes() {
        let safe = b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.' | b'~' | b'(' | b')' | b'[' | b']' | b'!' | b'\'' | b',' | b';' | b'=' | b'+' | b'@' | b'$' | b'&');
        if safe || b >= 0x80 {
            out.push(b as char);
        } else {
            out.push('%');
            out.push(HEX[(b >> 4) as usize] as char);
            out.push(HEX[(b & 0x0F) as usize] as char);
        }
    }
    // Re-encode raw UTF-8 bytes cleanly if non-ASCII was pushed above
    if input.is_ascii() {
        return out;
    }
    let mut utf8_out = String::with_capacity(input.len());
    for ch in input.chars() {
        if ch.is_ascii() {
            let b = ch as u8;
            if b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.' | b'~' | b'(' | b')' | b'[' | b']' | b'!' | b'\'' | b',' | b';' | b'=' | b'+' | b'@' | b'$' | b'&') {
                utf8_out.push(ch);
            } else {
                utf8_out.push('%');
                utf8_out.push(HEX[(b >> 4) as usize] as char);
                utf8_out.push(HEX[(b & 0x0F) as usize] as char);
            }
        } else {
            utf8_out.push(ch);
        }
    }
    utf8_out
}

/// Escape XML special characters (`&`, `<`, `>`, `"`, `'`).
pub fn xml_escape(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for ch in s.chars() {
        match ch {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&apos;"),
            _ => out.push(ch),
        }
    }
    out
}

/// Unescape named XML entities (`&amp;`, `&lt;`, `&gt;`, `&quot;`, `&apos;`) and numeric char refs (`&#39;`, `&#x27;`).
pub fn xml_unescape(s: &str) -> String {
    if !s.contains('&') {
        return s.to_string();
    }
    let mut out = String::with_capacity(s.len());
    let mut rest = s;
    while let Some(amp) = rest.find('&') {
        out.push_str(&rest[..amp]);
        let after = &rest[amp + 1..];
        let Some(semi) = after.find(';') else {
            out.push_str(&rest[amp..]);
            return out;
        };
        let entity = &after[..semi];
        if let Some(ch) = resolve_xml_entity_str(entity) {
            out.push(ch);
        } else {
            out.push('&');
            out.push_str(entity);
            out.push(';');
        }
        rest = &after[semi + 1..];
    }
    out.push_str(rest);
    out
}

#[inline]
pub fn resolve_xml_entity_str(entity: &str) -> Option<char> {
    match entity {
        "amp" => Some('&'),
        "lt" => Some('<'),
        "gt" => Some('>'),
        "quot" => Some('"'),
        "apos" => Some('\''),
        s if s.starts_with('#') => {
            let num = &s[1..];
            let code = if let Some(hex) = num.strip_prefix('x').or_else(|| num.strip_prefix('X')) {
                u32::from_str_radix(hex, 16).ok()?
            } else {
                num.parse::<u32>().ok()?
            };
            char::from_u32(code)
        }
        _ => None,
    }
}

/// Resolve a `quick_xml` `Event::GeneralRef` payload into its decoded string.
pub fn resolve_xml_general_ref(g: &BytesRef<'_>) -> Option<String> {
    let raw: &str = g.as_ref();
    if let Some(ch) = resolve_xml_entity_str(raw) {
        return Some(ch.to_string());
    }
    g.resolve_char_ref()
        .ok()
        .flatten()
        .map(|c| c.to_string())
        .or_else(|| Some(format!("&{raw};")))
}

/// Zero-allocation case-insensitive substring check when `needle_lower` is ASCII, with Unicode fallback.
#[inline]
pub fn contains_case_insensitive(haystack: &str, needle_lower: &str) -> bool {
    if needle_lower.is_empty() {
        return true;
    }
    if needle_lower.is_ascii() {
        let nb = needle_lower.as_bytes();
        let hb = haystack.as_bytes();
        if nb.len() > hb.len() {
            return false;
        }
        let first = nb[0];
        let limit = hb.len() - nb.len();
        let mut i = 0;
        while i <= limit {
            if hb[i].to_ascii_lowercase() == first
                && hb[i + 1..i + nb.len()]
                    .iter()
                    .zip(&nb[1..])
                    .all(|(h, n)| h.to_ascii_lowercase() == *n)
            {
                return true;
            }
            i += 1;
        }
        return false;
    }
    haystack.to_lowercase().contains(needle_lower)
}
