//! Canonical 94-format file association catalog (5 groups: 18 + 18 + 15 + 17 + 26) & zero-alloc drop classification.

use serde::{Deserialize, Serialize};
use std::path::Path;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum AssocCategory {
    MainVideo,
    DiscBroadcastVideo,
    HiResAudio,
    StandardAudio,
    LegacyVideoAndPlaylist,
}

impl AssocCategory {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::MainVideo => "主流视频",
            Self::DiscBroadcastVideo => "蓝光原盘 / DVD 与广电封装",
            Self::HiResAudio => "无损与高解析音频",
            Self::StandardAudio => "常规音频与伴音",
            Self::LegacyVideoAndPlaylist => "其他传统视频与播放列表",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ExtensionMediaRole {
    Video,
    Audio,
    Playlist,
    Subtitle,
    Lyrics,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FormatEntry {
    pub ext: &'static str,
    pub category: AssocCategory,
    pub role: ExtensionMediaRole,
    pub recommended_default: bool,
}

/// Shared canonical subtitle extensions consumed by drop classification, auto-matcher, and file dialogs.
pub const SUBTITLE_EXTENSIONS: &[&str] = &[
    "srt", "ass", "ssa", "vtt", "sup", "sub", "idx", "smi", "sami",
];

/// Shared canonical lyrics extensions consumed by drop classification and file dialogs.
pub const LYRICS_EXTENSIONS: &[&str] = &["lrc", "elrc", "ttml", "yrc", "qrc", "trc", "krc"];

macro_rules! format_catalog {
    ($(($cat:ident, $role:ident, $def:expr) => [$($ext:literal),* $(,)?]),* $(,)?) => {
        pub const FORMAT_CATALOG: &[FormatEntry] = &[
            $($(FormatEntry {
                ext: $ext,
                category: AssocCategory::$cat,
                role: ExtensionMediaRole::$role,
                recommended_default: $def,
            },)*)*
        ];

        #[inline]
        fn lookup_catalog_lower(ext: &str) -> Option<(AssocCategory, ExtensionMediaRole)> {
            match ext {
                $($($ext => Some((AssocCategory::$cat, ExtensionMediaRole::$role)),)*)*
                _ => None,
            }
        }
    };
}

// Full 94-format media & playlist catalog aligned with CandyPlayer's GPL audiophile `libmpv` build.
format_catalog! {
    // 1. Mainstream Video (18)
    (MainVideo, Video, true) => [
        "mp4", "mkv", "mov", "avi", "wmv", "flv", "f4v", "webm", "m4v",
        "mpg", "mpeg", "mpe", "rmvb", "rm", "asf", "3gp", "3g2", "divx",
    ],
    // 2. Blu-ray / DVD & Broadcast (18)
    (DiscBroadcastVideo, Video, true) => [
        "iso", "bdmv", "mpls", "m2ts", "ts", "mts", "m2t", "tp", "vob",
        "ifo", "vro", "dat", "m2v", "m1v", "m2p", "wtv", "dvr-ms", "mxf",
    ],
    // 3. Lossless & Hi-Res Audio (15)
    (HiResAudio, Audio, true) => [
        "flac", "alac", "wav", "ape", "dsf", "dff", "wv", "tta", "tak",
        "aiff", "aif", "dts", "dtshd", "thd", "caf",
    ],
    // 4. Standard Audio & Companion Tracks (17)
    (StandardAudio, Audio, true) => [
        "mp3", "aac", "m4a", "m4b", "ogg", "oga", "opus", "spx", "wma",
        "ac3", "eac3", "mka", "mp2", "mpc", "amr", "ra", "mid",
    ],
    // 5. Legacy Video & Raw Streams (18) + Playlists (8)
    (LegacyVideoAndPlaylist, Video, false) => [
        "ogv", "ogm", "qt", "wm", "wmp", "3gpp", "3gp2", "264", "h264",
        "265", "h265", "hevc", "mk3d", "ivf", "y4m", "vpy", "bik", "dv",
    ],
    (LegacyVideoAndPlaylist, Playlist, false) => [
        "m3u", "m3u8", "cue", "pls", "xspf", "wpl", "dpl", "asx",
    ],
}

#[inline]
fn lower_ext_stack<'a>(path: &Path, buf: &'a mut [u8; 16]) -> Option<&'a str> {
    let ext = path.extension()?.to_str()?;
    let bytes = ext.as_bytes();
    if bytes.is_empty() || bytes.len() > buf.len() {
        return None;
    }
    for (dst, &src) in buf.iter_mut().zip(bytes) {
        *dst = src.to_ascii_lowercase();
    }
    std::str::from_utf8(&buf[..bytes.len()]).ok()
}

#[inline]
fn is_disc_root(path: &Path) -> bool {
    path.file_name()
        .is_some_and(|n| n.eq_ignore_ascii_case("BDMV") || n.eq_ignore_ascii_case("VIDEO_TS"))
}

pub fn classify_path(path: &Path) -> Option<ExtensionMediaRole> {
    if is_disc_root(path) {
        return Some(ExtensionMediaRole::Video);
    }
    let mut buf = [0u8; 16];
    let ext = lower_ext_stack(path, &mut buf)?;
    match ext {
        "srt" | "ass" | "ssa" | "vtt" | "sup" | "sub" | "idx" | "smi" | "sami" => {
            Some(ExtensionMediaRole::Subtitle)
        }
        "lrc" | "elrc" | "ttml" | "yrc" | "qrc" | "trc" | "krc" => Some(ExtensionMediaRole::Lyrics),
        _ => lookup_catalog_lower(ext).map(|(_, role)| role),
    }
}

/// Classify a media path into one of the 5 canonical file-association categories.
pub fn classify_assoc_category(path: &Path) -> Option<AssocCategory> {
    if is_disc_root(path) {
        return Some(AssocCategory::DiscBroadcastVideo);
    }
    let mut buf = [0u8; 16];
    let ext = lower_ext_stack(path, &mut buf)?;
    lookup_catalog_lower(ext).map(|(cat, _)| cat)
}
