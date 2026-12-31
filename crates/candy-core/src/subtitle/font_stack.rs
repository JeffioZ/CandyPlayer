//! 3-tier subtitle font stack: Western+CJK dual-font pairing, sandbox `Fonts/` directory, and PGS/ASS policies.

use crate::state::SubtitleTrackKind;
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SubtitleStyleCapabilities {
    pub can_edit_font_and_color: bool,
    pub can_toggle_ass_override: bool,
    pub can_adjust_position_scale_delay: bool,
    pub notice_zh: Option<&'static str>,
}

/// Determine which subtitle styling controls are active vs gracefully disabled (no misleading knobs on PGS bitmaps).
pub fn capabilities_for_track(kind: SubtitleTrackKind) -> SubtitleStyleCapabilities {
    match kind {
        SubtitleTrackKind::SrtOrVtt => SubtitleStyleCapabilities {
            can_edit_font_and_color: true,
            can_toggle_ass_override: false,
            can_adjust_position_scale_delay: true,
            notice_zh: None,
        },
        SubtitleTrackKind::AssOrSsa => SubtitleStyleCapabilities {
            can_edit_font_and_color: true,
            can_toggle_ass_override: true,
            can_adjust_position_scale_delay: true,
            notice_zh: None,
        },
        SubtitleTrackKind::PgsOrVobSub => SubtitleStyleCapabilities {
            can_edit_font_and_color: false,
            can_toggle_ass_override: false,
            can_adjust_position_scale_delay: true,
            notice_zh: Some("当前为图形字幕，不支持修改字体与颜色（可调位置、缩放与延迟）"),
        },
    }
}

/// Resolve Western + CJK paired font family string for `libmpv --sub-font` (prevents SimSun fallback & loose Latin kerning).
pub fn resolve_paired_font_family(preset: &str) -> String {
    match preset {
        "default" | "" => {
            if cfg!(target_os = "macos") {
                "SF Pro Text, PingFang SC".to_string()
            } else if cfg!(target_os = "windows") {
                "Segoe UI Variable, Microsoft YaHei UI".to_string()
            } else {
                "Noto Sans, Noto Sans CJK SC, sans-serif".to_string()
            }
        }
        "hei" => "Inter, Source Han Sans SC, Microsoft YaHei UI".to_string(),
        "kai" => "LXGW WenKai, Kaiti SC, KaiTi".to_string(),
        "song" => "Source Han Serif SC, Songti SC, SimSun".to_string(),
        "round" => "Hiragino Maru Gothic ProN, YouYuan, Microsoft YaHei UI".to_string(),
        "mono" => "Cascadia Code, JetBrains Mono, SF Mono, Microsoft YaHei UI".to_string(),
        custom => custom.to_string(),
    }
}

/// Locate sibling `Fonts/` or `字体/` folder for in-memory per-session `sub-fonts-dir` mounting without polluting OS fonts.
pub fn find_sandbox_fonts_dir(media_path: &Path) -> Option<PathBuf> {
    let parent = media_path.parent()?;
    for candidate_name in ["Fonts", "fonts", "FONT", "字体"] {
        let dir = parent.join(candidate_name);
        if dir.is_dir() {
            return Some(dir);
        }
    }
    None
}
