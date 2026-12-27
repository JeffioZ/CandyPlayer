//! Isomorphic cross-platform shortcut system (PotPlayer / IINA / VLC) with conflict detection.

use crate::config::atomic_write_bytes;
use anyhow::Result;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::fs;
use std::path::Path;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub enum ShortcutAction {
    PlayPause,
    PrevItem,
    NextItem,
    SeekBack5s,
    SeekForward5s,
    VolumeUp,
    VolumeDown,
    ToggleMute,
    Fullscreen,
    FullscreenNextMonitor,
    WindowScale05x,
    WindowScale10x,
    WindowScale15x,
    WindowScale20x,
    FrameStepForward,
    FrameStepBackward,
    SpeedUp,
    SpeedDown,
    SpeedReset,
    AudioPanel,
    SubtitlePanel,
    VideoPanel,
    PlaylistToggle,
    QuickSearch,
    TogglePin,
    ScreenshotWithSub,
    ScreenshotNoSub,
    SaveContactSheet,
    MiniAudioMode,
    SpecsPanel,
    ToggleHwdec,
    Preferences,
    BossKey,
}

#[derive(Debug, Clone, Copy)]
pub struct ShortcutSpec {
    pub action: ShortcutAction,
    pub id: &'static str,
    pub label_zh: &'static str,
    pub potplayer_default: &'static str,
    pub iina_default: &'static str,
    pub vlc_override: Option<&'static str>,
}

/// Canonical ordered action manifest: identical set and order across PotPlayer / IINA / VLC.
pub const SHORTCUT_ACTIONS: &[ShortcutSpec] = &[
    ShortcutSpec { action: ShortcutAction::PlayPause, id: "play", label_zh: "播放 / 暂停", potplayer_default: "Space", iina_default: "Space", vlc_override: Some("Space") },
    ShortcutSpec { action: ShortcutAction::PrevItem, id: "prev", label_zh: "上一个", potplayer_default: "PageUp", iina_default: "Cmd+Left", vlc_override: Some("P") },
    ShortcutSpec { action: ShortcutAction::NextItem, id: "next", label_zh: "下一个", potplayer_default: "PageDown", iina_default: "Cmd+Right", vlc_override: Some("N") },
    ShortcutSpec { action: ShortcutAction::SeekBack5s, id: "seek-back", label_zh: "快退 5 秒", potplayer_default: "Left", iina_default: "Left", vlc_override: Some("Left") },
    ShortcutSpec { action: ShortcutAction::SeekForward5s, id: "seek-fwd", label_zh: "快进 5 秒", potplayer_default: "Right", iina_default: "Right", vlc_override: Some("Right") },
    ShortcutSpec { action: ShortcutAction::VolumeUp, id: "vol-up", label_zh: "音量增加", potplayer_default: "Up", iina_default: "Up", vlc_override: Some("Up") },
    ShortcutSpec { action: ShortcutAction::VolumeDown, id: "vol-dn", label_zh: "音量减小", potplayer_default: "Down", iina_default: "Down", vlc_override: Some("Down") },
    ShortcutSpec { action: ShortcutAction::ToggleMute, id: "mute", label_zh: "静音切换", potplayer_default: "M", iina_default: "M", vlc_override: Some("M") },
    ShortcutSpec { action: ShortcutAction::Fullscreen, id: "fullscreen", label_zh: "全屏切换", potplayer_default: "Enter", iina_default: "Cmd+F", vlc_override: Some("F") },
    ShortcutSpec { action: ShortcutAction::FullscreenNextMonitor, id: "fs-monitor", label_zh: "全屏到其他显示器", potplayer_default: "Ctrl+Enter", iina_default: "Cmd+Shift+F", vlc_override: None },
    ShortcutSpec { action: ShortcutAction::WindowScale05x, id: "scale-05", label_zh: "窗口尺寸 0.5x", potplayer_default: "1", iina_default: "Cmd+0", vlc_override: None },
    ShortcutSpec { action: ShortcutAction::WindowScale10x, id: "scale-10", label_zh: "窗口尺寸 1.0x", potplayer_default: "2", iina_default: "Cmd+1", vlc_override: None },
    ShortcutSpec { action: ShortcutAction::WindowScale15x, id: "scale-15", label_zh: "窗口尺寸 1.5x", potplayer_default: "3", iina_default: "Cmd+2", vlc_override: None },
    ShortcutSpec { action: ShortcutAction::WindowScale20x, id: "scale-20", label_zh: "窗口尺寸 2.0x", potplayer_default: "4", iina_default: "Cmd+3", vlc_override: None },
    ShortcutSpec { action: ShortcutAction::FrameStepForward, id: "frame-fwd", label_zh: "下一帧", potplayer_default: "F", iina_default: ".", vlc_override: Some("E") },
    ShortcutSpec { action: ShortcutAction::FrameStepBackward, id: "frame-back", label_zh: "上一帧", potplayer_default: "D", iina_default: ",", vlc_override: Some("Shift+E") },
    ShortcutSpec { action: ShortcutAction::SpeedUp, id: "speed-up", label_zh: "倍速 +0.1x", potplayer_default: "C", iina_default: "]", vlc_override: Some("+") },
    ShortcutSpec { action: ShortcutAction::SpeedDown, id: "speed-dn", label_zh: "倍速 -0.1x", potplayer_default: "X", iina_default: "[", vlc_override: Some("-") },
    ShortcutSpec { action: ShortcutAction::SpeedReset, id: "speed-rst", label_zh: "倍速重置 1.0x", potplayer_default: "Z", iina_default: "\\", vlc_override: Some("=") },
    ShortcutSpec { action: ShortcutAction::AudioPanel, id: "audio-trk", label_zh: "音轨面板", potplayer_default: "Alt+A", iina_default: "A", vlc_override: Some("B") },
    ShortcutSpec { action: ShortcutAction::SubtitlePanel, id: "sub-trk", label_zh: "字幕面板", potplayer_default: "Alt+H", iina_default: "S", vlc_override: Some("V") },
    ShortcutSpec { action: ShortcutAction::VideoPanel, id: "video-tune", label_zh: "画面调校面板", potplayer_default: "Q", iina_default: "Cmd+E", vlc_override: None },
    ShortcutSpec { action: ShortcutAction::PlaylistToggle, id: "playlist", label_zh: "播放列表", potplayer_default: "L", iina_default: "P", vlc_override: Some("Ctrl+L") },
    ShortcutSpec { action: ShortcutAction::QuickSearch, id: "search", label_zh: "搜索已添加资源", potplayer_default: "Ctrl+K", iina_default: "Cmd+K", vlc_override: None },
    ShortcutSpec { action: ShortcutAction::TogglePin, id: "pin", label_zh: "窗口置顶", potplayer_default: "Ctrl+T", iina_default: "Cmd+T", vlc_override: None },
    ShortcutSpec { action: ShortcutAction::ScreenshotWithSub, id: "shot", label_zh: "视频截图（含字幕）", potplayer_default: "Ctrl+E", iina_default: "Cmd+S", vlc_override: Some("Shift+S") },
    ShortcutSpec { action: ShortcutAction::ScreenshotNoSub, id: "shot-raw", label_zh: "视频截图（无字幕）", potplayer_default: "Ctrl+Alt+E", iina_default: "Cmd+Shift+S", vlc_override: None },
    ShortcutSpec { action: ShortcutAction::SaveContactSheet, id: "shot-grid", label_zh: "保存缩略图", potplayer_default: "Alt+S", iina_default: "Alt+S", vlc_override: None },
    ShortcutSpec { action: ShortcutAction::MiniAudioMode, id: "mini-audio", label_zh: "音频迷你模式", potplayer_default: "Ctrl+M", iina_default: "Cmd+Shift+M", vlc_override: None },
    ShortcutSpec { action: ShortcutAction::SpecsPanel, id: "specs", label_zh: "规格 / MediaInfo", potplayer_default: "Tab", iina_default: "Tab", vlc_override: None },
    ShortcutSpec { action: ShortcutAction::ToggleHwdec, id: "hwdec", label_zh: "硬解 / 软解快切", potplayer_default: "Ctrl+H", iina_default: "Ctrl+H", vlc_override: None },
    ShortcutSpec { action: ShortcutAction::Preferences, id: "settings", label_zh: "偏好设置", potplayer_default: "Ctrl+,", iina_default: "Cmd+,", vlc_override: Some("Ctrl+P") },
    ShortcutSpec { action: ShortcutAction::BossKey, id: "boss", label_zh: "老板键（需开启）", potplayer_default: "Alt+B", iina_default: "Alt+B", vlc_override: None },
];

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum KeymapPreset {
    PotPlayer,
    Iina,
    Vlc,
}

impl Default for KeymapPreset {
    fn default() -> Self {
        Self::platform_default()
    }
}

impl KeymapPreset {
    pub fn platform_default() -> Self {
        if cfg!(target_os = "macos") {
            Self::Iina
        } else {
            Self::PotPlayer
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Default)]
pub struct KeymapTable {
    pub custom_overrides: BTreeMap<String, String>,
}

impl KeymapTable {
    pub fn load_or_default(path: &Path) -> Self {
        let Ok(raw) = fs::read_to_string(path) else {
            return Self::default();
        };
        match toml::from_str(&raw) {
            Ok(t) => t,
            Err(err) => {
                tracing::warn!(
                    "Failed to parse keymaps ({}): {err}; backing up corrupt file",
                    path.display()
                );
                let bak = path.with_extension("toml.bak");
                let _ = fs::copy(path, bak);
                Self::default()
            }
        }
    }

    pub fn save_atomic(&self, path: &Path) -> Result<()> {
        let raw = toml::to_string_pretty(self)?;
        atomic_write_bytes(path, raw.as_bytes())
    }

    /// Resolve effective bindings in canonical order with collision-free base inheritance for VLC.
    pub fn resolve_all(&self, preset: KeymapPreset) -> Vec<(ShortcutSpec, String)> {
        let mut occupied: Vec<String> = Vec::with_capacity(SHORTCUT_ACTIONS.len());
        for custom in self.custom_overrides.values() {
            let norm = normalize_chord(custom);
            if !norm.is_empty() {
                occupied.push(norm);
            }
        }
        if preset == KeymapPreset::Vlc {
            for spec in SHORTCUT_ACTIONS {
                if !self.custom_overrides.contains_key(spec.id)
                    && let Some(vlc_key) = spec.vlc_override
                {
                    occupied.push(normalize_chord(vlc_key));
                }
            }
        }

        SHORTCUT_ACTIONS
            .iter()
            .map(|spec| {
                let key = if let Some(custom) = self.custom_overrides.get(spec.id) {
                    custom.clone()
                } else {
                    match preset {
                        KeymapPreset::PotPlayer => spec.potplayer_default.to_string(),
                        KeymapPreset::Iina => spec.iina_default.to_string(),
                        KeymapPreset::Vlc => {
                            if let Some(v) = spec.vlc_override {
                                v.to_string()
                            } else {
                                let base = if cfg!(target_os = "macos") {
                                    spec.iina_default
                                } else {
                                    spec.potplayer_default
                                };
                                if occupied.contains(&normalize_chord(base)) {
                                    String::new()
                                } else {
                                    base.to_string()
                                }
                            }
                        }
                    }
                };
                (*spec, key)
            })
            .collect()
    }

    /// Check if `chord` conflicts with another action under `preset`. Returns conflicting action label.
    pub fn find_conflict(
        &self,
        preset: KeymapPreset,
        target_action: ShortcutAction,
        chord: &str,
    ) -> Option<&'static str> {
        let norm = normalize_chord(chord);
        if norm.is_empty() {
            return None;
        }
        self.resolve_all(preset)
            .into_iter()
            .find(|(spec, bound)| spec.action != target_action && normalize_chord(bound) == norm)
            .map(|(spec, _)| spec.label_zh)
    }

    pub fn bind_custom(&mut self, action_id: &str, chord: impl Into<String>) {
        self.custom_overrides
            .insert(action_id.to_string(), chord.into());
    }

    /// Resolve a pressed normalized chord into its bound `ShortcutAction` under `preset`.
    pub fn lookup_action(&self, preset: KeymapPreset, chord: &str) -> Option<ShortcutAction> {
        let norm = normalize_chord(chord);
        if norm.is_empty() {
            return None;
        }
        self.resolve_all(preset)
            .into_iter()
            .find(|(_, bound)| normalize_chord(bound) == norm)
            .map(|(spec, _)| spec.action)
    }

    pub fn unbind_custom(&mut self, action_id: &str) {
        self.custom_overrides.insert(action_id.to_string(), String::new());
    }

    pub fn reset_all(&mut self) {
        self.custom_overrides.clear();
    }
}

pub fn normalize_chord(chord: &str) -> String {
    let cleaned = chord
        .trim()
        .replace('⌘', "Cmd")
        .replace('⌥', "Alt")
        .replace('⇧', "Shift");
    if cleaned.is_empty() {
        return String::new();
    }
    // Preserve literal "+" key binding (e.g. VLC SpeedUp "+")
    if cleaned == "+" {
        return "+".to_string();
    }
    let mut ctrl = false;
    let mut alt = false;
    let mut shift = false;
    let mut cmd = false;
    let mut key = String::new();
    for raw_part in cleaned.split('+') {
        let part = raw_part.trim().to_ascii_lowercase();
        match part.as_str() {
            "" => {
                if key.is_empty() {
                    key = "+".to_string();
                }
            }
            "ctrl" | "control" => ctrl = true,
            "alt" | "option" => alt = true,
            "shift" => shift = true,
            "cmd" | "super" | "meta" | "platform" => cmd = true,
            "return" => key = "enter".to_string(),
            "esc" => key = "escape".to_string(),
            "spacebar" | " " => key = "space".to_string(),
            other => key = other.to_string(),
        }
    }
    if key.is_empty() {
        return String::new();
    }
    let mut parts: Vec<&str> = Vec::with_capacity(5);
    if ctrl {
        parts.push("ctrl");
    }
    if cmd {
        parts.push("cmd");
    }
    if alt {
        parts.push("alt");
    }
    if shift {
        parts.push("shift");
    }
    parts.push(&key);
    parts.join("+")
}
