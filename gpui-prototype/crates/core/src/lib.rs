pub mod config;
pub mod i18n;
pub mod theme;

pub use config::{
    AppSettings, CustomLocalProfile, FileTypeMapping, HostExtraConfig, McpSettings,
    SavedSessionTab, SftpSettings, SshHostEntry, SystemLogEntry, TunnelProfile, config_dir,
    db_path, default_file_type_mappings, hosts_config_path, load_settings, load_ssh_hosts,
    resolve_file_type_label, save_settings,
};
pub use i18n::{Locale, t};
pub use theme::{AppTheme, TerminalPalette, ThemeId, ThemeVariant, all_themes, theme_by_id};
