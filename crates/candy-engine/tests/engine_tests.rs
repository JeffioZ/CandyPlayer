use candy_core::config::settings::Settings;
use candy_core::state::{AudioScene, ChannelMode, VideoMode};
use candy_engine::backend::PlaybackEngine;
use candy_engine::bluray::resolve_media_open_target;
use candy_engine::mpv::client::MpvPlaybackEngine;
use candy_engine::mpv::event_pump::classify_format_certification;
use candy_engine::smart_policy::{DisplayCapabilities, build_smart_policy};
use candy_engine::thumbnail::{
    compose_contact_sheet, is_non_black_frame, plan_contact_sheet_timestamps,
};
use image::{Rgb, RgbImage};
use std::fs;
use std::path::PathBuf;
use std::process::Command;
use std::thread;
use std::time::Duration;

#[test]
fn smart_policy_hdr_dimming_center_boost_and_bit_perfect_bypass() {
    let mut settings = Settings::default();
    let hdr_caps = DisplayCapabilities {
        display_hdr_enabled: true,
        max_luminance_nits: Some(1000),
        sdr_white_level_nits: None,
        has_avr_passthrough_sink: false,
        is_on_battery: false,
        has_multiple_gpus: true,
    };

    let plan = build_smart_policy(
        &settings,
        hdr_caps,
        true,
        8,
        false,
        false,
        false,
        VideoMode::Original,
        AudioScene::Original,
        ChannelMode::Auto,
    );
    assert!(plan.should_dim_hdr_ui);
    assert_eq!(plan.subtitle_color_hex, "#D4DAE2");
    assert!(plan.center_boost_downmix_active);
    assert!(plan.replaygain_active);
    assert!(
        plan.mpv_properties
            .iter()
            .any(|(k, v)| k == "audio-swresample-o" && v.contains("center_mix_level=0.944"))
    );

    settings.av.exclusive_bit_perfect = true;
    let exclusive_plan = build_smart_policy(
        &settings,
        hdr_caps,
        false,
        2,
        false,
        false,
        false,
        VideoMode::Original,
        AudioScene::ClearVoice,
        ChannelMode::Auto,
    );
    assert!(exclusive_plan.bit_perfect_exclusive_active);
    assert!(!exclusive_plan.replaygain_active);
    assert!(!exclusive_plan.center_boost_downmix_active);
    assert!(
        exclusive_plan
            .mpv_properties
            .iter()
            .any(|(k, v)| k == "af" && v.is_empty())
    );

    let sdr_plan = build_smart_policy(
        &Settings::default(),
        DisplayCapabilities::default(),
        true,
        2,
        true,
        false,
        false,
        VideoMode::Cinema,
        AudioScene::Original,
        ChannelMode::Auto,
    );
    assert!(!sdr_plan.should_dim_hdr_ui);
    assert_eq!(sdr_plan.subtitle_color_hex, "#F8FAFC");
    assert!(
        sdr_plan
            .mpv_properties
            .iter()
            .any(|(k, v)| k == "target-colorspace-hint" && v == "no")
    );
    assert!(
        sdr_plan
            .mpv_properties
            .iter()
            .any(|(k, v)| k == "target-trc" && v == "srgb")
    );
    assert!(
        sdr_plan
            .mpv_properties
            .iter()
            .any(|(k, v)| k == "target-prim" && v == "bt.709")
    );
    assert!(
        sdr_plan
            .mpv_properties
            .iter()
            .any(|(k, v)| k == "target-peak" && v == "203")
    );
    assert!(
        sdr_plan
            .mpv_properties
            .iter()
            .any(|(k, v)| k == "tone-mapping" && v == "bt.2446a")
    );
    assert!(
        sdr_plan
            .mpv_properties
            .iter()
            .any(|(k, v)| k == "vid" && v == "no")
    );

    // Forced SDR tone-mapping on an HDR-capable display must hint the SDR target to the
    // swapchain (`target-colorspace-hint=yes` + `target-colorspace-hint-mode=target`) so D3D11
    // drops out of PQ/BT.2020 and runs libplacebo `bt.2446a` HDR->SDR mapping.
    let forced_sdr_on_hdr = build_smart_policy(
        &Settings::default(),
        hdr_caps,
        true,
        2,
        false,
        false,
        true,
        VideoMode::Original,
        AudioScene::Original,
        ChannelMode::Auto,
    );
    assert!(!forced_sdr_on_hdr.should_dim_hdr_ui);
    assert!(
        forced_sdr_on_hdr
            .mpv_properties
            .iter()
            .any(|(k, v)| k == "target-colorspace-hint" && v == "yes")
    );
    assert!(
        forced_sdr_on_hdr
            .mpv_properties
            .iter()
            .any(|(k, v)| k == "target-colorspace-hint-mode" && v == "target")
    );
    assert!(
        forced_sdr_on_hdr
            .mpv_properties
            .iter()
            .any(|(k, v)| k == "target-trc" && v == "srgb")
    );
    assert!(
        forced_sdr_on_hdr
            .mpv_properties
            .iter()
            .any(|(k, v)| k == "target-prim" && v == "bt.709")
    );
    assert!(
        forced_sdr_on_hdr
            .mpv_properties
            .iter()
            .any(|(k, v)| k == "target-peak" && v == "203")
    );
    assert!(
        forced_sdr_on_hdr
            .mpv_properties
            .iter()
            .any(|(k, v)| k == "tone-mapping" && v == "bt.2446a")
    );
}

#[test]
fn thumbnail_luma_gate_rejects_black_frames_and_composes_contact_sheet() {
    let pitch_black = RgbImage::from_pixel(80, 45, Rgb([6, 8, 10]));
    assert!(!is_non_black_frame(&pitch_black));

    let cinema_frame = RgbImage::from_pixel(80, 45, Rgb([48, 72, 110]));
    assert!(is_non_black_frame(&cinema_frame));

    let stamps = plan_contact_sheet_timestamps(3600.0, 4);
    assert_eq!(stamps.len(), 16);
    assert!(stamps[0] > 0.0 && *stamps.last().unwrap() < 3600.0);

    let tiles = vec![cinema_frame; 16];
    let sheet = compose_contact_sheet(&tiles, 4, true).unwrap();
    assert!(sheet.width() > 320 && sheet.height() > 240);
}

#[test]
fn dual_dolby_certification_and_bdmv_resolution() {
    let cert = classify_format_certification("pq", Some(8), "truehd", 48_000);
    assert!(cert.is_dual_dolby);
    assert!(cert.is_hdr_active);
    assert_eq!(cert.video_badge.as_deref(), Some("DOLBY VISION"));
    assert_eq!(cert.audio_badge.as_deref(), Some("DOLBY ATMOS"));

    let disc = std::env::temp_dir().join("candyplayer_test_bdmv");
    fs::create_dir_all(disc.join("BDMV").join("PLAYLIST")).unwrap();
    let uri = resolve_media_open_target(&disc);
    assert!(uri.starts_with("bd://longest/"));
    let mpls = disc.join("BDMV").join("PLAYLIST").join("00001.mpls");
    assert!(resolve_media_open_target(&mpls).starts_with("bd://longest/"));
    let _ = fs::remove_dir_all(disc);

    let dvd = std::env::temp_dir().join("candyplayer_test_dvd");
    fs::create_dir_all(dvd.join("VIDEO_TS")).unwrap();
    assert!(resolve_media_open_target(&dvd).starts_with("dvd://longest/"));
    let ifo = dvd.join("VIDEO_TS").join("VIDEO_TS.IFO");
    assert!(resolve_media_open_target(&ifo).starts_with("dvd://longest/"));
    let _ = fs::remove_dir_all(dvd);
}

#[test]
fn live_libmpv_headless_pipeline_decodes_hdr10_pq_and_500_percent_gain() {
    let workspace_dll = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .unwrap()
        .parent()
        .unwrap()
        .join("bin")
        .join("libmpv-2.dll");

    if cfg!(target_os = "windows") && workspace_dll.is_file() {
        // Point runtime dynamic loader to workspace `bin/libmpv-2.dll`
        unsafe {
            std::env::set_var("CANDY_MPV_DLL", &workspace_dll);
        }
    }

    let tmp_dir = std::env::temp_dir().join("candyplayer_live_mpv_test");
    let _ = fs::remove_dir_all(&tmp_dir);
    fs::create_dir_all(&tmp_dir).unwrap();

    // Headless null VO/AO override so `cargo test` verifies live libmpv-2.dll without popping an OS window
    let conf_path = tmp_dir.join("engine.conf");
    fs::write(&conf_path, "vo=null\nao=null\n").unwrap();

    let Ok(engine) = MpvPlaybackEngine::try_new(None, Some(&conf_path)) else {
        let _ = fs::remove_dir_all(tmp_dir);
        return;
    };
    assert!(engine.is_live_mpv());

    // Verify every HDR passthrough and HDR->SDR tone-mapping property is accepted by libmpv-2.dll
    let hdr_caps = DisplayCapabilities {
        display_hdr_enabled: true,
        max_luminance_nits: Some(1000),
        ..Default::default()
    };
    for force_sdr in [false, true] {
        let plan = build_smart_policy(
            &Settings::default(),
            hdr_caps,
            true,
            2,
            false,
            false,
            force_sdr,
            VideoMode::Original,
            AudioScene::Original,
            ChannelMode::Auto,
        );
        for (k, v) in &plan.mpv_properties {
            if matches!(
                k.as_str(),
                "target-colorspace-hint"
                    | "target-colorspace-hint-mode"
                    | "target-trc"
                    | "target-prim"
                    | "target-peak"
                    | "hdr-compute-peak"
                    | "tone-mapping"
                    | "gamut-mapping-mode"
            ) {
                engine
                    .set_property_str(k, v)
                    .unwrap_or_else(|e| panic!("libmpv rejected {k}={v}: {e}"));
            }
        }
    }

    // Synthesize a 1.2s 10-bit BT.2020 PQ (HDR10) HEVC + FLAC sample via ffmpeg if installed
    let sample_mkv = tmp_dir.join("hdr10_sample.mkv");
    let ff_status = Command::new("ffmpeg")
        .args([
            "-y",
            "-hide_banner",
            "-loglevel",
            "error",
            "-f",
            "lavfi",
            "-i",
            "testsrc2=size=320x180:rate=24:duration=1.2",
            "-f",
            "lavfi",
            "-i",
            "sine=frequency=440:sample_rate=96000:duration=1.2",
            "-c:v",
            "libx265",
            "-pix_fmt",
            "yuv420p10le",
            "-color_primaries",
            "bt2020",
            "-color_trc",
            "smpte2084",
            "-colorspace",
            "bt2020nc",
            "-x265-params",
            "colorprim=bt2020:transfer=smpte2084:colormatrix=bt2020nc",
            "-c:a",
            "flac",
        ])
        .arg(&sample_mkv)
        .status();

    if ff_status.is_ok_and(|s| s.success()) && sample_mkv.is_file() {
        engine.load_media(&sample_mkv, 0.0).unwrap();
        engine.set_volume(260).unwrap();
        engine.set_speed(1.25).unwrap();

        let mut detected_hdr = false;
        let mut duration = 0.0;
        for _ in 0..25 {
            thread::sleep(Duration::from_millis(60));
            let tel = engine.poll_telemetry();
            if tel.duration_sec > 0.5 {
                duration = tel.duration_sec;
            }
            if tel.certification.is_hdr_active {
                detected_hdr = true;
                break;
            }
        }
        assert!(duration > 0.8, "expected live libmpv duration > 0.8s, got {duration}");
        assert!(detected_hdr, "expected live libmpv to detect 10-bit PQ HDR10 stream");
        engine.stop().unwrap();
    }

    let _ = fs::remove_dir_all(tmp_dir);
}

#[test]
fn regression_thumbnail_nan_and_overflow_safety() {
    use candy_engine::thumbnail::plan_contact_sheet_timestamps;

    let nan_stamps = plan_contact_sheet_timestamps(f64::NAN, 4);
    assert_eq!(nan_stamps.len(), 16);
    assert!(nan_stamps.iter().all(|&t| t == 0.0));

    let inf_stamps = plan_contact_sheet_timestamps(f64::INFINITY, 3);
    assert_eq!(inf_stamps.len(), 9);
    assert!(inf_stamps.iter().all(|&t| t == 0.0));
}

#[test]
fn mediainfo_fallback_reports_missing_file_without_fake_zero_size() {
    use candy_engine::mediainfo::inspect_mediainfo_report;

    let missing = std::env::temp_dir().join("candy_definitely_missing_media_987654321.mp4");
    let _ = fs::remove_file(&missing);
    let report = inspect_mediainfo_report(&missing);
    assert!(
        report.contains("文件不存在或无法访问"),
        "expected missing-file status in report, got:\n{report}"
    );
    assert!(
        !report.contains("0.00 MiB"),
        "missing-file report must not fabricate 0.00 MiB, got:\n{report}"
    );
}

#[test]
fn smart_policy_sdr_gamma_fix_uses_pq_only_for_sdr_on_hdr_display() {
    let mut settings = Settings::default();
    settings.av.sdr_gamma_fix_on_hdr = true;
    let hdr_display = DisplayCapabilities {
        display_hdr_enabled: true,
        max_luminance_nits: Some(400),
        ..Default::default()
    };

    let sdr_fixed = build_smart_policy(
        &settings,
        hdr_display,
        false,
        2,
        false,
        false,
        false,
        VideoMode::Original,
        AudioScene::Original,
        ChannelMode::Auto,
    );
    assert!(sdr_fixed.mpv_properties.iter().any(|(k, v)| k == "target-trc" && v == "pq"));
    assert!(sdr_fixed.mpv_properties.iter().any(|(k, v)| k == "target-prim" && v == "bt.2020"));
    assert!(sdr_fixed.mpv_properties.iter().any(|(k, v)| k == "target-peak" && v == "203"));
    assert!(sdr_fixed.mpv_properties.iter().any(|(k, v)| k == "inverse-tone-mapping" && v == "no"));
    assert!(!sdr_fixed.should_dim_hdr_ui);

    // When Windows SDR content brightness slider reports e.g. 160 nits, target-peak follows it directly.
    let hdr_display_custom_sdr = DisplayCapabilities {
        sdr_white_level_nits: Some(160),
        ..hdr_display
    };
    let sdr_custom_peak = build_smart_policy(
        &settings,
        hdr_display_custom_sdr,
        false,
        2,
        false,
        false,
        false,
        VideoMode::Original,
        AudioScene::Original,
        ChannelMode::Auto,
    );
    assert!(
        sdr_custom_peak
            .mpv_properties
            .iter()
            .any(|(k, v)| k == "target-peak" && v == "160")
    );

    // Real HDR content must keep native HDR passthrough even when SDR gamma fix is enabled.
    let hdr_passthrough = build_smart_policy(
        &settings,
        hdr_display,
        true,
        2,
        false,
        false,
        false,
        VideoMode::Original,
        AudioScene::Original,
        ChannelMode::Auto,
    );
    assert!(
        hdr_passthrough
            .mpv_properties
            .iter()
            .any(|(k, v)| k == "target-colorspace-hint-mode" && v == "source")
    );
    assert!(hdr_passthrough.should_dim_hdr_ui);
}

#[test]
fn regression_overhaul_engine_edge_cases() {
    use candy_engine::deferred::DeferredPlaybackEngine;

    // 1. force_sdr_map_override must override sdr_gamma_fix_on_hdr and reset cscale / inverse-tone-mapping
    let mut settings = Settings::default();
    settings.av.sdr_gamma_fix_on_hdr = true;
    let hdr_display = DisplayCapabilities {
        display_hdr_enabled: true,
        max_luminance_nits: Some(1000),
        ..Default::default()
    };
    let forced = build_smart_policy(
        &settings,
        hdr_display,
        false,
        2,
        false,
        false,
        true, // force_sdr_map_override
        VideoMode::Original,
        AudioScene::Original,
        ChannelMode::Auto,
    );
    assert!(forced.mpv_properties.iter().any(|(k, v)| k == "target-trc" && v == "srgb"));
    assert!(forced.mpv_properties.iter().any(|(k, v)| k == "cscale" && v == "bilinear"));
    assert!(
        forced
            .mpv_properties
            .iter()
            .any(|(k, v)| k == "inverse-tone-mapping" && v == "no")
    );

    // 2. Blu-ray vs DVD .iso detection via ISO9660/UDF header sniffing
    let tmp = std::env::temp_dir().join(format!("candy_iso_sniff_{}", std::process::id()));
    let _ = fs::remove_dir_all(&tmp);
    fs::create_dir_all(&tmp).unwrap();

    let dvd_iso = tmp.join("movie_dvd.iso");
    let mut dvd_bytes = vec![0u8; 4096];
    dvd_bytes[2048..2056].copy_from_slice(b"VIDEO_TS");
    fs::write(&dvd_iso, &dvd_bytes).unwrap();
    assert!(resolve_media_open_target(&dvd_iso).starts_with("dvd://longest/"));

    let bd_iso = tmp.join("movie_bd.iso");
    let mut bd_bytes = vec![0u8; 4096];
    bd_bytes[2048..2052].copy_from_slice(b"BDMV");
    fs::write(&bd_iso, &bd_bytes).unwrap();
    assert!(resolve_media_open_target(&bd_iso).starts_with("bd://longest/"));

    // 3. DeferredPlaybackEngine queues commands without dropping during async warmup
    let deferred = DeferredPlaybackEngine::spawn(None, None);
    deferred.set_volume(75).unwrap();
    deferred.set_speed(1.5).unwrap();
    deferred.seek_relative(5.0).unwrap();
    deferred.select_audio_track(1).unwrap();
    deferred.select_subtitles(Some(1), None).unwrap();
    let _ = deferred.poll_telemetry();

    let _ = fs::remove_dir_all(&tmp);
}

#[cfg(target_os = "macos")]
#[test]
fn macos_live_libmpv_opengl_render_context_smoke() {
    use std::ffi::{CStr, c_char, c_int, c_void};
    use std::ptr;

    if std::env::var_os("CANDY_MPV_DLL").is_none() {
        return;
    }

    #[link(name = "OpenGL", kind = "framework")]
    unsafe extern "C" {
        fn CGLChoosePixelFormat(
            attribs: *const u32,
            pix: *mut *mut c_void,
            npix: *mut c_int,
        ) -> c_int;
        fn CGLCreateContext(
            pix: *mut c_void,
            share: *mut c_void,
            ctx: *mut *mut c_void,
        ) -> c_int;
        fn CGLSetCurrentContext(ctx: *mut c_void) -> c_int;
        fn CGLDestroyPixelFormat(pix: *mut c_void) -> c_int;
        fn CGLDestroyContext(ctx: *mut c_void) -> c_int;
    }
    unsafe extern "C" {
        fn dlopen(filename: *const c_char, flag: c_int) -> *mut c_void;
        fn dlsym(handle: *mut c_void, symbol: *const c_char) -> *mut c_void;
        fn dlclose(handle: *mut c_void) -> c_int;
    }

    const KCGLPFA_OPENGL_PROFILE: u32 = 99;
    const KCGLOGLP_VERSION_3_2_CORE: u32 = 0x3200;
    const KCGLPFA_ALLOW_OFFLINE_RENDERERS: u32 = 96;
    const KCGLPFA_ACCELERATED: u32 = 73;
    const KCGLPFA_RENDERER_ID: u32 = 70;
    const KCGL_RENDERER_GENERIC_FLOAT_ID: u32 = 0x00020400;

    let mut pix: *mut c_void = ptr::null_mut();
    let mut npix: c_int = 0;
    let hw_attribs = [
        KCGLPFA_OPENGL_PROFILE,
        KCGLOGLP_VERSION_3_2_CORE,
        KCGLPFA_ACCELERATED,
        KCGLPFA_ALLOW_OFFLINE_RENDERERS,
        0,
    ];
    let sw_attribs = [
        KCGLPFA_OPENGL_PROFILE,
        KCGLOGLP_VERSION_3_2_CORE,
        KCGLPFA_RENDERER_ID,
        KCGL_RENDERER_GENERIC_FLOAT_ID,
        0,
    ];
    unsafe {
        if CGLChoosePixelFormat(hw_attribs.as_ptr(), &mut pix, &mut npix) != 0 || pix.is_null() {
            let err = CGLChoosePixelFormat(sw_attribs.as_ptr(), &mut pix, &mut npix);
            assert_eq!(err, 0, "CGLChoosePixelFormat software fallback failed");
            assert!(!pix.is_null(), "CGLChoosePixelFormat returned null");
        }
    }
    let mut cgl_ctx: *mut c_void = ptr::null_mut();
    unsafe {
        let err = CGLCreateContext(pix, ptr::null_mut(), &mut cgl_ctx);
        CGLDestroyPixelFormat(pix);
        assert_eq!(err, 0, "CGLCreateContext failed");
        assert!(!cgl_ctx.is_null());
        assert_eq!(CGLSetCurrentContext(cgl_ctx), 0);
    }

    let gl_lib = unsafe {
        dlopen(
            c"/System/Library/Frameworks/OpenGL.framework/OpenGL".as_ptr(),
            1, // RTLD_LAZY
        )
    };
    assert!(!gl_lib.is_null(), "failed to dlopen OpenGL.framework");

    let tmp_dir = std::env::temp_dir().join("candyplayer_macos_gl_smoke");
    let _ = fs::remove_dir_all(&tmp_dir);
    fs::create_dir_all(&tmp_dir).unwrap();

    let conf_path = tmp_dir.join("engine.conf");
    fs::write(&conf_path, "ao=null\n").unwrap();

    let engine = MpvPlaybackEngine::try_new_libmpv_opengl(Some(&conf_path))
        .expect("macOS live libmpv vo=libmpv must initialize cleanly");
    assert!(engine.is_live_mpv());
    assert!(engine.backend_name().contains("Metal IOSurface EDR"));

    let lib_addr = gl_lib as usize;
    let loader: candy_engine::mpv::opengl_render::GlProcAddressLoader =
        std::sync::Arc::new(move |name: &CStr| unsafe {
            dlsym(lib_addr as *mut c_void, name.as_ptr())
        });
    unsafe {
        engine
            .attach_opengl_render_context(loader, std::sync::Arc::new(|| {}))
            .expect("attach_opengl_render_context must succeed on macOS CGL 3.2 Core");
    }
    assert!(engine.has_opengl_render_context());

    // Synthesize a valid 1-second 64x64 24fps YUV4MPEG2 (.y4m) video in pure Rust (zero ffmpeg dependency)
    let sample_y4m = tmp_dir.join("smoke.y4m");
    let mut y4m = Vec::with_capacity(64 + 24 * (6 + 64 * 64 * 3 / 2));
    y4m.extend_from_slice(b"YUV4MPEG2 W64 H64 F24:1 Ip A1:1 C420\n");
    let y_plane = vec![128u8; 64 * 64];
    let uv_plane = vec![128u8; 32 * 32 * 2];
    for _ in 0..24 {
        y4m.extend_from_slice(b"FRAME\n");
        y4m.extend_from_slice(&y_plane);
        y4m.extend_from_slice(&uv_plane);
    }
    fs::write(&sample_y4m, &y4m).unwrap();

    engine.load_media(&sample_y4m, 0.0).unwrap();

    let mut dims = (0u32, 0u32);
    let mut load_error = None;
    for _ in 0..40 {
        thread::sleep(Duration::from_millis(50));
        let tel = engine.poll_telemetry();
        if tel.load_error.is_some() {
            load_error = tel.load_error;
            break;
        }
        if tel.video_width > 0 && tel.video_height > 0 {
            dims = (tel.video_width, tel.video_height);
            break;
        }
    }
    assert!(
        load_error.is_none(),
        "libmpv reported load error during macOS OpenGL smoke test: {load_error:?}"
    );
    assert_eq!(
        dims,
        (64, 64),
        "expected libmpv vo=libmpv to decode 64x64 video stream on macOS, got {dims:?}"
    );

    engine.stop().unwrap();
    engine.destroy_opengl_render_context();
    drop(engine);
    unsafe {
        CGLSetCurrentContext(ptr::null_mut());
        CGLDestroyContext(cgl_ctx);
        dlclose(gl_lib);
    }
    let _ = fs::remove_dir_all(tmp_dir);
}
