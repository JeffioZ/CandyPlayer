//! Cover-art dominant color extraction and rasterized 3-orb mesh ambient backdrop for Audio Stage.
//!
//! Pipeline:
//! 1. Downsample album artwork to a 64x64 thumbnail and scan into 24 fine hue buckets (15° each)
//!    with center-biased spatial weighting (ignores white/black framing borders).
//! 2. Select primary dominant hue + a distinct complementary/secondary hue (>= 45° away), or
//!    synthesize an analogous companion for monochromatic covers (and cool silver-slate for B&W).
//! 3. Apply dark-yellow -> warm-amber perceptual correction (prevents muddy olive-green in sRGB)
//!    and Rec.709 relative luminance normalization so every hue (from deep cobalt to bright yellow)
//!    lands at the exact same comfortable dark-cinema brightness for crisp lyrics & HUD contrast.
//! 4. Rasterize a smooth 480x270 3-orb mesh gradient + soft edge vignette once per track switch.

use crate::components::media_cover::CoverArtKind;
use crate::components::svg_icon::rasterize_color_svg;
use candy_core::audio_meta::cover::CoverSource;
use gpui::RenderImage;
use std::path::Path;
use std::sync::{Arc, LazyLock};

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
            base_top: (36, 25, 16),
            base_bottom: (14, 11, 9),
            primary_glow: (166, 112, 46),
            secondary_glow: (116, 66, 36),
            accent_bloom: (144, 92, 42),
        },
        // Standard Audio: Deep Acoustic Violet & Indigo
        CoverArtKind::StandardAudio => AudioBackdropPalette {
            base_top: (30, 23, 49),
            base_bottom: (12, 11, 22),
            primary_glow: (122, 98, 206),
            secondary_glow: (72, 98, 178),
            accent_bloom: (98, 86, 188),
        },
        // Audio-only Video: Mineral Cobalt Cinema
        CoverArtKind::MainVideo => AudioBackdropPalette {
            base_top: (20, 31, 52),
            base_bottom: (10, 14, 24),
            primary_glow: (78, 124, 204),
            secondary_glow: (58, 90, 160),
            accent_bloom: (68, 108, 184),
        },
        // Disc / Broadcast: Deep Sapphire & Optical Cyan
        CoverArtKind::DiscBroadcast => AudioBackdropPalette {
            base_top: (16, 37, 50),
            base_bottom: (9, 16, 24),
            primary_glow: (54, 146, 184),
            secondary_glow: (46, 102, 152),
            accent_bloom: (52, 124, 168),
        },
        // Playlist / Legacy: Deep Emerald Slate
        CoverArtKind::PlaylistOrLegacy => AudioBackdropPalette {
            base_top: (17, 39, 34),
            base_bottom: (9, 17, 17),
            primary_glow: (56, 150, 118),
            secondary_glow: (46, 108, 122),
            accent_bloom: (50, 130, 116),
        },
        // Universal fallback: Refined Obsidian Slate-Blue
        CoverArtKind::Universal => AudioBackdropPalette {
            base_top: (24, 31, 44),
            base_bottom: (11, 13, 19),
            primary_glow: (96, 120, 162),
            secondary_glow: (68, 88, 128),
            accent_bloom: (82, 104, 146),
        },
    }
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
            base_top: (26, 30, 42),
            base_bottom: (11, 13, 19),
            primary_glow: (110, 126, 156),
            secondary_glow: (76, 92, 120),
            accent_bloom: (94, 110, 140),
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
        base_top: hsl_at_target_luma(ph, (ps * 0.52).clamp(0.18, 0.42), 0.022),
        base_bottom: hsl_at_target_luma(sh, (ss * 0.44).clamp(0.14, 0.34), 0.008),
        primary_glow: hsl_at_target_luma(ph, ps.clamp(0.34, 0.72), 0.145),
        secondary_glow: hsl_at_target_luma(sh, ss.clamp(0.28, 0.66), 0.095),
        accent_bloom: hsl_at_target_luma(mid_h, mid_s, 0.115),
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

/// Shift dark yellow / yellow-green (`48°..96°`) slightly toward warm amber so dark backdrops look rich & golden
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

fn relative_luma((r, g, b): (u8, u8, u8)) -> f32 {
    let lin = |c: u8| {
        let x = f32::from(c) / 255.0;
        if x <= 0.04045 {
            x / 12.92
        } else {
            ((x + 0.055) / 1.055).powf(2.4)
        }
    };
    0.2126 * lin(r) + 0.7152 * lin(g) + 0.0722 * lin(b)
}

/// Rasterize a smooth 480x270 3-orb mesh-gradient SVG once per track switch (zero per-frame blur cost).
pub fn build_backdrop_image(p: AudioBackdropPalette) -> Arc<RenderImage> {
    let bt = hex_rgb(p.base_top);
    let bb = hex_rgb(p.base_bottom);
    let g1 = hex_rgb(p.primary_glow);
    let g2 = hex_rgb(p.secondary_glow);
    let g3 = hex_rgb(p.accent_bloom);
    let svg = format!(
        r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 480 270" preserveAspectRatio="none">
  <defs>
    <linearGradient id="base" x1="0%" y1="0%" x2="100%" y2="100%">
      <stop offset="0%" stop-color="{bt}"/>
      <stop offset="100%" stop-color="{bb}"/>
    </linearGradient>
    <radialGradient id="orb1" cx="28%" cy="38%" r="64%">
      <stop offset="0%" stop-color="{g1}" stop-opacity="0.62"/>
      <stop offset="48%" stop-color="{g1}" stop-opacity="0.24"/>
      <stop offset="100%" stop-color="{g1}" stop-opacity="0"/>
    </radialGradient>
    <radialGradient id="orb2" cx="78%" cy="68%" r="62%">
      <stop offset="0%" stop-color="{g2}" stop-opacity="0.50"/>
      <stop offset="52%" stop-color="{g2}" stop-opacity="0.18"/>
      <stop offset="100%" stop-color="{g2}" stop-opacity="0"/>
    </radialGradient>
    <radialGradient id="orb3" cx="56%" cy="22%" r="52%">
      <stop offset="0%" stop-color="{g3}" stop-opacity="0.26"/>
      <stop offset="55%" stop-color="{g3}" stop-opacity="0.08"/>
      <stop offset="100%" stop-color="{g3}" stop-opacity="0"/>
    </radialGradient>
    <radialGradient id="vignette" cx="50%" cy="48%" r="78%">
      <stop offset="56%" stop-color="#07090F" stop-opacity="0"/>
      <stop offset="100%" stop-color="#07090F" stop-opacity="0.46"/>
    </radialGradient>
  </defs>
  <rect width="480" height="270" fill="url(#base)"/>
  <rect width="480" height="270" fill="url(#orb1)"/>
  <rect width="480" height="270" fill="url(#orb2)"/>
  <rect width="480" height="270" fill="url(#orb3)"/>
  <rect width="480" height="270" fill="url(#vignette)"/>
</svg>"##
    );
    rasterize_color_svg(svg.as_bytes(), 480, 270)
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

fn hex_rgb((r, g, b): (u8, u8, u8)) -> String {
    format!("#{r:02X}{g:02X}{b:02X}")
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
}
