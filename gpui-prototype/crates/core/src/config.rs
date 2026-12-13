use crate::i18n::Locale;
use crate::theme::ThemeId;
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::PathBuf;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SshHostEntry {
    #[serde(default = "default_host_id")]
    pub id: String,
    pub name: String,
    pub hostname: String,
    #[serde(default = "default_port")]
    pub port: u16,
    pub username: String,
    #[serde(default = "default_group")]
    pub group_name: String,
    #[serde(default = "default_color")]
    pub color: String,
    #[serde(default)]
    pub password: Option<String>,
    #[serde(default)]
    pub identity_file: Option<String>,
    #[serde(default)]
    pub passphrase: Option<String>,
}

fn default_host_id() -> String {
    format!(
        "host-{}",
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0)
    )
}

fn default_port() -> u16 {
    22
}

fn default_group() -> String {
    "UNGROUPED".to_string()
}

fn default_color() -> String {
    "#059669".to_string()
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TunnelProfile {
    pub id: String,
    pub host_id: String,
    pub name: String,
    pub local_host: String,
    pub local_port: u16,
    pub remote_host: String,
    pub remote_port: u16,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SystemLogEntry {
    pub id: i64,
    pub timestamp: String,
    pub level: String,
    pub source: String,
    pub message: String,
    pub detail: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct McpSettings {
    #[serde(default = "default_true")]
    pub enabled: bool,
    #[serde(default = "default_mcp_host")]
    pub host: String,
    #[serde(default = "default_mcp_port")]
    pub port: u16,
    #[serde(default = "default_mcp_token")]
    pub token: String,
    #[serde(default = "default_true")]
    pub allow_local_exec: bool,
    #[serde(default = "default_true")]
    pub allow_remote_exec: bool,
    #[serde(default = "default_true")]
    pub allow_file_read: bool,
    #[serde(default = "default_true")]
    pub allow_file_write: bool,
    #[serde(default = "default_timeout_secs")]
    pub timeout_secs: u64,
}

fn default_true() -> bool {
    true
}

fn default_mcp_host() -> String {
    "127.0.0.1".to_string()
}

fn default_mcp_port() -> u16 {
    17891
}

fn default_mcp_token() -> String {
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    format!("hs_gpui_{nanos:032x}")
}

fn default_timeout_secs() -> u64 {
    60
}

impl Default for McpSettings {
    fn default() -> Self {
        Self {
            enabled: true,
            host: default_mcp_host(),
            port: default_mcp_port(),
            token: default_mcp_token(),
            allow_local_exec: true,
            allow_remote_exec: true,
            allow_file_read: true,
            allow_file_write: true,
            timeout_secs: default_timeout_secs(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SavedSessionTab {
    pub kind: String, // "local" | "ssh" | "sftp"
    pub target_id: String,
    pub label: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AppSettings {
    pub theme: ThemeId,
    pub preferred_dark_theme: ThemeId,
    pub preferred_light_theme: ThemeId,
    pub locale: Locale,
    pub font_size: f32,
    pub font_family: Option<String>,
    #[serde(default = "default_true")]
    pub session_recovery_prompt: bool,
    #[serde(default = "default_true")]
    pub crash_recovery_prompt: bool,
    #[serde(default = "default_true")]
    pub show_running_program_in_tab: bool,
    #[serde(default = "default_true")]
    pub confirm_on_close: bool,
    #[serde(default)]
    pub enable_telnet: bool,
    #[serde(default = "default_true")]
    pub sftp_show_hidden: bool,
    #[serde(default = "default_true")]
    pub copy_on_select: bool,
    #[serde(default)]
    pub mcp: McpSettings,
    #[serde(default)]
    pub disabled_plugins: Vec<String>,
    #[serde(default)]
    pub hidden_local_shells: Vec<String>,
    #[serde(default)]
    pub saved_sessions: Vec<SavedSessionTab>,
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
            session_recovery_prompt: true,
            crash_recovery_prompt: true,
            show_running_program_in_tab: true,
            confirm_on_close: true,
            enable_telnet: false,
            sftp_show_hidden: true,
            copy_on_select: true,
            mcp: McpSettings::default(),
            disabled_plugins: Vec::new(),
            hidden_local_shells: Vec::new(),
            saved_sessions: Vec::new(),
        }
    }
}

pub fn config_dir() -> PathBuf {
    let base = dirs::home_dir().unwrap_or_else(|| PathBuf::from("."));
    base.join(".hypershell-gpui")
}

pub fn db_path() -> PathBuf {
    config_dir().join("hypershell.db")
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
        return Vec::new();
    }
    match fs::read_to_string(&path) {
        Ok(raw) => serde_json::from_str::<Vec<SshHostEntry>>(&raw).unwrap_or_default(),
        Err(_) => Vec::new(),
    }
}
