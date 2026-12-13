use crate::i18n::Locale;
use crate::theme::ThemeId;
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::PathBuf;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SshHostEntry {
    pub name: String,
    pub hostname: String,
    #[serde(default = "default_port")]
    pub port: u16,
    pub username: String,
    #[serde(default)]
    pub password: Option<String>,
    #[serde(default)]
    pub identity_file: Option<String>,
    #[serde(default)]
    pub passphrase: Option<String>,
}

fn default_port() -> u16 {
    22
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AppSettings {
    pub theme: ThemeId,
    pub preferred_dark_theme: ThemeId,
    pub preferred_light_theme: ThemeId,
    pub locale: Locale,
    pub font_size: f32,
    pub font_family: Option<String>,
}

impl Default for AppSettings {
    fn default() -> Self {
        Self {
            theme: ThemeId::HyperShellLight,
            preferred_dark_theme: ThemeId::HyperShellDark,
            preferred_light_theme: ThemeId::HyperShellLight,
            locale: Locale::ZhCn,
            font_size: 14.0,
            font_family: None,
        }
    }
}

pub fn config_dir() -> PathBuf {
    let base = dirs::home_dir().unwrap_or_else(|| PathBuf::from("."));
    base.join(".hypershell-gpui")
}

pub fn hosts_config_path() -> PathBuf {
    config_dir().join("hosts.json")
}

pub fn settings_config_path() -> PathBuf {
    config_dir().join("settings.json")
}

pub fn load_settings() -> AppSettings {
    let path = settings_config_path();
    match fs::read_to_string(&path) {
        Ok(raw) => serde_json::from_str::<AppSettings>(&raw).unwrap_or_default(),
        Err(_) => AppSettings::default(),
    }
}

pub fn save_settings(settings: &AppSettings) {
    let path = settings_config_path();
    if let Some(parent) = path.parent() {
        let _ = fs::create_dir_all(parent);
    }
    if let Ok(json) = serde_json::to_string_pretty(settings) {
        let _ = fs::write(path, json);
    }
}

pub fn load_ssh_hosts() -> Vec<SshHostEntry> {
    let path = hosts_config_path();
    if !path.exists() {
        if let Some(parent) = path.parent() {
            let _ = fs::create_dir_all(parent);
        }
        let sample = vec![SshHostEntry {
            name: "example-server (edit hosts.json)".to_string(),
            hostname: "127.0.0.1".to_string(),
            port: 22,
            username: "root".to_string(),
            password: None,
            identity_file: Some("~/.ssh/id_ed25519".to_string()),
            passphrase: None,
        }];
        if let Ok(json) = serde_json::to_string_pretty(&sample) {
            let _ = fs::write(&path, json);
        }
        return sample;
    }

    match fs::read_to_string(&path) {
        Ok(raw) => serde_json::from_str::<Vec<SshHostEntry>>(&raw).unwrap_or_default(),
        Err(_) => Vec::new(),
    }
}
