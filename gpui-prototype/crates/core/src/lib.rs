pub mod config;
pub mod i18n;
pub mod theme;

pub use config::{
    AppSettings, McpSettings, SavedSessionTab, SshHostEntry, SystemLogEntry, TunnelProfile,
    config_dir, db_path, hosts_config_path, load_settings, load_ssh_hosts, save_settings,
};
pub use i18n::{Locale, t};
pub use theme::{AppTheme, TerminalPalette, ThemeId, ThemeVariant, all_themes, theme_by_id};
