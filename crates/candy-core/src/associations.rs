//! Canonical 80-format file association catalog (5 groups: 18 + 16 + 12 + 14 + 20) & drop classification.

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

/// Exact 80 formats aligned 1:1 with `proto/template.html` and `PROPOSAL.md` Section 四.4.5.
pub const FORMAT_CATALOG: &[FormatEntry] = &[
    // 1. Mainstream Video (18)
    FormatEntry { ext: "mp4", category: AssocCategory::MainVideo, role: ExtensionMediaRole::Video, recommended_default: true },
    FormatEntry { ext: "mkv", category: AssocCategory::MainVideo, role: ExtensionMediaRole::Video, recommended_default: true },
    FormatEntry { ext: "mov", category: AssocCategory::MainVideo, role: ExtensionMediaRole::Video, recommended_default: true },
    FormatEntry { ext: "avi", category: AssocCategory::MainVideo, role: ExtensionMediaRole::Video, recommended_default: true },
    FormatEntry { ext: "wmv", category: AssocCategory::MainVideo, role: ExtensionMediaRole::Video, recommended_default: true },
    FormatEntry { ext: "flv", category: AssocCategory::MainVideo, role: ExtensionMediaRole::Video, recommended_default: true },
    FormatEntry { ext: "f4v", category: AssocCategory::MainVideo, role: ExtensionMediaRole::Video, recommended_default: true },
    FormatEntry { ext: "webm", category: AssocCategory::MainVideo, role: ExtensionMediaRole::Video, recommended_default: true },
    FormatEntry { ext: "m4v", category: AssocCategory::MainVideo, role: ExtensionMediaRole::Video, recommended_default: true },
    FormatEntry { ext: "mpg", category: AssocCategory::MainVideo, role: ExtensionMediaRole::Video, recommended_default: true },
    FormatEntry { ext: "mpeg", category: AssocCategory::MainVideo, role: ExtensionMediaRole::Video, recommended_default: true },
    FormatEntry { ext: "mpe", category: AssocCategory::MainVideo, role: ExtensionMediaRole::Video, recommended_default: true },
    FormatEntry { ext: "rmvb", category: AssocCategory::MainVideo, role: ExtensionMediaRole::Video, recommended_default: true },
    FormatEntry { ext: "rm", category: AssocCategory::MainVideo, role: ExtensionMediaRole::Video, recommended_default: true },
    FormatEntry { ext: "asf", category: AssocCategory::MainVideo, role: ExtensionMediaRole::Video, recommended_default: true },
    FormatEntry { ext: "3gp", category: AssocCategory::MainVideo, role: ExtensionMediaRole::Video, recommended_default: true },
    FormatEntry { ext: "3g2", category: AssocCategory::MainVideo, role: ExtensionMediaRole::Video, recommended_default: true },
    FormatEntry { ext: "divx", category: AssocCategory::MainVideo, role: ExtensionMediaRole::Video, recommended_default: true },
    // 2. Blu-ray / DVD & Broadcast (16)
    FormatEntry { ext: "iso", category: AssocCategory::DiscBroadcastVideo, role: ExtensionMediaRole::Video, recommended_default: true },
    FormatEntry { ext: "m2ts", category: AssocCategory::DiscBroadcastVideo, role: ExtensionMediaRole::Video, recommended_default: true },
    FormatEntry { ext: "ts", category: AssocCategory::DiscBroadcastVideo, role: ExtensionMediaRole::Video, recommended_default: true },
    FormatEntry { ext: "mts", category: AssocCategory::DiscBroadcastVideo, role: ExtensionMediaRole::Video, recommended_default: true },
    FormatEntry { ext: "m2t", category: AssocCategory::DiscBroadcastVideo, role: ExtensionMediaRole::Video, recommended_default: true },
    FormatEntry { ext: "tp", category: AssocCategory::DiscBroadcastVideo, role: ExtensionMediaRole::Video, recommended_default: true },
    FormatEntry { ext: "vob", category: AssocCategory::DiscBroadcastVideo, role: ExtensionMediaRole::Video, recommended_default: true },
    FormatEntry { ext: "ifo", category: AssocCategory::DiscBroadcastVideo, role: ExtensionMediaRole::Video, recommended_default: true },
    FormatEntry { ext: "vro", category: AssocCategory::DiscBroadcastVideo, role: ExtensionMediaRole::Video, recommended_default: true },
    FormatEntry { ext: "dat", category: AssocCategory::DiscBroadcastVideo, role: ExtensionMediaRole::Video, recommended_default: true },
    FormatEntry { ext: "m2v", category: AssocCategory::DiscBroadcastVideo, role: ExtensionMediaRole::Video, recommended_default: true },
    FormatEntry { ext: "m1v", category: AssocCategory::DiscBroadcastVideo, role: ExtensionMediaRole::Video, recommended_default: true },
    FormatEntry { ext: "m2p", category: AssocCategory::DiscBroadcastVideo, role: ExtensionMediaRole::Video, recommended_default: true },
    FormatEntry { ext: "wtv", category: AssocCategory::DiscBroadcastVideo, role: ExtensionMediaRole::Video, recommended_default: true },
    FormatEntry { ext: "dvr-ms", category: AssocCategory::DiscBroadcastVideo, role: ExtensionMediaRole::Video, recommended_default: true },
    FormatEntry { ext: "mxf", category: AssocCategory::DiscBroadcastVideo, role: ExtensionMediaRole::Video, recommended_default: true },
    // 3. Lossless & Hi-Res Audio (12)
    FormatEntry { ext: "flac", category: AssocCategory::HiResAudio, role: ExtensionMediaRole::Audio, recommended_default: true },
    FormatEntry { ext: "alac", category: AssocCategory::HiResAudio, role: ExtensionMediaRole::Audio, recommended_default: true },
    FormatEntry { ext: "wav", category: AssocCategory::HiResAudio, role: ExtensionMediaRole::Audio, recommended_default: true },
    FormatEntry { ext: "ape", category: AssocCategory::HiResAudio, role: ExtensionMediaRole::Audio, recommended_default: true },
    FormatEntry { ext: "dsf", category: AssocCategory::HiResAudio, role: ExtensionMediaRole::Audio, recommended_default: true },
    FormatEntry { ext: "dff", category: AssocCategory::HiResAudio, role: ExtensionMediaRole::Audio, recommended_default: true },
    FormatEntry { ext: "wv", category: AssocCategory::HiResAudio, role: ExtensionMediaRole::Audio, recommended_default: true },
    FormatEntry { ext: "tta", category: AssocCategory::HiResAudio, role: ExtensionMediaRole::Audio, recommended_default: true },
    FormatEntry { ext: "tak", category: AssocCategory::HiResAudio, role: ExtensionMediaRole::Audio, recommended_default: true },
    FormatEntry { ext: "aiff", category: AssocCategory::HiResAudio, role: ExtensionMediaRole::Audio, recommended_default: true },
    FormatEntry { ext: "aif", category: AssocCategory::HiResAudio, role: ExtensionMediaRole::Audio, recommended_default: true },
    FormatEntry { ext: "dts", category: AssocCategory::HiResAudio, role: ExtensionMediaRole::Audio, recommended_default: true },
    // 4. Standard Audio & Companion Tracks (14)
    FormatEntry { ext: "mp3", category: AssocCategory::StandardAudio, role: ExtensionMediaRole::Audio, recommended_default: true },
    FormatEntry { ext: "aac", category: AssocCategory::StandardAudio, role: ExtensionMediaRole::Audio, recommended_default: true },
    FormatEntry { ext: "m4a", category: AssocCategory::StandardAudio, role: ExtensionMediaRole::Audio, recommended_default: true },
    FormatEntry { ext: "ogg", category: AssocCategory::StandardAudio, role: ExtensionMediaRole::Audio, recommended_default: true },
    FormatEntry { ext: "opus", category: AssocCategory::StandardAudio, role: ExtensionMediaRole::Audio, recommended_default: true },
    FormatEntry { ext: "wma", category: AssocCategory::StandardAudio, role: ExtensionMediaRole::Audio, recommended_default: true },
    FormatEntry { ext: "ac3", category: AssocCategory::StandardAudio, role: ExtensionMediaRole::Audio, recommended_default: true },
    FormatEntry { ext: "eac3", category: AssocCategory::StandardAudio, role: ExtensionMediaRole::Audio, recommended_default: true },
    FormatEntry { ext: "mka", category: AssocCategory::StandardAudio, role: ExtensionMediaRole::Audio, recommended_default: true },
    FormatEntry { ext: "mp2", category: AssocCategory::StandardAudio, role: ExtensionMediaRole::Audio, recommended_default: true },
    FormatEntry { ext: "mpc", category: AssocCategory::StandardAudio, role: ExtensionMediaRole::Audio, recommended_default: true },
    FormatEntry { ext: "amr", category: AssocCategory::StandardAudio, role: ExtensionMediaRole::Audio, recommended_default: true },
    FormatEntry { ext: "ra", category: AssocCategory::StandardAudio, role: ExtensionMediaRole::Audio, recommended_default: true },
    FormatEntry { ext: "mid", category: AssocCategory::StandardAudio, role: ExtensionMediaRole::Audio, recommended_default: true },
    // 5. Legacy Video & Playlists (20)
    FormatEntry { ext: "ogv", category: AssocCategory::LegacyVideoAndPlaylist, role: ExtensionMediaRole::Video, recommended_default: false },
    FormatEntry { ext: "ogm", category: AssocCategory::LegacyVideoAndPlaylist, role: ExtensionMediaRole::Video, recommended_default: false },
    FormatEntry { ext: "qt", category: AssocCategory::LegacyVideoAndPlaylist, role: ExtensionMediaRole::Video, recommended_default: false },
    FormatEntry { ext: "wm", category: AssocCategory::LegacyVideoAndPlaylist, role: ExtensionMediaRole::Video, recommended_default: false },
    FormatEntry { ext: "wmp", category: AssocCategory::LegacyVideoAndPlaylist, role: ExtensionMediaRole::Video, recommended_default: false },
    FormatEntry { ext: "3gpp", category: AssocCategory::LegacyVideoAndPlaylist, role: ExtensionMediaRole::Video, recommended_default: false },
    FormatEntry { ext: "3gp2", category: AssocCategory::LegacyVideoAndPlaylist, role: ExtensionMediaRole::Video, recommended_default: false },
    FormatEntry { ext: "264", category: AssocCategory::LegacyVideoAndPlaylist, role: ExtensionMediaRole::Video, recommended_default: false },
    FormatEntry { ext: "265", category: AssocCategory::LegacyVideoAndPlaylist, role: ExtensionMediaRole::Video, recommended_default: false },
    FormatEntry { ext: "hevc", category: AssocCategory::LegacyVideoAndPlaylist, role: ExtensionMediaRole::Video, recommended_default: false },
    FormatEntry { ext: "bik", category: AssocCategory::LegacyVideoAndPlaylist, role: ExtensionMediaRole::Video, recommended_default: false },
    FormatEntry { ext: "dv", category: AssocCategory::LegacyVideoAndPlaylist, role: ExtensionMediaRole::Video, recommended_default: false },
    FormatEntry { ext: "m3u", category: AssocCategory::LegacyVideoAndPlaylist, role: ExtensionMediaRole::Playlist, recommended_default: false },
    FormatEntry { ext: "m3u8", category: AssocCategory::LegacyVideoAndPlaylist, role: ExtensionMediaRole::Playlist, recommended_default: false },
    FormatEntry { ext: "cue", category: AssocCategory::LegacyVideoAndPlaylist, role: ExtensionMediaRole::Playlist, recommended_default: false },
    FormatEntry { ext: "pls", category: AssocCategory::LegacyVideoAndPlaylist, role: ExtensionMediaRole::Playlist, recommended_default: false },
    FormatEntry { ext: "xspf", category: AssocCategory::LegacyVideoAndPlaylist, role: ExtensionMediaRole::Playlist, recommended_default: false },
    FormatEntry { ext: "wpl", category: AssocCategory::LegacyVideoAndPlaylist, role: ExtensionMediaRole::Playlist, recommended_default: false },
    FormatEntry { ext: "dpl", category: AssocCategory::LegacyVideoAndPlaylist, role: ExtensionMediaRole::Playlist, recommended_default: false },
    FormatEntry { ext: "asx", category: AssocCategory::LegacyVideoAndPlaylist, role: ExtensionMediaRole::Playlist, recommended_default: false },
];

pub fn classify_path(path: &Path) -> Option<ExtensionMediaRole> {
    if path.file_name().is_some_and(|n| n.eq_ignore_ascii_case("BDMV")) {
        return Some(ExtensionMediaRole::Video);
    }
    let ext = path.extension()?.to_str()?.to_ascii_lowercase();
    match ext.as_str() {
        "srt" | "ass" | "ssa" | "vtt" | "sup" | "sub" | "idx" => Some(ExtensionMediaRole::Subtitle),
        "lrc" | "elrc" | "ttml" | "yrc" | "qrc" | "trc" | "krc" => Some(ExtensionMediaRole::Lyrics),
        _ => FORMAT_CATALOG
            .iter()
            .find(|e| e.ext == ext)
            .map(|e| e.role),
    }
}
