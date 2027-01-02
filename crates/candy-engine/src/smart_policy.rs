//! Smart AV adaptation engine: HDR/EDR passthrough vs SDR `bt.2446a` mapping, `+2.5 dB` center dialogue downmix,
//! Bit-Perfect exclusive ReplayGain bypass, and HDR 120nit UI/subtitle dimming.

use candy_core::config::settings::{DecodeStrategy, Settings};
use candy_core::state::{AudioScene, ChannelMode, VideoMode};
use candy_core::subtitle::font_stack::resolve_paired_font_family;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct DisplayCapabilities {
    pub display_hdr_enabled: bool,
    pub max_luminance_nits: Option<u32>,
    pub sdr_white_level_nits: Option<u32>,
    pub has_avr_passthrough_sink: bool,
    pub is_on_battery: bool,
    pub has_multiple_gpus: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct EnginePolicyPlan {
    pub mpv_properties: Vec<(String, String)>,
    pub should_dim_hdr_ui: bool,
    pub subtitle_color_hex: String,
    pub center_boost_downmix_active: bool,
    pub bit_perfect_exclusive_active: bool,
    pub replaygain_active: bool,
}

#[allow(clippy::too_many_arguments)]
pub fn build_smart_policy(
    settings: &Settings,
    caps: DisplayCapabilities,
    source_is_hdr: bool,
    source_channels: u8,
    audio_only_mode: bool,
    force_sw_override: bool,
    force_sdr_map_override: bool,
    video_mode: VideoMode,
    audio_scene: AudioScene,
    channel_mode: ChannelMode,
) -> EnginePolicyPlan {
    let mut props = Vec::with_capacity(24);

    // 1. Zero-copy hardware decode vs software fallback
    let use_hw = !force_sw_override
        && settings.advanced.decode_strategy == DecodeStrategy::AutoHardwareZeroCopy;
    let hwdec = if !use_hw {
        "no"
    } else if cfg!(target_os = "macos") {
        "videotoolbox"
    } else if cfg!(target_os = "windows") {
        "d3d11va"
    } else {
        "auto-safe"
    };
    props.push(("hwdec".into(), hwdec.into()));

    // 2. Audio-only power-saving mode disables video decode/render pipeline (`<1.5%` CPU)
    props.push((
        "vid".into(),
        if audio_only_mode { "no" } else { "auto" }.into(),
    ));

    // 3. HDR / Dolby Vision passthrough vs SDR perceptual dynamic tone-mapping (`bt.2446a`)
    //    Plus optional flicker-free SDR Gamma 2.2 PQ output on Windows HDR desktops to bypass DWM piecewise-sRGB washout.
    let hdr_passthrough = caps.display_hdr_enabled && !force_sdr_map_override;
    let sdr_pq_gamma_fix = caps.display_hdr_enabled
        && !force_sdr_map_override
        && !source_is_hdr
        && settings.av.sdr_gamma_fix_on_hdr;
    if sdr_pq_gamma_fix {
        let sdr_peak = caps
            .sdr_white_level_nits
            .map(|n| n.clamp(80, 480))
            .unwrap_or(203);
        props.push(("target-colorspace-hint".into(), "yes".into()));
        props.push(("target-colorspace-hint-mode".into(), "target".into()));
        props.push(("target-trc".into(), "pq".into()));
        props.push(("target-prim".into(), "bt.2020".into()));
        props.push(("target-peak".into(), sdr_peak.to_string()));
        props.push(("hdr-compute-peak".into(), "auto".into()));
        props.push(("inverse-tone-mapping".into(), "no".into()));
        props.push(("tone-mapping".into(), "auto".into()));
        props.push(("gamut-mapping-mode".into(), "perceptual".into()));
    } else if hdr_passthrough {
        props.push(("target-colorspace-hint".into(), "yes".into()));
        props.push(("target-colorspace-hint-mode".into(), "source".into()));
        props.push(("target-trc".into(), "auto".into()));
        props.push(("target-prim".into(), "auto".into()));
        props.push(("hdr-compute-peak".into(), "auto".into()));
        props.push(("inverse-tone-mapping".into(), "no".into()));
        props.push(("tone-mapping".into(), "auto".into()));
        props.push(("gamut-mapping-mode".into(), "auto".into()));
        if let Some(nits) = caps.max_luminance_nits.filter(|&n| n >= 400) {
            props.push(("target-peak".into(), nits.to_string()));
        } else {
            props.push(("target-peak".into(), "auto".into()));
        }
    } else {
        props.push((
            "target-colorspace-hint".into(),
            if caps.display_hdr_enabled { "yes" } else { "no" }.into(),
        ));
        props.push(("target-colorspace-hint-mode".into(), "target".into()));
        props.push(("target-trc".into(), "srgb".into()));
        props.push(("target-prim".into(), "bt.709".into()));
        props.push(("target-peak".into(), "203".into()));
        props.push(("hdr-compute-peak".into(), "yes".into()));
        props.push(("inverse-tone-mapping".into(), "no".into()));
        props.push(("tone-mapping".into(), "bt.2446a".into()));
        props.push(("gamut-mapping-mode".into(), "perceptual".into()));
    }

    // 4. HDR ~140nit soft-dimmed UI & subtitle calibration (suppresses 1000-nit glare while staying razor-sharp, never muddy gray)
    let should_dim_hdr_ui =
        !audio_only_mode && hdr_passthrough && source_is_hdr && settings.av.hdr_ui_dim_120nit;
    let subtitle_color_hex = if should_dim_hdr_ui
        && (settings.av.subtitle_color_hex.eq_ignore_ascii_case("#F8FAFC")
            || settings.av.subtitle_color_hex.eq_ignore_ascii_case("#FFFFFF"))
    {
        "#D4DAE2".to_string()
    } else {
        settings.av.subtitle_color_hex.clone()
    };
    props.push(("sub-color".into(), subtitle_color_hex.clone()));
    props.push(("sub-border-color".into(), "#D8090B0F".into()));
    props.push((
        "sub-ass-override".into(),
        if settings.av.ass_override_default {
            "force"
        } else {
            "no"
        }
        .into(),
    ));
    props.push((
        "sub-font".into(),
        resolve_paired_font_family(&settings.av.subtitle_font_preset),
    ));
    let mpv_sub_sz = ((settings.av.subtitle_font_size_px as f32) * 1.9)
        .round()
        .clamp(16.0, 96.0) as u32;
    props.push(("sub-font-size".into(), mpv_sub_sz.to_string()));
    props.push((
        "sub-border-size".into(),
        if settings.av.subtitle_stroke { "2.2" } else { "0.0" }.into(),
    ));

    // 5. Audio output chain: Bit-Perfect Exclusive vs HDMI Passthrough vs +2.5 dB Center Dialogue Stereo Downmix
    let bit_perfect = settings.av.exclusive_bit_perfect;
    props.push((
        "audio-exclusive".into(),
        if bit_perfect { "yes" } else { "no" }.into(),
    ));
    props.push(("gapless-audio".into(), "yes".into()));

    let passthrough_active =
        !bit_perfect && settings.av.hdmi_passthrough && caps.has_avr_passthrough_sink;
    if passthrough_active {
        props.push((
            "audio-spdif".into(),
            "ac3,eac3,truehd,dts,dts-hd".into(),
        ));
    } else {
        props.push(("audio-spdif".into(), String::new()));
    }

    // ReplayGain is automatically bypassed whenever Bit-Perfect Exclusive is active!
    let replaygain_active = !bit_perfect && settings.av.replay_gain;
    props.push((
        "replaygain".into(),
        if replaygain_active { "track" } else { "no" }.into(),
    ));
    props.push(("replaygain-clip".into(), "no".into()));

    // 6. Native libmpv + libswresample downmix & dialogue boost (zero FFmpeg `lavfi` dependency!)
    let mut center_boost_downmix_active = false;
    props.push(("af".into(), String::new()));
    if bit_perfect || passthrough_active {
        props.push(("audio-channels".into(), "auto-safe".into()));
        props.push(("audio-normalize-downmix".into(), "no".into()));
        props.push(("audio-swresample-o".into(), String::new()));
        props.push(("balance".into(), "0".into()));
    } else {
        append_native_audio_downmix_props(
            &mut props,
            source_channels,
            audio_scene,
            channel_mode,
            &mut center_boost_downmix_active,
        );
    }

    // 7. Video scene preset
    match video_mode {
        VideoMode::Original => {
            props.push(("deband".into(), "no".into()));
            props.push(("scale".into(), "bilinear".into()));
            props.push(("cscale".into(), "bilinear".into()));
        }
        VideoMode::Cinema => {
            props.push(("deband".into(), "yes".into()));
            props.push(("scale".into(), "spline36".into()));
            props.push(("cscale".into(), "spline36".into()));
        }
        VideoMode::Anime4K => {
            props.push(("deband".into(), "yes".into()));
            props.push(("scale".into(), "ewa_lanczossharp".into()));
            props.push(("cscale".into(), "ewa_lanczossharp".into()));
        }
    }

    EnginePolicyPlan {
        mpv_properties: props,
        should_dim_hdr_ui,
        subtitle_color_hex,
        center_boost_downmix_active,
        bit_perfect_exclusive_active: bit_perfect,
        replaygain_active,
    }
}

fn append_native_audio_downmix_props(
    props: &mut Vec<(String, String)>,
    source_channels: u8,
    scene: AudioScene,
    channel_mode: ChannelMode,
    center_boost_active: &mut bool,
) {
    let (channels, balance) = match channel_mode {
        ChannelMode::Auto => ("auto-safe", "0"),
        ChannelMode::StereoDownmix => ("stereo", "0"),
        ChannelMode::Surround51 => ("5.1", "0"),
        ChannelMode::Surround71 => ("7.1", "0"),
        ChannelMode::LeftOnly => ("stereo", "-1"),
        ChannelMode::RightOnly => ("stereo", "1"),
        ChannelMode::Mono => ("mono", "0"),
    };
    props.push(("audio-channels".into(), channels.into()));
    props.push(("balance".into(), balance.into()));

    let need_center_boost = matches!(channel_mode, ChannelMode::StereoDownmix)
        || (channel_mode == ChannelMode::Auto && source_channels >= 6);
    if need_center_boost {
        *center_boost_active = true;
    }

    let (normalize, swr_opts) = match scene {
        AudioScene::ClearVoice => (
            "yes",
            "center_mix_level=1.00,surround_mix_level=0.45,lfe_mix_level=0.10",
        ),
        AudioScene::LateNight => (
            "yes",
            "center_mix_level=0.95,surround_mix_level=0.50,lfe_mix_level=0.05",
        ),
        AudioScene::Original if need_center_boost => (
            "yes",
            // +2.5 dB center vocal presence (`0.944` vs `0.707` ITU default) via built-in `libswresample`
            "center_mix_level=0.944,surround_mix_level=0.62,lfe_mix_level=0.25",
        ),
        AudioScene::Original => ("no", ""),
    };
    props.push(("audio-normalize-downmix".into(), normalize.into()));
    props.push(("audio-swresample-o".into(), swr_opts.into()));
}
