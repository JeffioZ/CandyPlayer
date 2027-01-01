//! Mineral Cobalt Cinema Design Tokens (1:1 parity with `candy-ui::theme::tokens`)
//! + Win7/macOS/Linux native CJK font setup and `egui::Visuals` theme binder.

#![allow(dead_code)]

use egui::{Color32, CornerRadius, FontData, FontDefinitions, FontFamily, Stroke, Visuals};
use std::path::{Path, PathBuf};
use std::sync::Arc;

/// Unified integer typography scale (1:1 with `candy-ui`).
pub const FONT_MICRO: f32 = 10.0;
pub const FONT_XS: f32 = 11.0;
pub const FONT_SM: f32 = 12.0;
pub const FONT_BASE: f32 = 13.0;
pub const FONT_MD: f32 = 14.0;
pub const FONT_LG: f32 = 16.0;

/// Unified crisp corner radii across controls, cards, popovers, and modals (1:1 with `candy-ui`).
pub const RADIUS_XS: u8 = 6;
pub const RADIUS_SM: u8 = 8;
pub const RADIUS_MD: u8 = 10;
pub const RADIUS_POPOVER: u8 = 14;
pub const RADIUS_MODAL: u8 = 16;
pub const RADIUS_PILL: u8 = 255;

#[inline]
pub const fn rgb(hex: u32) -> Color32 {
    Color32::from_rgb(
        ((hex >> 16) & 0xFF) as u8,
        ((hex >> 8) & 0xFF) as u8,
        (hex & 0xFF) as u8,
    )
}

#[inline]
pub const fn rgba(hex: u32) -> Color32 {
    Color32::from_rgba_unmultiplied_const(
        ((hex >> 24) & 0xFF) as u8,
        ((hex >> 16) & 0xFF) as u8,
        ((hex >> 8) & 0xFF) as u8,
        (hex & 0xFF) as u8,
    )
}

#[derive(Debug, Clone, Copy)]
pub struct ThemeTokens {
    pub is_hdr_dimmed: bool,
    // Surfaces (Elevation L0-L4 + L-OSD)
    pub l0_stage: Color32,
    pub l1_chrome: Color32,
    pub l2_popover: Color32,
    pub l3_modal: Color32,
    pub l4_scrim: Color32,
    pub l_osd_badge: Color32,
    // Anti-melt inner control fills
    pub control_fill: Color32,
    pub control_hover: Color32,
    pub control_pressed: Color32,
    pub icon_hover: Color32,
    pub icon_pressed: Color32,
    pub row_pressed: Color32,
    pub pill_track: Color32,
    pub selected_row_bg: Color32,
    pub selected_row_border: Color32,
    // Borders
    pub border_subtle: Color32,
    pub border_glass: Color32,
    pub border_modal: Color32,
    pub border_osd: Color32,
    pub border_control: Color32,
    pub border_control_hover: Color32,
    pub border_control_pressed: Color32,
    pub focus_ring: Color32,
    // Foregrounds & Accents
    pub fg_primary: Color32,
    pub fg_icon: Color32,
    pub fg_icon_hover: Color32,
    pub fg_secondary: Color32,
    pub fg_muted: Color32,
    pub fg_inverse: Color32,
    pub accent_primary: Color32,
    pub accent_primary_hover: Color32,
    pub accent_primary_active: Color32,
    pub accent_hdr: Color32,
    pub accent_hdr_bg: Color32,
    pub accent_hdr_bg_hover: Color32,
    pub accent_hdr_border: Color32,
    pub accent_ok: Color32,
    pub accent_ok_bg: Color32,
    pub accent_danger: Color32,
    pub danger_surface: Color32,
    pub danger_surface_active: Color32,
    pub pin_active_bg: Color32,
    pub pin_active_fg: Color32,
    pub playhead_thumb: Color32,
    // Control tracks, dividers & scrollbars
    pub slider_track: Color32,
    pub switch_track: Color32,
    pub switch_track_hover: Color32,
    pub row_divider: Color32,
    pub scrollbar_idle: Color32,
    pub scrollbar_hover: Color32,
    pub scrollbar_active: Color32,
}

impl ThemeTokens {
    pub const fn sdr_mineral_cobalt() -> Self {
        Self {
            is_hdr_dimmed: false,
            l0_stage: rgb(0x090b0f),
            l1_chrome: rgba(0x12151bc7),
            l2_popover: rgba(0x20242ded),
            l3_modal: rgba(0x222731f5),
            l4_scrim: rgba(0x04060a8f),
            l_osd_badge: rgba(0x0a0c10d6),
            control_fill: rgba(0xffffff12),
            control_hover: rgba(0xc7daff26),
            control_pressed: rgba(0x080b129e),
            icon_hover: rgba(0xc7daff22),
            icon_pressed: rgba(0x6fa0ff66),
            row_pressed: rgba(0x6fa0ff42),
            pill_track: rgba(0xffffff0d),
            selected_row_bg: rgba(0x6fa0ff24),
            selected_row_border: rgba(0x6fa0ff47),
            border_subtle: rgba(0xc7daff17),
            border_glass: rgba(0xc7daff24),
            border_modal: rgba(0xc7daff29),
            border_osd: rgba(0xffffff2e),
            border_control: rgba(0xffffff21),
            border_control_hover: rgba(0xc7daff48),
            border_control_pressed: rgba(0x6fa0ffb8),
            focus_ring: rgba(0x6fa0ffbf),
            fg_primary: rgb(0xeef1f6),
            fg_icon: rgba(0xf3f5f8d9),
            fg_icon_hover: rgb(0xffffff),
            fg_secondary: rgb(0xa4aebf),
            fg_muted: rgb(0x96a1b5),
            fg_inverse: rgb(0x0b152e),
            accent_primary: rgb(0x6fa0ff),
            accent_primary_hover: rgb(0x9ebeff),
            accent_primary_active: rgb(0x5a8df0),
            accent_hdr: rgb(0xf0b44c),
            accent_hdr_bg: rgba(0xf0b44c24),
            accent_hdr_bg_hover: rgba(0xf0b44c38),
            accent_hdr_border: rgba(0xf0b44c54),
            accent_ok: rgb(0x4dd19d),
            accent_ok_bg: rgba(0x4dd19d1a),
            accent_danger: rgb(0xf57680),
            danger_surface: rgb(0xc42b1c),
            danger_surface_active: rgb(0x8c1b10),
            pin_active_bg: rgba(0x6fa0ff24),
            pin_active_fg: rgb(0x9ebeff),
            playhead_thumb: rgb(0xffffff),
            slider_track: rgba(0xc7daff2e),
            switch_track: rgba(0xffffff24),
            switch_track_hover: rgba(0xffffff33),
            row_divider: rgba(0xffffff0e),
            scrollbar_idle: rgba(0xc7daff42),
            scrollbar_hover: rgba(0xd4e4ff9e),
            scrollbar_active: rgba(0x6fa0ffdb),
        }
    }

    pub const fn hdr_dimmed_120nit() -> Self {
        Self {
            is_hdr_dimmed: true,
            fg_primary: rgb(0xd0d6df),
            fg_icon: rgba(0xd0d6dfd9),
            fg_icon_hover: rgb(0xdbe1ea),
            fg_secondary: rgb(0xa2abb9),
            fg_muted: rgb(0x929db0),
            accent_primary: rgb(0x6894e8),
            accent_primary_hover: rgb(0x88aef2),
            accent_primary_active: rgb(0x5580d6),
            icon_pressed: rgba(0x6894e859),
            row_pressed: rgba(0x6894e83b),
            border_control_hover: rgba(0xb4caf240),
            border_control_pressed: rgba(0x6894e8a6),
            accent_hdr: rgb(0xd9ac5e),
            accent_hdr_bg: rgba(0xd9ac5e22),
            accent_hdr_bg_hover: rgba(0xd9ac5e33),
            accent_hdr_border: rgba(0xd9ac5e4a),
            accent_ok: rgb(0x4bc493),
            accent_ok_bg: rgba(0x4bc4931a),
            accent_danger: rgb(0xe0747a),
            danger_surface: rgb(0xa8291e),
            danger_surface_active: rgb(0x78170e),
            pin_active_fg: rgb(0x88aef2),
            playhead_thumb: rgb(0xd4dae2),
            slider_track: rgba(0x9cb4e029),
            switch_track: rgba(0xd0d6df21),
            switch_track_hover: rgba(0xd0d6df2e),
            row_divider: rgba(0xd0d6df0d),
            scrollbar_idle: rgba(0x9cb4e038),
            scrollbar_hover: rgba(0xb4caf285),
            scrollbar_active: rgba(0x5e8be0c4),
            ..Self::sdr_mineral_cobalt()
        }
    }
}

/// Ordered system UI & CJK font candidates across Windows 7 SP1+, Windows 10/11, macOS, and Linux.
/// Windows 7 SP1 always ships `segoeui.ttf` + `msyh.ttf` (Microsoft YaHei) in `%WINDIR%\Fonts`.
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
            "/System/Library/Fonts/Supplemental/Songti.ttc",
            "/System/Library/Fonts/Hiragino Sans W3.ttc",
            "/System/Library/Fonts/Supplemental/Arial Unicode.ttf",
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

pub fn find_system_cjk_font(candidates: &[PathBuf]) -> Option<PathBuf> {
    candidates.iter().find(|p| p.is_file()).cloned()
}

/// Format a platform-appropriate shortcut label (`Cmd+...` on macOS, `Ctrl+...` on Windows/Linux).
#[inline]
pub const fn platform_chord(win_chord: &'static str, mac_chord: &'static str) -> &'static str {
    if cfg!(target_os = "macos") {
        mac_chord
    } else {
        win_chord
    }
}

/// Load native OS UI + monospace + CJK fallback fonts on Windows (Segoe UI/Consolas/YaHei)
/// and macOS (SF Pro/Helvetica Neue/Menlo/PingFang/Hiragino Sans).
pub fn setup_candy_fonts(ctx: &egui::Context) -> Option<String> {
    let mut fonts = FontDefinitions::default();

    #[cfg(target_os = "windows")]
    {
        let windir = std::env::var_os("WINDIR")
            .map(PathBuf::from)
            .unwrap_or_else(|| PathBuf::from(r"C:\Windows"));
        let segoe = windir.join("Fonts").join("segoeui.ttf");
        if let Ok(bytes) = std::fs::read(&segoe) {
            fonts
                .font_data
                .insert("candy_segoe".to_owned(), Arc::new(FontData::from_owned(bytes)));
            if let Some(prop) = fonts.families.get_mut(&FontFamily::Proportional) {
                prop.insert(0, "candy_segoe".to_owned());
            }
        }
        let consolas = windir.join("Fonts").join("consola.ttf");
        if let Ok(bytes) = std::fs::read(&consolas) {
            fonts
                .font_data
                .insert("candy_mono".to_owned(), Arc::new(FontData::from_owned(bytes)));
            if let Some(mono) = fonts.families.get_mut(&FontFamily::Monospace) {
                mono.insert(0, "candy_mono".to_owned());
            }
        }
    }

    #[cfg(target_os = "macos")]
    {
        for ui_font in [
            "/System/Library/Fonts/SFNS.ttf",
            "/System/Library/Fonts/HelveticaNeue.ttc",
        ] {
            if let Ok(bytes) = std::fs::read(ui_font) {
                fonts
                    .font_data
                    .insert("candy_mac_ui".to_owned(), Arc::new(FontData::from_owned(bytes)));
                if let Some(prop) = fonts.families.get_mut(&FontFamily::Proportional) {
                    prop.insert(0, "candy_mac_ui".to_owned());
                }
                break;
            }
        }
        for mono_font in [
            "/System/Library/Fonts/Menlo.ttc",
            "/System/Library/Fonts/SFNSMono.ttf",
        ] {
            if let Ok(bytes) = std::fs::read(mono_font) {
                fonts
                    .font_data
                    .insert("candy_mac_mono".to_owned(), Arc::new(FontData::from_owned(bytes)));
                if let Some(mono) = fonts.families.get_mut(&FontFamily::Monospace) {
                    mono.insert(0, "candy_mac_mono".to_owned());
                }
                break;
            }
        }
    }

    let candidates = candidate_cjk_font_paths();
    let loaded_cjk = find_system_cjk_font(&candidates).and_then(|font_path| {
        let bytes = std::fs::read(&font_path).ok()?;
        let font_name = font_path
            .file_name()
            .map(|s| s.to_string_lossy().into_owned())
            .unwrap_or_else(|| "system-cjk".to_string());
        fonts
            .font_data
            .insert("candy_cjk".to_owned(), Arc::new(FontData::from_owned(bytes)));
        if let Some(prop) = fonts.families.get_mut(&FontFamily::Proportional) {
            prop.push("candy_cjk".to_owned());
        }
        if let Some(mono) = fonts.families.get_mut(&FontFamily::Monospace) {
            mono.push("candy_cjk".to_owned());
        }
        Some(font_name)
    });
    ctx.set_fonts(fonts);
    loaded_cjk
}

pub fn apply_candy_visuals(ctx: &egui::Context, tokens: &ThemeTokens) {
    let mut visuals = Visuals::dark();
    visuals.panel_fill = tokens.l0_stage;
    visuals.window_fill = tokens.l3_modal;
    visuals.window_stroke = Stroke::new(1.0, tokens.border_modal);
    visuals.window_corner_radius = CornerRadius::same(RADIUS_MODAL);
    visuals.faint_bg_color = tokens.pill_track;
    visuals.extreme_bg_color = rgb(0x07090d);
    visuals.override_text_color = Some(tokens.fg_primary);
    visuals.selection.bg_fill = tokens.selected_row_bg;
    visuals.selection.stroke = Stroke::new(1.0, tokens.accent_primary);

    visuals.widgets.noninteractive.bg_fill = tokens.control_fill;
    visuals.widgets.noninteractive.bg_stroke = Stroke::new(1.0, tokens.border_subtle);
    visuals.widgets.noninteractive.fg_stroke = Stroke::new(1.0, tokens.fg_secondary);
    visuals.widgets.noninteractive.corner_radius = CornerRadius::same(RADIUS_SM);

    visuals.widgets.inactive.bg_fill = tokens.control_fill;
    visuals.widgets.inactive.bg_stroke = Stroke::new(1.0, tokens.border_control);
    visuals.widgets.inactive.fg_stroke = Stroke::new(1.0, tokens.fg_primary);
    visuals.widgets.inactive.corner_radius = CornerRadius::same(RADIUS_SM);

    visuals.widgets.hovered.bg_fill = tokens.control_hover;
    visuals.widgets.hovered.bg_stroke = Stroke::new(1.0, tokens.border_control_hover);
    visuals.widgets.hovered.fg_stroke = Stroke::new(1.0, tokens.fg_icon_hover);
    visuals.widgets.hovered.corner_radius = CornerRadius::same(RADIUS_SM);

    visuals.widgets.active.bg_fill = tokens.control_pressed;
    visuals.widgets.active.bg_stroke = Stroke::new(1.0, tokens.border_control_pressed);
    visuals.widgets.active.fg_stroke = Stroke::new(1.0, tokens.fg_icon_hover);
    visuals.widgets.active.corner_radius = CornerRadius::same(RADIUS_SM);

    ctx.set_visuals(visuals);
    ctx.style_mut_of(egui::Theme::Dark, |s| {
        s.interaction.selectable_labels = false;
    });
    ctx.style_mut_of(egui::Theme::Light, |s| {
        s.interaction.selectable_labels = false;
    });
}

/// Format seconds cleanly as `MM:SS`, `-MM:SS`, or `H:MM:SS` (1:1 with `candy-ui::controller::format_timecode`).
pub fn format_timecode(sec: f64, negative_prefix: bool) -> String {
    if !sec.is_finite() || sec < 0.0 {
        return if negative_prefix {
            "-00:00".to_string()
        } else {
            "00:00".to_string()
        };
    }
    let total = sec.floor() as u64;
    let h = total / 3600;
    let m = (total % 3600) / 60;
    let s = total % 60;
    let sign = if negative_prefix { "-" } else { "" };
    if h > 0 {
        format!("{sign}{h}:{m:02}:{s:02}")
    } else {
        format!("{sign}{m:02}:{s:02}")
    }
}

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
    fn timecode_formats_minutes_hours_and_remaining() {
        assert_eq!(format_timecode(-5.0, false), "00:00");
        assert_eq!(format_timecode(f64::NAN, true), "-00:00");
        assert_eq!(format_timecode(65.9, false), "01:05");
        assert_eq!(format_timecode(65.9, true), "-01:05");
        assert_eq!(format_timecode(3661.0, false), "1:01:01");
    }

    #[test]
    fn candidate_cjk_paths_non_empty() {
        assert!(!candidate_cjk_font_paths().is_empty());
    }
}
