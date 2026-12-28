//! macOS display & GPU discovery via `system_profiler SPDisplaysDataType -json`.

use crate::{GpuAdapterInfo, MonitorDescriptor, RectPx};
use serde_json::Value;
use std::process::Command;

pub fn enumerate_gpus_and_monitors() -> (Vec<GpuAdapterInfo>, Vec<MonitorDescriptor>) {
    let output = Command::new("system_profiler")
        .args(["SPDisplaysDataType", "-json"])
        .output();

    if let Ok(out) = output
        && out.status.success()
        && let Ok(text) = String::from_utf8(out.stdout)
    {
        let parsed = parse_sp_displays_json(&text);
        if !parsed.1.is_empty() || !parsed.0.is_empty() {
            return parsed;
        }
    }

    (Vec::new(), default_retina_monitors())
}

pub fn default_retina_monitors() -> Vec<MonitorDescriptor> {
    vec![MonitorDescriptor {
        id: "main".into(),
        name: "Built-in Retina Display".into(),
        bounds: RectPx {
            left: 0,
            top: 0,
            right: 3456,
            bottom: 2234,
        },
        work_area: RectPx {
            left: 0,
            top: 76,
            right: 3456,
            bottom: 2100,
        },
        scale_factor: 2.0,
        hdr_active: true,
        max_luminance_nits: Some(1600),
        sdr_white_level_nits: None,
        is_primary: true,
    }]
}

/// Pure-Rust parser for `system_profiler SPDisplaysDataType -json` output.
pub fn parse_sp_displays_json(json_text: &str) -> (Vec<GpuAdapterInfo>, Vec<MonitorDescriptor>) {
    let Ok(root) = serde_json::from_str::<Value>(json_text) else {
        return (Vec::new(), Vec::new());
    };
    let Some(adapters) = root.get("SPDisplaysDataType").and_then(Value::as_array) else {
        return (Vec::new(), Vec::new());
    };

    let mut gpus = Vec::new();
    let mut monitors = Vec::new();

    for (idx, adapter) in adapters.iter().enumerate() {
        let name = adapter
            .get("sppci_model")
            .or_else(|| adapter.get("_name"))
            .and_then(Value::as_str)
            .unwrap_or("Apple GPU")
            .to_string();

        let vendor_str = adapter
            .get("spdisplays_vendor")
            .and_then(Value::as_str)
            .unwrap_or_default();
        let vendor_id = parse_vendor_id(vendor_str);

        let vram_mb = adapter
            .get("spdisplays_vram")
            .or_else(|| adapter.get("spdisplays_vram_shared"))
            .and_then(Value::as_str)
            .and_then(parse_vram_mb)
            .unwrap_or(0);

        let is_discrete = !name.to_ascii_lowercase().contains("apple m")
            && !name.to_ascii_lowercase().contains("intel");

        gpus.push(GpuAdapterInfo {
            index: idx as u32,
            name,
            vendor_id,
            dedicated_vram_mb: vram_mb,
            is_discrete,
        });

        if let Some(displays) = adapter.get("spdisplays_ndrvs").and_then(Value::as_array) {
            for (d_idx, disp) in displays.iter().enumerate() {
                let d_name = disp
                    .get("_name")
                    .and_then(Value::as_str)
                    .unwrap_or("Display")
                    .to_string();

                let raw_res = disp
                    .get("_spdisplays_pixels")
                    .or_else(|| disp.get("spdisplays_resolution"))
                    .and_then(Value::as_str)
                    .unwrap_or("1920 x 1080");
                let (px_w, px_h) = parse_dimensions(raw_res).unwrap_or((1920, 1080));

                let ui_res = disp
                    .get("spdisplays_resolution")
                    .and_then(Value::as_str)
                    .and_then(parse_dimensions);

                let is_retina = disp
                    .get("spdisplays_display_type")
                    .and_then(Value::as_str)
                    .is_some_and(|s| s.to_ascii_lowercase().contains("retina"))
                    || ui_res.is_some_and(|(uw, _)| uw > 0 && px_w >= uw * 2);

                let scale_factor = if is_retina {
                    if let Some((uw, _)) = ui_res
                        && uw > 0
                    {
                        (px_w as f32 / uw as f32).clamp(1.0, 3.0)
                    } else {
                        2.0
                    }
                } else {
                    1.0
                };

                let (logical_w, logical_h) = ui_res.unwrap_or((
                    (px_w as f32 / scale_factor).round() as i32,
                    (px_h as f32 / scale_factor).round() as i32,
                ));

                let is_primary = disp
                    .get("spdisplays_main")
                    .and_then(Value::as_str)
                    .is_some_and(|s| s.eq_ignore_ascii_case("spdisplays_yes"))
                    || monitors.is_empty();

                let disp_type = disp
                    .get("spdisplays_display_type")
                    .and_then(Value::as_str)
                    .unwrap_or_default()
                    .to_ascii_lowercase();
                let hdr_active = disp_type.contains("xdr")
                    || disp_type.contains("liquid retina")
                    || disp_type.contains("hdr");
                let max_luminance_nits = if disp_type.contains("xdr") {
                    Some(1600)
                } else if hdr_active {
                    Some(600)
                } else {
                    None
                };

                let menu_bar_px = ((if is_primary { 38.0 } else { 25.0 }) * scale_factor).round() as i32;
                let dock_px = (60.0 * scale_factor).round() as i32;
                let phys_w = px_w.max((logical_w as f32 * scale_factor).round() as i32);
                let phys_h = px_h.max((logical_h as f32 * scale_factor).round() as i32);
                monitors.push(MonitorDescriptor {
                    id: format!("display-{idx}-{d_idx}"),
                    name: d_name,
                    bounds: RectPx {
                        left: 0,
                        top: 0,
                        right: phys_w,
                        bottom: phys_h,
                    },
                    work_area: RectPx {
                        left: 0,
                        top: menu_bar_px,
                        right: phys_w,
                        bottom: (phys_h - dock_px).max(menu_bar_px + 200),
                    },
                    scale_factor,
                    hdr_active,
                    max_luminance_nits,
                    sdr_white_level_nits: None,
                    is_primary,
                });
            }
        }
    }

    (gpus, monitors)
}

fn parse_vendor_id(vendor: &str) -> u32 {
    if let Some(pos) = vendor.find("0x") {
        let hex: String = vendor[pos + 2..]
            .chars()
            .take_while(|c| c.is_ascii_hexdigit())
            .collect();
        if let Ok(v) = u32::from_str_radix(&hex, 16) {
            return v;
        }
    }
    let lower = vendor.to_ascii_lowercase();
    if lower.contains("apple") {
        0x106B
    } else if lower.contains("amd") || lower.contains("ati") {
        0x1002
    } else if lower.contains("intel") {
        0x8086
    } else {
        0
    }
}

fn parse_vram_mb(raw: &str) -> Option<u64> {
    let mut parts = raw.split_whitespace();
    let num: u64 = parts.next()?.parse().ok()?;
    let unit = parts.next().unwrap_or("MB").to_ascii_uppercase();
    if unit.starts_with("GB") {
        Some(num.saturating_mul(1024))
    } else {
        Some(num)
    }
}

fn parse_dimensions(raw: &str) -> Option<(i32, i32)> {
    let mut nums = Vec::new();
    let mut cur = String::new();
    for ch in raw.chars() {
        if ch.is_ascii_digit() {
            cur.push(ch);
        } else if !cur.is_empty() {
            if let Ok(n) = cur.parse::<i32>() {
                nums.push(n);
            }
            cur.clear();
            if nums.len() == 2 {
                break;
            }
        }
    }
    if !cur.is_empty() && nums.len() < 2
        && let Ok(n) = cur.parse::<i32>()
    {
        nums.push(n);
    }
    if nums.len() >= 2 && nums[0] > 0 && nums[1] > 0 {
        Some((nums[0], nums[1]))
    } else {
        None
    }
}
