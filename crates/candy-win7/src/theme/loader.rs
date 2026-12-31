//! Embedded 4-language (`zh-CN`, `zh-TW`, `en`, `ja`) dictionary loader (1:1 shared with `candy-ui`).

use candy_core::config::settings::{UiLanguage, detect_os_locale_tag};
use std::collections::HashMap;

const I18N_ZH_CN: &str = include_str!("../../../../assets/i18n/zh-CN.json");
const I18N_ZH_TW: &str = include_str!("../../../../assets/i18n/zh-TW.json");
const I18N_EN: &str = include_str!("../../../../assets/i18n/en.json");
const I18N_JA: &str = include_str!("../../../../assets/i18n/ja.json");

#[derive(Debug, Clone)]
pub struct I18nDict {
    entries: HashMap<String, String>,
}

impl I18nDict {
    pub fn load(lang: UiLanguage) -> Self {
        let effective = if lang == UiLanguage::System {
            lang.resolve_with_locale(&detect_os_locale_tag())
        } else {
            lang
        };
        let raw = match effective {
            UiLanguage::ZhCn | UiLanguage::System => I18N_ZH_CN,
            UiLanguage::ZhTw => I18N_ZH_TW,
            UiLanguage::En => I18N_EN,
            UiLanguage::Ja => I18N_JA,
        };
        let entries = serde_json::from_str(raw).unwrap_or_default();
        Self { entries }
    }

    pub fn tr<'a>(&'a self, key: &'a str) -> &'a str {
        self.entries.get(key).map(String::as_str).unwrap_or(key)
    }

    /// Format a localized template containing `{name}` placeholders.
    #[allow(dead_code)]
    pub fn tr_fmt(&self, key: &str, args: &[(&str, &str)]) -> String {
        let mut out = self.tr(key).to_string();
        for (k, v) in args {
            out = out.replace(&format!("{{{k}}}"), v);
        }
        out
    }
}
