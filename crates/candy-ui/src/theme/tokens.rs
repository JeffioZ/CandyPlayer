//! Mineral Cobalt Cinema Design Tokens (SDR Standard vs HDR Soft-Dimmed) + Unified Integer Type & Radius Scale.

use gpui::{Rgba, rgb, rgba};

/// Unified integer typography scale (eliminates blurry fractional sizes and inconsistent text hierarchy).
pub const FONT_MICRO: f32 = 10.0;
pub const FONT_XS: f32 = 11.0;
pub const FONT_SM: f32 = 12.0;
pub const FONT_BASE: f32 = 13.0;
pub const FONT_MD: f32 = 14.0;
pub const FONT_LG: f32 = 16.0;

/// Unified crisp corner radii across controls, cards, popovers, and modals.
pub const RADIUS_XS: f32 = 6.0;
pub const RADIUS_SM: f32 = 8.0;
pub const RADIUS_MD: f32 = 10.0;
pub const RADIUS_POPOVER: f32 = 14.0;
pub const RADIUS_MODAL: f32 = 16.0;
pub const RADIUS_PILL: f32 = 999.0;

/// Primary UI font family with crisp native fallbacks across Windows, macOS, and Linux.
pub fn ui_font_family() -> &'static str {
    if cfg!(target_os = "macos") {
        ".SystemUIFont"
    } else if cfg!(target_os = "windows") {
        "Segoe UI"
    } else {
        "Noto Sans"
    }
}

/// Monospace font family for MediaInfo specs and aligned numeric diagnostics.
pub fn mono_font_family() -> &'static str {
    if cfg!(target_os = "macos") {
        "Menlo"
    } else if cfg!(target_os = "windows") {
        "Cascadia Mono"
    } else {
        "JetBrains Mono"
    }
}

#[derive(Debug, Clone, Copy)]
pub struct ThemeTokens {
    pub is_hdr_dimmed: bool,
    // Surfaces (Elevation L0-L4 + L-OSD)
    pub l0_stage: Rgba,
    pub l1_chrome: Rgba,
    pub l2_popover: Rgba,
    pub l3_modal: Rgba,
    pub l4_scrim: Rgba,
    pub l_osd_badge: Rgba,
    // Anti-melt inner control fills (DESIGN.md Section 一.1 & 二)
    pub control_fill: Rgba,
    pub control_hover: Rgba,
    pub control_pressed: Rgba,
    pub icon_hover: Rgba,
    pub icon_pressed: Rgba,
    pub row_pressed: Rgba,
    pub pill_track: Rgba,
    pub selected_row_bg: Rgba,
    pub selected_row_border: Rgba,
    // Borders
    pub border_subtle: Rgba,
    pub border_glass: Rgba,
    pub border_modal: Rgba,
    pub border_osd: Rgba,
    pub border_control: Rgba,
    pub border_control_hover: Rgba,
    pub border_control_pressed: Rgba,
    pub focus_ring: Rgba,
    // Foregrounds & Accents
    pub fg_primary: Rgba,
    pub fg_icon: Rgba,
    pub fg_icon_hover: Rgba,
    pub fg_secondary: Rgba,
    pub fg_muted: Rgba,
    pub fg_inverse: Rgba,
    pub accent_primary: Rgba,
    pub accent_primary_hover: Rgba,
    pub accent_primary_active: Rgba,
    pub accent_hdr: Rgba,
    pub accent_hdr_bg: Rgba,
    pub accent_hdr_bg_hover: Rgba,
    pub accent_hdr_border: Rgba,
    pub accent_ok: Rgba,
    pub accent_ok_bg: Rgba,
    pub accent_danger: Rgba,
    pub danger_surface: Rgba,
    pub danger_surface_active: Rgba,
    pub pin_active_bg: Rgba,
    pub pin_active_fg: Rgba,
    pub playhead_thumb: Rgba,
    // Control tracks, dividers & scrollbars
    pub slider_track: Rgba,
    pub switch_track: Rgba,
    pub switch_track_hover: Rgba,
    pub row_divider: Rgba,
    pub scrollbar_idle: Rgba,
    pub scrollbar_hover: Rgba,
    pub scrollbar_active: Rgba,
}

impl ThemeTokens {
    pub fn sdr_mineral_cobalt() -> Self {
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

    pub fn hdr_dimmed_120nit() -> Self {
        Self {
            is_hdr_dimmed: true,
            // Calibrated ~140-nit soft cinema white: suppresses 1000-nit HDR glare while keeping >=4.5:1 razor-sharp contrast.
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
