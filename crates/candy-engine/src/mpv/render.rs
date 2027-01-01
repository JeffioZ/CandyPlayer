//! `vo=gpu-next` (`libplacebo`) native D3D11 Flip / Metal EDR pipeline options & `data/engine.conf` override loader.

use std::fs;
use std::path::Path;

/// Base initialization options applied before `mpv_initialize()` for zero-copy 10-bit HDR & fast startup.
pub fn base_gpu_next_init_options() -> Vec<(&'static str, &'static str)> {
    #[allow(unused_mut)]
    let mut opts = vec![
        (
            "vo",
            if cfg!(target_os = "macos") {
                "libmpv"
            } else {
                "gpu-next"
            },
        ),
        ("keep-open", "yes"),
        ("idle", "yes"),
        ("osc", "no"),
        ("osd-level", "0"),
        ("input-default-bindings", "no"),
        ("input-vo-keyboard", "no"),
        (
            "video-sync",
            if cfg!(target_os = "macos") {
                "audio"
            } else {
                "display-resample"
            },
        ),
        ("target-colorspace-hint", "yes"),
        ("hdr-compute-peak", "yes"),
        ("tone-mapping", "auto"),
        // Disable slow fontconfig full-disk scan: connect libass directly to DirectWrite / CoreText!
        ("sub-font-provider", "auto"),
        ("embeddedfonts", "yes"),
        ("sub-ass-override", "no"),
        ("secondary-sub-pos", "8"),
        ("audio-pitch-correction", "yes"),
        // CandyPlayer renders its own GPUI album art stage; prevent mpv from painting embedded covers into video_hwnd.
        ("audio-display", "no"),
        ("volume-max", "500"),
        // Tag screenshots with accurate ICC/cICP colorspace metadata so HDR/Dolby Vision captures never look washed out.
        ("screenshot-tag-colorspace", "yes"),
    ];

    #[cfg(target_os = "windows")]
    {
        opts.push(("gpu-api", "d3d11"));
        opts.push(("gpu-context", "d3d11"));
        opts.push(("d3d11-flip", "yes"));
        opts.push(("d3d11-output-csp", "auto"));
        opts.push(("hwdec", "d3d11va"));
    }

    #[cfg(target_os = "macos")]
    {
        opts.push(("keepaspect", "yes"));
        opts.push(("gpu-hwdec-interop", "auto"));
        opts.push(("hwdec", "videotoolbox"));
    }

    opts
}

/// Base initialization options for cross-platform `vo=libmpv` OpenGL Render API compositing
/// (single-window Win7 SP1+ / Win10 / Win11 / Linux / macOS with zero DirectComposition dependency).
pub fn base_opengl_libmpv_init_options() -> Vec<(&'static str, &'static str)> {
    vec![
        ("vo", "libmpv"),
        ("keep-open", "yes"),
        ("idle", "yes"),
        ("osc", "no"),
        ("osd-level", "0"),
        ("input-default-bindings", "no"),
        ("input-vo-keyboard", "no"),
        ("video-sync", "audio"),
        ("keepaspect", "yes"),
        ("hwdec", "auto-safe"),
        ("gpu-hwdec-interop", "auto"),
        ("sub-font-provider", "auto"),
        ("embeddedfonts", "yes"),
        ("sub-ass-override", "no"),
        ("secondary-sub-pos", "8"),
        ("audio-pitch-correction", "yes"),
        ("audio-display", "no"),
        ("volume-max", "500"),
        ("screenshot-tag-colorspace", "yes"),
    ]
}

/// Optional geek silent override file (`data/engine.conf`), parsed as `key=value` lines without exposing mpv jargon in UI.
pub fn load_geek_engine_conf(path: &Path) -> Vec<(String, String)> {
    let Ok(raw) = fs::read_to_string(path) else {
        return Vec::new();
    };
    raw.lines()
        .map(str::trim)
        .filter(|l| !l.is_empty() && !l.starts_with('#'))
        .map(|l| l.trim_start_matches("--"))
        .filter_map(|l| {
            let (k, v) = l.split_once('=')?;
            Some((k.trim().to_string(), v.trim().trim_matches('"').to_string()))
        })
        .collect()
}
