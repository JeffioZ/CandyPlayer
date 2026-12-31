//! Mineral Cobalt Obsidian Glass design tokens + native Win7/macOS/Linux CJK font loader for `egui`.

use egui::{Color32, CornerRadius, FontData, FontDefinitions, FontFamily, Stroke, Visuals};
use std::path::{Path, PathBuf};
use std::sync::Arc;

#[derive(Debug, Clone, Copy)]
pub struct CandyPalette {
    pub stage_bg: Color32,
    pub chrome_glass: Color32,
    pub chrome_elevated: Color32,
    pub control_fill: Color32,
    pub control_hover: Color32,
    pub control_active: Color32,
    pub border_glass: Color32,
    pub border_subtle: Color32,
    pub fg_primary: Color32,
    pub fg_secondary: Color32,
    pub fg_muted: Color32,
    pub accent: Color32,
    pub accent_hover: Color32,
    pub accent_soft: Color32,
    pub ok: Color32,
    pub ok_soft: Color32,
    pub warn: Color32,
    pub warn_soft: Color32,
    pub danger: Color32,
    pub track_bg: Color32,
}

pub const PALETTE: CandyPalette = CandyPalette {
    stage_bg: Color32::from_rgb(0x09, 0x0B, 0x0F),
    chrome_glass: Color32::from_rgba_premultiplied(0x12, 0x15, 0x1B, 0xD8),
    chrome_elevated: Color32::from_rgba_premultiplied(0x1B, 0x20, 0x2B, 0xEA),
    control_fill: Color32::from_rgba_premultiplied(0xFF, 0xFF, 0xFF, 0x14),
    control_hover: Color32::from_rgba_premultiplied(0xC7, 0xDA, 0xFF, 0x28),
    control_active: Color32::from_rgba_premultiplied(0x6F, 0xA0, 0xFF, 0x52),
    border_glass: Color32::from_rgba_premultiplied(0xC7, 0xDA, 0xFF, 0x2A),
    border_subtle: Color32::from_rgba_premultiplied(0xC7, 0xDA, 0xFF, 0x18),
    fg_primary: Color32::from_rgb(0xEE, 0xF1, 0xF6),
    fg_secondary: Color32::from_rgb(0xA4, 0xAE, 0xBF),
    fg_muted: Color32::from_rgb(0x7D, 0x88, 0x9C),
    accent: Color32::from_rgb(0x6F, 0xA0, 0xFF),
    accent_hover: Color32::from_rgb(0x9E, 0xBE, 0xFF),
    accent_soft: Color32::from_rgba_premultiplied(0x6F, 0xA0, 0xFF, 0x2E),
    ok: Color32::from_rgb(0x4D, 0xD1, 0x9D),
    ok_soft: Color32::from_rgba_premultiplied(0x4D, 0xD1, 0x9D, 0x24),
    warn: Color32::from_rgb(0xF0, 0xB4, 0x4C),
    warn_soft: Color32::from_rgba_premultiplied(0xF0, 0xB4, 0x4C, 0x26),
    danger: Color32::from_rgb(0xE0, 0x52, 0x52),
    track_bg: Color32::from_rgba_premultiplied(0xC7, 0xDA, 0xFF, 0x36),
};

/// Ordered system CJK font candidates across Windows 7 SP1+, Windows 10/11, macOS, and Linux.
/// Windows 7 SP1 always ships `msyh.ttf` (Microsoft YaHei) and `simhei.ttf` in `%WINDIR%\Fonts`.
pub fn candidate_cjk_font_paths() -> Vec<PathBuf> {
    let mut out = Vec::new();
    #[cfg(target_os = "windows")]
    {
        let windir = std::env::var_os("WINDIR")
            .map(PathBuf::from)
            .unwrap_or_else(|| PathBuf::from(r"C:\Windows"));
        let fonts = windir.join("Fonts");
        for file in [
            "msyh.ttc",
            "msyh.ttf",
            "msyhl.ttc",
            "simhei.ttf",
            "simsun.ttc",
            "meiryo.ttc",
        ] {
            out.push(fonts.join(file));
        }
    }
    #[cfg(target_os = "macos")]
    {
        for p in [
            "/System/Library/Fonts/PingFang.ttc",
            "/System/Library/Fonts/Hiragino Sans GB.ttc",
            "/System/Library/Fonts/STHeiti Medium.ttc",
        ] {
            out.push(PathBuf::from(p));
        }
    }
    #[cfg(all(unix, not(target_os = "macos")))]
    {
        for p in [
            "/usr/share/fonts/opentype/noto/NotoSansCJK-Regular.ttc",
            "/usr/share/fonts/noto-cjk/NotoSansCJK-Regular.ttc",
            "/usr/share/fonts/truetype/noto/NotoSansCJK-Regular.ttc",
            "/usr/share/fonts/truetype/wqy/wqy-microhei.ttc",
            "/usr/share/fonts/truetype/wqy/wqy-zenhei.ttc",
            "/usr/share/fonts/truetype/droid/DroidSansFallbackFull.ttf",
        ] {
            out.push(PathBuf::from(p));
        }
    }
    out
}

/// Find the first existing readable CJK font on the host OS.
pub fn find_system_cjk_font(candidates: &[PathBuf]) -> Option<PathBuf> {
    candidates.iter().find(|p| p.is_file()).cloned()
}

/// Install a system CJK fallback font into `egui` so Chinese titles, playlist names, and lyrics
/// render crisply on Windows 7 SP1 (`msyh.ttf`) without bloating the executable with a 15MB font.
pub fn setup_candy_fonts(ctx: &egui::Context) -> Option<String> {
    let mut fonts = FontDefinitions::default();
    let candidates = candidate_cjk_font_paths();
    let font_path = find_system_cjk_font(&candidates)?;
    let bytes = std::fs::read(&font_path).ok()?;
    let font_name = font_path
        .file_name()
        .map(|s| s.to_string_lossy().into_owned())
        .unwrap_or_else(|| "system-cjk".to_string());

    fonts.font_data.insert(
        "candy_cjk".to_owned(),
        Arc::new(FontData::from_owned(bytes)),
    );
    if let Some(prop) = fonts.families.get_mut(&FontFamily::Proportional) {
        prop.push("candy_cjk".to_owned());
    }
    if let Some(mono) = fonts.families.get_mut(&FontFamily::Monospace) {
        mono.push("candy_cjk".to_owned());
    }
    ctx.set_fonts(fonts);
    Some(font_name)
}

/// Apply CandyPlayer's signature Mineral Cobalt Obsidian Glass visuals to `egui`.
pub fn apply_candy_visuals(ctx: &egui::Context) {
    let mut visuals = Visuals::dark();
    visuals.panel_fill = PALETTE.stage_bg;
    visuals.window_fill = PALETTE.chrome_elevated;
    visuals.window_stroke = Stroke::new(1.0, PALETTE.border_glass);
    visuals.window_corner_radius = CornerRadius::same(14);
    visuals.faint_bg_color = Color32::from_rgba_premultiplied(0xFF, 0xFF, 0xFF, 0x0A);
    visuals.extreme_bg_color = Color32::from_rgb(0x07, 0x09, 0x0D);
    visuals.override_text_color = Some(PALETTE.fg_primary);
    visuals.selection.bg_fill = PALETTE.accent_soft;
    visuals.selection.stroke = Stroke::new(1.0, PALETTE.accent);

    visuals.widgets.noninteractive.bg_fill = PALETTE.control_fill;
    visuals.widgets.noninteractive.bg_stroke = Stroke::new(1.0, PALETTE.border_subtle);
    visuals.widgets.noninteractive.fg_stroke = Stroke::new(1.0, PALETTE.fg_secondary);
    visuals.widgets.noninteractive.corner_radius = CornerRadius::same(8);

    visuals.widgets.inactive.bg_fill = PALETTE.control_fill;
    visuals.widgets.inactive.bg_stroke = Stroke::new(1.0, PALETTE.border_subtle);
    visuals.widgets.inactive.fg_stroke = Stroke::new(1.0, PALETTE.fg_primary);
    visuals.widgets.inactive.corner_radius = CornerRadius::same(8);

    visuals.widgets.hovered.bg_fill = PALETTE.control_hover;
    visuals.widgets.hovered.bg_stroke = Stroke::new(1.0, PALETTE.border_glass);
    visuals.widgets.hovered.fg_stroke = Stroke::new(1.0, Color32::WHITE);
    visuals.widgets.hovered.corner_radius = CornerRadius::same(8);

    visuals.widgets.active.bg_fill = PALETTE.control_active;
    visuals.widgets.active.bg_stroke = Stroke::new(1.0, PALETTE.accent);
    visuals.widgets.active.fg_stroke = Stroke::new(1.0, Color32::WHITE);
    visuals.widgets.active.corner_radius = CornerRadius::same(8);

    ctx.set_visuals(visuals);
}

/// Format seconds cleanly as `MM:SS` or `H:MM:SS` for HUD timecodes.
pub fn format_timecode(sec: f64) -> String {
    if !sec.is_finite() || sec < 0.0 {
        return "00:00".to_string();
    }
    let total = sec.floor() as u64;
    let h = total / 3600;
    let m = (total % 3600) / 60;
    let s = total % 60;
    if h > 0 {
        format!("{h}:{m:02}:{s:02}")
    } else {
        format!("{m:02}:{s:02}")
    }
}

/// Clean display stem for a media file path.
pub fn display_stem(path: &Path) -> String {
    path.file_stem()
        .or_else(|| path.file_name())
        .map(|s| s.to_string_lossy().into_owned())
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| path.to_string_lossy().into_owned())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn timecode_formats_minutes_and_hours() {
        assert_eq!(format_timecode(-5.0), "00:00");
        assert_eq!(format_timecode(f64::NAN), "00:00");
        assert_eq!(format_timecode(0.0), "00:00");
        assert_eq!(format_timecode(65.9), "01:05");
        assert_eq!(format_timecode(3661.0), "1:01:01");
    }

    #[test]
    fn candidate_cjk_paths_non_empty() {
        assert!(!candidate_cjk_font_paths().is_empty());
    }
}
