//! Mineral Cobalt Cinema Design Tokens (1:1 parity with `candy-ui::theme::tokens`)
//! + Win7/macOS/Linux native CJK font setup and `egui::Visuals` theme binder.

#![allow(dead_code)]

use egui::epaint::FontColorTransferFunction;
use egui::epaint::text::{Blob, HintingTarget, SmoothHinting, VariationCoords};
use egui::{
    Color32, CornerRadius, FontData, FontDefinitions, FontFamily, FontId, FontTweak, Shadow,
    Stroke, Visuals,
};
use std::path::{Path, PathBuf};
use std::sync::{Arc, LazyLock};

/// Unified integer typography scale (1:1 with `candy-ui`).
pub const FONT_MICRO: f32 = 10.0;
pub const FONT_XS: f32 = 11.0;
pub const FONT_SM: f32 = 12.0;
pub const FONT_BASE: f32 = 13.0;
pub const FONT_MD: f32 = 14.0;
pub const FONT_LG: f32 = 16.0;

static FAMILY_MEDIUM: LazyLock<FontFamily> = LazyLock::new(|| FontFamily::Name("medium".into()));
static FAMILY_SEMIBOLD: LazyLock<FontFamily> =
    LazyLock::new(|| FontFamily::Name("semibold".into()));
static FAMILY_MONO_SEMIBOLD: LazyLock<FontFamily> =
    LazyLock::new(|| FontFamily::Name("mono_semibold".into()));

#[inline]
pub fn font_medium(size: f32) -> FontId {
    FontId::new(size, FAMILY_MEDIUM.clone())
}

#[inline]
pub fn font_semibold(size: f32) -> FontId {
    FontId::new(size, FAMILY_SEMIBOLD.clone())
}

#[inline]
pub fn font_mono_semibold(size: f32) -> FontId {
    FontId::new(size, FAMILY_MONO_SEMIBOLD.clone())
}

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

    // ------------------------------------------------------------------------
    // Calibrated Elevation Shadows (tuned for epaint's linear feather ramp &
    // sRGB/linear blending so floating glass feels airy and never muddy).
    // ------------------------------------------------------------------------

    #[inline]
    pub const fn shadow_tooltip(&self) -> Shadow {
        Shadow {
            offset: [0, 3],
            blur: 14,
            spread: 0,
            color: Color32::from_black_alpha(58),
        }
    }

    #[inline]
    pub const fn shadow_toast(&self) -> Shadow {
        Shadow {
            offset: [0, 4],
            blur: 16,
            spread: 0,
            color: Color32::from_black_alpha(68),
        }
    }

    #[inline]
    pub const fn shadow_chrome(&self) -> Shadow {
        Shadow {
            offset: [0, 6],
            blur: 22,
            spread: 0,
            color: Color32::from_black_alpha(72),
        }
    }

    #[inline]
    pub const fn shadow_dropdown(&self) -> Shadow {
        Shadow {
            offset: [0, 6],
            blur: 20,
            spread: 0,
            color: Color32::from_black_alpha(82),
        }
    }

    #[inline]
    pub const fn shadow_popover(&self) -> Shadow {
        Shadow {
            offset: [0, 8],
            blur: 26,
            spread: 0,
            color: Color32::from_black_alpha(92),
        }
    }

    #[inline]
    pub const fn shadow_modal(&self) -> Shadow {
        Shadow {
            offset: [0, 10],
            blur: 30,
            spread: 0,
            color: Color32::from_black_alpha(98),
        }
    }

    #[inline]
    pub const fn shadow_cover(&self) -> Shadow {
        Shadow {
            offset: [0, 10],
            blur: 28,
            spread: 0,
            color: Color32::from_black_alpha(92),
        }
    }

    #[inline]
    pub const fn shadow_cta(&self) -> Shadow {
        Shadow {
            offset: [0, 4],
            blur: 14,
            spread: 0,
            color: Color32::from_black_alpha(66),
        }
    }
}

/// Ordered system UI & CJK font candidates across Windows 7 SP1+, Windows 10/11, macOS 13–15, and Linux.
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
            "/System/Library/Fonts/PingFangUI.ttc",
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

// ============================================================================
// Zero-dependency bounds-checked TrueType Collection (`.ttc`) `name` table parser
// ============================================================================

#[inline]
fn read_be_u16(bytes: &[u8], off: usize) -> Option<u16> {
    let slice = bytes.get(off..off.checked_add(2)?)?;
    Some(u16::from_be_bytes([slice[0], slice[1]]))
}

#[inline]
fn read_be_u32(bytes: &[u8], off: usize) -> Option<u32> {
    let slice = bytes.get(off..off.checked_add(4)?)?;
    Some(u32::from_be_bytes([slice[0], slice[1], slice[2], slice[3]]))
}

/// Number of faces inside a `.ttc` file (`None` if not a valid `ttcf` header).
pub fn ttc_face_count(bytes: &[u8]) -> Option<u32> {
    if bytes.get(0..4) != Some(b"ttcf") {
        return None;
    }
    read_be_u32(bytes, 8)
}

/// Decode a `name` table entry (UTF-16BE for platform 0/3, ASCII/MacRoman for platform 1).
fn decode_name_record(raw: &[u8], platform_id: u16) -> Option<String> {
    match platform_id {
        0 | 3 => {
            if !raw.len().is_multiple_of(2) {
                return None;
            }
            let units: Vec<u16> = raw
                .as_chunks::<2>()
                .0
                .iter()
                .map(|c| u16::from_be_bytes(*c))
                .collect();
            String::from_utf16(&units).ok()
        }
        1 => {
            let s: String = raw
                .iter()
                .map(|&b| if b < 0x80 { b as char } else { ' ' })
                .collect();
            Some(s)
        }
        _ => None,
    }
}

/// Inspect a single SFNT face at `face_offset` and test whether its `name` table (Full Name ID=4
/// or PostScript Name ID=6) matches any case-insensitive substring in `needles`.
fn sfnt_face_matches_any(bytes: &[u8], face_offset: usize, needles: &[&str]) -> bool {
    let Some(num_tables) = read_be_u16(bytes, face_offset.saturating_add(4)) else {
        return false;
    };
    let table_dir = match face_offset.checked_add(12) {
        Some(v) => v,
        None => return false,
    };
    let mut name_table_off = None;
    for t in 0..usize::from(num_tables) {
        let Some(rec) = table_dir.checked_add(t * 16) else {
            return false;
        };
        if bytes.get(rec..rec + 4) == Some(b"name") {
            name_table_off = read_be_u32(bytes, rec + 8).map(|v| v as usize);
            break;
        }
    }
    let Some(name_off) = name_table_off else {
        return false;
    };
    let Some(count) = read_be_u16(bytes, name_off.saturating_add(2)) else {
        return false;
    };
    let Some(str_storage_rel) = read_be_u16(bytes, name_off.saturating_add(4)) else {
        return false;
    };
    let Some(storage_off) = name_off.checked_add(usize::from(str_storage_rel)) else {
        return false;
    };
    let Some(records_off) = name_off.checked_add(6) else {
        return false;
    };

    for i in 0..usize::from(count) {
        let Some(rec) = records_off.checked_add(i * 12) else {
            break;
        };
        let (Some(platform_id), Some(name_id), Some(len), Some(str_off)) = (
            read_be_u16(bytes, rec),
            read_be_u16(bytes, rec + 6),
            read_be_u16(bytes, rec + 8),
            read_be_u16(bytes, rec + 10),
        ) else {
            break;
        };
        // nameID 4 = Full Font Name, nameID 6 = PostScript Name
        if name_id != 4 && name_id != 6 {
            continue;
        }
        let Some(start) = storage_off.checked_add(usize::from(str_off)) else {
            continue;
        };
        let Some(end) = start.checked_add(usize::from(len)) else {
            continue;
        };
        let Some(raw) = bytes.get(start..end) else {
            continue;
        };
        if let Some(decoded) = decode_name_record(raw, platform_id) {
            let low = decoded.to_ascii_lowercase();
            if needles
                .iter()
                .any(|needle| low.contains(&needle.to_ascii_lowercase()))
            {
                return true;
            }
        }
    }
    false
}

/// Resolve the 0-based face index inside a `.ttc` collection matching any of `needles` in order
/// of preference (each inner slice is checked across all faces before moving to the next tier).
pub fn find_ttc_face_index(bytes: &[u8], needle_tiers: &[&[&str]]) -> Option<u32> {
    let count = ttc_face_count(bytes)?.min(64);
    for tier in needle_tiers {
        for idx in 0..count {
            let off_pos = 12usize.checked_add((idx as usize) * 4)?;
            let face_off = read_be_u32(bytes, off_pos)? as usize;
            if sfnt_face_matches_any(bytes, face_off, tier) {
                return Some(idx);
            }
        }
    }
    None
}

fn platform_ui_tweak(y_offset_factor: f32, wght: Option<f32>) -> FontTweak {
    let mut tweak = FontTweak {
        y_offset_factor,
        // `hinting: None` inherits global `TextOptions::font_hinting`.
        hinting: None,
        // On Windows & Linux (1x-1.5x TrueType bytecode fonts), enable horizontal stem grid-fitting
        // so 11-13px stems snap cleanly instead of softening. On macOS Retina, keep smooth linear
        // metrics so SF Pro / PingFang outlines stay faithful to CoreText.
        hinting_target: if cfg!(target_os = "macos") {
            HintingTarget::default()
        } else {
            HintingTarget::Smooth(SmoothHinting {
                light: false,
                symmetric_rendering: false,
                preserve_linear_metrics: false,
            })
        },
        ..Default::default()
    };
    if let Some(w) = wght {
        tweak.coords = VariationCoords::new([(b"wght", w)]);
    }
    tweak
}

fn insert_at_front_or_push(list: &mut Vec<String>, idx: usize, name: String) {
    let pos = idx.min(list.len());
    list.insert(pos, name);
}

fn build_family_chain(primary: &[Option<String>], builtin_tail: &[String]) -> Vec<String> {
    let mut chain = Vec::with_capacity(primary.len() + builtin_tail.len());
    for entry in primary.iter().flatten() {
        if !chain.contains(entry) {
            chain.push(entry.clone());
        }
    }
    for tail in builtin_tail {
        if !chain.contains(tail) {
            chain.push(tail.clone());
        }
    }
    chain
}

fn load_font_blob(path: &Path) -> Option<Blob> {
    let bytes = std::fs::read(path).ok()?;
    Some(Arc::new(bytes))
}

fn register_blob_face(
    fonts: &mut FontDefinitions,
    key: &str,
    blob: &Blob,
    face_index: u32,
    tweak: FontTweak,
) -> String {
    let data = FontData::from_blob(Arc::clone(blob), face_index).tweak(tweak);
    fonts.font_data.insert(key.to_owned(), Arc::new(data));
    key.to_owned()
}

/// Load native OS UI + Medium/Semibold + Monospace + CJK fallback fonts with shared `Blob`s,
/// TTC face-name resolution (`Microsoft YaHei UI` on Win10/11, `PingFangUI.ttc` SC on macOS 13–15,
/// `NotoSans` on Linux), CJK priority right behind the primary OS face, and crisp platform hinting.
pub fn setup_candy_fonts(ctx: &egui::Context) -> Option<String> {
    static CACHED_FONTS: std::sync::OnceLock<(FontDefinitions, Option<String>)> =
        std::sync::OnceLock::new();
    let (fonts, loaded_cjk) = CACHED_FONTS.get_or_init(build_candy_font_definitions);
    ctx.set_fonts(fonts.clone());
    loaded_cjk.clone()
}

fn build_candy_font_definitions() -> (FontDefinitions, Option<String>) {
    let mut fonts = FontDefinitions::default();
    let prop_tail = fonts
        .families
        .get(&FontFamily::Proportional)
        .cloned()
        .unwrap_or_default();
    let mono_tail = fonts
        .families
        .get(&FontFamily::Monospace)
        .cloned()
        .unwrap_or_default();

    let mut ui_reg: Option<String> = None;
    let mut ui_med: Option<String> = None;
    let mut ui_semi: Option<String> = None;
    let mut mono_reg: Option<String> = None;
    let mut mono_semi: Option<String> = None;
    let mut cjk_reg: Option<String> = None;
    let mut cjk_med: Option<String> = None;
    let mut cjk_semi: Option<String> = None;
    let mut loaded_cjk: Option<String> = None;

    #[cfg(target_os = "windows")]
    {
        let windir = std::env::var_os("WINDIR")
            .map(PathBuf::from)
            .unwrap_or_else(|| PathBuf::from(r"C:\Windows"));
        let sys_fonts = windir.join("Fonts");
        let user_fonts = std::env::var_os("LOCALAPPDATA")
            .map(|p| PathBuf::from(p).join("Microsoft").join("Windows").join("Fonts"));

        // 1. UI Latin: Segoe UI (Regular, optional Win11 Variable Medium, Semibold)
        if let Some(blob) = load_font_blob(&sys_fonts.join("segoeui.ttf")) {
            ui_reg = Some(register_blob_face(
                &mut fonts,
                "candy_segoe_reg",
                &blob,
                0,
                platform_ui_tweak(0.0, None),
            ));
        }
        if let Some(blob) = load_font_blob(&sys_fonts.join("SegUIVar.ttf")) {
            ui_med = Some(register_blob_face(
                &mut fonts,
                "candy_segoe_med",
                &blob,
                0,
                platform_ui_tweak(0.0, Some(500.0)),
            ));
        }
        if let Some(blob) = load_font_blob(&sys_fonts.join("seguisb.ttf")) {
            ui_semi = Some(register_blob_face(
                &mut fonts,
                "candy_segoe_semi",
                &blob,
                0,
                platform_ui_tweak(0.0, None),
            ));
        }

        // 2. Monospace: Prefer Cascadia Mono (variable wght, Win11 / Windows Terminal) over Consolas.
        let cascadia_paths = [
            Some(sys_fonts.join("CascadiaMono.ttf")),
            user_fonts.as_ref().map(|d| d.join("CascadiaMono.ttf")),
        ];
        let cascadia_blob = cascadia_paths
            .iter()
            .flatten()
            .find_map(|p| load_font_blob(p));
        if let Some(blob) = cascadia_blob {
            mono_reg = Some(register_blob_face(
                &mut fonts,
                "candy_mono_reg",
                &blob,
                0,
                platform_ui_tweak(0.0, Some(400.0)),
            ));
            mono_semi = Some(register_blob_face(
                &mut fonts,
                "candy_mono_semi",
                &blob,
                0,
                platform_ui_tweak(0.0, Some(600.0)),
            ));
        } else {
            // Consolas puts ~0.19em line_gap at the bottom; +0.08 y_offset_factor brings raw labels
            // into visual center while staying harmonious with CJK fallback and optical centering.
            if let Some(blob) = load_font_blob(&sys_fonts.join("consola.ttf")) {
                mono_reg = Some(register_blob_face(
                    &mut fonts,
                    "candy_mono_reg",
                    &blob,
                    0,
                    platform_ui_tweak(0.08, None),
                ));
            }
            if let Some(blob) = load_font_blob(&sys_fonts.join("consolab.ttf")) {
                mono_semi = Some(register_blob_face(
                    &mut fonts,
                    "candy_mono_semi",
                    &blob,
                    0,
                    platform_ui_tweak(0.08, None),
                ));
            }
        }

        // 3. CJK: Prefer Microsoft YaHei UI inside `msyh.ttc` (Win10/11), fallback to `msyh.ttf` (Win7 SP1).
        let candidates = candidate_cjk_font_paths();
        if let Some(path) = find_system_cjk_font(&candidates)
            && let Ok(bytes) = std::fs::read(&path)
        {
            let face_idx = find_ttc_face_index(&bytes, &[&["microsoft yahei ui", "yahei ui"]])
                .unwrap_or_else(|| if ttc_face_count(&bytes).unwrap_or(0) >= 2 { 1 } else { 0 });
            let blob: Blob = Arc::new(bytes);
            cjk_reg = Some(register_blob_face(
                &mut fonts,
                "candy_cjk_reg",
                &blob,
                face_idx,
                platform_ui_tweak(0.0, None),
            ));
            // Keep Medium CJK at Regular YaHei UI (msyhbd is heavy Bold 700).
            cjk_med = cjk_reg.clone();
            loaded_cjk = Some(
                path.file_name()
                    .map(|s| s.to_string_lossy().into_owned())
                    .unwrap_or_else(|| "system-cjk".to_string()),
            );
        }
        // Semibold CJK: `msyhbd.ttc` (Win10/11 YaHei UI Bold) or `msyhbd.ttf` (Win7 SP1).
        for bold_file in ["msyhbd.ttc", "msyhbd.ttf"] {
            let p = sys_fonts.join(bold_file);
            if let Ok(bytes) = std::fs::read(&p) {
                let face_idx =
                    find_ttc_face_index(&bytes, &[&["microsoft yahei ui bold", "yahei ui"]])
                        .unwrap_or_else(|| {
                            if ttc_face_count(&bytes).unwrap_or(0) >= 2 {
                                1
                            } else {
                                0
                            }
                        });
                let blob: Blob = Arc::new(bytes);
                cjk_semi = Some(register_blob_face(
                    &mut fonts,
                    "candy_cjk_semi",
                    &blob,
                    face_idx,
                    platform_ui_tweak(0.0, None),
                ));
                break;
            }
        }
    }

    #[cfg(target_os = "macos")]
    {
        // 1. UI Latin: SFNS.ttf shared Blob with variable `wght` (400 / 500 / 600).
        if let Some(blob) = load_font_blob(Path::new("/System/Library/Fonts/SFNS.ttf")) {
            ui_reg = Some(register_blob_face(
                &mut fonts,
                "candy_mac_ui_reg",
                &blob,
                0,
                platform_ui_tweak(0.0, Some(400.0)),
            ));
            ui_med = Some(register_blob_face(
                &mut fonts,
                "candy_mac_ui_med",
                &blob,
                0,
                platform_ui_tweak(0.0, Some(500.0)),
            ));
            ui_semi = Some(register_blob_face(
                &mut fonts,
                "candy_mac_ui_semi",
                &blob,
                0,
                platform_ui_tweak(0.0, Some(600.0)),
            ));
        } else if let Some(blob) =
            load_font_blob(Path::new("/System/Library/Fonts/HelveticaNeue.ttc"))
        {
            ui_reg = Some(register_blob_face(
                &mut fonts,
                "candy_mac_ui_reg",
                &blob,
                0,
                platform_ui_tweak(0.0, None),
            ));
        }

        // 2. Monospace: Prefer SFNSMono.ttf (variable wght), fallback Menlo.ttc (Regular=0, Bold=1).
        if let Some(blob) = load_font_blob(Path::new("/System/Library/Fonts/SFNSMono.ttf")) {
            mono_reg = Some(register_blob_face(
                &mut fonts,
                "candy_mac_mono_reg",
                &blob,
                0,
                platform_ui_tweak(0.0, Some(400.0)),
            ));
            mono_semi = Some(register_blob_face(
                &mut fonts,
                "candy_mac_mono_semi",
                &blob,
                0,
                platform_ui_tweak(0.0, Some(600.0)),
            ));
        } else if let Some(blob) = load_font_blob(Path::new("/System/Library/Fonts/Menlo.ttc")) {
            mono_reg = Some(register_blob_face(
                &mut fonts,
                "candy_mac_mono_reg",
                &blob,
                0,
                platform_ui_tweak(0.0, None),
            ));
            mono_semi = Some(register_blob_face(
                &mut fonts,
                "candy_mac_mono_semi",
                &blob,
                1,
                platform_ui_tweak(0.0, None),
            ));
        }

        // 3. CJK: PingFangUI.ttc (macOS 15 Sequoia) -> PingFang.ttc (macOS 13/14) -> Hiragino.
        let candidates = candidate_cjk_font_paths();
        if let Some(path) = find_system_cjk_font(&candidates)
            && let Ok(bytes) = std::fs::read(&path)
        {
            let reg_idx = find_ttc_face_index(
                &bytes,
                &[
                    &["pingfang sc regular", "pingfangsc-regular"],
                    &["pingfang sc", "pingfangsc"],
                ],
            )
            .unwrap_or(0);
            let med_idx = find_ttc_face_index(
                &bytes,
                &[&["pingfang sc medium", "pingfangsc-medium"]],
            )
            .unwrap_or(reg_idx);
            let semi_idx = find_ttc_face_index(
                &bytes,
                &[&["pingfang sc semibold", "pingfangsc-semibold"]],
            )
            .unwrap_or(med_idx);
            let blob: Blob = Arc::new(bytes);
            cjk_reg = Some(register_blob_face(
                &mut fonts,
                "candy_cjk_reg",
                &blob,
                reg_idx,
                platform_ui_tweak(0.0, None),
            ));
            cjk_med = if med_idx == reg_idx {
                cjk_reg.clone()
            } else {
                Some(register_blob_face(
                    &mut fonts,
                    "candy_cjk_med",
                    &blob,
                    med_idx,
                    platform_ui_tweak(0.0, None),
                ))
            };
            cjk_semi = if semi_idx == med_idx {
                cjk_med.clone()
            } else {
                Some(register_blob_face(
                    &mut fonts,
                    "candy_cjk_semi",
                    &blob,
                    semi_idx,
                    platform_ui_tweak(0.0, None),
                ))
            };
            loaded_cjk = Some(
                path.file_name()
                    .map(|s| s.to_string_lossy().into_owned())
                    .unwrap_or_else(|| "system-cjk".to_string()),
            );
        }
    }

    #[cfg(all(unix, not(target_os = "macos")))]
    {
        // 1. UI Latin on Linux (replaces thin Ubuntu-Light 300 default).
        for p in [
            "/usr/share/fonts/truetype/noto/NotoSans-Regular.ttf",
            "/usr/share/fonts/noto/NotoSans-Regular.ttf",
            "/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf",
            "/usr/share/fonts/TTF/DejaVuSans.ttf",
        ] {
            if let Some(blob) = load_font_blob(Path::new(p)) {
                ui_reg = Some(register_blob_face(
                    &mut fonts,
                    "candy_linux_ui_reg",
                    &blob,
                    0,
                    platform_ui_tweak(0.0, None),
                ));
                break;
            }
        }
        for p in [
            "/usr/share/fonts/truetype/noto/NotoSans-Medium.ttf",
            "/usr/share/fonts/noto/NotoSans-Medium.ttf",
        ] {
            if let Some(blob) = load_font_blob(Path::new(p)) {
                ui_med = Some(register_blob_face(
                    &mut fonts,
                    "candy_linux_ui_med",
                    &blob,
                    0,
                    platform_ui_tweak(0.0, None),
                ));
                break;
            }
        }
        for p in [
            "/usr/share/fonts/truetype/noto/NotoSans-SemiBold.ttf",
            "/usr/share/fonts/noto/NotoSans-SemiBold.ttf",
            "/usr/share/fonts/truetype/noto/NotoSans-Bold.ttf",
            "/usr/share/fonts/truetype/dejavu/DejaVuSans-Bold.ttf",
        ] {
            if let Some(blob) = load_font_blob(Path::new(p)) {
                ui_semi = Some(register_blob_face(
                    &mut fonts,
                    "candy_linux_ui_semi",
                    &blob,
                    0,
                    platform_ui_tweak(0.0, None),
                ));
                break;
            }
        }
        for p in [
            "/usr/share/fonts/truetype/jetbrains-mono/JetBrainsMono-Regular.ttf",
            "/usr/share/fonts/truetype/noto/NotoSansMono-Regular.ttf",
            "/usr/share/fonts/truetype/dejavu/DejaVuSansMono.ttf",
        ] {
            if let Some(blob) = load_font_blob(Path::new(p)) {
                mono_reg = Some(register_blob_face(
                    &mut fonts,
                    "candy_linux_mono_reg",
                    &blob,
                    0,
                    platform_ui_tweak(0.0, None),
                ));
                break;
            }
        }
        for p in [
            "/usr/share/fonts/truetype/jetbrains-mono/JetBrainsMono-SemiBold.ttf",
            "/usr/share/fonts/truetype/noto/NotoSansMono-Bold.ttf",
            "/usr/share/fonts/truetype/dejavu/DejaVuSansMono-Bold.ttf",
        ] {
            if let Some(blob) = load_font_blob(Path::new(p)) {
                mono_semi = Some(register_blob_face(
                    &mut fonts,
                    "candy_linux_mono_semi",
                    &blob,
                    0,
                    platform_ui_tweak(0.0, None),
                ));
                break;
            }
        }

        let candidates = candidate_cjk_font_paths();
        if let Some(path) = find_system_cjk_font(&candidates)
            && let Ok(bytes) = std::fs::read(&path)
        {
            let sc_idx = find_ttc_face_index(
                &bytes,
                &[&["noto sans cjk sc", "notosanscjksc"]],
            )
            .unwrap_or(0);
            let blob: Blob = Arc::new(bytes);
            cjk_reg = Some(register_blob_face(
                &mut fonts,
                "candy_cjk_reg",
                &blob,
                sc_idx,
                platform_ui_tweak(0.0, None),
            ));
            cjk_med = cjk_reg.clone();
            loaded_cjk = Some(
                path.file_name()
                    .map(|s| s.to_string_lossy().into_owned())
                    .unwrap_or_else(|| "system-cjk".to_string()),
            );
        }
        for p in [
            "/usr/share/fonts/opentype/noto/NotoSansCJK-Bold.ttc",
            "/usr/share/fonts/noto-cjk/NotoSansCJK-Bold.ttc",
        ] {
            if let Ok(bytes) = std::fs::read(p) {
                let sc_idx = find_ttc_face_index(
                    &bytes,
                    &[&["noto sans cjk sc", "notosanscjksc"]],
                )
                .unwrap_or(0);
                let blob: Blob = Arc::new(bytes);
                cjk_semi = Some(register_blob_face(
                    &mut fonts,
                    "candy_cjk_semi",
                    &blob,
                    sc_idx,
                    platform_ui_tweak(0.0, None),
                ));
                break;
            }
        }
    }

    // Wire Proportional & Monospace with CJK immediately after the primary OS face (before Ubuntu-Light / egui-icons).
    if let Some(prop) = fonts.families.get_mut(&FontFamily::Proportional) {
        let mut insert_idx = 0usize;
        if let Some(ref primary) = ui_reg {
            insert_at_front_or_push(prop, insert_idx, primary.clone());
            insert_idx += 1;
        }
        if let Some(ref cjk) = cjk_reg {
            insert_at_front_or_push(prop, insert_idx, cjk.clone());
        }
    }
    if let Some(mono) = fonts.families.get_mut(&FontFamily::Monospace) {
        let mut insert_idx = 0usize;
        if let Some(ref primary) = mono_reg {
            insert_at_front_or_push(mono, insert_idx, primary.clone());
            insert_idx += 1;
        }
        if let Some(ref cjk) = cjk_reg {
            insert_at_front_or_push(mono, insert_idx, cjk.clone());
        }
    }

    // Register real Medium / Semibold / MonoSemibold families with complete fallback chains.
    fonts.families.insert(
        FAMILY_MEDIUM.clone(),
        build_family_chain(
            &[
                ui_med.clone().or_else(|| ui_reg.clone()),
                cjk_med.clone().or_else(|| cjk_reg.clone()),
                ui_reg.clone(),
                cjk_reg.clone(),
            ],
            &prop_tail,
        ),
    );
    fonts.families.insert(
        FAMILY_SEMIBOLD.clone(),
        build_family_chain(
            &[
                ui_semi.clone().or_else(|| ui_med.clone()).or_else(|| ui_reg.clone()),
                cjk_semi.clone().or_else(|| cjk_med.clone()).or_else(|| cjk_reg.clone()),
                ui_reg.clone(),
                cjk_reg.clone(),
            ],
            &prop_tail,
        ),
    );
    fonts.families.insert(
        FAMILY_MONO_SEMIBOLD.clone(),
        build_family_chain(
            &[
                mono_semi.clone().or_else(|| mono_reg.clone()),
                cjk_semi.clone().or_else(|| cjk_reg.clone()),
                mono_reg.clone(),
                cjk_reg.clone(),
            ],
            &mono_tail,
        ),
    );

    (fonts, loaded_cjk)
}

pub fn apply_candy_visuals(ctx: &egui::Context, tokens: &ThemeTokens) {
    apply_candy_visuals_ex(ctx, tokens, false, ctx.pixels_per_point());
}

/// Bind Mineral Cobalt Cinema dark visuals, lock `egui::Theme::Dark` against OS Light Mode flips,
/// calibrate font gamma transfer for linear-P3 Metal vs gamma-space D3D11/OpenGL, disable blurry
/// fractional subpixel binning below 1.75x DPI, and disable `ScrollArea`'s dark solid edge-fade bars.
pub fn apply_candy_visuals_ex(
    ctx: &egui::Context,
    tokens: &ThemeTokens,
    is_linear_hdr_target: bool,
    pixels_per_point: f32,
) {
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

    // Text clarity calibration:
    // - macOS Metal blends in extended linear Display P3 (`RGBA16Float`), so linear coverage (`Off`)
    //   is mathematically exact and eliminates double-gamma haloing.
    // - D3D11 & OpenGL blend in sRGB gamma space, so `TwoCoverageMinusCoverageSq` preserves crisp
    //   white-on-dark stroke weight (and locking Theme::Dark prevents OS Light Mode from disabling it!).
    visuals.text_options.color_transfer_function = if is_linear_hdr_target {
        FontColorTransferFunction::Off
    } else {
        FontColorTransferFunction::TwoCoverageMinusCoverageSq
    };
    visuals.text_options.subpixel_binning = pixels_per_point >= 1.75;
    visuals.text_options.font_hinting = !(is_linear_hdr_target && pixels_per_point >= 1.75);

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

    ctx.set_theme(egui::Theme::Dark);
    ctx.set_visuals_of(egui::Theme::Dark, visuals.clone());
    ctx.set_visuals_of(egui::Theme::Light, visuals);
    for theme in [egui::Theme::Dark, egui::Theme::Light] {
        ctx.style_mut_of(theme, |s| {
            s.interaction.selectable_labels = false;
            // Disable egui 0.38's solid-bg top/bottom ScrollArea fade bars (which pull `l0_stage`
            // `#090b0f` and paint dark horizontal stripes across colorful audio backdrops & glass).
            s.spacing.scroll.fade.strength = 0.0;
        });
    }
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

    fn build_minimal_sfnt_with_name(name_str: &str, utf16: bool) -> Vec<u8> {
        let mut out = Vec::new();
        // SFNT header: sfntVersion(4), numTables=1(2), searchRange/entrySelector/rangeShift(6)
        out.extend_from_slice(&[0, 1, 0, 0]);
        out.extend_from_slice(&1u16.to_be_bytes());
        out.extend_from_slice(&[0; 6]);
        // Table record for `name` (16 bytes); table starts right after header+record = offset 28
        let name_off = 28u32;
        let encoded: Vec<u8> = if utf16 {
            name_str
                .encode_utf16()
                .flat_map(|u| u.to_be_bytes())
                .collect()
        } else {
            name_str.as_bytes().to_vec()
        };
        let name_len = (6 + 12 + encoded.len()) as u32;
        out.extend_from_slice(b"name");
        out.extend_from_slice(&0u32.to_be_bytes()); // checksum
        out.extend_from_slice(&name_off.to_be_bytes());
        out.extend_from_slice(&name_len.to_be_bytes());
        // `name` table header: format=0, count=1, stringOffset=18
        out.extend_from_slice(&0u16.to_be_bytes());
        out.extend_from_slice(&1u16.to_be_bytes());
        out.extend_from_slice(&18u16.to_be_bytes());
        // NameRecord: platformID(3=Win UTF16BE, 1=Mac ASCII), encodingID, langID, nameID=4, length, offset=0
        let platform_id: u16 = if utf16 { 3 } else { 1 };
        out.extend_from_slice(&platform_id.to_be_bytes());
        out.extend_from_slice(&1u16.to_be_bytes());
        out.extend_from_slice(&0u16.to_be_bytes());
        out.extend_from_slice(&4u16.to_be_bytes());
        out.extend_from_slice(&(encoded.len() as u16).to_be_bytes());
        out.extend_from_slice(&0u16.to_be_bytes());
        out.extend_from_slice(&encoded);
        out
    }

    #[test]
    fn ttc_parser_resolves_utf16_and_mac_face_names_safely() {
        let face0 = build_minimal_sfnt_with_name("Microsoft YaHei", true);
        let face1 = build_minimal_sfnt_with_name("Microsoft YaHei UI", true);
        let face2 = build_minimal_sfnt_with_name("PingFangSC-Medium", false);

        // Header: "ttcf"(4) + version(4) + numFonts=3(4) + 3 offsets(12) = 24 bytes
        let off0 = 24u32;
        let off1 = off0 + face0.len() as u32;
        let off2 = off1 + face1.len() as u32;
        // Fix up each face's internal `name` table offset (TTC table offsets are file-relative!)
        let mut f0 = face0;
        let mut f1 = face1;
        let mut f2 = face2;
        for (f, base) in [(&mut f0, off0), (&mut f1, off1), (&mut f2, off2)] {
            let rel = u32::from_be_bytes([f[20], f[21], f[22], f[23]]);
            f[20..24].copy_from_slice(&(base + rel).to_be_bytes());
        }

        let mut ttc = Vec::new();
        ttc.extend_from_slice(b"ttcf");
        ttc.extend_from_slice(&0x0001_0000u32.to_be_bytes());
        ttc.extend_from_slice(&3u32.to_be_bytes());
        ttc.extend_from_slice(&off0.to_be_bytes());
        ttc.extend_from_slice(&off1.to_be_bytes());
        ttc.extend_from_slice(&off2.to_be_bytes());
        ttc.extend_from_slice(&f0);
        ttc.extend_from_slice(&f1);
        ttc.extend_from_slice(&f2);

        assert_eq!(ttc_face_count(&ttc), Some(3));
        assert_eq!(
            find_ttc_face_index(&ttc, &[&["microsoft yahei ui"]]),
            Some(1)
        );
        assert_eq!(
            find_ttc_face_index(&ttc, &[&["pingfangsc-medium"]]),
            Some(2)
        );
        assert_eq!(find_ttc_face_index(&ttc, &[&["nonexistent"]]), None);
        // Truncated / garbage buffers must never panic.
        assert_eq!(find_ttc_face_index(b"ttcf\x00\x01", &[&["x"]]), None);
        assert_eq!(find_ttc_face_index(b"not-a-ttc", &[&["x"]]), None);
    }

    #[test]
    fn calibrated_shadows_stay_light_and_ordered() {
        let t = ThemeTokens::sdr_mineral_cobalt();
        assert!(t.shadow_tooltip().color.a() <= 64);
        assert!(t.shadow_toast().color.a() <= 72);
        assert!(t.shadow_chrome().color.a() <= 76);
        assert!(t.shadow_popover().color.a() <= 96);
        assert!(t.shadow_modal().color.a() <= 104);
    }
}
