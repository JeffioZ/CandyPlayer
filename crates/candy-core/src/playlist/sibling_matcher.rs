//! Smart sibling episode matcher: matches ONLY same-prefix sequential episodes (cap 200), never random Downloads files.

use crate::associations::{ExtensionMediaRole, classify_path};
use crate::playlist::sort::natural_cmp;
use std::fs;
use std::path::{Path, PathBuf};

pub const MAX_SIBLING_EPISODES: usize = 200;

#[derive(Debug, Clone, PartialEq, Eq)]
struct EpisodeSignature {
    normalized_prefix: String,
    season: Option<u32>,
    role: ExtensionMediaRole,
}

/// Given an opened single file, scan its parent directory (cap 200 matches, windowed around the opened file).
pub fn find_sibling_episodes(opened_file: &Path) -> Vec<PathBuf> {
    let Some(target_sig) = extract_episode_signature(opened_file) else {
        return vec![opened_file.to_path_buf()];
    };
    let Some(parent) = opened_file.parent() else {
        return vec![opened_file.to_path_buf()];
    };
    let Ok(entries) = fs::read_dir(parent) else {
        return vec![opened_file.to_path_buf()];
    };

    let opened_name = opened_file.file_name();
    let mut matched: Vec<PathBuf> = entries
        .flatten()
        .filter(|e| e.file_type().is_ok_and(|ft| ft.is_file() || ft.is_symlink()))
        .map(|e| e.path())
        .filter(|p| p.is_file())
        .filter(|p| {
            extract_episode_signature(p).is_some_and(|sig| {
                sig.role == target_sig.role
                    && sig.normalized_prefix == target_sig.normalized_prefix
                    && sig.season == target_sig.season
            })
        })
        .collect();

    if !matched
        .iter()
        .any(|p| p == opened_file || (opened_name.is_some() && p.file_name() == opened_name))
    {
        matched.push(opened_file.to_path_buf());
    }
    matched.sort_by(|a, b| {
        let na = a.file_name().unwrap_or_default().to_string_lossy();
        let nb = b.file_name().unwrap_or_default().to_string_lossy();
        natural_cmp(&na, &nb)
    });
    if matched.len() > MAX_SIBLING_EPISODES {
        let anchor = matched
            .iter()
            .position(|p| p == opened_file || (opened_name.is_some() && p.file_name() == opened_name))
            .unwrap_or(0);
        let half = MAX_SIBLING_EPISODES / 2;
        let start = anchor
            .saturating_sub(half)
            .min(matched.len() - MAX_SIBLING_EPISODES);
        matched = matched[start..start + MAX_SIBLING_EPISODES].to_vec();
    }
    matched
}

fn extract_episode_signature(path: &Path) -> Option<EpisodeSignature> {
    let role = classify_path(path)?;
    if !matches!(role, ExtensionMediaRole::Video | ExtensionMediaRole::Audio) {
        return None;
    }
    let stem = path.file_stem()?.to_str()?;

    if let Some((prefix, season)) = parse_sxx_eyy(stem) {
        return Some(EpisodeSignature {
            normalized_prefix: clean_prefix(prefix),
            season: Some(season),
            role,
        });
    }
    if let Some(prefix) = parse_ep_tag(stem).or_else(|| parse_cjk_episode(stem)) {
        return Some(EpisodeSignature {
            normalized_prefix: clean_prefix(prefix),
            season: None,
            role,
        });
    }
    None
}

fn clean_prefix(raw: &str) -> String {
    raw.trim_matches(|c: char| {
        c.is_whitespace() || ['.', '_', '-', '[', ']', '(', ')'].contains(&c)
    })
    .to_ascii_lowercase()
}

fn parse_sxx_eyy(stem: &str) -> Option<(&str, u32)> {
    let bytes = stem.as_bytes();
    for i in 0..bytes.len() {
        if (bytes[i] == b'S' || bytes[i] == b's')
            && i + 3 < bytes.len()
            && bytes[i + 1].is_ascii_digit()
        {
            if i > 0 && bytes[i - 1].is_ascii_alphabetic() {
                continue;
            }
            let Some((season, s_end)) = consume_digits(stem, i + 1) else {
                continue;
            };
            if s_end < bytes.len()
                && (bytes[s_end] == b'E' || bytes[s_end] == b'e')
                && consume_digits(stem, s_end + 1).is_some()
            {
                let prefix = &stem[..i];
                if !clean_prefix(prefix).is_empty() {
                    return Some((prefix, season));
                }
            }
        }
    }
    None
}

fn parse_ep_tag(stem: &str) -> Option<&str> {
    let bytes = stem.as_bytes();
    for i in 0..bytes.len() {
        if i > 0 && bytes[i - 1].is_ascii_alphanumeric() {
            continue;
        }
        let rem = &bytes[i..];
        let digit_start = if rem.len() >= 3
            && rem[0].eq_ignore_ascii_case(&b'e')
            && rem[1].eq_ignore_ascii_case(&b'p')
            && (rem[2] == b'.' || rem[2] == b' ')
        {
            Some(i + 3)
        } else if rem.len() >= 2
            && rem[0].eq_ignore_ascii_case(&b'e')
            && rem[1].eq_ignore_ascii_case(&b'p')
        {
            Some(i + 2)
        } else if rem[0].eq_ignore_ascii_case(&b'e') {
            Some(i + 1)
        } else {
            None
        };
        if let Some(ds) = digit_start
            && let Some((_, end)) = consume_digits(stem, ds)
        {
            let valid_boundary = end == bytes.len() || !bytes[end].is_ascii_alphabetic();
            let prefix = &stem[..i];
            if valid_boundary && !clean_prefix(prefix).is_empty() {
                return Some(prefix);
            }
        }
    }
    None
}

fn parse_cjk_episode(stem: &str) -> Option<&str> {
    for (di_pos, _) in stem.match_indices('第') {
        let after_di = &stem[di_pos + '第'.len_utf8()..];
        let digit_len = after_di.chars().take_while(|c| c.is_ascii_digit()).count();
        if digit_len == 0 || after_di[..digit_len].parse::<u32>().is_err() {
            continue;
        }
        let Some(suffix_char) = after_di[digit_len..].chars().next() else {
            continue;
        };
        if !['集', '话', '話', '回', '期', '章'].contains(&suffix_char) {
            continue;
        }
        let prefix = &stem[..di_pos];
        if !clean_prefix(prefix).is_empty() {
            return Some(prefix);
        }
    }
    None
}

fn consume_digits(s: &str, start: usize) -> Option<(u32, usize)> {
    let bytes = s.as_bytes();
    let mut end = start;
    while end < bytes.len() && bytes[end].is_ascii_digit() {
        end += 1;
    }
    if end == start || end - start > 4 {
        return None;
    }
    let val: u32 = s[start..end].parse().ok()?;
    Some((val, end))
}
