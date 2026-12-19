//! Tiny Chinese/English localization helper and persisted language preference.

use serde::{Deserialize, Serialize};
use std::fs;
use std::path::PathBuf;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Lang {
    En,
    Zh,
}

impl Lang {
    pub fn is_zh(self) -> bool {
        self == Lang::Zh
    }

    pub fn pick(self, en: &'static str, zh: &'static str) -> &'static str {
        if self.is_zh() { zh } else { en }
    }

    #[allow(dead_code)]
    pub fn toggle(&mut self) {
        *self = match self {
            Lang::En => Lang::Zh,
            Lang::Zh => Lang::En,
        };
    }

    pub fn code(self) -> &'static str {
        match self {
            Lang::En => "en",
            Lang::Zh => "zh",
        }
    }

    pub fn display(self) -> &'static str {
        match self {
            Lang::En => "English",
            Lang::Zh => "中文",
        }
    }

    pub fn detect_from_env() -> Lang {
        for key in ["LC_ALL", "LC_MESSAGES", "LANG"] {
            if let Ok(v) = std::env::var(key) {
                let v = v.to_ascii_lowercase();
                if v.starts_with("zh") || v.contains("_zh") || v.contains(".zh") {
                    return Lang::Zh;
                }
                if !v.is_empty() && key == "LC_ALL" {
                    return Lang::En;
                }
            }
        }
        Lang::En
    }

    pub fn resolve(arg: Option<&str>) -> Lang {
        match arg.map(|s| s.to_ascii_lowercase()) {
            Some(ref s) if s == "zh" || s == "cn" || s == "chinese" => Lang::Zh,
            Some(ref s) if s == "en" || s == "english" => Lang::En,
            Some(ref s) if s == "auto" || s.is_empty() => {
                load_preference().unwrap_or_else(Lang::detect_from_env)
            }
            Some(_) => Lang::Zh,
            None => load_preference().unwrap_or_else(Lang::detect_from_env),
        }
    }

    pub fn save_preference(self) {
        save_preferences(self, load_key_audition());
    }
}

fn config_base() -> Option<PathBuf> {
    std::env::var_os("XDG_CONFIG_HOME")
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".config")))
}

fn config_path() -> Option<PathBuf> {
    Some(config_base()?.join("rkt").join("config.json"))
}

fn legacy_config_path() -> Option<PathBuf> {
    Some(config_base()?.join("keygen-tui").join("config.json"))
}

#[derive(Deserialize)]
struct ConfigFile {
    lang: Option<String>,
    key_audition: Option<bool>,
    #[serde(default)]
    theme: Option<usize>,
}

fn read_config(path: Option<PathBuf>) -> Option<ConfigFile> {
    let path = path?;
    let text = fs::read_to_string(path).ok()?;
    serde_json::from_str(&text).ok()
}

fn read_preference(path: Option<PathBuf>) -> Option<Lang> {
    let cfg = read_config(path)?;
    match cfg.lang?.to_ascii_lowercase().as_str() {
        "zh" | "cn" | "chinese" => Some(Lang::Zh),
        "en" | "english" => Some(Lang::En),
        _ => None,
    }
}

fn load_preference() -> Option<Lang> {
    read_preference(config_path()).or_else(|| read_preference(legacy_config_path()))
}

pub fn load_key_audition() -> bool {
    read_config(config_path())
        .or_else(|| read_config(legacy_config_path()))
        .and_then(|cfg| cfg.key_audition)
        .unwrap_or(true)
}

pub fn load_theme_id() -> usize {
    read_config(config_path())
        .or_else(|| read_config(legacy_config_path()))
        .and_then(|cfg| cfg.theme)
        .unwrap_or(0)
}

pub fn save_theme_id(id: usize) {
    save_preferences_with_theme(current_lang_for_save(), load_key_audition(), id);
}

fn current_lang_for_save() -> Lang {
    load_preference().unwrap_or(Lang::Zh)
}

pub fn save_preferences(lang: Lang, key_audition: bool) {
    save_preferences_with_theme(lang, key_audition, load_theme_id());
}

pub fn save_preferences_with_theme(lang: Lang, key_audition: bool, theme: usize) {
    if cfg!(test) {
        return;
    }
    let Some(path) = config_path() else { return; };
    if let Some(parent) = path.parent() {
        let _ = fs::create_dir_all(parent);
    }
    let body = format!(
        "{{\"lang\":\"{}\",\"key_audition\":{},\"theme\":{}}}\n",
        lang.code(),
        key_audition,
        theme
    );
    let _ = fs::write(path, body);
}