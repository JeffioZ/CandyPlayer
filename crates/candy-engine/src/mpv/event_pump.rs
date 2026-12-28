//! Non-blocking `libmpv` telemetry reader, HDR/Dolby/Hi-Res certification classifier, and log bridge.

use crate::backend::EngineTelemetry;
use crate::mpv::ffi::{
    MPV_END_FILE_REASON_ERROR, MPV_EVENT_END_FILE, MPV_EVENT_FILE_LOADED, MPV_EVENT_LOG_MESSAGE,
    MPV_EVENT_NONE, MPV_FORMAT_DOUBLE, MPV_FORMAT_FLAG, MPV_FORMAT_INT64, MpvApi,
    mpv_event_end_file, mpv_event_log_message, mpv_handle, to_cstring,
};
use candy_core::state::{ChapterInfo, FormatCertification, SubtitleTrackKind, TrackInfo};
use std::ffi::{CStr, c_char, c_double, c_int, c_void};
use std::ptr;

pub(crate) unsafe fn drain_events_and_read_telemetry(
    api: &MpvApi,
    handle: *mut mpv_handle,
) -> EngineTelemetry {
    let mut fallback_notice = None;
    let mut need_spdif_pcm_resync = false;
    let mut load_error = None;

    // Drain queued mpv events without blocking
    for _ in 0..256 {
        let ev_ptr = unsafe { (api.wait_event)(handle, 0.0) };
        if ev_ptr.is_null() {
            break;
        }
        let ev = unsafe { &*ev_ptr };
        if ev.event_id == MPV_EVENT_NONE {
            break;
        }
        if ev.event_id == MPV_EVENT_FILE_LOADED {
            // A subsequent file loaded cleanly in the same drain batch; discard stale error.
            load_error = None;
        } else if ev.event_id == MPV_EVENT_END_FILE && !ev.data.is_null() {
            let end_ev = unsafe { &*(ev.data as *const mpv_event_end_file) };
            if end_ev.reason == MPV_END_FILE_REASON_ERROR {
                let err_msg = unsafe { cstr_or_empty((api.error_string)(end_ev.error)) };
                let detail = if err_msg.is_empty() {
                    format!("libmpv error ({})", end_ev.error)
                } else {
                    format!("{err_msg} ({})", end_ev.error)
                };
                tracing::warn!(target: "libmpv", "MPV_EVENT_END_FILE error: {detail}");
                load_error = Some(detail);
            }
        } else if ev.event_id == MPV_EVENT_LOG_MESSAGE && !ev.data.is_null() {
            let log_msg = unsafe { &*(ev.data as *const mpv_event_log_message) };
            let prefix = cstr_or_empty(log_msg.prefix);
            let text = cstr_or_empty(log_msg.text);
            tracing::debug!(target: "libmpv", "[{prefix}] {}", text.trim_end());
            if text.contains("Falling back to software decoding") {
                fallback_notice = Some("硬件解码不可用，已自动回退多线程软解".to_string());
            } else if text.contains("Falling back to PCM output")
                || (text.contains("spdif") && text.contains("failed"))
            {
                need_spdif_pcm_resync = true;
                fallback_notice = Some("当前设备不支持源码直通，已自动回退无损 PCM".to_string());
            }
        }
    }

    // Prevent MPEG-TS / Dolby Vision 0.0s demux stall when WASAPI rejects exclusive SPDIF passthrough!
    if need_spdif_pcm_resync {
        if let (Ok(k), Ok(v)) = (to_cstring("audio-spdif"), to_cstring("")) {
            unsafe {
                let _ = (api.set_property_string)(handle, k.as_ptr(), v.as_ptr());
            }
        }
        if let (Ok(c0), Ok(c1), Ok(c2)) = (
            to_cstring("seek"),
            to_cstring("0"),
            to_cstring("relative+exact"),
        ) {
            let mut argv: [*const c_char; 4] =
                [c0.as_ptr(), c1.as_ptr(), c2.as_ptr(), ptr::null()];
            unsafe {
                let _ = (api.command)(handle, argv.as_mut_ptr());
            }
        }
    }

    let position_sec = get_f64(api, handle, "time-pos").unwrap_or(0.0);
    let duration_sec = get_f64(api, handle, "duration").unwrap_or(0.0);
    let paused = get_bool(api, handle, "pause").unwrap_or(true);
    let eof_reached = get_bool(api, handle, "eof-reached").unwrap_or(false);
    let idle_active = get_bool(api, handle, "idle-active").unwrap_or(false);
    let hwdec_current = get_str(api, handle, "hwdec-current").unwrap_or_default();
    let video_codec = get_str(api, handle, "video-codec-name")
        .filter(|s| !s.trim().is_empty())
        .or_else(|| get_str(api, handle, "video-codec"))
        .unwrap_or_default();
    let audio_codec = get_str(api, handle, "audio-codec-name").unwrap_or_default();
    let audio_channels = get_i64(api, handle, "audio-params/channel-count")
        .or_else(|| get_i64(api, handle, "audio-out-params/channel-count"))
        .unwrap_or(0)
        .clamp(0, 16) as u8;
    let (video_width, video_height) = read_display_video_dimensions(api, handle);
    let gamma = get_str(api, handle, "video-params/gamma")
        .or_else(|| get_str(api, handle, "video-dec-params/gamma"))
        .unwrap_or_default();
    let colormatrix = get_str(api, handle, "video-params/colormatrix")
        .or_else(|| get_str(api, handle, "video-dec-params/colormatrix"))
        .unwrap_or_default();
    let mut dovi_profile = get_i64(api, handle, "video-params/dv-profile")
        .or_else(|| get_i64(api, handle, "video-dec-params/dv-profile"));
    if dovi_profile.is_none() && colormatrix.eq_ignore_ascii_case("dolbyvision") {
        dovi_profile = Some(5);
    }
    let sample_rate = get_i64(api, handle, "audio-params/samplerate").unwrap_or(0);
    let fps = get_f64(api, handle, "estimated-vf-fps")
        .or_else(|| get_f64(api, handle, "container-fps"))
        .unwrap_or(0.0);
    let video_bitrate_kbps = (get_f64(api, handle, "video-bitrate").unwrap_or(0.0) / 1000.0) as u32;
    let dropped_frames = get_i64(api, handle, "frame-drop-count").unwrap_or(0).max(0) as u64;
    let av_sync_ms = get_f64(api, handle, "avsync").unwrap_or(0.0) * 1000.0;

    let certification =
        classify_format_certification(&gamma, dovi_profile, &audio_codec, sample_rate);
    let tracks = read_mpv_track_lists(api, handle);
    let chapters = read_mpv_chapters(api, handle);

    EngineTelemetry {
        position_sec,
        duration_sec,
        paused,
        eof_reached,
        idle_active,
        load_error,
        hwdec_current,
        video_codec,
        audio_codec,
        audio_channels,
        video_width,
        video_height,
        fps,
        video_bitrate_kbps,
        dropped_frames,
        av_sync_ms,
        certification,
        audio_tracks: tracks.audio_tracks,
        sub_tracks: tracks.sub_tracks,
        active_audio_id: tracks.active_aid,
        active_sub_id: tracks.active_sid,
        secondary_sub_id: tracks.secondary_sid,
        chapters,
        hardware_fallback_notice: fallback_notice,
    }
}

struct MpvTrackSnapshot {
    audio_tracks: Vec<TrackInfo>,
    sub_tracks: Vec<TrackInfo>,
    active_aid: Option<i64>,
    active_sid: Option<i64>,
    secondary_sid: Option<i64>,
}

/// Read true post-SAR & post-rotation display dimensions so anamorphic and 90°/270° vertical videos fit with 0px black bars.
fn read_display_video_dimensions(api: &MpvApi, handle: *mut mpv_handle) -> (u32, u32) {
    if let (Some(dw), Some(dh)) = (
        get_i64(api, handle, "video-out-params/dw").filter(|&v| v > 0),
        get_i64(api, handle, "video-out-params/dh").filter(|&v| v > 0),
    ) {
        return (dw as u32, dh as u32);
    }
    let rot = get_i64(api, handle, "video-params/rotate").unwrap_or(0).rem_euclid(360);
    let raw_w = get_i64(api, handle, "video-params/dw")
        .or_else(|| get_i64(api, handle, "dwidth"))
        .or_else(|| get_i64(api, handle, "video-params/w"))
        .unwrap_or(0)
        .max(0) as u32;
    let raw_h = get_i64(api, handle, "video-params/dh")
        .or_else(|| get_i64(api, handle, "dheight"))
        .or_else(|| get_i64(api, handle, "video-params/h"))
        .unwrap_or(0)
        .max(0) as u32;
    if rot == 90 || rot == 270 {
        (raw_h, raw_w)
    } else {
        (raw_w, raw_h)
    }
}

fn read_mpv_track_lists(api: &MpvApi, handle: *mut mpv_handle) -> MpvTrackSnapshot {
    let count = get_i64(api, handle, "track-list/count").unwrap_or(0).clamp(0, 64);
    let mut audio_tracks = Vec::new();
    let mut sub_tracks = Vec::new();
    let mut active_aid = None;
    let mut active_sid = None;
    let secondary_sid = get_i64(api, handle, "secondary-sid").filter(|&id| id > 0);

    for i in 0..count {
        let kind = get_str(api, handle, &format!("track-list/{i}/type")).unwrap_or_default();
        if kind != "audio" && kind != "sub" {
            continue;
        }
        let id = get_i64(api, handle, &format!("track-list/{i}/id")).unwrap_or(i + 1);
        let raw_title = get_str(api, handle, &format!("track-list/{i}/title")).unwrap_or_default();
        let lang = get_str(api, handle, &format!("track-list/{i}/lang"));
        let codec = get_str(api, handle, &format!("track-list/{i}/codec")).unwrap_or_default();
        let is_external =
            get_bool(api, handle, &format!("track-list/{i}/external")).unwrap_or(false);
        let selected = get_bool(api, handle, &format!("track-list/{i}/selected")).unwrap_or(false);

        if kind == "audio" {
            let ch = get_i64(api, handle, &format!("track-list/{i}/demux-channel-count"))
                .unwrap_or(2);
            let sr =
                get_i64(api, handle, &format!("track-list/{i}/demux-samplerate")).unwrap_or(48_000);
            let ch_str = match ch {
                8 => "7.1".to_string(),
                6 => "5.1".to_string(),
                1 => "1.0".to_string(),
                2 => "2.0".to_string(),
                n => format!("{n}ch"),
            };
            let codec_up = codec.to_ascii_uppercase();
            let title = if !raw_title.is_empty() {
                raw_title
            } else if let Some(l) = &lang {
                format!("{codec_up} {ch_str} ({l})")
            } else {
                format!("音轨 #{id} · {codec_up} {ch_str}")
            };
            let short_tag = if codec.contains("truehd") {
                "Atmos".into()
            } else if codec.contains("eac3") {
                "DD+".into()
            } else if codec.contains("dts") {
                "DTS".into()
            } else if codec.contains("flac") {
                "FLAC".into()
            } else {
                lang.as_deref()
                    .map(|l| l.chars().take(3).collect::<String>().to_ascii_uppercase())
                    .unwrap_or_else(|| format!("#{id}"))
            };
            if selected {
                active_aid = Some(id);
            }
            audio_tracks.push(TrackInfo {
                id,
                title,
                lang,
                codec,
                meta_summary: format!("{codec_up} · {ch_str} · {:.1} kHz", sr as f64 / 1000.0),
                short_tag,
                is_external,
                sub_kind: None,
            });
        } else {
            let c_low = codec.to_ascii_lowercase();
            let sub_kind = if c_low.contains("pgs")
                || c_low.contains("dvd_subtitle")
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
            } else if title.contains("简英") || title.contains("双语") {
                "双语".into()
            } else if title.contains("繁") || lang.as_deref() == Some("zht") {
                "繁中".into()
            } else if title.contains("简")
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
                codec: codec.clone(),
                meta_summary: codec.to_ascii_uppercase(),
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
    }
}

fn read_mpv_chapters(api: &MpvApi, handle: *mut mpv_handle) -> Vec<ChapterInfo> {
    let count = get_i64(api, handle, "chapter-list/count")
        .unwrap_or(0)
        .clamp(0, 128);
    let mut out = Vec::with_capacity(count as usize);
    for i in 0..count {
        let start_sec = get_f64(api, handle, &format!("chapter-list/{i}/time")).unwrap_or(0.0);
        let raw = get_str(api, handle, &format!("chapter-list/{i}/title")).unwrap_or_default();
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
        (Some("DOLBY ATMOS".to_string()), Some("TrueHD 无损直通".to_string()), true)
    } else if ac_low.contains("eac3") {
        (Some("DOLBY AUDIO".to_string()), Some("DD+ 空间音频".to_string()), true)
    } else if ac_low.contains("dts") {
        (Some("DTS-HD MA".to_string()), Some("无损多声道".to_string()), false)
    } else if ac_low.contains("dsd") {
        (Some("DSD".to_string()), Some("原生 DSD 位流".to_string()), false)
    } else if sample_rate_hz > 48_000 || ac_low.contains("flac") || ac_low.contains("alac") {
        (
            Some("HI-RES AUDIO".to_string()),
            Some(format!("{:.1} kHz 无损", sample_rate_hz.max(44_100) as f64 / 1000.0)),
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

fn get_f64(api: &MpvApi, handle: *mut mpv_handle, name: &str) -> Option<f64> {
    let c_name = to_cstring(name).ok()?;
    let mut val: c_double = 0.0;
    let rc = unsafe {
        (api.get_property)(
            handle,
            c_name.as_ptr(),
            MPV_FORMAT_DOUBLE,
            (&mut val as *mut c_double).cast::<c_void>(),
        )
    };
    (rc >= 0).then_some(val)
}

fn get_i64(api: &MpvApi, handle: *mut mpv_handle, name: &str) -> Option<i64> {
    let c_name = to_cstring(name).ok()?;
    let mut val: i64 = 0;
    let rc = unsafe {
        (api.get_property)(
            handle,
            c_name.as_ptr(),
            MPV_FORMAT_INT64,
            (&mut val as *mut i64).cast::<c_void>(),
        )
    };
    (rc >= 0).then_some(val)
}

fn get_bool(api: &MpvApi, handle: *mut mpv_handle, name: &str) -> Option<bool> {
    let c_name = to_cstring(name).ok()?;
    let mut val: c_int = 0;
    let rc = unsafe {
        (api.get_property)(
            handle,
            c_name.as_ptr(),
            MPV_FORMAT_FLAG,
            (&mut val as *mut c_int).cast::<c_void>(),
        )
    };
    (rc >= 0).then_some(val != 0)
}

fn get_str(api: &MpvApi, handle: *mut mpv_handle, name: &str) -> Option<String> {
    let c_name = to_cstring(name).ok()?;
    let ptr = unsafe { (api.get_property_string)(handle, c_name.as_ptr()) };
    if ptr.is_null() {
        return None;
    }
    let out = unsafe { CStr::from_ptr(ptr).to_string_lossy().into_owned() };
    unsafe { (api.free)(ptr.cast::<c_void>()) };
    Some(out)
}

fn cstr_or_empty(ptr: *const c_char) -> String {
    if ptr.is_null() {
        String::new()
    } else {
        unsafe { CStr::from_ptr(ptr).to_string_lossy().into_owned() }
    }
}
