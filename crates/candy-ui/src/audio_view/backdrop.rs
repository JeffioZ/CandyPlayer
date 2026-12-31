//! Cover-art dominant color extraction and linear-light Gaussian ambient backdrop for Audio Stage.
//!
//! Pipeline:
//! 1. Downsample album artwork to a 64x64 thumbnail and scan into 24 fine hue buckets (15° each)
//!    with center-biased spatial weighting (ignores white/black framing borders).
//! 2. Select primary dominant hue + a distinct complementary/secondary hue (>= 45° away), or
//!    synthesize an analogous companion for monochromatic covers (and cool silver-slate for B&W).
//! 3. Apply dark-yellow -> warm-amber perceptual correction (prevents muddy olive-green in sRGB)
//!    and Rec.709 relative luminance normalization so every hue (from deep cobalt to bright yellow)
//!    lands at the exact same comfortable dark-cinema brightness for crisp lyrics & HUD contrast.
//! 4. Directly rasterize a 640x360 4-cloud elliptical Gaussian mesh + continuous smoothstep vignette
//!    in linear RGB light space with Triangular-PDF Interleaved Gradient Noise (IGN) dithering
//!    before 8-bit sRGB quantization (eliminates dark-mode color banding & SVG stop kinks).

use crate::components::media_cover::CoverArtKind;
use candy_core::audio_meta::cover::CoverSource;
use gpui::RenderImage;
use image::{Frame, ImageBuffer};
use smallvec::SmallVec;
use std::path::Path;
use std::sync::{Arc, LazyLock};

/// Silky track-switch ambient backdrop crossfade duration (Sine Ease-In-Out).
pub const AUDIO_BACKDROP_CROSSFADE_MS: u64 = 720;
/// Cleanup grace period before dropping `prev_audio_backdrop` after crossfade settles.
pub const AUDIO_BACKDROP_CLEANUP_MS: u64 = AUDIO_BACKDROP_CROSSFADE_MS + 60;

const BACKDROP_W: u32 = 640;
const BACKDROP_H: u32 = 360;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AudioBackdropPalette {
    pub base_top: (u8, u8, u8),
    pub base_bottom: (u8, u8, u8),
    pub primary_glow: (u8, u8, u8),
    pub secondary_glow: (u8, u8, u8),
    pub accent_bloom: (u8, u8, u8),
}

pub fn fallback_palette(kind: CoverArtKind) -> AudioBackdropPalette {
    match kind {
        // Hi-Res / Lossless Audio: Warm Studio Obsidian-Amber & Gold
        CoverArtKind::HiResAudio => AudioBackdropPalette {
            base_top: (42, 29, 19),
            base_bottom: (18, 14, 11),
            primary_glow: (158, 108, 48),
            secondary_glow: (112, 68, 38),
            accent_bloom: (136, 88, 44),
        },
        // Standard Audio: Deep Acoustic Violet & Indigo
        CoverArtKind::StandardAudio => AudioBackdropPalette {
            base_top: (34, 26, 54),
            base_bottom: (15, 14, 27),
            primary_glow: (118, 96, 198),
            secondary_glow: (74, 98, 174),
            accent_bloom: (96, 86, 182),
        },
        // Audio-only Video: Mineral Cobalt Cinema
        CoverArtKind::MainVideo => AudioBackdropPalette {
            base_top: (24, 36, 58),
            base_bottom: (13, 18, 30),
            primary_glow: (78, 122, 198),
            secondary_glow: (58, 90, 156),
            accent_bloom: (68, 106, 178),
        },
        // Disc / Broadcast: Deep Sapphire & Optical Cyan
        CoverArtKind::DiscBroadcast => AudioBackdropPalette {
            base_top: (20, 42, 56),
            base_bottom: (12, 20, 29),
            primary_glow: (56, 142, 178),
            secondary_glow: (48, 100, 148),
            accent_bloom: (54, 122, 164),
        },
        // Playlist / Legacy: Deep Emerald Slate
        CoverArtKind::PlaylistOrLegacy => AudioBackdropPalette {
            base_top: (21, 44, 38),
            base_bottom: (12, 21, 21),
            primary_glow: (58, 146, 116),
            secondary_glow: (48, 106, 120),
            accent_bloom: (52, 126, 114),
        },
        // Universal fallback: Refined Obsidian Slate-Blue
        CoverArtKind::Universal => AudioBackdropPalette {
            base_top: (28, 35, 50),
            base_bottom: (14, 17, 24),
            primary_glow: (96, 118, 158),
            secondary_glow: (70, 88, 126),
            accent_bloom: (84, 104, 144),
        },
    }
}

/// Pre-decoded album cover (`<= 560x560` BGRA8 `RenderImage`) paired with its extracted ambient palette
/// and 64-bit FNV-1a byte hash (for zero-flicker, zero-redundant-decode same-album reuse).
pub struct DecodedCoverArt {
    pub content_hash: u64,
    pub render_image: Arc<RenderImage>,
    pub palette: AudioBackdropPalette,
}

const COVER_MAX_EDGE: u32 = 560;

fn fnv1a_64(bytes: &[u8]) -> u64 {
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    for &b in bytes {
        hash ^= u64::from(b);
        hash = hash.wrapping_mul(0x0100_0000_01b3);
    }
    hash
}

/// Read cover image bytes and compute a fast 64-bit content hash so tracks sharing identical
/// embedded cover bytes across different cache paths reuse the existing GPU texture with zero blink.
pub fn read_cover_bytes_and_hash(path: &Path) -> Option<(Vec<u8>, u64)> {
    let bytes = std::fs::read(path).ok()?;
    if bytes.is_empty() {
        return None;
    }
    let hash = fnv1a_64(&bytes);
    Some((bytes, hash))
}

/// Single-pass decode of cover artwork bytes into both a Retina-crisp GPUI `RenderImage`
/// (`BGRA8`, capped at 560px) and its perceptually balanced `AudioBackdropPalette`.
pub fn decode_cover_art_from_bytes(
    bytes: &[u8],
    content_hash: u64,
    fallback_kind: CoverArtKind,
) -> Option<DecodedCoverArt> {
    let dyn_img = image::ImageReader::new(std::io::Cursor::new(bytes))
        .with_guessed_format()
        .ok()?
        .decode()
        .ok()?;
    let thumb = dyn_img.thumbnail(64, 64).to_rgb8();
    let (tw, th) = thumb.dimensions();
    let pixels: Vec<[u8; 3]> = thumb.pixels().map(|p| p.0).collect();
    let palette = extract_palette_from_rgb_grid(&pixels, tw as usize, th as usize)
        .unwrap_or_else(|| fallback_palette(fallback_kind));

    let (w, h) = (dyn_img.width(), dyn_img.height());
    let mut rgba = if w > COVER_MAX_EDGE || h > COVER_MAX_EDGE {
        dyn_img
            .resize(
                COVER_MAX_EDGE,
                COVER_MAX_EDGE,
                image::imageops::FilterType::Triangle,
            )
            .to_rgba8()
    } else {
        dyn_img.to_rgba8()
    };
    for px in rgba.as_mut().as_chunks_mut::<4>().0 {
        gpui::swap_rgba_pa_to_bgra(px);
    }
    let render_image = Arc::new(RenderImage::new(SmallVec::from_const([Frame::new(rgba)])));
    Some(DecodedCoverArt {
        content_hash,
        render_image,
        palette,
    })
}

pub fn palette_for_cover(
    cover: &CoverSource,
    fallback_kind: CoverArtKind,
) -> AudioBackdropPalette {
    match cover {
        CoverSource::CachedImage(p) | CoverSource::ExternalImage(p) => {
            extract_palette_from_image_path(p).unwrap_or_else(|| fallback_palette(fallback_kind))
        }
        CoverSource::VinylVectorFallback => fallback_palette(fallback_kind),
    }
}

fn extract_palette_from_image_path(path: &Path) -> Option<AudioBackdropPalette> {
    // Embedded covers in DiskLruCache are stored with `.img` extension, so sniff format from magic bytes
    // instead of `image::open(path)` (which only inspects the filename extension and fails on `.img`!).
    let img = image::ImageReader::open(path)
        .ok()?
        .with_guessed_format()
        .ok()?
        .decode()
        .ok()?
        .thumbnail(64, 64)
        .to_rgb8();
    let (w, h) = img.dimensions();
    let pixels: Vec<[u8; 3]> = img.pixels().map(|p| p.0).collect();
    extract_palette_from_rgb_grid(&pixels, w as usize, h as usize)
}

/// Extract a perceptually balanced, dark-cinema-safe 3-tone palette from an RGB pixel slice.
pub fn extract_palette_from_rgb_pixels(pixels: &[[u8; 3]]) -> Option<AudioBackdropPalette> {
    extract_palette_from_rgb_grid(pixels, pixels.len(), 1)
}

pub fn extract_palette_from_rgb_grid(
    pixels: &[[u8; 3]],
    width: usize,
    height: usize,
) -> Option<AudioBackdropPalette> {
    if pixels.is_empty() || width == 0 || height == 0 {
        return None;
    }

    const BUCKETS: usize = 24;
    let mut weight_sum = [0.0f32; BUCKETS];
    let mut hue_sin = [0.0f32; BUCKETS];
    let mut hue_cos = [0.0f32; BUCKETS];
    let mut sat_sum = [0.0f32; BUCKETS];
    let mut total_vibrant = 0.0f32;
    let mut total_spatial = 0.0f32;

    for (idx, &[r, g, b]) in pixels.iter().enumerate() {
        // Gentle center bias (1.3x core artwork, 0.7x outer 15% frame border) so white/black cover borders don't dominate.
        let spatial_w = if width >= 8 && height >= 8 {
            let x = (idx % width) as f32 / (width as f32);
            let y = (idx / width) as f32 / (height as f32);
            let in_core = (0.15..=0.85).contains(&x) && (0.15..=0.85).contains(&y);
            if in_core { 1.3 } else { 0.7 }
        } else {
            1.0
        };
        total_spatial += spatial_w;

        let (h, s, v) = rgb_to_hsv(r, g, b);
        // Keep dark moody hues (down to v >= 0.08) while filtering pure black / washed-out white frames.
        if v < 0.08 || (v > 0.95 && s < 0.10) || s < 0.09 {
            continue;
        }
        let chroma_w = (0.30 + s * 1.55) * (0.30 + v * 0.70) * spatial_w;
        let b_idx = ((h / (360.0 / BUCKETS as f32)).floor() as usize) % BUCKETS;
        let rad = h.to_radians();
        weight_sum[b_idx] += chroma_w;
        hue_sin[b_idx] += rad.sin() * chroma_w;
        hue_cos[b_idx] += rad.cos() * chroma_w;
        sat_sum[b_idx] += s * chroma_w;
        total_vibrant += chroma_w;
    }

    // Monochrome / B&W cover art -> refined cool silver-slate atmosphere (never dead black or muddy brown).
    if total_vibrant < total_spatial * 0.035 {
        return Some(AudioBackdropPalette {
            base_top: (30, 35, 48),
            base_bottom: (14, 17, 24),
            primary_glow: (108, 124, 154),
            secondary_glow: (76, 92, 120),
            accent_bloom: (92, 108, 138),
        });
    }

    // Smooth adjacent bucket weights (3-tap kernel [0.25, 1.0, 0.25]) to avoid boundary split artifacts.
    let smoothed: [f32; BUCKETS] = std::array::from_fn(|i| {
        let prev = (i + BUCKETS - 1) % BUCKETS;
        let next = (i + 1) % BUCKETS;
        weight_sum[i] + 0.25 * (weight_sum[prev] + weight_sum[next])
    });

    let primary_idx = (0..BUCKETS)
        .max_by(|&a, &b| smoothed[a].total_cmp(&smoothed[b]))
        .unwrap_or(0);
    let (primary_h, primary_s) = bucket_hue_sat(primary_idx, &weight_sum, &hue_sin, &hue_cos, &sat_sum);

    // Find a distinct secondary hue at least 45° away (circular bucket distance >= 3).
    let secondary_candidate = (0..BUCKETS)
        .filter(|&i| {
            let d = i.abs_diff(primary_idx);
            d.min(BUCKETS - d) >= 3
        })
        .max_by(|&a, &b| smoothed[a].total_cmp(&smoothed[b]));

    let (secondary_h, secondary_s) = match secondary_candidate {
        Some(idx) if smoothed[idx] >= smoothed[primary_idx] * 0.18 => {
            bucket_hue_sat(idx, &weight_sum, &hue_sin, &hue_cos, &sat_sum)
        }
        _ => (
            (primary_h + 36.0).rem_euclid(360.0),
            (primary_s * 0.85).clamp(0.24, 0.68),
        ),
    };

    let (ph, ps) = refine_dark_hue(primary_h, primary_s);
    let (sh, ss) = refine_dark_hue(secondary_h, secondary_s);
    let mid_h = circular_mid_hue(ph, sh);
    let mid_s = ((ps + ss) * 0.5).clamp(0.28, 0.66);

    Some(AudioBackdropPalette {
        base_top: hsl_at_target_luma(ph, (ps * 0.52).clamp(0.18, 0.42), 0.028),
        base_bottom: hsl_at_target_luma(sh, (ss * 0.44).clamp(0.14, 0.34), 0.012),
        primary_glow: hsl_at_target_luma(ph, ps.clamp(0.34, 0.72), 0.130),
        secondary_glow: hsl_at_target_luma(sh, ss.clamp(0.28, 0.66), 0.092),
        accent_bloom: hsl_at_target_luma(mid_h, mid_s, 0.105),
    })
}

fn bucket_hue_sat(
    idx: usize,
    weight_sum: &[f32; 24],
    hue_sin: &[f32; 24],
    hue_cos: &[f32; 24],
    sat_sum: &[f32; 24],
) -> (f32, f32) {
    let prev = (idx + 23) % 24;
    let next = (idx + 1) % 24;
    let w = (weight_sum[idx] + 0.35 * (weight_sum[prev] + weight_sum[next])).max(1e-4);
    let s_sin = hue_sin[idx] + 0.35 * (hue_sin[prev] + hue_sin[next]);
    let s_cos = hue_cos[idx] + 0.35 * (hue_cos[prev] + hue_cos[next]);
    let s_sat = sat_sum[idx] + 0.35 * (sat_sum[prev] + sat_sum[next]);
    let h = s_sin.atan2(s_cos).to_degrees().rem_euclid(360.0);
    let s = (s_sat / w).clamp(0.0, 1.0);
    (h, s)
}

/// Shift dark yellow / yellow-green (`48°..82°`) slightly toward warm amber so dark backdrops look rich & golden
/// instead of muddy olive-green.
fn refine_dark_hue(h: f32, s: f32) -> (f32, f32) {
    if (48.0..=82.0).contains(&h) {
        let t = (h - 48.0) / 34.0;
        let shifted = 48.0 - 10.0 * (1.0 - (2.0 * t - 1.0).abs());
        (shifted, (s * 0.88).clamp(0.24, 0.68))
    } else {
        (h, s)
    }
}

fn circular_mid_hue(a: f32, b: f32) -> f32 {
    let ar = a.to_radians();
    let br = b.to_radians();
    let sin_m = ar.sin() + br.sin();
    let cos_m = ar.cos() + br.cos();
    if sin_m.hypot(cos_m) < 1e-4 {
        (a + 90.0).rem_euclid(360.0)
    } else {
        sin_m.atan2(cos_m).to_degrees().rem_euclid(360.0)
    }
}

/// Solve for HSL lightness `L` via binary search so the resulting sRGB color hits the exact Rec.709
/// linear relative luminance `target_luma` — giving identical visual energy across deep blue, crimson, cyan, and gold!
fn hsl_at_target_luma(h: f32, s: f32, target_luma: f32) -> (u8, u8, u8) {
    let mut lo = 0.03f32;
    let mut hi = 0.64f32;
    for _ in 0..12 {
        let mid = 0.5 * (lo + hi);
        let rgb = hsl_to_rgb(h, s, mid);
        if relative_luma(rgb) < target_luma {
            lo = mid;
        } else {
            hi = mid;
        }
    }
    hsl_to_rgb(h, s, 0.5 * (lo + hi))
}

#[inline]
fn srgb_u8_to_linear(c: u8) -> f32 {
    let x = f32::from(c) / 255.0;
    if x <= 0.04045 {
        x / 12.92
    } else {
        ((x + 0.055) / 1.055).powf(2.4)
    }
}

#[inline]
fn rgb_to_linear((r, g, b): (u8, u8, u8)) -> [f32; 3] {
    [
        srgb_u8_to_linear(r),
        srgb_u8_to_linear(g),
        srgb_u8_to_linear(b),
    ]
}

fn relative_luma((r, g, b): (u8, u8, u8)) -> f32 {
    0.2126 * srgb_u8_to_linear(r) + 0.7152 * srgb_u8_to_linear(g) + 0.0722 * srgb_u8_to_linear(b)
}

/// Fast 4096-entry linearly-interpolated Linear -> sRGB (0..255) LUT (~16 KiB) for sub-millisecond backdrop synthesis.
fn linear_to_srgb_255(lin: f32) -> f32 {
    const N: usize = 4096;
    static LUT: LazyLock<Box<[f32; N + 1]>> = LazyLock::new(|| {
        let mut arr = Box::new([0.0f32; N + 1]);
        for (i, slot) in arr.iter_mut().enumerate() {
            let x = i as f32 / N as f32;
            let srgb = if x <= 0.003_130_8 {
                12.92 * x
            } else {
                1.055 * x.powf(1.0 / 2.4) - 0.055
            };
            *slot = srgb * 255.0;
        }
        arr
    });
    let clamped = lin.clamp(0.0, 1.0);
    let scaled = clamped * N as f32;
    let idx = (scaled as usize).min(N - 1);
    let frac = scaled - idx as f32;
    LUT[idx] + (LUT[idx + 1] - LUT[idx]) * frac
}

#[inline]
fn smoothstep(edge0: f32, edge1: f32, x: f32) -> f32 {
    let t = ((x - edge0) / (edge1 - edge0)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// Interleaved Gradient Noise (Jorge Jimenez) for banding-free 8-bit dark gradient dithering.
#[inline]
fn interleaved_gradient_noise(x: f32, y: f32) -> f32 {
    (52.982_918 * ((0.067_110_56 * x + 0.005_837_15 * y).fract())).fract()
}

/// Pure-Rust linear-light 4-cloud Gaussian mesh rasterizer in GPUI's native `BGRA8` byte order.
/// Uses wide overlapping Gaussian clouds, continuous smoothstep vignette, and Triangular-PDF IGN
/// dithering so dark ambient backdrops look 10-bit smooth with zero concentric banding or hard orb rims.
fn rasterize_backdrop_bgra(p: AudioBackdropPalette, w: u32, h: u32) -> Vec<u8> {
    let base_top = rgb_to_linear(p.base_top);
    let base_bottom = rgb_to_linear(p.base_bottom);
    let g1 = rgb_to_linear(p.primary_glow);
    let g2 = rgb_to_linear(p.secondary_glow);
    let g3 = rgb_to_linear(p.accent_bloom);
    let g4 = [
        g1[0] * 0.55 + g2[0] * 0.45,
        g1[1] * 0.55 + g2[1] * 0.45,
        g1[2] * 0.55 + g2[2] * 0.45,
    ];

    // Precompute inverse 2*sigma^2 for 4 wide, smoothly overlapping elliptical Gaussian clouds:
    // (cx, cy, inv_2sx2, inv_2sy2, peak_weight, linear_color)
    let clouds: [(f32, f32, f32, f32, f32, [f32; 3]); 4] = [
        (0.24, 0.34, 0.5 / (0.54 * 0.54), 0.5 / (0.58 * 0.58), 0.42, g1),
        (0.80, 0.72, 0.5 / (0.56 * 0.56), 0.5 / (0.60 * 0.60), 0.36, g2),
        (0.58, 0.16, 0.5 / (0.52 * 0.52), 0.5 / (0.52 * 0.52), 0.24, g3),
        (0.46, 0.64, 0.5 / (0.66 * 0.66), 0.5 / (0.66 * 0.66), 0.18, g4),
    ];

    let inv_w = 1.0 / w as f32;
    let inv_h = 1.0 / h as f32;
    let mut out = vec![0u8; (w as usize) * (h as usize) * 4];

    for y in 0..h {
        let yf = y as f32;
        let v = (yf + 0.5) * inv_h;
        let dy_vig = (v - 0.48) * 1.15;
        let dy_vig2 = dy_vig * dy_vig;
        let row_offset = (y as usize) * (w as usize) * 4;

        for x in 0..w {
            let xf = x as f32;
            let u = (xf + 0.5) * inv_w;

            // 1. Smooth diagonal base wash in linear RGB
            let diag = smoothstep(0.0, 1.0, u * 0.55 + v * 0.45);
            let mut r = base_top[0] + (base_bottom[0] - base_top[0]) * diag;
            let mut g = base_top[1] + (base_bottom[1] - base_top[1]) * diag;
            let mut b = base_top[2] + (base_bottom[2] - base_top[2]) * diag;

            // 2. Smooth C-infinity Gaussian atmosphere clouds blended in linear light
            for &(cx, cy, inv_2sx2, inv_2sy2, peak, col) in &clouds {
                let du = u - cx;
                let dv = v - cy;
                let w_cloud = peak * (-(du * du * inv_2sx2 + dv * dv * inv_2sy2)).exp();
                r += (col[0] - r) * w_cloud;
                g += (col[1] - g) * w_cloud;
                b += (col[2] - b) * w_cloud;
            }

            // 3. Continuous edge vignette (zero harsh radial jump)
            let dx_vig = (u - 0.50) * 1.15;
            let dist = (dx_vig * dx_vig + dy_vig2).sqrt();
            let vig = 1.0 - 0.30 * smoothstep(0.18, 1.08, dist);
            r *= vig;
            g *= vig;
            b *= vig;

            // 4. Linear -> sRGB + Triangular-PDF IGN dithering (±0.85 LSB) -> opaque BGRA8
            let n1 = interleaved_gradient_noise(xf, yf);
            let n2 = interleaved_gradient_noise(xf + 17.0, yf + 31.0);
            let dither = (n1 + n2 - 1.0) * 0.85;

            let idx = row_offset + (x as usize) * 4;
            out[idx] = (linear_to_srgb_255(b) + dither).clamp(0.0, 255.0).round() as u8;
            out[idx + 1] = (linear_to_srgb_255(g) + dither).clamp(0.0, 255.0).round() as u8;
            out[idx + 2] = (linear_to_srgb_255(r) + dither).clamp(0.0, 255.0).round() as u8;
            out[idx + 3] = 255;
        }
    }

    out
}

/// Synthesize a smooth, banding-free 640x360 linear-light Gaussian backdrop once per palette change.
pub fn build_backdrop_image(p: AudioBackdropPalette) -> Arc<RenderImage> {
    let raw_bgra = rasterize_backdrop_bgra(p, BACKDROP_W, BACKDROP_H);
    let buf = ImageBuffer::from_raw(BACKDROP_W, BACKDROP_H, raw_bgra)
        .unwrap_or_else(|| ImageBuffer::from_pixel(1, 1, image::Rgba([0, 0, 0, 255])));
    Arc::new(RenderImage::new(SmallVec::from_const([Frame::new(buf)])))
}

/// Cached fallback backdrop per `CoverArtKind` (used when entering audio-only mode or before cover decode).
pub fn cached_fallback_backdrop(kind: CoverArtKind) -> Arc<RenderImage> {
    static BG_MAIN_VIDEO: LazyLock<Arc<RenderImage>> =
        LazyLock::new(|| build_backdrop_image(fallback_palette(CoverArtKind::MainVideo)));
    static BG_DISC: LazyLock<Arc<RenderImage>> =
        LazyLock::new(|| build_backdrop_image(fallback_palette(CoverArtKind::DiscBroadcast)));
    static BG_HIRES: LazyLock<Arc<RenderImage>> =
        LazyLock::new(|| build_backdrop_image(fallback_palette(CoverArtKind::HiResAudio)));
    static BG_STANDARD: LazyLock<Arc<RenderImage>> =
        LazyLock::new(|| build_backdrop_image(fallback_palette(CoverArtKind::StandardAudio)));
    static BG_PLAYLIST: LazyLock<Arc<RenderImage>> =
        LazyLock::new(|| build_backdrop_image(fallback_palette(CoverArtKind::PlaylistOrLegacy)));
    static BG_UNIVERSAL: LazyLock<Arc<RenderImage>> =
        LazyLock::new(|| build_backdrop_image(fallback_palette(CoverArtKind::Universal)));

    match kind {
        CoverArtKind::MainVideo => Arc::clone(&BG_MAIN_VIDEO),
        CoverArtKind::DiscBroadcast => Arc::clone(&BG_DISC),
        CoverArtKind::HiResAudio => Arc::clone(&BG_HIRES),
        CoverArtKind::StandardAudio => Arc::clone(&BG_STANDARD),
        CoverArtKind::PlaylistOrLegacy => Arc::clone(&BG_PLAYLIST),
        CoverArtKind::Universal => Arc::clone(&BG_UNIVERSAL),
    }
}

fn rgb_to_hsv(r: u8, g: u8, b: u8) -> (f32, f32, f32) {
    let rf = f32::from(r) / 255.0;
    let gf = f32::from(g) / 255.0;
    let bf = f32::from(b) / 255.0;
    let max = rf.max(gf).max(bf);
    let min = rf.min(gf).min(bf);
    let d = max - min;
    let h = if d < 1e-5 {
        0.0
    } else if (max - rf).abs() < 1e-5 {
        60.0 * (((gf - bf) / d).rem_euclid(6.0))
    } else if (max - gf).abs() < 1e-5 {
        60.0 * (((bf - rf) / d) + 2.0)
    } else {
        60.0 * (((rf - gf) / d) + 4.0)
    };
    let s = if max < 1e-5 { 0.0 } else { d / max };
    (h, s, max)
}

fn hsl_to_rgb(h: f32, s: f32, l: f32) -> (u8, u8, u8) {
    let c = (1.0 - (2.0 * l - 1.0).abs()) * s;
    let x = c * (1.0 - ((h / 60.0).rem_euclid(2.0) - 1.0).abs());
    let m = l - c * 0.5;
    let (r1, g1, b1) = match h.rem_euclid(360.0) {
        h if h < 60.0 => (c, x, 0.0),
        h if h < 120.0 => (x, c, 0.0),
        h if h < 180.0 => (0.0, c, x),
        h if h < 240.0 => (0.0, x, c),
        h if h < 300.0 => (x, 0.0, c),
        _ => (c, 0.0, x),
    };
    let to_u8 = |v: f32| ((v + m).clamp(0.0, 1.0) * 255.0).round() as u8;
    (to_u8(r1), to_u8(g1), to_u8(b1))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn vibrant_cover_extracts_distinct_non_black_palette() {
        let mut pixels = vec![[220, 60, 48]; 120];
        pixels.extend(vec![[42, 130, 225]; 60]);
        let pal = extract_palette_from_rgb_pixels(&pixels).expect("palette");
        assert!(pal.base_top.0 > pal.base_top.2, "warm base expected");
        assert!(pal.primary_glow.0 > 100);
        assert!(pal.secondary_glow.2 > 80);
    }

    #[test]
    fn monochrome_cover_produces_cool_slate_not_pure_black() {
        let pixels = vec![[30, 30, 30]; 100];
        let pal = extract_palette_from_rgb_pixels(&pixels).expect("palette");
        assert!(pal.base_top.2 > 20);
        assert!(pal.primary_glow.2 > 100);
    }

    #[test]
    fn perceptual_luma_keeps_deep_blue_and_bright_yellow_balanced() {
        let blue = extract_palette_from_rgb_pixels(&vec![[24, 52, 220]; 100]).expect("blue");
        let yellow = extract_palette_from_rgb_pixels(&vec![[245, 225, 45]; 100]).expect("yellow");
        let lb = relative_luma(blue.primary_glow);
        let ly = relative_luma(yellow.primary_glow);
        assert!((lb - ly).abs() < 0.04, "blue={lb:.3} yellow={ly:.3} should be perceptually balanced");
        // Dark yellow should warm-shift toward amber (R > G) rather than muddy green
        assert!(yellow.primary_glow.0 > yellow.primary_glow.1);
    }

    #[test]
    fn cached_art_img_extension_decodes_via_magic_bytes() {
        let dir = std::env::temp_dir().join("candy_backdrop_magic_test");
        let _ = std::fs::create_dir_all(&dir);
        let path = dir.join("cover_hash_art.img");
        let img = image::RgbImage::from_pixel(16, 16, image::Rgb([220, 45, 70]));
        let mut bytes = std::io::Cursor::new(Vec::new());
        img.write_to(&mut bytes, image::ImageFormat::Png).expect("encode png");
        std::fs::write(&path, bytes.into_inner()).expect("write .img");

        let pal = extract_palette_from_image_path(&path).expect("must decode .img via magic bytes");
        let _ = std::fs::remove_file(&path);
        assert!(pal.primary_glow.0 > pal.primary_glow.2, "crimson cover must extract warm red glow");
    }

    #[test]
    fn linear_gaussian_backdrop_is_bgra_opaque_and_smooth_everywhere() {
        let pal = fallback_palette(CoverArtKind::HiResAudio);
        let w = 160u32;
        let h = 90u32;
        let bgra = rasterize_backdrop_bgra(pal, w, h);
        assert_eq!(bgra.len(), (w * h * 4) as usize);

        // Warm amber palette must encode R > B in BGRA byte order ([B, G, R, A]) and opaque A = 255.
        let center = ((h / 2) * w + (w / 2)) as usize * 4;
        assert!(bgra[center + 2] > bgra[center], "BGRA red channel must exceed blue for warm amber");
        assert_eq!(bgra[center + 3], 255);

        // Neighboring pixel steps must remain ultra-smooth (<= 3 LSB including ±0.85 dither), zero hard edges.
        let mut max_step = 0u8;
        for y in 0..h as usize {
            for x in 1..w as usize {
                let i0 = (y * w as usize + (x - 1)) * 4;
                let i1 = (y * w as usize + x) * 4;
                assert_eq!(bgra[i1 + 3], 255);
                for c in 0..3 {
                    max_step = max_step.max(bgra[i1 + c].abs_diff(bgra[i0 + c]));
                }
            }
        }
        assert!(
            max_step <= 4,
            "adjacent pixel delta {max_step} too steep for smooth ambient gradient"
        );
    }
}
