//! Embedded 4-language (`zh-CN`, `zh-TW`, `en`, `ja`) dictionary loader (1:1 shared with `candy-ui`).

use candy_core::config::settings::{UiLanguage, detect_os_locale_tag};
use std::collections::HashMap;
use std::sync::{Arc, OnceLock};

const I18N_ZH_CN: &str = include_str!("../../../../assets/i18n/zh-CN.json");
const I18N_ZH_TW: &str = include_str!("../../../../assets/i18n/zh-TW.json");
const I18N_EN: &str = include_str!("../../../../assets/i18n/en.json");
const I18N_JA: &str = include_str!("../../../../assets/i18n/ja.json");

#[derive(Debug, Clone)]
struct SharedDict(Arc<HashMap<String, String>>);

impl std::ops::Deref for SharedDict {
    type Target = HashMap<String, String>;
    #[inline]
    fn deref(&self) -> &Self::Target {
        &self.0
    }
}

impl<'a> IntoIterator for &'a SharedDict {
    type Item = (&'a String, &'a String);
    type IntoIter = std::collections::hash_map::Iter<'a, String, String>;
    #[inline]
    fn into_iter(self) -> Self::IntoIter {
        self.0.iter()
    }
}

#[derive(Debug, Clone)]
pub struct I18nDict {
    entries: SharedDict,
}

impl I18nDict {
    pub fn load(lang: UiLanguage) -> Self {
        static CACHE_ZH_CN: OnceLock<Arc<HashMap<String, String>>> = OnceLock::new();
        static CACHE_ZH_TW: OnceLock<Arc<HashMap<String, String>>> = OnceLock::new();
        static CACHE_EN: OnceLock<Arc<HashMap<String, String>>> = OnceLock::new();
        static CACHE_JA: OnceLock<Arc<HashMap<String, String>>> = OnceLock::new();

        let effective = if lang == UiLanguage::System {
            lang.resolve_with_locale(&detect_os_locale_tag())
        } else {
            lang
        };
        let (slot, raw) = match effective {
            UiLanguage::ZhCn | UiLanguage::System => (&CACHE_ZH_CN, I18N_ZH_CN),
            UiLanguage::ZhTw => (&CACHE_ZH_TW, I18N_ZH_TW),
            UiLanguage::En => (&CACHE_EN, I18N_EN),
            UiLanguage::Ja => (&CACHE_JA, I18N_JA),
        };
        let entries = SharedDict(Arc::clone(
            slot.get_or_init(|| Arc::new(serde_json::from_str(raw).unwrap_or_default())),
        ));
        Self { entries }
    }

    pub fn tr<'a>(&'a self, key: &'a str) -> &'a str {
        self.entries.get(key).map(String::as_str).unwrap_or(key)
    }

    /// Format a localized template containing `{name}` placeholders.
    pub fn tr_fmt(&self, key: &str, args: &[(&str, &str)]) -> String {
        let mut out = self.tr(key).to_string();
        for (k, v) in args {
            out = out.replace(&format!("{{{k}}}"), v);
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::Path;

    fn collect_rs_files(dir: &Path, out: &mut Vec<std::path::PathBuf>) {
        let Ok(entries) = std::fs::read_dir(dir) else {
            return;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            if path.is_dir() {
                collect_rs_files(&path, out);
            } else if path.extension().and_then(|e| e.to_str()) == Some("rs") {
                out.push(path);
            }
        }
    }

    fn extract_i18n_keys(src: &str) -> Vec<String> {
        let mut keys = Vec::new();
        for needle in [".tr(", ".tr_fmt("] {
            let mut rest = src;
            while let Some(pos) = rest.find(needle) {
                rest = &rest[pos + needle.len()..];
                let trimmed = rest.trim_start();
                if let Some(after_q) = trimmed.strip_prefix('"')
                    && let Some(end) = after_q.find('"')
                {
                    keys.push(after_q[..end].to_string());
                    rest = &after_q[end + 1..];
                }
            }
        }
        keys
    }

    #[test]
    fn every_used_i18n_key_exists_in_all_four_dictionaries() {
        let dicts = [
            ("zh-CN", I18nDict::load(UiLanguage::ZhCn)),
            ("zh-TW", I18nDict::load(UiLanguage::ZhTw)),
            ("en", I18nDict::load(UiLanguage::En)),
            ("ja", I18nDict::load(UiLanguage::Ja)),
        ];
        for (name, dict) in &dicts {
            assert!(
                !dict.entries.is_empty(),
                "i18n dictionary {name} failed to parse or is empty"
            );
        }

        let src_dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
        let mut files = Vec::new();
        collect_rs_files(&src_dir, &mut files);
        assert!(!files.is_empty());

        let mut missing = Vec::new();
        let mut checked = 0usize;
        for file in files {
            if file.ends_with("theme/loader.rs") {
                continue;
            }
            let content = std::fs::read_to_string(&file).expect("read source file");
            for key in extract_i18n_keys(&content) {
                checked += 1;
                for (lang, dict) in &dicts {
                    if !dict.entries.contains_key(&key) {
                        missing.push(format!("{lang}: missing key `{key}` in {}", file.display()));
                    }
                }
            }
        }

        assert!(checked > 20, "expected to scan >20 i18n keys, got {checked}");
        assert!(
            missing.is_empty(),
            "Found missing i18n keys that would fall back to raw English keys:\n{}",
            missing.join("\n")
        );
    }

    #[test]
    fn i18n_four_languages_have_identical_keys_and_polished_terms() {
        use std::collections::BTreeSet;

        let zh_cn = I18nDict::load(UiLanguage::ZhCn);
        let zh_tw = I18nDict::load(UiLanguage::ZhTw);
        let en = I18nDict::load(UiLanguage::En);
        let ja = I18nDict::load(UiLanguage::Ja);

        let keys_cn: BTreeSet<&str> = zh_cn.entries.keys().map(String::as_str).collect();
        let keys_tw: BTreeSet<&str> = zh_tw.entries.keys().map(String::as_str).collect();
        let keys_en: BTreeSet<&str> = en.entries.keys().map(String::as_str).collect();
        let keys_ja: BTreeSet<&str> = ja.entries.keys().map(String::as_str).collect();

        assert_eq!(keys_cn, keys_tw, "zh-CN vs zh-TW key mismatch");
        assert_eq!(keys_cn, keys_en, "zh-CN vs en key mismatch");
        assert_eq!(keys_cn, keys_ja, "zh-CN vs ja key mismatch");
        assert!(keys_cn.len() >= 250, "expected >= 250 i18n keys");

        // Terminology & regression checks across all four locales.
        assert!(
            zh_tw.entries.values().any(|v| v.contains("HDMI 位元流直通")),
            "zh-TW should use polished HDMI 位元流直通 terminology"
        );
        assert!(
            !ja.entries.values().any(|v| v.contains("録音")),
            "ja should not misuse 録音 for hotkey capture"
        );
        assert!(
            en.entries.values().any(|v| v.contains("Mini Mode")),
            "en should include Mini Mode label"
        );
        assert!(
            keys_cn.contains("hud_siblings_added_fmt") && keys_cn.contains("hud_siblings_none"),
            "all four locales should define hud_siblings_added_fmt and hud_siblings_none"
        );
        assert!(
            !keys_cn.contains("standard_badge"),
            "legacy misleading standard_badge key must remain removed across all locales"
        );
        for (name, dict) in [("zh-CN", &zh_cn), ("zh-TW", &zh_tw), ("en", &en), ("ja", &ja)] {
            for (k, v) in &dict.entries {
                assert!(
                    !v.contains("0.1.0"),
                    "{name}[{k}] should not hardcode stale version 0.1.0: {v}"
                );
            }
        }
    }
}

