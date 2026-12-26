//! Embedded JSON theme metadata & 4-language (`zh-CN`, `zh-TW`, `en`, `ja`) dictionary loader.

use candy_core::config::settings::UiLanguage;
use serde::Deserialize;
use std::collections::HashMap;

const THEME_JSON: &str = include_str!("../../../../assets/themes/mineral_cobalt_cinema.json");
const I18N_ZH_CN: &str = include_str!("../../../../assets/i18n/zh-CN.json");
const I18N_ZH_TW: &str = include_str!("../../../../assets/i18n/zh-TW.json");
const I18N_EN: &str = include_str!("../../../../assets/i18n/en.json");
const I18N_JA: &str = include_str!("../../../../assets/i18n/ja.json");

#[derive(Debug, Clone, Deserialize)]
pub struct ThemeManifestMeta {
    pub id: String,
    pub name: String,
    pub family: String,
}

pub fn builtin_theme_manifest() -> ThemeManifestMeta {
    serde_json::from_str(THEME_JSON).unwrap_or(ThemeManifestMeta {
        id: "mineral-cobalt-cinema".into(),
        name: "Mineral Cobalt Cinema".into(),
        family: "Candy V3-B".into(),
    })
}

#[derive(Debug, Clone)]
pub struct I18nDict {
    entries: HashMap<String, String>,
}

impl I18nDict {
    pub fn load(lang: UiLanguage) -> Self {
        let raw = match lang {
            UiLanguage::ZhCn => I18N_ZH_CN,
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
}
