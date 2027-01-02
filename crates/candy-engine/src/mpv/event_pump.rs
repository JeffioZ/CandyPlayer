//! Non-blocking `libmpv` telemetry reader with zero-alloc `&CStr` queries, cached track/chapter lists,
//! HDR/Dolby/Hi-Res certification classifier, and log bridge.

use crate::backend::EngineTelemetry;
use crate::mpv::ffi::{
    MPV_END_FILE_REASON_ERROR, MPV_EVENT_END_FILE, MPV_EVENT_FILE_LOADED, MPV_EVENT_LOG_MESSAGE,
    MPV_EVENT_NONE, MPV_EVENT_SHUTDOWN, MPV_EVENT_START_FILE, MPV_FORMAT_DOUBLE, MPV_FORMAT_FLAG,
    MPV_FORMAT_INT64, MpvApi, mpv_event_end_file, mpv_event_log_message, mpv_event_start_file,
    mpv_handle, to_cstring,
};
use candy_core::state::{ChapterInfo, FormatCertification, SubtitleTrackKind, TrackInfo};
use std::ffi::{CStr, c_char, c_double, c_int, c_void};
use std::ptr;

/// Caches slowly-changing track & chapter metadata plus an async `loadfile` barrier so 120ms telemetry ticks
/// perform ~18 zero-alloc FFI calls and never leak stale telemetry/EOF/errors from a superseded track.
#[derive(Default)]
pub(crate) struct TelemetryCache {
    last_track_count: i64,
    last_aid: Option<i64>,
    last_sid: Option<i64>,
    last_secondary_sid: Option<i64>,
    last_chapter_count: i64,
    audio_tracks: Vec<TrackInfo>,
    sub_tracks: Vec<TrackInfo>,
    chapters: Vec<ChapterInfo>,
    has_video_track: bool,
    media_title: Option<String>,
    meta_artist: Option<String>,
    meta_album: Option<String>,
    tracks_valid: bool,
    chapters_valid: bool,
    meta_valid: bool,
    // Async `loadfile ... replace` correlation barrier
    awaiting_load: bool,
    started_expected: bool,
    file_loaded: bool,
    expected_target: Option<String>,
    last_entry_id: i64,
    min_entry_id: i64,
}

impl TelemetryCache {
    pub(crate) fn invalidate_lists(&mut self) {
        self.tracks_valid = false;
        self.chapters_valid = false;
        self.meta_valid = false;
    }

    pub(crate) fn begin_load(&mut self, target: &str) {
        self.awaiting_load = true;
        self.started_expected = false;
        self.file_loaded = false;
        self.expected_target = Some(target.to_string());
        self.min_entry_id = self.last_entry_id.saturating_add(1);
        self.has_video_track = false;
        self.media_title = None;
        self.meta_artist = None;
        self.meta_album = None;
        self.invalidate_lists();
    }

    pub(crate) fn reset_for_stop(&mut self) {
        self.awaiting_load = false;
        self.started_expected = false;
        self.file_loaded = false;
        self.expected_target = None;
        self.has_video_track = false;
        self.media_title = None;
        self.meta_artist = None;
        self.meta_album = None;
        self.invalidate_lists();
    }

    fn matches_expected_path(&self, cur_path: Option<&str>) -> bool {
        let (Some(exp), Some(cur)) = (self.expected_target.as_deref(), cur_path) else {
            return false;
        };
        if exp == cur {
            return true;
        }
        // Normalize Windows slashes for loose path equality.
        exp.replace('\\', "/").eq_ignore_ascii_case(&cur.replace('\\', "/"))
    }
}

pub(crate) unsafe fn drain_events_and_read_telemetry(
    api: &MpvApi,
    handle: *mut mpv_handle,
    cache: &mut TelemetryCache,
) -> EngineTelemetry {
    let mut fallback_notice: Option<String> = None;
    let mut need_spdif_pcm_resync = false;
    let mut load_error = None;

    for _ in 0..256 {
        let ev_ptr = unsafe { (api.wait_event)(handle, 0.0) };
        if ev_ptr.is_null() {
            break;
        }
        let ev = unsafe { &*ev_ptr };
        match ev.event_id {
            MPV_EVENT_NONE => break,
            MPV_EVENT_SHUTDOWN => {
                cache.reset_for_stop();
                break;
            }
            MPV_EVENT_START_FILE => {
                let entry_id = if !ev.data.is_null() {
                    unsafe { (*(ev.data as *const mpv_event_start_file)).playlist_entry_id }
                } else {
                    0
                };
                if entry_id > 0 {
                    cache.last_entry_id = cache.last_entry_id.max(entry_id);
                }
                if entry_id >= cache.min_entry_id
                    || cache.matches_expected_path(get_str_c(api, handle, c"path").as_deref())
                {
                    cache.started_expected = true;
                }
                cache.file_loaded = false;
                cache.invalidate_lists();
            }
            MPV_EVENT_FILE_LOADED => {
                let matches = !cache.awaiting_load
                    || cache.started_expected
                    || cache.last_entry_id >= cache.min_entry_id
                    || cache.matches_expected_path(get_str_c(api, handle, c"path").as_deref());
                if matches {
                    cache.awaiting_load = false;
                    cache.started_expected = true;
                    cache.file_loaded = true;
                    load_error = None;
                    cache.invalidate_lists();
                }
            }
            MPV_EVENT_END_FILE if !ev.data.is_null() => {
                let end_ev = unsafe { &*(ev.data as *const mpv_event_end_file) };
                let is_current = !cache.awaiting_load
                    || cache.started_expected
                    || (end_ev.playlist_entry_id > 0
                        && end_ev.playlist_entry_id >= cache.min_entry_id);
                if end_ev.reason == MPV_END_FILE_REASON_ERROR {
                    if is_current {
                        let err_msg = unsafe { cstr_or_empty((api.error_string)(end_ev.error)) };
                        let detail = if err_msg.is_empty() {
                            format!("libmpv error ({})", end_ev.error)
                        } else {
                            format!("{err_msg} ({})", end_ev.error)
                        };
                        tracing::warn!(target: "libmpv", "MPV_EVENT_END_FILE error: {detail}");
                        load_error = Some(detail);
                        cache.awaiting_load = false;
                        cache.file_loaded = false;
                        cache.invalidate_lists();
                    }
                } else if is_current {
                    cache.file_loaded = false;
                    cache.invalidate_lists();
                }
            }
            MPV_EVENT_LOG_MESSAGE if !ev.data.is_null() => {
                let log_msg = unsafe { &*(ev.data as *const mpv_event_log_message) };
                let prefix = cstr_or_empty(log_msg.prefix);
                let text = cstr_or_empty(log_msg.text);
                tracing::debug!(target: "libmpv", "[{prefix}] {}", text.trim_end());
                if text.contains("Falling back to software decoding") {
                    fallback_notice
                        .get_or_insert_with(|| "硬件解码不可用，已自动回退多线程软解".to_string());
                } else if text.contains("Falling back to PCM output")
                    || (text.contains("spdif") && text.contains("failed"))
                {
                    need_spdif_pcm_resync = true;
                    fallback_notice
                        .get_or_insert_with(|| "当前设备不支持源码直通，已自动回退无损 PCM".to_string());
                }
            }
            _ => {}
        }
    }

    // Prevent MPEG-TS / Dolby Vision 0.0s demux stall when WASAPI rejects exclusive SPDIF passthrough.
    if need_spdif_pcm_resync {
        unsafe {
            let _ = (api.set_property_string)(handle, c"audio-spdif".as_ptr(), c"".as_ptr());
            let mut argv: [*const c_char; 4] = [
                c"seek".as_ptr(),
                c"0".as_ptr(),
                c"relative+exact".as_ptr(),
                ptr::null(),
            ];
            let _ = (api.command)(handle, argv.as_mut_ptr());
        }
    }

    // Barrier: while mpv is still tearing down the previous file and opening the new `loadfile`
    // target, never leak the old file's position, duration, EOF flag, codecs, or HDR state!
    if cache.awaiting_load {
        return EngineTelemetry {
            paused: false,
            file_loaded: false,
            load_error,
            hardware_fallback_notice: fallback_notice,
            ..Default::default()
        };
    }

    let position_sec = get_f64_c(api, handle, c"time-pos").unwrap_or(0.0);
    let duration_sec = get_f64_c(api, handle, c"duration").unwrap_or(0.0);
    let paused = get_bool_c(api, handle, c"pause").unwrap_or(true);
    let eof_reached = get_bool_c(api, handle, c"eof-reached").unwrap_or(false);
    let idle_active = get_bool_c(api, handle, c"idle-active").unwrap_or(false);
    let paused_for_cache = get_bool_c(api, handle, c"paused-for-cache").unwrap_or(false);
    let hwdec_current = get_str_c(api, handle, c"hwdec-current").unwrap_or_default();
    // `video-format` is libmpv's short codec ID (`hevc`, `h264`, `av1`, `vp9`);
    // `video-codec` is FFmpeg's verbose description (`H.265 / HEVC (High Efficiency Video Coding)`).
    let video_codec_desc = get_str_c(api, handle, c"video-codec").unwrap_or_default();
    let video_codec = get_str_c(api, handle, c"video-format")
        .filter(|s| !s.trim().is_empty())
        .unwrap_or_else(|| video_codec_desc.clone());
    let audio_codec_desc = get_str_c(api, handle, c"audio-codec").unwrap_or_default();
    let audio_codec = get_str_c(api, handle, c"audio-codec-name")
        .filter(|s| !s.trim().is_empty())
        .unwrap_or_else(|| audio_codec_desc.clone());
    let audio_channels = get_i64_c(api, handle, c"audio-params/channel-count")
        .or_else(|| get_i64_c(api, handle, c"audio-out-params/channel-count"))
        .unwrap_or(0)
        .clamp(0, 16) as u8;
    let (video_width, video_height) = read_display_video_dimensions(api, handle);
    let gamma = get_str_c(api, handle, c"video-params/gamma")
        .or_else(|| get_str_c(api, handle, c"video-dec-params/gamma"))
        .unwrap_or_default();
    let colormatrix = get_str_c(api, handle, c"video-params/colormatrix")
        .or_else(|| get_str_c(api, handle, c"video-dec-params/colormatrix"))
        .unwrap_or_default();
    let mut dovi_profile = get_i64_c(api, handle, c"video-params/dv-profile")
        .or_else(|| get_i64_c(api, handle, c"video-dec-params/dv-profile"));
    if dovi_profile.is_none() && colormatrix.eq_ignore_ascii_case("dolbyvision") {
        dovi_profile = Some(5);
    }
    let sample_rate = get_i64_c(api, handle, c"audio-params/samplerate").unwrap_or(0);
    let audio_sample_rate = sample_rate.max(0) as u32;
    let fps = get_f64_c(api, handle, c"estimated-vf-fps")
        .or_else(|| get_f64_c(api, handle, c"container-fps"))
        .unwrap_or(0.0);
    let video_bitrate_kbps =
        (get_f64_c(api, handle, c"video-bitrate").unwrap_or(0.0) / 1000.0).max(0.0) as u32;
    let dropped_frames = get_i64_c(api, handle, c"frame-drop-count").unwrap_or(0).max(0) as u64;
    let av_sync_ms = get_f64_c(api, handle, c"avsync").unwrap_or(0.0) * 1000.0;

    let certification =
        classify_format_certification(&gamma, dovi_profile, &audio_codec, sample_rate);

    // Only scan indexed track-list/* and chapter-list/* when counts or selected track IDs actually change!
    let track_count = get_i64_c(api, handle, c"track-list/count")
        .unwrap_or(0)
        .clamp(0, 64);
    let cur_aid = get_i64_c(api, handle, c"aid").filter(|&id| id > 0);
    let cur_sid = get_i64_c(api, handle, c"sid").filter(|&id| id > 0);
    let cur_sec_sid = get_i64_c(api, handle, c"secondary-sid").filter(|&id| id > 0);
    if !cache.tracks_valid
        || track_count != cache.last_track_count
        || cur_aid != cache.last_aid
        || cur_sid != cache.last_sid
        || cur_sec_sid != cache.last_secondary_sid
    {
        let snap = read_mpv_track_lists(api, handle, track_count, cur_sec_sid);
        cache.last_track_count = track_count;
        cache.last_aid = snap.active_aid.or(cur_aid);
        cache.last_sid = snap.active_sid.or(cur_sid);
        cache.last_secondary_sid = snap.secondary_sid;
        cache.audio_tracks = snap.audio_tracks;
        cache.sub_tracks = snap.sub_tracks;
        cache.has_video_track = snap.has_video_track;
        cache.tracks_valid = true;
    }

    if !cache.meta_valid && cache.file_loaded {
        cache.media_title = get_str_c(api, handle, c"media-title")
            .filter(|s| !s.trim().is_empty());
        cache.meta_artist = get_str_c(api, handle, c"metadata/by-key/artist")
            .or_else(|| get_str_c(api, handle, c"metadata/by-key/icy-name"))
            .filter(|s| !s.trim().is_empty());
        cache.meta_album = get_str_c(api, handle, c"metadata/by-key/album")
            .filter(|s| !s.trim().is_empty());
        cache.meta_valid = true;
    }

    let chapter_count = get_i64_c(api, handle, c"chapter-list/count")
        .unwrap_or(0)
        .clamp(0, 128);
    if !cache.chapters_valid || chapter_count != cache.last_chapter_count {
        cache.chapters = read_mpv_chapters(api, handle, chapter_count);
        cache.last_chapter_count = chapter_count;
        cache.chapters_valid = true;
    }

    EngineTelemetry {
        position_sec,
        duration_sec,
        paused,
        eof_reached,
        idle_active,
        file_loaded: cache.file_loaded,
        paused_for_cache,
        has_video_track: cache.has_video_track,
        load_error,
        hwdec_current,
        video_codec,
        video_codec_desc,
        audio_codec,
        audio_codec_desc,
        audio_channels,
        audio_sample_rate,
        video_width,
        video_height,
        fps,
        video_bitrate_kbps,
        dropped_frames,
        av_sync_ms,
        media_title: cache.media_title.clone(),
        meta_artist: cache.meta_artist.clone(),
        meta_album: cache.meta_album.clone(),
        certification,
        audio_tracks: cache.audio_tracks.clone(),
        sub_tracks: cache.sub_tracks.clone(),
        active_audio_id: cache.last_aid,
        active_sub_id: cache.last_sid,
        secondary_sub_id: cache.last_secondary_sid,
        chapters: cache.chapters.clone(),
        hardware_fallback_notice: fallback_notice,
    }
}

struct MpvTrackSnapshot {
    audio_tracks: Vec<TrackInfo>,
    sub_tracks: Vec<TrackInfo>,
    active_aid: Option<i64>,
    active_sid: Option<i64>,
    secondary_sid: Option<i64>,
    has_video_track: bool,
}

/// Read true post-SAR & post-rotation display dimensions so anamorphic and 90°/270° vertical videos fit with 0px black bars.
fn read_display_video_dimensions(api: &MpvApi, handle: *mut mpv_handle) -> (u32, u32) {
    if let (Some(dw), Some(dh)) = (
        get_i64_c(api, handle, c"video-out-params/dw").filter(|&v| v > 0),
        get_i64_c(api, handle, c"video-out-params/dh").filter(|&v| v > 0),
    ) {
        return (dw as u32, dh as u32);
    }
    let rot = get_i64_c(api, handle, c"video-params/rotate")
        .unwrap_or(0)
        .rem_euclid(360);
    let raw_w = get_i64_c(api, handle, c"video-params/dw")
        .or_else(|| get_i64_c(api, handle, c"dwidth"))
        .or_else(|| get_i64_c(api, handle, c"video-params/w"))
        .unwrap_or(0)
        .max(0) as u32;
    let raw_h = get_i64_c(api, handle, c"video-params/dh")
        .or_else(|| get_i64_c(api, handle, c"dheight"))
        .or_else(|| get_i64_c(api, handle, c"video-params/h"))
        .unwrap_or(0)
        .max(0) as u32;
    if rot == 90 || rot == 270 {
        (raw_h, raw_w)
    } else {
        (raw_w, raw_h)
    }
}

fn read_mpv_track_lists(
    api: &MpvApi,
    handle: *mut mpv_handle,
    count: i64,
    secondary_sid: Option<i64>,
) -> MpvTrackSnapshot {
    let mut audio_tracks = Vec::new();
    let mut sub_tracks = Vec::new();
    let mut active_aid = None;
    let mut active_sid = None;
    let mut has_video_track = false;

    for i in 0..count {
        let kind = get_str_dyn(api, handle, &format!("track-list/{i}/type")).unwrap_or_default();
        if kind == "video" {
            let is_albumart =
                get_bool_dyn(api, handle, &format!("track-list/{i}/albumart")).unwrap_or(false);
            if !is_albumart {
                has_video_track = true;
            }
            continue;
        }
        if kind != "audio" && kind != "sub" {
            continue;
        }
        let id = get_i64_dyn(api, handle, &format!("track-list/{i}/id")).unwrap_or(i + 1);
        let raw_title =
            get_str_dyn(api, handle, &format!("track-list/{i}/title")).unwrap_or_default();
        let lang = get_str_dyn(api, handle, &format!("track-list/{i}/lang"));
        let codec = get_str_dyn(api, handle, &format!("track-list/{i}/codec")).unwrap_or_default();
        let is_external =
            get_bool_dyn(api, handle, &format!("track-list/{i}/external")).unwrap_or(false);
        let selected =
            get_bool_dyn(api, handle, &format!("track-list/{i}/selected")).unwrap_or(false);

        if kind == "audio" {
            let ch = get_i64_dyn(api, handle, &format!("track-list/{i}/demux-channel-count"))
                .unwrap_or(2);
            let sr = get_i64_dyn(api, handle, &format!("track-list/{i}/demux-samplerate"))
                .filter(|&r| r > 0);
            let ch_str = match ch {
                8 => "7.1".to_string(),
                6 => "5.1".to_string(),
                1 => "1.0".to_string(),
                2 => "2.0".to_string(),
                n => format!("{n}ch"),
            };
            let codec_up = codec.to_ascii_uppercase();
            let codec_low = codec.to_ascii_lowercase();
            let title = if !raw_title.is_empty() {
                raw_title
            } else if let Some(l) = &lang {
                format!("{codec_up} {ch_str} ({l})")
            } else {
                format!("音轨 #{id} · {codec_up} {ch_str}")
            };
            let short_tag = if codec_low.contains("truehd") {
                "Atmos".into()
            } else if codec_low.contains("eac3") {
                "DD+".into()
            } else if codec_low.contains("dts") {
                "DTS".into()
            } else if codec_low.contains("flac") {
                "FLAC".into()
            } else {
                lang.as_deref()
                    .map(|l| l.chars().take(3).collect::<String>().to_ascii_uppercase())
                    .unwrap_or_else(|| format!("#{id}"))
            };
            if selected {
                active_aid = Some(id);
            }
            let meta_summary = match sr {
                Some(rate) => format!("{codec_up} · {ch_str} · {:.1} kHz", rate as f64 / 1000.0),
                None => format!("{codec_up} · {ch_str}"),
            };
            audio_tracks.push(TrackInfo {
                id,
                title,
                lang,
                codec,
                meta_summary,
                short_tag,
                is_external,
                sub_kind: None,
            });
        } else {
            let c_low = codec.to_ascii_lowercase();
            let sub_kind = if c_low.contains("pgs")
                || c_low.contains("dvd_subtitle")
                || c_low.contains("dvb_subtitle")
                || c_low.contains("vob")
                || c_low.contains("hdmv")
            {
                SubtitleTrackKind::PgsOrVobSub
            } else if c_low.contains("ass") || c_low.contains("ssa") {
                SubtitleTrackKind::AssOrSsa
            } else {
                SubtitleTrackKind::SrtOrVtt
            };
            let title = if !raw_title.is_empty() {
                raw_title.clone()
            } else if let Some(l) = &lang {
                format!("字幕 #{id} ({l}) · {}", codec.to_ascii_uppercase())
            } else {
                format!("字幕 #{id} · {}", codec.to_ascii_uppercase())
            };
            let short_tag = if sub_kind == SubtitleTrackKind::PgsOrVobSub {
                "PGS".into()
            } else if title.contains("简英") || title.contains("双语") || title.contains("雙語") {
                "双语".into()
            } else if title.contains("繁") || lang.as_deref() == Some("zht") {
                "繁中".into()
            } else if title.contains("简")
                || title.contains("簡")
                || lang
                    .as_deref()
                    .is_some_and(|l| l.starts_with("zh") || l.starts_with("chi"))
            {
                "简中".into()
            } else if lang.as_deref().is_some_and(|l| l.starts_with("en")) {
                "EN".into()
            } else {
                format!("S{id}")
            };
            if selected && Some(id) != secondary_sid {
                active_sid = Some(id);
            }
            sub_tracks.push(TrackInfo {
                id,
                title,
                lang,
                meta_summary: codec.to_ascii_uppercase(),
                codec,
                short_tag,
                is_external,
                sub_kind: Some(sub_kind),
            });
        }
    }

    MpvTrackSnapshot {
        audio_tracks,
        sub_tracks,
        active_aid,
        active_sid,
        secondary_sid,
        has_video_track,
    }
}

fn read_mpv_chapters(api: &MpvApi, handle: *mut mpv_handle, count: i64) -> Vec<ChapterInfo> {
    let mut out = Vec::with_capacity(count as usize);
    for i in 0..count {
        let start_sec = get_f64_dyn(api, handle, &format!("chapter-list/{i}/time")).unwrap_or(0.0);
        let raw = get_str_dyn(api, handle, &format!("chapter-list/{i}/title")).unwrap_or_default();
        let title = if raw.trim().is_empty() {
            format!("章节 {:02}", i + 1)
        } else {
            raw
        };
        out.push(ChapterInfo {
            index: i as usize,
            title,
            start_sec,
        });
    }
    out
}

pub fn classify_format_certification(
    gamma: &str,
    dovi_profile: Option<i64>,
    audio_codec: &str,
    sample_rate_hz: i64,
) -> FormatCertification {
    let gamma_low = gamma.to_ascii_lowercase();
    let ac_low = audio_codec.to_ascii_lowercase();

    let (video_badge, video_sub, is_hdr) = if let Some(prof) = dovi_profile {
        (
            Some("DOLBY VISION".to_string()),
            Some(format!("Profile {prof}")),
            true,
        )
    } else if gamma_low.contains("pq") || gamma_low.contains("st2084") {
        (Some("HDR10".to_string()), None, true)
    } else if gamma_low.contains("hlg") {
        (Some("HLG".to_string()), None, true)
    } else {
        (None, None, false)
    };

    let (audio_badge, audio_sub, is_dolby_audio) = if ac_low.contains("truehd") {
        (
            Some("DOLBY ATMOS".to_string()),
            Some("TrueHD 无损直通".to_string()),
            true,
        )
    } else if ac_low.contains("eac3") {
        (
            Some("DOLBY AUDIO".to_string()),
            Some("DD+ 空间音频".to_string()),
            true,
        )
    } else if ac_low.contains("dts") {
        (
            Some("DTS-HD MA".to_string()),
            Some("无损多声道".to_string()),
            false,
        )
    } else if ac_low.contains("dsd") {
        (
            Some("DSD".to_string()),
            Some("原生 DSD 位流".to_string()),
            false,
        )
    } else if sample_rate_hz > 48_000 || ac_low.contains("flac") || ac_low.contains("alac") {
        (
            Some("HI-RES AUDIO".to_string()),
            Some(format!(
                "{:.1} kHz 无损",
                sample_rate_hz.max(44_100) as f64 / 1000.0
            )),
            false,
        )
    } else {
        (None, None, false)
    };

    let is_dual_dolby = video_badge.as_deref() == Some("DOLBY VISION") && is_dolby_audio;

    FormatCertification {
        video_badge,
        video_sub,
        audio_badge,
        audio_sub,
        is_dual_dolby,
        is_hdr_active: is_hdr,
    }
}

#[inline]
fn get_prop_c<T: Default>(
    api: &MpvApi,
    handle: *mut mpv_handle,
    name: &CStr,
    fmt: c_int,
) -> Option<T> {
    let mut val = T::default();
    let rc = unsafe {
        (api.get_property)(
            handle,
            name.as_ptr(),
            fmt,
            (&mut val as *mut T).cast::<c_void>(),
        )
    };
    (rc >= 0).then_some(val)
}

#[inline]
fn get_f64_c(api: &MpvApi, handle: *mut mpv_handle, name: &CStr) -> Option<f64> {
    get_prop_c::<c_double>(api, handle, name, MPV_FORMAT_DOUBLE)
}

#[inline]
fn get_i64_c(api: &MpvApi, handle: *mut mpv_handle, name: &CStr) -> Option<i64> {
    get_prop_c::<i64>(api, handle, name, MPV_FORMAT_INT64)
}

#[inline]
fn get_bool_c(api: &MpvApi, handle: *mut mpv_handle, name: &CStr) -> Option<bool> {
    get_prop_c::<c_int>(api, handle, name, MPV_FORMAT_FLAG).map(|v| v != 0)
}

fn get_str_c(api: &MpvApi, handle: *mut mpv_handle, name: &CStr) -> Option<String> {
    let ptr = unsafe { (api.get_property_string)(handle, name.as_ptr()) };
    if ptr.is_null() {
        return None;
    }
    let out = unsafe { CStr::from_ptr(ptr).to_string_lossy().into_owned() };
    unsafe { (api.free)(ptr.cast::<c_void>()) };
    Some(out)
}

fn get_f64_dyn(api: &MpvApi, handle: *mut mpv_handle, name: &str) -> Option<f64> {
    let c = to_cstring(name).ok()?;
    get_f64_c(api, handle, &c)
}

fn get_i64_dyn(api: &MpvApi, handle: *mut mpv_handle, name: &str) -> Option<i64> {
    let c = to_cstring(name).ok()?;
    get_i64_c(api, handle, &c)
}

fn get_bool_dyn(api: &MpvApi, handle: *mut mpv_handle, name: &str) -> Option<bool> {
    let c = to_cstring(name).ok()?;
    get_bool_c(api, handle, &c)
}

fn get_str_dyn(api: &MpvApi, handle: *mut mpv_handle, name: &str) -> Option<String> {
    let c = to_cstring(name).ok()?;
    get_str_c(api, handle, &c)
}

fn cstr_or_empty(ptr: *const c_char) -> String {
    if ptr.is_null() {
        String::new()
    } else {
        unsafe { CStr::from_ptr(ptr).to_string_lossy().into_owned() }
    }
}
