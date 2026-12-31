//! Isomorphic cross-platform shortcut system (PotPlayer / IINA / VLC) with O(1) lookup & conflict detection.

use crate::config::{atomic_write_bytes, load_toml_or_backup_default};
use anyhow::Result;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashMap, HashSet};
use std::path::Path;
use std::sync::OnceLock;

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

macro_rules! shortcut_specs {
    ($(($action:ident, $id:literal, $zh:literal, $pot:literal, $iina:literal, $vlc:expr)),* $(,)?) => {
        /// Canonical ordered action manifest: identical set and order across PotPlayer / IINA / VLC.
        pub const SHORTCUT_ACTIONS: &[ShortcutSpec] = &[
            $(ShortcutSpec {
                action: ShortcutAction::$action,
                id: $id,
                label_zh: $zh,
                potplayer_default: $pot,
                iina_default: $iina,
                vlc_override: $vlc,
            },)*
        ];
    };
}

shortcut_specs! {
    (PlayPause, "play", "播放 / 暂停", "Space", "Space", Some("Space")),
    (PrevItem, "prev", "上一个", "PageUp", "Cmd+Left", Some("P")),
    (NextItem, "next", "下一个", "PageDown", "Cmd+Right", Some("N")),
    (SeekBack5s, "seek-back", "快退 5 秒", "Left", "Left", Some("Left")),
    (SeekForward5s, "seek-fwd", "快进 5 秒", "Right", "Right", Some("Right")),
    (VolumeUp, "vol-up", "音量增加", "Up", "Up", Some("Up")),
    (VolumeDown, "vol-dn", "音量减小", "Down", "Down", Some("Down")),
    (ToggleMute, "mute", "静音切换", "M", "M", Some("M")),
    (Fullscreen, "fullscreen", "全屏切换", "Enter", "Cmd+F", Some("F")),
    (FullscreenNextMonitor, "fs-monitor", "全屏到其他显示器", "Ctrl+Enter", "Cmd+Shift+F", None),
    (WindowScale05x, "scale-05", "窗口尺寸 0.5x", "1", "Cmd+0", None),
    (WindowScale10x, "scale-10", "窗口尺寸 1.0x", "2", "Cmd+1", None),
    (WindowScale15x, "scale-15", "窗口尺寸 1.5x", "3", "Cmd+2", None),
    (WindowScale20x, "scale-20", "窗口尺寸 2.0x", "4", "Cmd+3", None),
    (FrameStepForward, "frame-fwd", "下一帧", "F", ".", Some("E")),
    (FrameStepBackward, "frame-back", "上一帧", "D", ",", Some("Shift+E")),
    (SpeedUp, "speed-up", "倍速 +0.1x", "C", "]", Some("+")),
    (SpeedDown, "speed-dn", "倍速 -0.1x", "X", "[", Some("-")),
    (SpeedReset, "speed-rst", "倍速重置 1.0x", "Z", "\\", Some("=")),
    (AudioPanel, "audio-trk", "音轨面板", "Alt+A", "A", Some("B")),
    (SubtitlePanel, "sub-trk", "字幕面板", "Alt+H", "S", Some("V")),
    (VideoPanel, "video-tune", "画面调校面板", "Q", "Cmd+E", None),
    (PlaylistToggle, "playlist", "播放列表", "L", "P", Some("Ctrl+L")),
    (QuickSearch, "search", "搜索已添加资源", "Ctrl+K", "Cmd+K", None),
    (TogglePin, "pin", "窗口置顶", "Ctrl+T", "Cmd+T", None),
    (ScreenshotWithSub, "shot", "视频截图（含字幕）", "Ctrl+E", "Cmd+S", Some("Shift+S")),
    (ScreenshotNoSub, "shot-raw", "视频截图（无字幕）", "Ctrl+Alt+E", "Cmd+Shift+S", None),
    (SaveContactSheet, "shot-grid", "保存缩略图", "Alt+S", "Alt+S", None),
    (MiniAudioMode, "mini-audio", "音频迷你模式", "Ctrl+M", "Cmd+Shift+M", None),
    (SpecsPanel, "specs", "规格 / MediaInfo", "Tab", "Tab", None),
    (ToggleHwdec, "hwdec", "硬解 / 软解快切", "Ctrl+H", "Ctrl+H", None),
    (Preferences, "settings", "偏好设置", "Ctrl+,", "Cmd+,", Some("Ctrl+P")),
    (BossKey, "boss", "老板键（需开启）", "Alt+B", "Alt+B", None),
}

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

    #[inline]
    fn idx(self) -> usize {
        match self {
            Self::PotPlayer => 0,
            Self::Iina => 1,
            Self::Vlc => 2,
        }
    }
}

struct PresetLookupCache {
    by_chord: [HashMap<String, ShortcutSpec>; 3],
}

fn default_preset_cache() -> &'static PresetLookupCache {
    static CACHE: OnceLock<PresetLookupCache> = OnceLock::new();
    CACHE.get_or_init(|| {
        let empty = KeymapTable::default();
        let build = |preset: KeymapPreset| {
            let mut map = HashMap::with_capacity(SHORTCUT_ACTIONS.len());
            for (spec, bound) in empty.resolve_all(preset) {
                let norm = normalize_chord(&bound);
                if !norm.is_empty() {
                    map.entry(norm).or_insert(spec);
                }
            }
            map
        };
        PresetLookupCache {
            by_chord: [
                build(KeymapPreset::PotPlayer),
                build(KeymapPreset::Iina),
                build(KeymapPreset::Vlc),
            ],
        }
    })
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Default)]
pub struct KeymapTable {
    pub custom_overrides: BTreeMap<String, String>,
}

impl KeymapTable {
    pub fn load_or_default(path: &Path) -> Self {
        load_toml_or_backup_default(path, "keymaps")
    }

    pub fn save_atomic(&self, path: &Path) -> Result<()> {
        let raw = toml::to_string_pretty(self)?;
        atomic_write_bytes(path, raw.as_bytes())
    }

    /// Resolve effective bindings in canonical order with collision-free base inheritance for VLC.
    pub fn resolve_all(&self, preset: KeymapPreset) -> Vec<(ShortcutSpec, String)> {
        let mut occupied: HashSet<String> = HashSet::with_capacity(SHORTCUT_ACTIONS.len());
        if preset == KeymapPreset::Vlc {
            for custom in self.custom_overrides.values() {
                let norm = normalize_chord(custom);
                if !norm.is_empty() {
                    occupied.insert(norm);
                }
            }
            for spec in SHORTCUT_ACTIONS {
                if !self.custom_overrides.contains_key(spec.id)
                    && let Some(vlc_key) = spec.vlc_override
                {
                    occupied.insert(normalize_chord(vlc_key));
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
        if self.custom_overrides.is_empty() {
            return default_preset_cache().by_chord[preset.idx()]
                .get(&norm)
                .filter(|spec| spec.action != target_action)
                .map(|spec| spec.label_zh);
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

    /// Resolve a pressed normalized chord into its bound `ShortcutAction` under `preset` in O(1) for default tables.
    pub fn lookup_action(&self, preset: KeymapPreset, chord: &str) -> Option<ShortcutAction> {
        let norm = normalize_chord(chord);
        if norm.is_empty() {
            return None;
        }
        if self.custom_overrides.is_empty() {
            return default_preset_cache().by_chord[preset.idx()]
                .get(&norm)
                .map(|spec| spec.action);
        }
        // Check custom overrides first, then fallback to default cache if not overridden/collided.
        for spec in SHORTCUT_ACTIONS {
            if let Some(custom) = self.custom_overrides.get(spec.id)
                && normalize_chord(custom) == norm
            {
                return Some(spec.action);
            }
        }
        if preset != KeymapPreset::Vlc {
            return default_preset_cache().by_chord[preset.idx()]
                .get(&norm)
                .filter(|spec| !self.custom_overrides.contains_key(spec.id))
                .map(|spec| spec.action);
        }
        self.resolve_all(preset)
            .into_iter()
            .find(|(_, bound)| normalize_chord(bound) == norm)
            .map(|(spec, _)| spec.action)
    }

    pub fn unbind_custom(&mut self, action_id: &str) {
        self.custom_overrides
            .insert(action_id.to_string(), String::new());
    }

    pub fn reset_all(&mut self) {
        self.custom_overrides.clear();
    }
}

pub fn normalize_chord(chord: &str) -> String {
    if chord == " " {
        return "space".to_string();
    }
    let trimmed = chord.trim();
    if trimmed.is_empty() {
        return String::new();
    }
    if trimmed == "+" {
        return "+".to_string();
    }

    // Fast path: single ASCII token with no modifiers or symbols (e.g. "Space", "Right", "M")
    if !trimmed.contains(['+', '⌘', '⌥', '⇧', ' ']) {
        let low = trimmed.to_ascii_lowercase();
        return match low.as_str() {
            "ctrl" | "control" | "alt" | "option" | "shift" | "cmd" | "super" | "meta"
            | "platform" => String::new(),
            "return" => "enter".to_string(),
            "esc" => "escape".to_string(),
            "spacebar" => "space".to_string(),
            _ => low,
        };
    }

    // Expand compact macOS glyph chords like "⌘F" or "⌘⇧S" into "+"-delimited tokens.
    let expanded = if trimmed.contains(['⌘', '⌥', '⇧']) {
        let mut s = String::with_capacity(trimmed.len() + 12);
        for ch in trimmed.chars() {
            match ch {
                '⌘' => s.push_str("Cmd+"),
                '⌥' => s.push_str("Alt+"),
                '⇧' => s.push_str("Shift+"),
                other => s.push(other),
            }
        }
        std::borrow::Cow::Owned(s)
    } else {
        std::borrow::Cow::Borrowed(trimmed)
    };

    let mut ctrl = false;
    let mut alt = false;
    let mut shift = false;
    let mut cmd = false;
    let mut key = String::new();
    let mut empty_segments = 0usize;

    for raw_part in expanded.split('+') {
        if raw_part == " " {
            if !key.is_empty() {
                return String::new();
            }
            key = "space".to_string();
            continue;
        }
        let part = raw_part.trim();
        if part.is_empty() {
            empty_segments += 1;
            continue;
        }
        let low = part.to_ascii_lowercase();
        match low.as_str() {
            "ctrl" | "control" => ctrl = true,
            "alt" | "option" => alt = true,
            "shift" => shift = true,
            "cmd" | "super" | "meta" | "platform" => cmd = true,
            "return" => {
                if !key.is_empty() {
                    return String::new();
                }
                key = "enter".to_string();
            }
            "esc" => {
                if !key.is_empty() {
                    return String::new();
                }
                key = "escape".to_string();
            }
            "spacebar" => {
                if !key.is_empty() {
                    return String::new();
                }
                key = "space".to_string();
            }
            _ => {
                if !key.is_empty() {
                    return String::new();
                }
                key = low;
            }
        }
    }

    // "Ctrl++" splits as ["Ctrl", "", ""] -> 2 empty segments means literal "+" key;
    // dangling "Ctrl+" splits as ["Ctrl", ""] -> 1 empty segment -> invalid.
    if key.is_empty() {
        if empty_segments >= 2 && expanded.ends_with("++") {
            key = "+".to_string();
        } else {
            return String::new();
        }
    }

    let mut out = String::with_capacity(key.len() + 20);
    if ctrl {
        out.push_str("ctrl+");
    }
    if cmd {
        out.push_str("cmd+");
    }
    if alt {
        out.push_str("alt+");
    }
    if shift {
        out.push_str("shift+");
    }
    out.push_str(&key);
    out
}
