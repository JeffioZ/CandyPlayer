//! macOS system font discovery (scanning standard CoreText font directories + curated CJK defaults).

use std::collections::BTreeSet;
use std::fs;
use std::path::PathBuf;

pub fn enumerate_macos_ui_fonts() -> Vec<String> {
    let mut set = BTreeSet::new();
    for base in [
        "SF Pro Text",
        "SF Pro Display",
        "PingFang SC",
        "PingFang TC",
        "Hiragino Sans",
        "Helvetica Neue",
    ] {
        set.insert(base.to_string());
    }

    let mut dirs = vec![
        PathBuf::from("/System/Library/Fonts"),
        PathBuf::from("/System/Library/Fonts/Supplemental"),
        PathBuf::from("/Library/Fonts"),
    ];
    if let Some(home) = std::env::var_os("HOME") {
        dirs.push(PathBuf::from(home).join("Library/Fonts"));
    }

    for dir in dirs {
        let Ok(entries) = fs::read_dir(&dir) else {
            continue;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            let Some(ext) = path.extension().and_then(|e| e.to_str()) else {
                continue;
            };
            if !matches!(
                ext.to_ascii_lowercase().as_str(),
                "ttf" | "otf" | "ttc" | "otc"
            ) {
                continue;
            }
            let Some(stem) = path.file_stem().and_then(|s| s.to_str()) else {
                continue;
            };
            if is_valid_ui_font_name(stem) {
                set.insert(stem.to_string());
            }
        }
    }

    set.into_iter().collect()
}

fn is_valid_ui_font_name(name: &str) -> bool {
    let trimmed = name.trim();
    if trimmed.is_empty() || trimmed.starts_with('.') || trimmed.starts_with('@') {
        return false;
    }
    let lower = trimmed.to_ascii_lowercase();
    !lower.contains("lastresort")
        && !lower.contains("wingdings")
        && !lower.contains("webdings")
        && !lower.contains("zapfdingbats")
        && !lower.contains("symbol")
        && !lower.contains("emoji")
}
