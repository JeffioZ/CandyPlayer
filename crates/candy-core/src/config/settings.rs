//! Audited factory defaults (`Settings::default()`) and atomic `config.toml` persistence.

use crate::associations::FORMAT_CATALOG;
use crate::config::keymaps::KeymapPreset;
use crate::config::{atomic_write_bytes, load_toml_or_backup_default};
use crate::state::{OsdStyle, PinMode};
use anyhow::Result;
use serde::{Deserialize, Serialize};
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
    for var in ["LC_ALL", "LC_MESSAGES", "LANG", "LC_CTYPE"] {
        if let Ok(val) = std::env::var(var) {
            let trimmed = val.trim();
            if !trimmed.is_empty() && !trimmed.eq_ignore_ascii_case("C") && !trimmed.eq_ignore_ascii_case("POSIX") {
                return trimmed.split('.').next().unwrap_or(trimmed).to_string();
            }
        }
    }
    "en-US".to_string()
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
    #[serde(default)]
    pub saved_window_pos_px: Option<(i32, i32)>,
    pub saved_window_maximized: bool,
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
            saved_window_pos_px: None,
            saved_window_maximized: false,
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
        return PathBuf::from(profile).join("Pictures").join("CandyPlayer");
    }
    #[cfg(not(target_os = "windows"))]
    if let Ok(home) = std::env::var("HOME") {
        return PathBuf::from(home).join("Pictures").join("CandyPlayer");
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
            sdr_gamma_fix_on_hdr: true,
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
    fn sanitize(&mut self) {
        self.playback.volume_percent = self.playback.volume_percent.min(100);
        self.playback.seek_forward_secs = self.playback.seek_forward_secs.clamp(1, 300);
        self.playback.seek_backward_secs = self.playback.seek_backward_secs.clamp(1, 300);
        self.playback.hold_right_speed = if self.playback.hold_right_speed.is_finite() {
            self.playback.hold_right_speed.clamp(0.5, 8.0)
        } else {
            2.0
        };
        self.av.subtitle_font_size_px = self.av.subtitle_font_size_px.clamp(10, 96);
        self.av.lyric_font_size_px = self.av.lyric_font_size_px.clamp(10, 96);
    }

    pub fn load_or_default(path: &Path) -> Self {
        let mut parsed: Self = load_toml_or_backup_default(path, "config");
        parsed.sanitize();
        parsed
    }

    pub fn save_atomic(&self, path: &Path) -> Result<()> {
        let mut sanitized = self.clone();
        sanitized.sanitize();
        let serialized = toml::to_string_pretty(&sanitized)?;
        atomic_write_bytes(path, serialized.as_bytes())
    }
}

fn clamp_proportional_px(
    mut w: f64,
    mut h: f64,
    min_w: f64,
    min_h: f64,
    max_w: f64,
    max_h: f64,
) -> (i32, i32, bool) {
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

#[inline]
fn clean_dpi_scale(dpi_scale: f32) -> f64 {
    if dpi_scale.is_finite() {
        f64::from(dpi_scale.clamp(1.0, 4.0))
    } else {
        1.0
    }
}

/// Compute target physical client `(width, height)` on media open/switch with 0px black-bar proportional clamping.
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
    let scale = clean_dpi_scale(dpi_scale);
    let min_w = (480.0 * scale).round();
    let min_h = (270.0 * scale).round();
    let max_w = (f64::from(work_max_cw) * 0.85).round().max(min_w);
    let max_h = (f64::from(work_max_ch) * 0.85).round().max(min_h);

    let (vw, vh) = (f64::from(video_w), f64::from(video_h));
    let aspect = (vw / vh).clamp(0.15, 6.0);
    let (w, h) = match mode {
        OpenWindowBehavior::FitVideo => (vw, vh),
        OpenWindowBehavior::FitAspect => {
            let base_w = f64::from(cur_cw).clamp(min_w, max_w);
            (base_w, base_w / aspect)
        }
        OpenWindowBehavior::KeepWindow => unreachable!(),
    };
    let (rw, rh, _) = clamp_proportional_px(w, h, min_w, min_h, max_w, max_h);
    Some((rw, rh))
}

/// Compute target physical client `(width, height, hit_screen_ceiling)` for explicit `0.5x / 1.0x / 1.5x / 2.0x` preset clicks.
pub fn compute_manual_scaled_client_px(
    factor: f32,
    video_w: u32,
    video_h: u32,
    work_max_cw: i32,
    work_max_ch: i32,
    dpi_scale: f32,
) -> (i32, i32, bool) {
    let scale = clean_dpi_scale(dpi_scale);
    let factor = if factor.is_finite() && factor > 0.0 {
        f64::from(factor)
    } else {
        1.0
    };
    let min_w = (420.0 * scale).round();
    let min_h = (236.0 * scale).round();
    let max_w = (f64::from(work_max_cw) * 0.94).round().max(min_w);
    let max_h = (f64::from(work_max_ch) * 0.94).round().max(min_h);

    let (base_w, base_h) = if video_w >= 64 && video_h >= 64 {
        (f64::from(video_w), f64::from(video_h))
    } else {
        (1152.0 * scale, 648.0 * scale)
    };
    clamp_proportional_px(base_w * factor, base_h * factor, min_w, min_h, max_w, max_h)
}

/// Compute adaptive default logical window size `(width, height)` for a monitor's logical work area.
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
        h *= (max_w / w).min(max_h / h);
    }

    let snapped_h = ((h / 18.0).round() * 18.0).clamp(432.0, 810.0);
    let snapped_w = (snapped_h * (16.0 / 9.0)).round();
    if snapped_w > max_w || snapped_h > max_h {
        let floored_h = ((h / 18.0).floor() * 18.0).clamp(432.0, 810.0);
        return ((floored_h * (16.0 / 9.0)).round(), floored_h);
    }
    (snapped_w, snapped_h)
}

/// Logical work area of a connected display (matching GPUI `PlatformDisplay::visible_bounds()`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LogicalWorkArea {
    pub left: f32,
    pub top: f32,
    pub width: f32,
    pub height: f32,
    pub is_primary: bool,
}

/// Safe, clamped startup window geometry guaranteed to sit 100% inside a connected monitor's work area.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RestoredWindowGeometry {
    pub monitor_index: Option<usize>,
    pub left: f32,
    pub top: f32,
    pub width: f32,
    pub height: f32,
    pub centered: bool,
    pub clamped: bool,
    pub restore_maximized: bool,
}

/// Fit a requested logical window size `(req_w, req_h)` strictly within `(work_w, work_h)`,
/// preserving aspect ratio when shrinking an oversized window (e.g. after unplugging a 4K display).
fn clamp_logical_size_to_work_area(req_w: f32, req_h: f32, work_w: f32, work_h: f32) -> (f32, f32) {
    let max_w = work_w.max(320.0);
    let max_h = work_h.max(200.0);
    let min_w = 480.0_f32.min(max_w);
    let min_h = 270.0_f32.min(max_h);
    let mut w = req_w.clamp(min_w, 3840.0);
    let mut h = req_h.clamp(min_h, 2160.0);
    if w > max_w || h > max_h {
        let scale = (max_w / w).min(max_h / h);
        w = (w * scale).round().clamp(min_w, max_w);
        h = (h * scale).round().clamp(min_h, max_h);
    }
    (w, h)
}

/// Resolve startup window bounds from persisted `GeneralSettings` against currently connected displays.
///
/// Guarantees:
/// - The resolved `(width, height)` never exceeds the chosen monitor's logical work area.
/// - All four edges `[left, left + width]` × `[top, top + height]` sit strictly inside that monitor's work area.
/// - If the previously saved monitor was unplugged (saved center outside all monitors and <50% area visible),
///   falls back cleanly to centered placement on the primary monitor.
pub fn resolve_restored_window_geometry(
    general: &GeneralSettings,
    monitors: &[LogicalWorkArea],
) -> RestoredWindowGeometry {
    let primary_idx = monitors
        .iter()
        .position(|m| m.is_primary)
        .or_else(|| (!monitors.is_empty()).then_some(0));

    let Some(p_idx) = primary_idx else {
        let (w, h) = (1152.0, 648.0);
        return RestoredWindowGeometry {
            monitor_index: None,
            left: 0.0,
            top: 0.0,
            width: w,
            height: h,
            centered: true,
            clamped: false,
            restore_maximized: false,
        };
    };

    let primary = monitors[p_idx];
    let (def_w, def_h) = compute_default_window_logical_size(primary.width, primary.height);
    let (def_w, def_h) = clamp_logical_size_to_work_area(def_w, def_h, primary.width, primary.height);

    if !general.remember_window_geometry {
        return RestoredWindowGeometry {
            monitor_index: Some(p_idx),
            left: (primary.left + (primary.width - def_w) * 0.5).round(),
            top: (primary.top + (primary.height - def_h) * 0.5).round(),
            width: def_w,
            height: def_h,
            centered: true,
            clamped: false,
            restore_maximized: false,
        };
    }

    let has_saved_size = general.saved_window_size.0 >= 480 && general.saved_window_size.1 >= 270;
    let req_w = if has_saved_size {
        general.saved_window_size.0.clamp(480, 3840) as f32
    } else {
        def_w
    };
    let req_h = if has_saved_size {
        general.saved_window_size.1.clamp(270, 2160) as f32
    } else {
        def_h
    };
    let restore_maximized = general.saved_window_maximized;

    if let Some((sx, sy)) = general.saved_window_pos {
        let sx_f = sx as f32;
        let sy_f = sy as f32;
        let cx = sx_f + req_w * 0.5;
        let cy = sy_f + req_h * 0.5;
        let saved_area = (req_w * req_h).max(1.0);

        // Pick the connected monitor that contains the saved window's center (preferred),
        // or overlaps at least 50% of its area.
        let mut best: Option<(usize, bool, f32)> = None;
        for (idx, m) in monitors.iter().enumerate() {
            if !m.width.is_finite() || !m.height.is_finite() || m.width <= 0.0 || m.height <= 0.0 {
                continue;
            }
            let mr = m.left + m.width;
            let mb = m.top + m.height;
            let ov_w = ((sx_f + req_w).min(mr) - sx_f.max(m.left)).max(0.0);
            let ov_h = ((sy_f + req_h).min(mb) - sy_f.max(m.top)).max(0.0);
            let ov_area = ov_w * ov_h;
            let center_inside = cx >= m.left && cx <= mr && cy >= m.top && cy <= mb;
            let half_visible = ov_area >= saved_area * 0.5 && ov_w >= 200.0 && ov_h >= 120.0;
            if center_inside || half_visible {
                let better = match best {
                    None => true,
                    Some((_, best_center, best_area)) => {
                        (center_inside && !best_center)
                            || (center_inside == best_center && ov_area > best_area)
                    }
                };
                if better {
                    best = Some((idx, center_inside, ov_area));
                }
            }
        }

        if let Some((m_idx, _, _)) = best {
            let m = monitors[m_idx];
            let (w, h) = clamp_logical_size_to_work_area(req_w, req_h, m.width, m.height);
            let max_left = (m.left + m.width - w).max(m.left);
            let max_top = (m.top + m.height - h).max(m.top);
            let left = sx_f.clamp(m.left, max_left).round();
            let top = sy_f.clamp(m.top, max_top).round();
            let clamped = (left - sx_f).abs() > 1.0
                || (top - sy_f).abs() > 1.0
                || (w - req_w).abs() > 1.0
                || (h - req_h).abs() > 1.0;
            return RestoredWindowGeometry {
                monitor_index: Some(m_idx),
                left,
                top,
                width: w,
                height: h,
                centered: false,
                clamped,
                restore_maximized,
            };
        }

        // Saved monitor was unplugged (or window sat mostly off-screen): rescue onto primary monitor centered.
        let (w, h) = if req_w > primary.width || req_h > primary.height {
            (def_w, def_h)
        } else {
            clamp_logical_size_to_work_area(req_w, req_h, primary.width, primary.height)
        };
        return RestoredWindowGeometry {
            monitor_index: Some(p_idx),
            left: (primary.left + (primary.width - w) * 0.5).round(),
            top: (primary.top + (primary.height - h) * 0.5).round(),
            width: w,
            height: h,
            centered: true,
            clamped: true,
            restore_maximized,
        };
    }

    // No saved position yet: center clamped size on primary monitor.
    let (w, h) = clamp_logical_size_to_work_area(req_w, req_h, primary.width, primary.height);
    let clamped = (w - req_w).abs() > 1.0 || (h - req_h).abs() > 1.0;
    RestoredWindowGeometry {
        monitor_index: Some(p_idx),
        left: (primary.left + (primary.width - w) * 0.5).round(),
        top: (primary.top + (primary.height - h) * 0.5).round(),
        width: w,
        height: h,
        centered: true,
        clamped,
        restore_maximized,
    }
}
