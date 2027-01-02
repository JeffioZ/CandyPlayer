//! `PlaybackEngine` trait decoupling UI/Core from raw `libmpv` FFI + deterministic `MockPlaybackEngine`.

use crate::smart_policy::EnginePolicyPlan;
use anyhow::Result;
use candy_core::associations::{ExtensionMediaRole, classify_path};
use candy_core::state::{
    ChapterInfo, FormatCertification, MediaKind, SubtitleTrackKind, TrackInfo,
};
use parking_lot::Mutex;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Default)]
pub struct EngineTelemetry {
    pub position_sec: f64,
    pub duration_sec: f64,
    pub paused: bool,
    pub eof_reached: bool,
    pub idle_active: bool,
    pub file_loaded: bool,
    pub paused_for_cache: bool,
    pub has_video_track: bool,
    pub load_error: Option<String>,
    pub hwdec_current: String,
    pub video_codec: String,
    pub video_codec_desc: String,
    pub audio_codec: String,
    pub audio_codec_desc: String,
    pub audio_channels: u8,
    pub audio_sample_rate: u32,
    pub video_width: u32,
    pub video_height: u32,
    pub fps: f64,
    pub video_bitrate_kbps: u32,
    pub dropped_frames: u64,
    pub av_sync_ms: f64,
    pub media_title: Option<String>,
    pub meta_artist: Option<String>,
    pub meta_album: Option<String>,
    pub certification: FormatCertification,
    pub audio_tracks: Vec<TrackInfo>,
    pub sub_tracks: Vec<TrackInfo>,
    pub active_audio_id: Option<i64>,
    pub active_sub_id: Option<i64>,
    pub secondary_sub_id: Option<i64>,
    pub chapters: Vec<ChapterInfo>,
    pub hardware_fallback_notice: Option<String>,
}

/// Streaming buffer and HTTP header options applied when opening a remote/NAS URI.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RemoteStreamOptions {
    pub headers: Vec<(String, String)>,
    pub demuxer_max_bytes: usize,
    pub demuxer_max_back_bytes: usize,
    pub cache_secs: u32,
}

impl Default for RemoteStreamOptions {
    fn default() -> Self {
        Self {
            headers: Vec::new(),
            demuxer_max_bytes: 256 * 1024 * 1024,
            demuxer_max_back_bytes: 64 * 1024 * 1024,
            cache_secs: 30,
        }
    }
}

pub trait PlaybackEngine: Send + Sync {
    fn backend_name(&self) -> &'static str;
    fn is_live_mpv(&self) -> bool;
    fn attach_window_handle(&self, raw_wid: i64) -> Result<()>;
    fn load_media(&self, path: &Path, start_sec: f64) -> Result<()>;
    fn load_remote_uri(
        &self,
        uri: &str,
        start_sec: f64,
        options: &RemoteStreamOptions,
    ) -> Result<()>;
    fn set_paused(&self, paused: bool) -> Result<()>;
    fn stop(&self) -> Result<()>;
    fn seek_absolute(&self, sec: f64) -> Result<()>;
    fn seek_relative(&self, delta_sec: f64) -> Result<()>;
    /// Re-decode the exact current frame (e.g. when re-enabling `vid=auto` while paused).
    fn seek_exact_refresh(&self) -> Result<()> {
        self.seek_relative(0.0)
    }
    fn frame_step(&self, forward: bool) -> Result<()>;
    fn set_volume(&self, volume_percent: u16) -> Result<()>;
    fn set_muted(&self, muted: bool) -> Result<()>;
    fn set_speed(&self, speed: f64) -> Result<()>;
    fn select_audio_track(&self, track_id: i64) -> Result<()>;
    fn add_external_audio(&self, path: &Path) -> Result<()>;
    fn select_subtitles(&self, primary: Option<i64>, secondary: Option<i64>) -> Result<()>;
    fn add_external_subtitle(&self, path: &Path) -> Result<()>;
    fn apply_policy(&self, plan: &EnginePolicyPlan) -> Result<()>;
    fn set_property_str(&self, name: &str, value: &str) -> Result<()>;
    fn take_screenshot(&self, output_path: &Path, include_subtitles: bool) -> Result<()>;
    fn poll_telemetry(&self) -> EngineTelemetry;
}

/// Pure-Rust deterministic engine used for headless tests and graceful UI startup when `libmpv-2.dll` is absent.
pub struct MockPlaybackEngine {
    inner: Mutex<MockState>,
}

#[derive(Debug)]
struct MockState {
    wid: Option<i64>,
    loaded: Option<PathBuf>,
    kind: MediaKind,
    paused: bool,
    position_sec: f64,
    duration_sec: f64,
    volume_percent: u16,
    muted: bool,
    speed: f64,
    last_policy: Option<EnginePolicyPlan>,
}

impl Default for MockPlaybackEngine {
    fn default() -> Self {
        Self::new()
    }
}

impl MockPlaybackEngine {
    pub fn new() -> Self {
        Self {
            inner: Mutex::new(MockState {
                wid: None,
                loaded: None,
                kind: MediaKind::Empty,
                paused: true,
                position_sec: 0.0,
                duration_sec: 0.0,
                volume_percent: 80,
                muted: false,
                speed: 1.0,
                last_policy: None,
            }),
        }
    }
}

impl PlaybackEngine for MockPlaybackEngine {
    fn backend_name(&self) -> &'static str {
        "CandyEngine Headless Mock (libmpv-2 not loaded)"
    }

    fn is_live_mpv(&self) -> bool {
        false
    }

    fn attach_window_handle(&self, raw_wid: i64) -> Result<()> {
        self.inner.lock().wid = Some(raw_wid);
        Ok(())
    }

    fn load_media(&self, path: &Path, start_sec: f64) -> Result<()> {
        let mut s = self.inner.lock();
        s.kind = match classify_path(path) {
            Some(ExtensionMediaRole::Audio) => MediaKind::Audio,
            _ => MediaKind::Video,
        };
        s.loaded = Some(path.to_path_buf());
        s.duration_sec = if s.kind == MediaKind::Audio { 268.0 } else { 5420.0 };
        s.position_sec = start_sec.clamp(0.0, s.duration_sec);
        s.paused = false;
        Ok(())
    }

    fn load_remote_uri(
        &self,
        uri: &str,
        start_sec: f64,
        _options: &RemoteStreamOptions,
    ) -> Result<()> {
        self.load_media(Path::new(uri), start_sec)
    }

    fn set_paused(&self, paused: bool) -> Result<()> {
        self.inner.lock().paused = paused;
        Ok(())
    }

    fn stop(&self) -> Result<()> {
        let mut s = self.inner.lock();
        s.loaded = None;
        s.kind = MediaKind::Empty;
        s.paused = true;
        s.position_sec = 0.0;
        s.duration_sec = 0.0;
        Ok(())
    }

    fn seek_absolute(&self, sec: f64) -> Result<()> {
        let mut s = self.inner.lock();
        let dur = s.duration_sec.max(0.0);
        s.position_sec = sec.clamp(0.0, dur);
        Ok(())
    }

    fn seek_relative(&self, delta_sec: f64) -> Result<()> {
        let mut s = self.inner.lock();
        let dur = s.duration_sec.max(0.0);
        s.position_sec = (s.position_sec + delta_sec).clamp(0.0, dur);
        Ok(())
    }

    fn frame_step(&self, forward: bool) -> Result<()> {
        let mut s = self.inner.lock();
        s.paused = true;
        let step = if forward { 1.0 / 24.0 } else { -1.0 / 24.0 };
        let dur = s.duration_sec.max(0.0);
        s.position_sec = (s.position_sec + step).clamp(0.0, dur);
        Ok(())
    }

    fn set_volume(&self, volume_percent: u16) -> Result<()> {
        self.inner.lock().volume_percent = volume_percent.min(500);
        Ok(())
    }

    fn set_muted(&self, muted: bool) -> Result<()> {
        self.inner.lock().muted = muted;
        Ok(())
    }

    fn set_speed(&self, speed: f64) -> Result<()> {
        self.inner.lock().speed = speed.clamp(0.25, 4.0);
        Ok(())
    }

    fn select_audio_track(&self, _track_id: i64) -> Result<()> {
        Ok(())
    }

    fn add_external_audio(&self, _path: &Path) -> Result<()> {
        Ok(())
    }

    fn select_subtitles(&self, _primary: Option<i64>, _secondary: Option<i64>) -> Result<()> {
        Ok(())
    }

    fn add_external_subtitle(&self, _path: &Path) -> Result<()> {
        Ok(())
    }

    fn apply_policy(&self, plan: &EnginePolicyPlan) -> Result<()> {
        self.inner.lock().last_policy = Some(plan.clone());
        Ok(())
    }

    fn set_property_str(&self, _name: &str, _value: &str) -> Result<()> {
        Ok(())
    }

    fn take_screenshot(&self, output_path: &Path, _include_subtitles: bool) -> Result<()> {
        let img = image::RgbImage::from_pixel(320, 180, image::Rgb([14, 18, 26]));
        img.save(output_path)?;
        Ok(())
    }

    fn poll_telemetry(&self) -> EngineTelemetry {
        let s = self.inner.lock();
        if s.loaded.is_none() {
            return EngineTelemetry::default();
        }
        let is_audio = s.kind == MediaKind::Audio;
        EngineTelemetry {
            position_sec: s.position_sec,
            duration_sec: s.duration_sec,
            paused: s.paused,
            eof_reached: false,
            idle_active: false,
            file_loaded: true,
            paused_for_cache: false,
            has_video_track: !is_audio,
            load_error: None,
            hwdec_current: if is_audio {
                "none".into()
            } else {
                "d3d11va".into()
            },
            video_codec: if is_audio {
                String::new()
            } else {
                "hevc".into()
            },
            video_codec_desc: if is_audio {
                String::new()
            } else {
                "H.265 / HEVC (Main 10)".into()
            },
            audio_codec: if is_audio {
                "flac".into()
            } else {
                "truehd".into()
            },
            audio_codec_desc: if is_audio {
                "FLAC (24-bit / 96kHz)".into()
            } else {
                "Dolby TrueHD (Atmos 7.1)".into()
            },
            audio_channels: if is_audio { 2 } else { 8 },
            audio_sample_rate: if is_audio { 96_000 } else { 48_000 },
            video_width: if is_audio { 0 } else { 3840 },
            video_height: if is_audio { 0 } else { 2160 },
            fps: if is_audio { 0.0 } else { 23.976 },
            video_bitrate_kbps: if is_audio { 0 } else { 64_200 },
            dropped_frames: 0,
            av_sync_ms: 0.0,
            media_title: None,
            meta_artist: None,
            meta_album: None,
            certification: FormatCertification {
                video_badge: (!is_audio).then(|| "DOLBY VISION".into()),
                video_sub: None,
                audio_badge: Some(if is_audio {
                    "HI-RES AUDIO".into()
                } else {
                    "DOLBY ATMOS".into()
                }),
                audio_sub: Some(if is_audio {
                    "FLAC 24/96".into()
                } else {
                    "源码直通".into()
                }),
                is_dual_dolby: !is_audio,
                is_hdr_active: !is_audio,
            },
            audio_tracks: vec![TrackInfo {
                id: 1,
                title: "主音轨 · TrueHD Atmos 7.1".into(),
                lang: Some("eng".into()),
                codec: "truehd".into(),
                meta_summary: "48kHz · 7.1".into(),
                short_tag: "英".into(),
                is_external: false,
                sub_kind: None,
            }],
            sub_tracks: if is_audio {
                Vec::new()
            } else {
                vec![TrackInfo {
                    id: 1,
                    title: "简英双语字幕".into(),
                    lang: Some("zh".into()),
                    codec: "subrip".into(),
                    meta_summary: "UTF-8 SRT".into(),
                    short_tag: "双语".into(),
                    is_external: false,
                    sub_kind: Some(SubtitleTrackKind::SrtOrVtt),
                }]
            },
            active_audio_id: Some(1),
            active_sub_id: (!is_audio).then_some(1),
            secondary_sub_id: None,
            chapters: Vec::new(),
            hardware_fallback_notice: None,
        }
    }
}
