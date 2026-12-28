//! Audited factory defaults (`Settings::default()`) and atomic `config.toml` persistence.

use crate::associations::FORMAT_CATALOG;
use crate::config::atomic_write_bytes;
use crate::config::keymaps::KeymapPreset;
use crate::state::{OsdStyle, PinMode};
use anyhow::Result;
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum UiLanguage {
    #[default]
    System,
    ZhCn,
    ZhTw,
    En,
    Ja,
}

impl UiLanguage {
    pub fn code(self) -> &'static str {
        match self {
            Self::System => "system",
            Self::ZhCn => "zh-CN",
            Self::ZhTw => "zh-TW",
            Self::En => "en",
            Self::Ja => "ja",
        }
    }

    /// Resolve `UiLanguage::System` against an OS locale tag (e.g. `"zh-CN"`, `"zh-TW"`, `"ja-JP"`, `"en-US"`).
    pub fn resolve_with_locale(self, locale_tag: &str) -> Self {
        if self != Self::System {
            return self;
        }
        let low = locale_tag.trim().to_ascii_lowercase().replace('_', "-");
        if low.starts_with("zh-tw")
            || low.starts_with("zh-hk")
            || low.starts_with("zh-mo")
            || low.contains("hant")
        {
            Self::ZhTw
        } else if low.starts_with("zh") {
            Self::ZhCn
        } else if low.starts_with("ja") {
            Self::Ja
        } else {
            Self::En
        }
    }
}

/// Detect the current OS UI locale tag (e.g. `"zh-CN"`, `"en-US"`, `"ja-JP"`).
pub fn detect_os_locale_tag() -> String {
    #[cfg(target_os = "windows")]
    {
        unsafe extern "system" {
            fn GetUserDefaultLocaleName(lp_locale_name: *mut u16, cch_locale_name: i32) -> i32;
        }
        let mut buf = [0u16; 85];
        let len = unsafe { GetUserDefaultLocaleName(buf.as_mut_ptr(), buf.len() as i32) };
        if len > 1 {
            return String::from_utf16_lossy(&buf[..(len as usize - 1)]);
        }
    }
    for var in ["LC_ALL", "LC_MESSAGES", "LANG"] {
        if let Ok(val) = std::env::var(var)
            && !val.trim().is_empty()
        {
            return val.split('.').next().unwrap_or(&val).to_string();
        }
    }
    "zh-CN".to_string()
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum OpenWindowBehavior {
    /// 窗口适应画面：按片源显示分辨率 1:1 去黑边；超屏（4K/8K）自动等比收敛至屏幕工作区 85%。
    #[default]
    FitVideo,
    /// 画面适应窗口：固定窗口尺寸不变（记忆上次大小），画面在窗口内等比缩放，切集零跳变。
    #[serde(alias = "RestoreLast")]
    KeepWindow,
    /// 定宽去黑边：保持当前窗口宽度不变，仅按片源长宽比微调窗口高度消除黑边。
    FitAspect,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum DecodeStrategy {
    #[default]
    AutoHardwareZeroCopy,
    ForceSoftware,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum GpuPreference {
    #[default]
    Auto,
    Integrated,
    Discrete,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum ScreenshotFormat {
    #[default]
    PngLossless,
    Jpeg,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum MouseClickAction {
    #[default]
    DragWindow,
    TogglePlayPause,
    ToggleFullscreen,
    ToggleMute,
    None,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum MouseWheelAction {
    #[default]
    Volume,
    Seek,
    None,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum FolderDropBehavior {
    #[default]
    Ask,
    IncludeSubfolders,
    CurrentOnly,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct GeneralSettings {
    pub language: UiLanguage,
    pub open_window_behavior: OpenWindowBehavior,
    pub remember_window_geometry: bool,
    pub saved_window_size: (u32, u32),
    pub saved_window_pos: Option<(i32, i32)>,
    pub pin_mode: PinMode,
    pub edge_snap: bool,
    pub chrome_always_visible: bool,
    pub allow_multi_instance: bool,
    pub stealth_mode: bool,
    pub boss_key_enabled: bool,
    pub clear_history_on_exit: bool,
    pub auto_install_updates_on_exit: bool,
    pub playlist_thumbnail_view: bool,
}

impl Default for GeneralSettings {
    fn default() -> Self {
        Self {
            language: UiLanguage::System,
            open_window_behavior: OpenWindowBehavior::FitVideo,
            remember_window_geometry: true,
            saved_window_size: (0, 0),
            saved_window_pos: None,
            pin_mode: PinMode::Off,
            edge_snap: true,
            chrome_always_visible: false,
            allow_multi_instance: false,
            stealth_mode: false,
            boss_key_enabled: false,
            clear_history_on_exit: false,
            auto_install_updates_on_exit: true,
            playlist_thumbnail_view: true,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct PlaybackSettings {
    pub volume_percent: u8,
    pub resume_playback: bool,
    pub auto_queue_siblings: bool,
    pub pause_on_headphone_unplug: bool,
    pub click_canvas_to_pause: bool,
    pub mouse_left_click: MouseClickAction,
    pub mouse_left_double_click: MouseClickAction,
    pub mouse_middle_click: MouseClickAction,
    pub mouse_wheel: MouseWheelAction,
    pub hold_right_speed: f64,
    pub keep_speed_across_episodes: bool,
    pub osd_style: OsdStyle,
    pub scrub_thumbnails: bool,
    pub pause_arrow_frame_step: bool,
    pub pause_on_minimize_or_lock: bool,
    pub seek_forward_secs: u16,
    pub seek_backward_secs: u16,
    pub folder_drop_behavior: FolderDropBehavior,
    pub screenshot_include_subtitles: bool,
    pub screenshot_copy_clipboard: bool,
    pub screenshot_format: ScreenshotFormat,
    pub screenshot_dir: Option<PathBuf>,
}

impl Default for PlaybackSettings {
    fn default() -> Self {
        Self {
            volume_percent: 80,
            resume_playback: true,
            auto_queue_siblings: true,
            pause_on_headphone_unplug: true,
            click_canvas_to_pause: false,
            mouse_left_click: MouseClickAction::DragWindow,
            mouse_left_double_click: MouseClickAction::ToggleFullscreen,
            mouse_middle_click: MouseClickAction::TogglePlayPause,
            mouse_wheel: MouseWheelAction::Volume,
            hold_right_speed: 2.0,
            keep_speed_across_episodes: false,
            osd_style: OsdStyle::CompactGraphic,
            scrub_thumbnails: true,
            pause_arrow_frame_step: false,
            pause_on_minimize_or_lock: false,
            seek_forward_secs: 5,
            seek_backward_secs: 5,
            folder_drop_behavior: FolderDropBehavior::Ask,
            screenshot_include_subtitles: true,
            screenshot_copy_clipboard: true,
            screenshot_format: ScreenshotFormat::PngLossless,
            screenshot_dir: None,
        }
    }
}

/// Resolve the default screenshot output folder (`<Pictures>/CandyPlayer`, falling back to temp dir).
pub fn default_screenshot_dir() -> PathBuf {
    #[cfg(target_os = "windows")]
    if let Ok(profile) = std::env::var("USERPROFILE") {
        let p = PathBuf::from(profile).join("Pictures").join("CandyPlayer");
        return p;
    }
    #[cfg(not(target_os = "windows"))]
    if let Ok(home) = std::env::var("HOME") {
        let p = PathBuf::from(home).join("Pictures").join("CandyPlayer");
        return p;
    }
    std::env::temp_dir().join("CandyPlayer")
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct AvSettings {
    pub hdr_ui_dim_120nit: bool,
    pub sdr_gamma_fix_on_hdr: bool,
    pub audio_device: String,
    pub hdmi_passthrough: bool,
    pub exclusive_bit_perfect: bool,
    pub replay_gain: bool,
    pub subtitle_font_preset: String,
    pub subtitle_font_size_px: u8,
    pub subtitle_font_weight: u16,
    pub subtitle_color_hex: String,
    pub subtitle_stroke: bool,
    pub auto_load_sibling_fonts: bool,
    pub ass_override_default: bool,
    pub show_bilingual_lyric_translation: bool,
    pub lyric_font_size_px: u8,
    pub smart_auto_adapt: bool,
    pub gyro_stabilization: bool,
}

impl Default for AvSettings {
    fn default() -> Self {
        Self {
            hdr_ui_dim_120nit: true,
            sdr_gamma_fix_on_hdr: false,
            audio_device: "auto".to_string(),
            hdmi_passthrough: true,
            exclusive_bit_perfect: false,
            replay_gain: true,
            subtitle_font_preset: "default".to_string(),
            subtitle_font_size_px: 20,
            subtitle_font_weight: 500,
            subtitle_color_hex: "#F8FAFC".to_string(),
            subtitle_stroke: true,
            auto_load_sibling_fonts: true,
            ass_override_default: false,
            show_bilingual_lyric_translation: true,
            lyric_font_size_px: 22,
            smart_auto_adapt: true,
            gyro_stabilization: false,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct AssociationSettings {
    pub keep_on_startup: bool,
    pub explorer_context_menu: bool,
    pub selected_extensions: Vec<String>,
}

impl Default for AssociationSettings {
    fn default() -> Self {
        Self {
            // Portable build never silently hijacks OS registry on first launch.
            keep_on_startup: false,
            explorer_context_menu: false,
            selected_extensions: FORMAT_CATALOG
                .iter()
                .filter(|f| f.recommended_default)
                .map(|f| f.ext.to_string())
                .collect(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct AdvancedSettings {
    pub decode_strategy: DecodeStrategy,
    pub gpu_preference: GpuPreference,
    pub debug_logging: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct Settings {
    pub general: GeneralSettings,
    pub playback: PlaybackSettings,
    pub av: AvSettings,
    pub keymap_preset: KeymapPreset,
    pub associations: AssociationSettings,
    pub advanced: AdvancedSettings,
}

impl Settings {
    pub fn load_or_default(path: &Path) -> Self {
        let Ok(raw) = fs::read_to_string(path) else {
            return Self::default();
        };
        let mut parsed: Self = match toml::from_str(&raw) {
            Ok(s) => s,
            Err(err) => {
                tracing::warn!(
                    "Failed to parse config ({}): {err}; backing up corrupt file",
                    path.display()
                );
                let bak = path.with_extension("toml.bak");
                let _ = fs::copy(path, bak);
                Self::default()
            }
        };
        parsed.playback.volume_percent = parsed.playback.volume_percent.min(100);
        parsed.playback.seek_forward_secs = parsed.playback.seek_forward_secs.clamp(1, 300);
        parsed.playback.seek_backward_secs = parsed.playback.seek_backward_secs.clamp(1, 300);
        parsed
    }

    pub fn save_atomic(&self, path: &Path) -> Result<()> {
        let mut sanitized = self.clone();
        sanitized.playback.volume_percent = sanitized.playback.volume_percent.min(100);
        sanitized.playback.seek_forward_secs = sanitized.playback.seek_forward_secs.clamp(1, 300);
        sanitized.playback.seek_backward_secs = sanitized.playback.seek_backward_secs.clamp(1, 300);
        let serialized = toml::to_string_pretty(&sanitized)?;
        atomic_write_bytes(path, serialized.as_bytes())
    }
}

/// Compute target physical client `(width, height)` on media open/switch with 0px black-bar proportional clamping.
/// - Oversized 4K/8K videos are proportionally capped to `85%` of `work_max_cw × work_max_ch` so the window never overflows or swallows the whole desktop.
/// - Small or vertical clips narrower than `480×270` logical dp are proportionally upscaled to preserve exact aspect ratio.
#[allow(clippy::too_many_arguments)]
pub fn compute_auto_video_client_px(
    mode: OpenWindowBehavior,
    video_w: u32,
    video_h: u32,
    cur_cw: i32,
    work_max_cw: i32,
    work_max_ch: i32,
    dpi_scale: f32,
) -> Option<(i32, i32)> {
    if mode == OpenWindowBehavior::KeepWindow || video_w < 64 || video_h < 64 {
        return None;
    }
    let scale = if dpi_scale.is_finite() {
        dpi_scale.clamp(1.0, 4.0) as f64
    } else {
        1.0
    };
    let min_w = (480.0 * scale).round();
    let min_h = (270.0 * scale).round();
    let max_w = ((work_max_cw as f64) * 0.85).round().max(min_w);
    let max_h = ((work_max_ch as f64) * 0.85).round().max(min_h);

    let vw = f64::from(video_w);
    let vh = f64::from(video_h);
    let aspect = (vw / vh).clamp(0.15, 6.0);

    let (mut w, mut h) = match mode {
        OpenWindowBehavior::FitVideo => (vw, vh),
        OpenWindowBehavior::FitAspect => {
            let base_w = (cur_cw as f64).clamp(min_w, max_w);
            (base_w, base_w / aspect)
        }
        OpenWindowBehavior::KeepWindow => unreachable!(),
    };

    if w < min_w || h < min_h {
        let up = (min_w / w).max(min_h / h);
        w *= up;
        h *= up;
    }
    if w > max_w || h > max_h {
        let down = (max_w / w).min(max_h / h);
        w *= down;
        h *= down;
    }

    Some((
        w.round().clamp(min_w, max_w) as i32,
        h.round().clamp(min_h, max_h) as i32,
    ))
}

/// Compute target physical client `(width, height, hit_screen_ceiling)` for explicit `0.5x / 1.0x / 1.5x / 2.0x` preset clicks.
/// Explicit manual scaling allows up to `94%` of monitor work area while preserving exact video aspect ratio.
pub fn compute_manual_scaled_client_px(
    factor: f32,
    video_w: u32,
    video_h: u32,
    work_max_cw: i32,
    work_max_ch: i32,
    dpi_scale: f32,
) -> (i32, i32, bool) {
    let scale = if dpi_scale.is_finite() {
        dpi_scale.clamp(1.0, 4.0) as f64
    } else {
        1.0
    };
    let factor = if factor.is_finite() && factor > 0.0 {
        f64::from(factor)
    } else {
        1.0
    };
    let min_w = (420.0 * scale).round();
    let min_h = (236.0 * scale).round();
    let max_w = ((work_max_cw as f64) * 0.94).round().max(min_w);
    let max_h = ((work_max_ch as f64) * 0.94).round().max(min_h);

    let (base_w, base_h) = if video_w >= 64 && video_h >= 64 {
        (f64::from(video_w), f64::from(video_h))
    } else {
        (1152.0 * scale, 648.0 * scale)
    };

    let mut w = base_w * factor;
    let mut h = base_h * factor;
    let mut clamped_ceiling = false;

    if w < min_w || h < min_h {
        let up = (min_w / w).max(min_h / h);
        w *= up;
        h *= up;
    }
    if w > max_w || h > max_h {
        let down = (max_w / w).min(max_h / h);
        w *= down;
        h *= down;
        clamped_ceiling = true;
    }

    (
        w.round().clamp(min_w, max_w) as i32,
        h.round().clamp(min_h, max_h) as i32,
        clamped_ceiling,
    )
}

/// Compute adaptive default logical window size `(width, height)` for a monitor's logical work area.
/// - Targets exact `16:9` cinema ratio sized to ~64% of logical work height (`504..=810` dp),
///   clamped to `<= 80%` width and `<= 82%` height, with a `768×432` floor.
/// - Snaps height to multiples of `18` so `width = height * 16 / 9` is an exact integer multiple of `32`.
pub fn compute_default_window_logical_size(work_w: f32, work_h: f32) -> (f32, f32) {
    let ww = if work_w.is_finite() && work_w >= 640.0 {
        work_w
    } else {
        1920.0
    };
    let wh = if work_h.is_finite() && work_h >= 400.0 {
        work_h
    } else {
        1032.0
    };

    let mut h = (wh * 0.64).clamp(504.0, 810.0);
    let w = h * (16.0 / 9.0);

    let max_w = (ww * 0.80).max(768.0);
    let max_h = (wh * 0.82).max(432.0);
    if w > max_w || h > max_h {
        let down = (max_w / w).min(max_h / h);
        h *= down;
    }

    // Snap height to nearest 18dp step (min 432dp -> 768x432) so 16:9 width is exact integer multiple of 32dp.
    let snapped_h = ((h / 18.0).round() * 18.0).clamp(432.0, 810.0);
    let snapped_w = (snapped_h * (16.0 / 9.0)).round();
    if snapped_w > max_w || snapped_h > max_h {
        let floored_h = ((h / 18.0).floor() * 18.0).clamp(432.0, 810.0);
        return ((floored_h * (16.0 / 9.0)).round(), floored_h);
    }
    (snapped_w, snapped_h)
}
