//! Immutable `PlaybackSnapshot` and domain value types driving the UI layer.

pub mod media_state;
pub mod persistence;

use serde::{Deserialize, Serialize};
use std::path::PathBuf;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum MediaKind {
    #[default]
    Empty,
    Video,
    Audio,
    Disc,
}

impl MediaKind {
    /// Zero-alloc SQLite representation compatible with legacy `serde_json` values.
    #[inline]
    pub const fn as_db_str(self) -> &'static str {
        match self {
            Self::Empty => "\"Empty\"",
            Self::Video => "\"Video\"",
            Self::Audio => "\"Audio\"",
            Self::Disc => "\"Disc\"",
        }
    }

    #[inline]
    pub fn from_db_str(s: &str, fallback: Self) -> Self {
        match s.trim_matches('"') {
            "Empty" => Self::Empty,
            "Video" => Self::Video,
            "Audio" => Self::Audio,
            "Disc" => Self::Disc,
            _ => fallback,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum MediaOrigin {
    #[default]
    Local,
    Nas,
    Stream,
}

impl MediaOrigin {
    #[inline]
    pub const fn as_db_str(self) -> &'static str {
        match self {
            Self::Local => "\"Local\"",
            Self::Nas => "\"Nas\"",
            Self::Stream => "\"Stream\"",
        }
    }

    #[inline]
    pub fn from_db_str(s: &str) -> Self {
        match s.trim_matches('"') {
            "Nas" => Self::Nas,
            "Stream" => Self::Stream,
            _ => Self::Local,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum VideoMode {
    #[default]
    Original,
    Cinema,
    Anime4K,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum AspectRatio {
    #[default]
    Original,
    W16H9,
    W21H9,
    W4H3,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum FitMode {
    #[default]
    Contain,
    Cover,
    Fill,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum AudioScene {
    #[default]
    Original,
    ClearVoice,
    LateNight,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum ChannelMode {
    #[default]
    Auto,
    StereoDownmix,
    Surround51,
    Surround71,
    LeftOnly,
    RightOnly,
    Mono,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum LoopMode {
    #[default]
    Sequential,
    LoopPlaylist,
    LoopSingle,
    Shuffle,
    PauseAfterCurrent,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum AfterPlayAction {
    #[default]
    None,
    QuitPlayer,
    SystemSleep,
    LockScreen,
    Shutdown,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum OsdStyle {
    #[default]
    CompactGraphic,
    MinimalText,
    Off,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum PinMode {
    #[default]
    Off,
    WhilePlaying,
    Always,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum SubtitleTrackKind {
    #[default]
    SrtOrVtt,
    AssOrSsa,
    PgsOrVobSub,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TrackInfo {
    pub id: i64,
    pub title: String,
    pub lang: Option<String>,
    pub codec: String,
    pub meta_summary: String,
    pub short_tag: String,
    pub is_external: bool,
    pub sub_kind: Option<SubtitleTrackKind>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ChapterInfo {
    pub index: usize,
    pub title: String,
    pub start_sec: f64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Default)]
pub struct FormatCertification {
    pub video_badge: Option<String>,
    pub video_sub: Option<String>,
    pub audio_badge: Option<String>,
    pub audio_sub: Option<String>,
    pub is_dual_dolby: bool,
    pub is_hdr_active: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum ErrorKind {
    MissingFile,
    CorruptOrUnsupported,
    NetworkDisconnected,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ErrorRecoveryState {
    pub kind: ErrorKind,
    pub title: String,
    pub display_path: String,
    pub detail: String,
    #[serde(default)]
    pub technical_detail: Option<String>,
    pub raw_path: PathBuf,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub struct EphemeralVideoTuning {
    pub rotation_deg: i32,
    pub flip_h: bool,
    pub flip_v: bool,
    pub brightness: i8,
    pub contrast: i8,
    pub saturation: i8,
    pub hue: i8,
    pub gamma: i8,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PlaybackSnapshot {
    pub media_path: Option<PathBuf>,
    pub filename: String,
    pub media_kind: MediaKind,
    pub origin: MediaOrigin,
    pub is_playing: bool,
    pub is_loading: bool,
    pub loading_subtitle: String,
    pub position_sec: f64,
    pub duration_sec: f64,
    pub buffered_ratio: f32,
    pub volume_percent: u16,
    pub muted: bool,
    pub speed: f64,
    pub hold_speed: Option<f64>,
    pub audio_only_mode: bool,
    pub mini_audio_mode: bool,
    pub hwdec_active: bool,
    pub hwdec_current: String,
    pub video_codec: String,
    pub audio_codec: String,
    pub audio_channels: u8,
    pub hdr_passthrough_active: bool,
    pub video_mode: VideoMode,
    pub aspect_ratio: AspectRatio,
    pub fit_mode: FitMode,
    pub video_tuning: EphemeralVideoTuning,
    pub audio_scene: AudioScene,
    pub channel_mode: ChannelMode,
    pub audio_delay_ms: i64,
    pub sub_delay_ms: i64,
    pub ass_override: bool,
    pub ab_loop: Option<(f64, Option<f64>)>,
    pub audio_tracks: Vec<TrackInfo>,
    pub sub_tracks: Vec<TrackInfo>,
    pub active_audio_id: Option<i64>,
    pub active_sub_id: Option<i64>,
    pub secondary_sub_id: Option<i64>,
    pub chapters: Vec<ChapterInfo>,
    pub certification: FormatCertification,
    pub specs_anchor_label: String,
    pub fps: f64,
    pub video_bitrate_kbps: u32,
    pub dropped_frames: u64,
    pub av_sync_ms: f64,
    pub active_error: Option<ErrorRecoveryState>,
}

impl Default for PlaybackSnapshot {
    fn default() -> Self {
        Self {
            media_path: None,
            filename: String::new(),
            media_kind: MediaKind::Empty,
            origin: MediaOrigin::Local,
            is_playing: false,
            is_loading: false,
            loading_subtitle: String::new(),
            position_sec: 0.0,
            duration_sec: 0.0,
            buffered_ratio: 0.0,
            volume_percent: 80,
            muted: false,
            speed: 1.0,
            hold_speed: None,
            audio_only_mode: false,
            mini_audio_mode: false,
            hwdec_active: true,
            hwdec_current: String::new(),
            video_codec: String::new(),
            audio_codec: String::new(),
            audio_channels: 0,
            hdr_passthrough_active: true,
            video_mode: VideoMode::Original,
            aspect_ratio: AspectRatio::Original,
            fit_mode: FitMode::Contain,
            video_tuning: EphemeralVideoTuning::default(),
            audio_scene: AudioScene::Original,
            channel_mode: ChannelMode::Auto,
            audio_delay_ms: 0,
            sub_delay_ms: 0,
            ass_override: false,
            ab_loop: None,
            audio_tracks: Vec::new(),
            sub_tracks: Vec::new(),
            active_audio_id: None,
            active_sub_id: None,
            secondary_sub_id: None,
            chapters: Vec::new(),
            certification: FormatCertification::default(),
            specs_anchor_label: String::new(),
            fps: 0.0,
            video_bitrate_kbps: 0,
            dropped_frames: 0,
            av_sync_ms: 0.0,
            active_error: None,
        }
    }
}
