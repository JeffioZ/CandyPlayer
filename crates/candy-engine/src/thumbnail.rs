//! Black-frame-skipping (`Y_avg > 18.0`) keyframe validator and MPC-style (`3x3 / 4x4 / 5x5`) contact sheet composer.

use anyhow::{Result, bail};
use image::{Rgb, RgbImage};

/// Minimum BT.709 average luma required to accept a sampled thumbnail frame (skips pitch-black intros & fades).
pub const MIN_NON_BLACK_LUMA: f32 = 18.0;

/// Compute BT.709 average luma (`0.0..=255.0`) across an RGB frame using fast strided sampling.
pub fn compute_average_luma_rgb(img: &RgbImage) -> f32 {
    let raw = img.as_raw();
    let pixel_count = raw.len() / 3;
    if pixel_count == 0 {
        return 0.0;
    }
    let stride = (pixel_count / 4096).max(1);
    let mut sum = 0.0f64;
    let mut sampled = 0usize;
    let mut idx = 0usize;
    while idx + 2 < raw.len() {
        let r = f64::from(raw[idx]);
        let g = f64::from(raw[idx + 1]);
        let b = f64::from(raw[idx + 2]);
        sum += 0.2126 * r + 0.7152 * g + 0.0722 * b;
        sampled += 1;
        idx += stride * 3;
    }
    if sampled == 0 {
        0.0
    } else {
        (sum / sampled as f64) as f32
    }
}

pub fn is_non_black_frame(img: &RgbImage) -> bool {
    compute_average_luma_rgb(img) > MIN_NON_BLACK_LUMA
}

/// Generate evenly spaced candidate timestamps (`count = grid * grid`) avoiding exact 0% and 100% black bumpers.
pub fn plan_contact_sheet_timestamps(duration_sec: f64, grid_dim: usize) -> Vec<f64> {
    let dim = grid_dim.clamp(3, 5);
    let total = dim * dim;
    if !duration_sec.is_finite() || duration_sec <= 1.0 {
        return vec![0.0; total];
    }
    (0..total)
        .map(|i| {
            let ratio = (i as f64 + 0.65) / (total as f64 + 0.30);
            (duration_sec * ratio).clamp(0.0, duration_sec)
        })
        .collect()
}

/// Compose `grid_dim x grid_dim` (`3x3`, `4x4`, `5x5`) RGB thumbnails onto a Mineral Cobalt dark contact sheet.
pub fn compose_contact_sheet(
    tiles: &[RgbImage],
    grid_dim: u32,
    include_header_band: bool,
) -> Result<RgbImage> {
    const MAX_CANVAS_DIM: u32 = 16_384;
    if !(3..=5).contains(&grid_dim) {
        bail!("contact sheet grid must be 3, 4, or 5");
    }
    let Some(first) = tiles.first() else {
        bail!("cannot compose contact sheet from empty tile list");
    };
    let tile_w = first.width().max(16);
    let tile_h = first.height().max(9);
    let pad = 16u32;
    let header_h = if include_header_band { 72u32 } else { 0u32 };

    let out_w = tile_w
        .checked_add(pad)
        .and_then(|v| v.checked_mul(grid_dim))
        .and_then(|v| v.checked_add(pad))
        .filter(|&v| v <= MAX_CANVAS_DIM)
        .ok_or_else(|| anyhow::anyhow!("contact sheet output width exceeds safe limit"))?;
    let out_h = tile_h
        .checked_add(pad)
        .and_then(|v| v.checked_mul(grid_dim))
        .and_then(|v| v.checked_add(pad))
        .and_then(|v| v.checked_add(header_h))
        .filter(|&v| v <= MAX_CANVAS_DIM)
        .ok_or_else(|| anyhow::anyhow!("contact sheet output height exceeds safe limit"))?;
    let mut canvas = RgbImage::from_pixel(out_w, out_h, Rgb([11, 14, 20]));

    if include_header_band {
        for y in 0..header_h {
            for x in 0..out_w {
                canvas.put_pixel(x, y, Rgb([18, 22, 30]));
            }
        }
    }

    for (idx, tile) in tiles.iter().take((grid_dim * grid_dim) as usize).enumerate() {
        let col = (idx as u32) % grid_dim;
        let row = (idx as u32) / grid_dim;
        let ox = pad + col * (tile_w + pad);
        let oy = header_h + pad + row * (tile_h + pad);
        let max_w = tile.width().min(tile_w);
        let max_h = tile.height().min(tile_h);
        for ty in 0..max_h {
            for tx in 0..max_w {
                canvas.put_pixel(ox + tx, oy + ty, *tile.get_pixel(tx, ty));
            }
        }
    }

    Ok(canvas)
}
