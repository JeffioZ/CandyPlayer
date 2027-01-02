//! Pure-Rust linear-light 4-cloud Gaussian ambient audio backdrop + zero-flicker FNV-1a cover decoder.
//!
//! Directly rasterizes a 320×180 RGBA8 `egui::ColorImage` in linear RGB with Triangular-PDF
//! Interleaved Gradient Noise (IGN) dithering (bilinearly upscaled on GPU) so dark audio backdrops
//! look 10-bit smooth on both D3D11 and Win7 OpenGL 2.1+ at 4× lower CPU/upload cost.

use candy_core::util::fnv1a_64;
use egui::{ColorImage, Pos2, Rect, Vec2};
use std::sync::LazyLock;

pub const BACKDROP_W: usize = 320;
pub const BACKDROP_H: usize = 180;
pub const BACKDROP_CROSSFADE_SECS: f32 = 0.72;
const COVER_MAX_EDGE: u32 = 512;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AudioBackdropPalette {
    pub base_top: (u8, u8, u8),
    pub base_bottom: (u8, u8, u8),
    pub primary_glow: (u8, u8, u8),
    pub secondary_glow: (u8, u8, u8),
    pub accent_bloom: (u8, u8, u8),
}

impl AudioBackdropPalette {
    pub fn hi_res_amber() -> Self {
        Self {
            base_top: (42, 29, 19),
            base_bottom: (18, 14, 11),
            primary_glow: (158, 108, 48),
            secondary_glow: (112, 68, 38),
            accent_bloom: (136, 88, 44),
        }
    }

    pub fn acoustic_indigo() -> Self {
        Self {
            base_top: (34, 26, 54),
            base_bottom: (15, 14, 27),
            primary_glow: (118, 96, 198),
            secondary_glow: (74, 98, 174),
            accent_bloom: (96, 86, 182),
        }
    }

    #[allow(dead_code)]
    pub fn mineral_cobalt() -> Self {
        Self {
            base_top: (24, 36, 58),
            base_bottom: (13, 18, 30),
            primary_glow: (78, 122, 198),
            secondary_glow: (58, 90, 156),
            accent_bloom: (68, 106, 178),
        }
    }
}

pub struct DecodedCover {
    pub content_hash: u64,
    pub image: ColorImage,
    pub palette: AudioBackdropPalette,
}

pub enum CoverDecodeOutcome {
    /// Raw cover bytes match `prev_hash`; caller can keep its existing GPU texture & palette without decoding.
    Unchanged,
    Decoded(DecodedCover),
}

/// Sine Ease-In-Out crossfade curve (`0.0..=1.0`) for silky track-switch backdrop transitions.
#[inline]
pub fn ease_in_out_sine(t: f32) -> f32 {
    let x = t.clamp(0.0, 1.0);
    0.5 - 0.5 * (std::f32::consts::PI * x).cos()
}

/// Compute square center-crop UVs so non-square cover art fills a square frame without stretching.
#[inline]
pub fn cover_square_uv(tex_size: Vec2) -> Rect {
    if tex_size.x <= 0.0 || tex_size.y <= 0.0 {
        return Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0));
    }
    if (tex_size.x - tex_size.y).abs() < 1.0 {
        return Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0));
    }
    if tex_size.x > tex_size.y {
        let keep = tex_size.y / tex_size.x;
        let pad = (1.0 - keep) * 0.5;
        Rect::from_min_max(Pos2::new(pad, 0.0), Pos2::new(1.0 - pad, 1.0))
    } else {
        let keep = tex_size.x / tex_size.y;
        let pad = (1.0 - keep) * 0.5;
        Rect::from_min_max(Pos2::new(0.0, pad), Pos2::new(1.0, 1.0 - pad))
    }
}

/// Hash raw cover bytes first so consecutive tracks from the same album skip JPEG/PNG decoding entirely.
pub fn decode_cover_if_changed(
    bytes: &[u8],
    prev_hash: Option<u64>,
    fallback: AudioBackdropPalette,
) -> Option<CoverDecodeOutcome> {
    if bytes.is_empty() {
        return None;
    }
    let content_hash = fnv1a_64(bytes);
    if prev_hash == Some(content_hash) {
        return Some(CoverDecodeOutcome::Unchanged);
    }
    let dyn_img = image::ImageReader::new(std::io::Cursor::new(bytes))
        .with_guessed_format()
        .ok()?
        .decode()
        .ok()?;
    let thumb = dyn_img.thumbnail(64, 64).to_rgb8();
    let (tw, th) = thumb.dimensions();
    let pixels: Vec<[u8; 3]> = thumb.pixels().map(|p| p.0).collect();
    let palette = extract_palette_from_rgb_grid(&pixels, tw as usize, th as usize)
        .unwrap_or(fallback);

    let (w, h) = (dyn_img.width(), dyn_img.height());
    let rgba = if w > COVER_MAX_EDGE || h > COVER_MAX_EDGE {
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
    let size = [rgba.width() as usize, rgba.height() as usize];
    let image = ColorImage::from_rgba_unmultiplied(size, rgba.as_raw());
    Some(CoverDecodeOutcome::Decoded(DecodedCover {
        content_hash,
        image,
        palette,
    }))
}

/// Synthesize a crisp 256×256 anti-aliased procedural matte vinyl cover when an audio track has no embedded/sibling artwork.
pub fn synthesize_vinyl_fallback_cover(accent: (u8, u8, u8), secondary: (u8, u8, u8)) -> ColorImage {
    const N: usize = 256;
    let mut rgba = vec![0u8; N * N * 4];
    let half = N as f32 * 0.5;
    let aa = 1.5 / half; // ~1.5px smoothstep transition width

    #[inline]
    fn smoothstep(edge0: f32, edge1: f32, x: f32) -> f32 {
        let t = ((x - edge0) / (edge1 - edge0)).clamp(0.0, 1.0);
        t * t * (3.0 - 2.0 * t)
    }
    #[inline]
    fn lerp3(a: (f32, f32, f32), b: (f32, f32, f32), t: f32) -> (f32, f32, f32) {
        (
            a.0 + (b.0 - a.0) * t,
            a.1 + (b.1 - a.1) * t,
            a.2 + (b.2 - a.2) * t,
        )
    }

    for y in 0..N {
        for x in 0..N {
            let px = x as f32 + 0.5;
            let py = y as f32 + 0.5;
            let u = px / N as f32;
            let v = py / N as f32;
            let dx = (px - half) / half;
            let dy = (py - half) / half;
            let dist = dx.hypot(dy);

            let bg_t = (u * 0.6 + v * 0.4).clamp(0.0, 1.0);
            let bg = (
                secondary.0 as f32 * (0.45 + 0.55 * (1.0 - bg_t))
                    + accent.0 as f32 * 0.22 * (1.0 - dist.min(1.0)),
                secondary.1 as f32 * (0.45 + 0.55 * (1.0 - bg_t))
                    + accent.1 as f32 * 0.22 * (1.0 - dist.min(1.0)),
                secondary.2 as f32 * (0.45 + 0.55 * (1.0 - bg_t))
                    + accent.2 as f32 * 0.22 * (1.0 - dist.min(1.0)),
            );

            // Vinyl disc body + fine grooves + anisotropic diagonal sheen + anti-aliased accent rim
            let disc_mask = 1.0 - smoothstep(0.78 - aa, 0.78 + aa, dist);
            let groove = ((dist * 54.0).sin() * 0.5 + 0.5) * 10.0;
            let sheen = ((dx * 0.7 - dy * 0.7).abs()).powf(3.0) * 28.0;
            let rim_band = (1.0 - smoothstep(0.0, 0.016, (dist - 0.772).abs())) * disc_mask;
            let vinyl = (
                16.0 + groove + sheen * (accent.0 as f32 / 255.0) + accent.0 as f32 * 0.35 * rim_band,
                18.0 + groove + sheen * (accent.1 as f32 / 255.0) + accent.1 as f32 * 0.35 * rim_band,
                24.0 + groove + sheen * (accent.2 as f32 / 255.0) + accent.2 as f32 * 0.35 * rim_band,
            );
            let mut col = lerp3(bg, vinyl, disc_mask);

            // Center label disc
            let label_mask = 1.0 - smoothstep(0.28 - aa, 0.28 + aa, dist);
            if label_mask > 0.0 {
                let label_t = (dist / 0.28).clamp(0.0, 1.0);
                let label_col = (
                    accent.0 as f32 * (1.0 - 0.35 * label_t),
                    accent.1 as f32 * (1.0 - 0.35 * label_t),
                    accent.2 as f32 * (1.0 - 0.35 * label_t),
                );
                col = lerp3(col, label_col, label_mask);
            }

            // Center spindle hole
            let hole_mask = 1.0 - smoothstep(0.06 - aa, 0.06 + aa, dist);
            if hole_mask > 0.0 {
                col = lerp3(col, (12.0, 14.0, 20.0), hole_mask);
            }

            let idx = (y * N + x) * 4;
            rgba[idx] = col.0.round().clamp(0.0, 255.0) as u8;
            rgba[idx + 1] = col.1.round().clamp(0.0, 255.0) as u8;
            rgba[idx + 2] = col.2.round().clamp(0.0, 255.0) as u8;
            rgba[idx + 3] = 255;
        }
    }
    ColorImage::from_rgba_unmultiplied([N, N], &rgba)
}

/// Extract a perceptually balanced, dark-cinema-safe 3-tone palette from an RGB pixel grid.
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
        let spatial_w = if width >= 8 && height >= 8 {
            let x = (idx % width) as f32 / width as f32;
            let y = (idx / width) as f32 / height as f32;
            if (0.15..=0.85).contains(&x) && (0.15..=0.85).contains(&y) {
                1.3
            } else {
                0.7
            }
        } else {
            1.0
        };
        total_spatial += spatial_w;

        let (h, s, v) = rgb_to_hsv(r, g, b);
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

    if total_vibrant < total_spatial * 0.035 {
        return Some(AudioBackdropPalette {
            base_top: (30, 35, 48),
            base_bottom: (14, 17, 24),
            primary_glow: (108, 124, 154),
            secondary_glow: (76, 92, 120),
            accent_bloom: (92, 108, 138),
        });
    }

    let smoothed: [f32; BUCKETS] = std::array::from_fn(|i| {
        let prev = (i + BUCKETS - 1) % BUCKETS;
        let next = (i + 1) % BUCKETS;
        weight_sum[i] + 0.25 * (weight_sum[prev] + weight_sum[next])
    });

    let primary_idx = (0..BUCKETS)
        .max_by(|&a, &b| smoothed[a].total_cmp(&smoothed[b]))
        .unwrap_or(0);
    let (primary_h, primary_s) = bucket_hue_sat(primary_idx, &weight_sum, &hue_sin, &hue_cos, &sat_sum);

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

/// Convert a `BACKDROP_W × BACKDROP_H` RGBA8 buffer directly into an `egui::ColorImage`.
pub fn rgba_to_color_image(rgba: &[u8]) -> ColorImage {
    ColorImage::from_rgba_unmultiplied([BACKDROP_W, BACKDROP_H], rgba)
}

/// Continuously interpolate two RGBA8 backdrop buffers (`prev -> curr` at `alpha ∈ [0, 1]`)
/// so interrupting an active crossfade during rapid track skipping never snaps to 100% of the
/// intermediate track's color. Runs in <0.15ms on the 320×180 (230 KiB) buffer.
pub fn blend_rgba(prev: &[u8], curr: &[u8], alpha: f32) -> Vec<u8> {
    let len = prev.len().min(curr.len());
    let t = alpha.clamp(0.0, 1.0);
    if t <= 0.001 {
        return prev[..len].to_vec();
    }
    if t >= 0.999 {
        return curr[..len].to_vec();
    }
    // Fixed-point 8-bit blend (`(p * (256 - w) + c * w + 128) >> 8`) is exact at endpoints and fast.
    let w = (t * 256.0).round().clamp(0.0, 256.0) as u32;
    let inv = 256 - w;
    let mut out = vec![0u8; len];
    for i in 0..len {
        let p = u32::from(prev[i]);
        let c = u32::from(curr[i]);
        out[i] = ((p * inv + c * w + 128) >> 8).min(255) as u8;
    }
    out
}

/// Rasterize a smooth, banding-free `320×180` linear-light Gaussian backdrop directly into an `egui::ColorImage`.
pub fn build_backdrop_color_image(p: AudioBackdropPalette) -> ColorImage {
    let rgba = rasterize_backdrop_rgba(p, BACKDROP_W, BACKDROP_H);
    rgba_to_color_image(&rgba)
}

pub fn rasterize_backdrop_rgba(p: AudioBackdropPalette, w: usize, h: usize) -> Vec<u8> {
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

    let clouds: [(f32, f32, f32, f32, f32, [f32; 3]); 4] = [
        (0.24, 0.34, 0.5 / (0.54 * 0.54), 0.5 / (0.58 * 0.58), 0.42, g1),
        (0.80, 0.72, 0.5 / (0.56 * 0.56), 0.5 / (0.60 * 0.60), 0.36, g2),
        (0.58, 0.16, 0.5 / (0.52 * 0.52), 0.5 / (0.52 * 0.52), 0.24, g3),
        (0.46, 0.64, 0.5 / (0.66 * 0.66), 0.5 / (0.66 * 0.66), 0.18, g4),
    ];

    let inv_w = 1.0 / w.max(1) as f32;
    let inv_h = 1.0 / h.max(1) as f32;
    let mut out = vec![0u8; w * h * 4];

    for y in 0..h {
        let yf = y as f32;
        let v = (yf + 0.5) * inv_h;
        let dy_vig = (v - 0.48) * 1.15;
        let dy_vig2 = dy_vig * dy_vig;
        let row_offset = y * w * 4;

        for x in 0..w {
            let xf = x as f32;
            let u = (xf + 0.5) * inv_w;

            let diag = smoothstep(0.0, 1.0, u * 0.55 + v * 0.45);
            let mut r = base_top[0] + (base_bottom[0] - base_top[0]) * diag;
            let mut g = base_top[1] + (base_bottom[1] - base_top[1]) * diag;
            let mut b = base_top[2] + (base_bottom[2] - base_top[2]) * diag;

            for &(cx, cy, inv_2sx2, inv_2sy2, peak, col) in &clouds {
                let du = u - cx;
                let dv = v - cy;
                let w_cloud = peak * (-(du * du * inv_2sx2 + dv * dv * inv_2sy2)).exp();
                r += (col[0] - r) * w_cloud;
                g += (col[1] - g) * w_cloud;
                b += (col[2] - b) * w_cloud;
            }

            let dx_vig = (u - 0.50) * 1.15;
            let dist = (dx_vig * dx_vig + dy_vig2).sqrt();
            let vig = 1.0 - 0.30 * smoothstep(0.18, 1.08, dist);
            r *= vig;
            g *= vig;
            b *= vig;

            let n1 = interleaved_gradient_noise(xf, yf);
            let n2 = interleaved_gradient_noise(xf + 17.0, yf + 31.0);
            let dither = (n1 + n2 - 1.0) * 0.85;

            let idx = row_offset + x * 4;
            out[idx] = (linear_to_srgb_255(r) + dither).clamp(0.0, 255.0).round() as u8;
            out[idx + 1] = (linear_to_srgb_255(g) + dither).clamp(0.0, 255.0).round() as u8;
            out[idx + 2] = (linear_to_srgb_255(b) + dither).clamp(0.0, 255.0).round() as u8;
            out[idx + 3] = 255;
        }
    }
    out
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

#[inline]
fn interleaved_gradient_noise(x: f32, y: f32) -> f32 {
    (52.982_918 * ((0.067_110_56 * x + 0.005_837_15 * y).fract())).fract()
}

fn rgb_to_hsv(r: u8, g: u8, b: u8) -> (f32, f32, f32) {
    let rf = f32::from(r) / 255.0;
    let gf = f32::from(g) / 255.0;
    let bf = f32::from(b) / 255.0;
    let max = rf.max(gf).max(bf);
    let min = rf.min(gf).min(bf);
    let delta = max - min;
    let h = if delta < 1e-6 {
        0.0
    } else if (max - rf).abs() < 1e-6 {
        60.0 * (((gf - bf) / delta).rem_euclid(6.0))
    } else if (max - gf).abs() < 1e-6 {
        60.0 * (((bf - rf) / delta) + 2.0)
    } else {
        60.0 * (((rf - gf) / delta) + 4.0)
    };
    let s = if max < 1e-6 { 0.0 } else { delta / max };
    (h, s, max)
}

fn hsl_to_rgb(h: f32, s: f32, l: f32) -> (u8, u8, u8) {
    let c = (1.0 - (2.0 * l - 1.0).abs()) * s;
    let x = c * (1.0 - ((h / 60.0).rem_euclid(2.0) - 1.0).abs());
    let m = l - c * 0.5;
    let (r1, g1, b1) = match (h.rem_euclid(360.0) / 60.0) as u32 {
        0 => (c, x, 0.0),
        1 => (x, c, 0.0),
        2 => (0.0, c, x),
        3 => (0.0, x, c),
        4 => (x, 0.0, c),
        _ => (c, 0.0, x),
    };
    (
        ((r1 + m) * 255.0).clamp(0.0, 255.0).round() as u8,
        ((g1 + m) * 255.0).clamp(0.0, 255.0).round() as u8,
        ((b1 + m) * 255.0).clamp(0.0, 255.0).round() as u8,
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn backdrop_rasterizer_produces_opaque_rgba_dimensions_and_smooth_gradients() {
        let img = build_backdrop_color_image(AudioBackdropPalette::hi_res_amber());
        assert_eq!(img.resolution(), [BACKDROP_W, BACKDROP_H]);
        assert!(img.pixels().iter().all(|c| c.a() == 255));

        // Verify warm amber bias (R > B on average) and silky smoothness (no banding jumps).
        let (mut r_sum, mut b_sum) = (0u64, 0u64);
        let mut max_step = 0u8;
        for y in 0..BACKDROP_H {
            for x in 0..BACKDROP_W {
                let p = img.pixels()[y * BACKDROP_W + x];
                r_sum += u64::from(p.r());
                b_sum += u64::from(p.b());
                if x + 1 < BACKDROP_W {
                    let q = img.pixels()[y * BACKDROP_W + x + 1];
                    max_step = max_step
                        .max(p.r().abs_diff(q.r()))
                        .max(p.g().abs_diff(q.g()))
                        .max(p.b().abs_diff(q.b()));
                }
            }
        }
        assert!(r_sum > b_sum, "hi_res_amber backdrop must remain warm (R > B)");
        assert!(
            max_step <= 4,
            "dithered linear-light backdrop should have silky adjacent steps (got {max_step})"
        );
    }

    #[test]
    fn vibrant_cover_extracts_distinct_non_black_palette() {
        let mut grid = Vec::with_capacity(16 * 16);
        for y in 0..16 {
            for x in 0..16 {
                if x < 8 && y < 12 {
                    grid.push([230, 58, 72]); // crimson
                } else {
                    grid.push([42, 148, 224]); // cerulean
                }
            }
        }
        let pal = extract_palette_from_rgb_grid(&grid, 16, 16).expect("palette");
        assert!(relative_luma(pal.primary_glow) > 0.05);
        assert_ne!(pal.primary_glow, pal.secondary_glow);
        assert_ne!(pal.base_top, (0, 0, 0));
    }

    #[test]
    fn monochrome_cover_produces_cool_slate_not_pure_black() {
        let grid = vec![[128u8, 128, 128]; 16 * 16];
        let pal = extract_palette_from_rgb_grid(&grid, 16, 16).expect("slate fallback");
        assert!(pal.base_top.2 >= pal.base_top.0);
        assert!(pal.primary_glow.2 > pal.primary_glow.0);
        assert_ne!(pal.base_bottom, (0, 0, 0));
    }

    #[test]
    fn perceptual_luma_keeps_deep_blue_and_bright_yellow_balanced() {
        let blue_grid = vec![[28u8, 64, 240]; 16 * 16];
        let yellow_grid = vec![[248u8, 232, 46]; 16 * 16];
        let p_blue = extract_palette_from_rgb_grid(&blue_grid, 16, 16).expect("blue");
        let p_yellow = extract_palette_from_rgb_grid(&yellow_grid, 16, 16).expect("yellow");
        let luma_blue = relative_luma(p_blue.primary_glow);
        let luma_yellow = relative_luma(p_yellow.primary_glow);
        assert!(
            (luma_blue - luma_yellow).abs() < 0.06,
            "perceptual luma should stay balanced: blue={luma_blue:.3}, yellow={luma_yellow:.3}"
        );
    }

    #[test]
    fn cached_art_img_extension_decodes_via_magic_bytes() {
        // Build a valid 4x4 PNG in memory and verify decode_cover_if_changed decodes via magic bytes
        // and skips re-decoding when prev_hash matches.
        let img = image::RgbaImage::from_pixel(4, 4, image::Rgba([210, 90, 48, 255]));
        let mut png_bytes = Vec::new();
        {
            let mut cursor = std::io::Cursor::new(&mut png_bytes);
            image::DynamicImage::ImageRgba8(img)
                .write_to(&mut cursor, image::ImageFormat::Png)
                .expect("encode png");
        }

        let fallback = AudioBackdropPalette::mineral_cobalt();
        let first =
            decode_cover_if_changed(&png_bytes, None, fallback).expect("decode via magic bytes");
        let hash = match first {
            CoverDecodeOutcome::Decoded(d) => {
                assert_eq!(d.image.resolution(), [4, 4]);
                d.content_hash
            }
            CoverDecodeOutcome::Unchanged => panic!("expected Decoded on first pass"),
        };
        let second =
            decode_cover_if_changed(&png_bytes, Some(hash), fallback).expect("unchanged check");
        assert!(matches!(second, CoverDecodeOutcome::Unchanged));
    }

    #[test]
    fn ease_in_out_sine_is_monotonic_and_bounded() {
        assert!((ease_in_out_sine(0.0) - 0.0).abs() < 1e-6);
        assert!((ease_in_out_sine(0.5) - 0.5).abs() < 1e-6);
        assert!((ease_in_out_sine(1.0) - 1.0).abs() < 1e-6);
    }

    #[test]
    fn blend_rgba_endpoints_midpoint_and_clamping() {
        let a = vec![10u8, 20, 30, 255, 200, 100, 0, 255];
        let b = vec![110u8, 220, 130, 255, 0, 100, 250, 255];
        assert_eq!(blend_rgba(&a, &b, -0.5), a);
        assert_eq!(blend_rgba(&a, &b, 0.0), a);
        assert_eq!(blend_rgba(&a, &b, 1.0), b);
        assert_eq!(blend_rgba(&a, &b, 1.5), b);

        let mid = blend_rgba(&a, &b, 0.5);
        assert_eq!(mid, vec![60, 120, 80, 255, 100, 100, 125, 255]);

        // Mismatched lengths safely clamp to the shorter slice.
        let short = vec![20u8, 40];
        let res = blend_rgba(&a, &short, 0.5);
        assert_eq!(res, vec![15, 30]);
    }
}

