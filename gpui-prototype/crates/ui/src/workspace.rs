use crate::context_menu::{ContextAction, ContextMenuItem, ContextMenuState};
use crate::icons::{
    ICON_ACTIVITY, ICON_BROADCAST, ICON_CHEVRON_DOWN, ICON_CHEVRON_RIGHT, ICON_CLOSE,
    ICON_CMD, ICON_DOCKER, ICON_FOLDER, ICON_GRID, ICON_LIST, ICON_LOGS, ICON_MAXIMIZE,
    ICON_MINIMIZE, ICON_MOON, ICON_NETWORK, ICON_PLUS, ICON_POWERSHELL, ICON_PUZZLE, ICON_RECORD,
    ICON_REFRESH, ICON_RESTORE, ICON_SEARCH, ICON_SERVER, ICON_SETTINGS, ICON_SUN, ICON_TERMINAL, ICON_TEXT_LOG,
    ICON_WSL, icon,
};
use crate::right_sidebar::{
    QuickCommandsTab, RightMonitorTab, RightSidebarMode, SavedWorkspacePreset, hypershell_data_dir,
    load_workspace_presets,
};
use crate::text_input::TextInput;
use crate::tooltip::text_tooltip;
use gpui::{
    AppContext, Context, Entity, FontWeight, InteractiveElement, IntoElement, KeyDownEvent,
    MouseButton, MouseDownEvent, ParentElement, PathPromptOptions, Render, SharedString,
    StatefulInteractiveElement, Styled, Window, WindowControlArea, div, px, rgb,
};
use hypershell_core::{
    AppSettings, Locale, SavedSessionTab, SshHostEntry, SystemLogEntry, ThemeVariant,
    TunnelProfile, t, theme_by_id,
};
use hypershell_plugins::{
    PluginDescriptor,
    docker_manager::{DockerContainer, docker_action, fetch_docker_containers},
    host_monitor::{HostMetrics, fetch_host_metrics},
    install_external_plugin, list_all_plugins,
    mcp::{McpServerHandle, spawn_mcp_server_background},
    package_external_plugin,
    process_manager::{
        RemotePort, RemoteProcess, fetch_ports, fetch_process_cwd, fetch_processes,
        kill_remote_process,
    },
    run_external_plugin, scaffold_external_plugin,
    sftp::{
        RemoteFileEntry, sftp_download_file, sftp_list_dir, sftp_mkdir, sftp_read_file,
        sftp_remove, sftp_upload_file,
    },
    tunnels::{TunnelHandle, start_local_tunnel},
    uninstall_external_plugin,
};
use hypershell_ssh::spawn_ssh_session;
use hypershell_storage::Storage;
use hypershell_terminal::{
    LocalShellProfile, NativeTerminalView, TerminalOptions, detect_local_shells, spawn_local_pty,
};
use portable_pty::{Child, PtySize};
use std::collections::{HashMap, HashSet};
use std::fs;
use std::path::PathBuf;
use uuid::Uuid;

#[derive(Debug, Clone)]
pub enum LaunchMode {
    Normal,
    SftpOnly { host: Option<String> },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SessionKind {
    Local,
    Ssh,
    Sftp,
    Monitor,
    Ops,
    Plugins,
    Logs,
}

#[derive(Debug, Clone)]
pub(crate) struct LocalFileEntry {
    pub name: String,
    pub path: PathBuf,
    pub is_dir: bool,
    pub size: u64,
    pub modified: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum SftpSortField {
    Name,
    Size,
    Modified,
}

#[derive(Debug, Clone)]
pub(crate) struct SftpState {
    pub host_id: Option<String>,
    pub local_dir: PathBuf,
    pub local_entries: Vec<LocalFileEntry>,
    pub local_history: Vec<PathBuf>,
    pub local_history_idx: usize,
    pub selected_local: Option<PathBuf>,
    pub local_sort: (SftpSortField, bool), // (field, asc)
    pub drives: Vec<String>,
    pub remote_dir: String,
    pub remote_entries: Vec<RemoteFileEntry>,
    pub remote_history: Vec<String>,
    pub remote_history_idx: usize,
    pub selected_remote: Option<String>,
    pub remote_sort: (SftpSortField, bool),
    pub search_open: bool,
    pub mkdir_open: bool,
    pub filter_input: Entity<TextInput>,
    pub mkdir_input: Entity<TextInput>,
    pub preview_file: Option<(String, String)>,
    pub status: String,
}

#[derive(Debug, Clone)]
pub(crate) struct MonitorHostSnapshot {
    pub host_name: String,
    pub metrics: Option<HostMetrics>,
    pub error: Option<String>,
}

#[derive(Debug, Clone)]
pub(crate) struct MonitorState {
    pub watched_host_ids: Vec<String>,
    pub snapshots: Vec<MonitorHostSnapshot>,
    pub interval_secs: u64,
    pub paused: bool,
    pub is_refreshing: bool,
    pub status: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum OpsSubTab {
    Processes,
    Ports,
    Docker,
    Tunnels,
}

#[derive(Debug, Clone)]
pub(crate) struct OpsState {
    pub host_id: Option<String>,
    pub sub_tab: OpsSubTab,
    pub filter_input: Entity<TextInput>,
    pub processes: Vec<RemoteProcess>,
    pub selected_pid: Option<u32>,
    pub selected_pid_detail: Option<String>,
    pub ports: Vec<RemotePort>,
    pub containers: Vec<DockerContainer>,
    pub status: String,
}

pub(crate) enum TabBody {
    Terminal {
        view: Entity<NativeTerminalView>,
        child: Option<Box<dyn Child + Send + Sync>>,
        host_id: Option<String>,
    },
    Sftp(SftpState),
    Monitor,
    Ops,
    Plugins,
    Logs,
}

pub(crate) struct WorkspaceTab {
    pub id: usize,
    pub title: SharedString,
    pub kind: SessionKind,
    pub icon_path: &'static str,
    pub accent_override: Option<u32>,
    pub body: TabBody,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum SettingsSection {
    General,
    Security,
    Terminal,
    Appearance,
    SshKeys,
    HostImport,
    Sftp,
    Mcp,
    Backup,
    Updates,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum LogFilter {
    All,
    Mcp,
    Ssh,
    Error,
}

pub(crate) struct HostFormState {
    pub editing_id: Option<String>,
    pub name: Entity<TextInput>,
    pub hostname: Entity<TextInput>,
    pub port: Entity<TextInput>,
    pub username: Entity<TextInput>,
    pub group: Entity<TextInput>,
    pub password: Entity<TextInput>,
    pub identity_file: Entity<TextInput>,
    pub color: String,
}

pub(crate) enum ActiveModal {
    None,
    HostForm(HostFormState),
    Settings(SettingsSection),
    QuickSearch(Entity<TextInput>),
    Workspaces(Entity<TextInput>),
    Recordings(Option<(String, String)>),
}

fn shell_icon(id: &str) -> &'static str {
    if id.starts_with("wsl") {
        return ICON_WSL;
    }
    match id {
        "pwsh" | "powershell" => ICON_POWERSHELL,
        "cmd" => ICON_CMD,
        _ => ICON_TERMINAL,
    }
}

pub(crate) fn parse_hex_color(hex: &str, fallback: u32) -> u32 {
    let clean = hex.trim().trim_start_matches('#');
    u32::from_str_radix(clean, 16).unwrap_or(fallback)
}

pub(crate) fn detect_local_drives() -> Vec<String> {
    #[cfg(windows)]
    {
        let mut drives = Vec::new();
        for letter in b'A'..=b'Z' {
            let root = format!("{}:\\", letter as char);
            if PathBuf::from(&root).exists() {
                drives.push(root);
            }
        }
        if drives.is_empty() {
            drives.push("C:\\".into());
        }
        drives
    }
    #[cfg(not(windows))]
    {
        vec!["/".into()]
    }
}

pub(crate) fn list_local_dir(dir: &PathBuf) -> Vec<LocalFileEntry> {
    let mut entries = Vec::new();
    if let Ok(rd) = fs::read_dir(dir) {
        for item in rd.flatten() {
            let path = item.path();
            let name = item.file_name().to_string_lossy().into_owned();
            let meta = item.metadata().ok();
            let is_dir = meta.as_ref().map(|m| m.is_dir()).unwrap_or(false);
            let size = meta.as_ref().map(|m| m.len()).unwrap_or(0);
            let modified = meta
                .as_ref()
                .and_then(|m| m.modified().ok())
                .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
                .map(|d| d.as_secs())
                .unwrap_or(0);
            entries.push(LocalFileEntry {
                name,
                path,
                is_dir,
                size,
                modified,
            });
        }
    }
    entries.sort_by(|a, b| {
        b.is_dir
            .cmp(&a.is_dir)
            .then_with(|| a.name.to_ascii_lowercase().cmp(&b.name.to_ascii_lowercase()))
    });
    entries
}

pub struct HyperShellWorkspace {
    pub(crate) storage: Storage,
    pub(crate) settings: AppSettings,
    pub(crate) mcp_handle: Option<McpServerHandle>,
    pub(crate) sidebar_open: bool,
    pub(crate) local_expanded: bool,
    pub(crate) show_hidden_shells: bool,
    pub(crate) ssh_expanded: bool,
    pub(crate) host_search_open: bool,
    pub(crate) host_search_input: Entity<TextInput>,
    pub(crate) recoverable_sessions: Vec<SavedSessionTab>,
    pub(crate) local_shells: Vec<LocalShellProfile>,
    pub(crate) ssh_hosts: Vec<SshHostEntry>,
    pub(crate) plugins: Vec<PluginDescriptor>,
    pub(crate) plugins_builtin_expanded: bool,
    pub(crate) plugins_external_expanded: bool,
    pub(crate) plugin_status: Option<String>,
    pub(crate) tunnels: Vec<TunnelProfile>,
    pub(crate) active_tunnels: HashMap<String, TunnelHandle>,
    pub(crate) logs: Vec<SystemLogEntry>,
    pub(crate) log_filter: LogFilter,
    pub(crate) tabs: Vec<WorkspaceTab>,
    pub(crate) active_tab_id: Option<usize>,
    pub(crate) split_tab_id: Option<usize>,
    pub(crate) split_vertical: bool,
    pub(crate) next_tab_id: usize,
    pub(crate) status_message: SharedString,
    pub(crate) monitor_state: MonitorState,
    pub(crate) ops_state: OpsState,
    pub(crate) modal: ActiveModal,
    pub(crate) context_menu: Option<ContextMenuState>,
    pub(crate) broadcast_enabled: bool,
    pub(crate) broadcast_target_tabs: Vec<usize>,
    pub(crate) broadcast_input: Entity<TextInput>,
    pub(crate) right_sidebar: RightSidebarMode,
    pub(crate) quick_cmd_tab: QuickCommandsTab,
    pub(crate) quick_cmd_filter: Entity<TextInput>,
    pub(crate) quick_cmd_expanded_cats: HashSet<String>,
    pub(crate) right_monitor_tab: RightMonitorTab,
    pub(crate) saved_workspaces: Vec<SavedWorkspacePreset>,
}

impl HyperShellWorkspace {
    pub fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        Self::new_with_mode(LaunchMode::Normal, window, cx)
    }

    pub fn new_with_mode(mode: LaunchMode, _window: &mut Window, cx: &mut Context<Self>) -> Self {
        let storage = Storage::open_default().expect("Failed to open SQLite database");
        let settings = storage.load_settings();
        let local_shells = detect_local_shells();
        let ssh_hosts = storage.list_hosts().unwrap_or_default();
        let plugins = list_all_plugins();
        let tunnels = storage.list_tunnels().unwrap_or_default();
        let _ = storage.append_log("INFO", "app", "HyperShell GPUI started", None);

        let mcp_handle = if settings.mcp.enabled {
            Some(spawn_mcp_server_background(
                storage.clone(),
                settings.mcp.clone(),
            ))
        } else {
            None
        };

        let logs = storage.list_logs(200).unwrap_or_default();
        let first_host_id = ssh_hosts.first().map(|h| h.id.clone());
        let ops_filter_input = cx.new(|cx| TextInput::new("筛选 PID、用户、端口、程序或命令...", cx));
        let host_search_input = cx.new(|cx| TextInput::new("搜索主机...", cx));
        let broadcast_input = cx.new(|cx| TextInput::new("输入要广播的命令...", cx));
        let quick_cmd_filter = cx.new(|cx| TextInput::new("筛选命令", cx));
        let saved_workspaces = load_workspace_presets();
        let recoverable_sessions = settings.saved_sessions.clone();
        let ready = t(settings.locale, "Ready");
        let is_sftp_only = matches!(mode, LaunchMode::SftpOnly { .. });

        let mut workspace = Self {
            storage,
            settings,
            mcp_handle,
            sidebar_open: !is_sftp_only,
            local_expanded: true,
            show_hidden_shells: false,
            ssh_expanded: true,
            host_search_open: false,
            host_search_input,
            recoverable_sessions,
            local_shells,
            ssh_hosts,
            plugins,
            plugins_builtin_expanded: true,
            plugins_external_expanded: true,
            plugin_status: None,
            tunnels,
            active_tunnels: HashMap::new(),
            logs,
            log_filter: LogFilter::All,
            tabs: Vec::new(),
            active_tab_id: None,
            split_tab_id: None,
            split_vertical: false,
            next_tab_id: 1,
            status_message: ready.into(),
            monitor_state: MonitorState {
                watched_host_ids: Vec::new(),
                snapshots: Vec::new(),
                interval_secs: 5,
                paused: false,
                is_refreshing: false,
                status: "点击上方主机标签添加要实时监控的主机".into(),
            },
            ops_state: OpsState {
                host_id: first_host_id,
                sub_tab: OpsSubTab::Processes,
                filter_input: ops_filter_input,
                processes: Vec::new(),
                selected_pid: None,
                selected_pid_detail: None,
                ports: Vec::new(),
                containers: Vec::new(),
                status: "选择主机后点击刷新".into(),
            },
            modal: ActiveModal::None,
            context_menu: None,
            broadcast_enabled: false,
            broadcast_target_tabs: Vec::new(),
            broadcast_input,
            right_sidebar: RightSidebarMode::None,
            quick_cmd_tab: QuickCommandsTab::Library,
            quick_cmd_filter,
            quick_cmd_expanded_cats: HashSet::new(),
            right_monitor_tab: RightMonitorTab::Overview,
            saved_workspaces,
        };

        workspace.start_monitor_timer(cx);

        match mode {
            LaunchMode::SftpOnly { host } => {
                let target_id = host.and_then(|key| {
                    workspace
                        .ssh_hosts
                        .iter()
                        .find(|h| h.id == key || h.name.eq_ignore_ascii_case(&key))
                        .map(|h| h.id.clone())
                });
                workspace.open_sftp_tab(target_id, cx);
            }
            LaunchMode::Normal => {
                // Start cleanly on the Welcome Screen (matching Electron HyperShell!)
            }
        }

        workspace
    }

    pub(crate) fn snapshot_open_sessions(&mut self) {
        let mut saved = Vec::new();
        for tab in &self.tabs {
            match &tab.body {
                TabBody::Terminal {
                    host_id: Some(hid), ..
                } => saved.push(SavedSessionTab {
                    kind: "ssh".into(),
                    target_id: hid.clone(),
                    label: tab.title.to_string(),
                }),
                TabBody::Terminal { host_id: None, .. } => {
                    if let Some(shell) = self
                        .local_shells
                        .iter()
                        .find(|s| s.label == tab.title.as_ref())
                    {
                        saved.push(SavedSessionTab {
                            kind: "local".into(),
                            target_id: shell.id.clone(),
                            label: shell.label.clone(),
                        });
                    }
                }
                TabBody::Sftp(state) => {
                    if let Some(ref hid) = state.host_id {
                        saved.push(SavedSessionTab {
                            kind: "sftp".into(),
                            target_id: hid.clone(),
                            label: tab.title.to_string(),
                        });
                    }
                }
                _ => {}
            }
        }
        self.settings.saved_sessions = saved;
        self.persist_settings();
    }

    pub(crate) fn restore_saved_sessions(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let to_restore = std::mem::take(&mut self.recoverable_sessions);
        for item in to_restore {
            match item.kind.as_str() {
                "local" => {
                    if let Some(shell) = self
                        .local_shells
                        .iter()
                        .find(|s| s.id == item.target_id)
                        .cloned()
                    {
                        self.open_local_tab(shell, false, window, cx);
                    }
                }
                "ssh" => {
                    if let Some(host) = self
                        .ssh_hosts
                        .iter()
                        .find(|h| h.id == item.target_id)
                        .cloned()
                    {
                        self.open_ssh_tab(host, window, cx);
                    }
                }
                "sftp" => {
                    self.open_sftp_tab(Some(item.target_id), cx);
                }
                _ => {}
            }
        }
        cx.notify();
    }

    pub(crate) fn dismiss_saved_sessions(&mut self, cx: &mut Context<Self>) {
        self.recoverable_sessions.clear();
        self.settings.saved_sessions.clear();
        self.persist_settings();
        cx.notify();
    }

    pub(crate) fn current_terminal_options(&self) -> TerminalOptions {
        let theme = theme_by_id(self.settings.theme);
        let mut opts = TerminalOptions::with_palette(theme.terminal);
        opts.font_size = self.settings.font_size;
        opts.font_family = self.settings.font_family.clone();
        opts
    }

    pub(crate) fn persist_settings(&self) {
        let _ = self.storage.save_settings(&self.settings);
    }

    pub(crate) fn open_local_tab(
        &mut self,
        profile: LocalShellProfile,
        as_split: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let options = self.current_terminal_options();
        let cols = options.cols as u16;
        let rows = options.rows as u16;

        match spawn_local_pty(&profile, cols, rows) {
            Ok(streams) => {
                let pty_master = streams.master;
                let resize_cb = move |new_cols: usize, new_rows: usize| {
                    let _ = pty_master.lock().resize(PtySize {
                        cols: new_cols.max(2) as u16,
                        rows: new_rows.max(2) as u16,
                        pixel_width: 0,
                        pixel_height: 0,
                    });
                };

                let tab_id = self.next_tab_id;
                self.next_tab_id += 1;

                let view = cx.new(|cx| {
                    NativeTerminalView::new(streams.writer, streams.reader, options, cx)
                        .with_resize_callback(resize_cb)
                });
                view.read(cx).focus_handle().focus(window);

                self.tabs.push(WorkspaceTab {
                    id: tab_id,
                    title: profile.label.clone().into(),
                    kind: SessionKind::Local,
                    icon_path: shell_icon(&profile.id),
                    accent_override: None,
                    body: TabBody::Terminal {
                        view,
                        child: Some(streams.child),
                        host_id: None,
                    },
                });
                if self.broadcast_enabled {
                    self.broadcast_target_tabs.push(tab_id);
                }
                if as_split && self.active_tab_id.is_some() {
                    self.split_tab_id = Some(tab_id);
                } else {
                    self.active_tab_id = Some(tab_id);
                }
                let _ = self
                    .storage
                    .record_connection(None, &profile.label, &profile.program, "local");
                self.status_message = profile.label.into();
                self.snapshot_open_sessions();
                cx.notify();
            }
            Err(err) => {
                let msg = format!("{}: {}", profile.label, err);
                let _ = self.storage.append_log("ERROR", "app", &msg, None);
                self.status_message = msg.into();
                cx.notify();
            }
        }
    }

    pub(crate) fn open_ssh_tab(
        &mut self,
        host: SshHostEntry,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let options = self.current_terminal_options();
        let cols = options.cols as u16;
        let rows = options.rows as u16;
        let streams = spawn_ssh_session(host.clone(), cols, rows);

        let tab_id = self.next_tab_id;
        self.next_tab_id += 1;

        let resizer = streams.resizer;
        let view = cx.new(|cx| {
            NativeTerminalView::new(streams.writer, streams.reader, options, cx)
                .with_resize_callback(move |c, r| resizer(c, r))
        });
        view.read(cx).focus_handle().focus(window);

        let host_accent = parse_hex_color(&host.color, 0x059669);
        self.tabs.push(WorkspaceTab {
            id: tab_id,
            title: format!("{}@{}", host.username, host.name).into(),
            kind: SessionKind::Ssh,
            icon_path: ICON_SERVER,
            accent_override: Some(host_accent),
            body: TabBody::Terminal {
                view,
                child: None,
                host_id: Some(host.id.clone()),
            },
        });
        if self.broadcast_enabled {
            self.broadcast_target_tabs.push(tab_id);
        }
        self.active_tab_id = Some(tab_id);
        let target = format!("{}@{}:{}", host.username, host.hostname, host.port);
        let _ = self
            .storage
            .record_connection(Some(&host.id), &host.name, &target, "ssh");
        let _ = self
            .storage
            .append_log("INFO", "ssh", &format!("Opened SSH session: {target}"), None);
        self.status_message = target.into();
        self.snapshot_open_sessions();
        cx.notify();
    }

    pub(crate) fn open_sftp_tab(&mut self, host_id: Option<String>, cx: &mut Context<Self>) {
        let resolved_host = host_id
            .or_else(|| self.ssh_hosts.first().map(|h| h.id.clone()));
        let host_label = resolved_host
            .as_deref()
            .and_then(|id| self.ssh_hosts.iter().find(|h| h.id == id))
            .map(|h| format!("SFTP · {}", h.name))
            .unwrap_or_else(|| t(self.settings.locale, "SFTP File Manager").to_string());

        let home_dir = dirs::home_dir().unwrap_or_else(|| PathBuf::from("."));
        let local_entries = list_local_dir(&home_dir);
        let tab_id = self.next_tab_id;
        self.next_tab_id += 1;

        let filter_input = cx.new(|cx| TextInput::new("搜索文件名...", cx));
        let mkdir_input = cx.new(|cx| TextInput::new("新目录名...", cx));
        let host_accent = resolved_host
            .as_deref()
            .and_then(|id| self.ssh_hosts.iter().find(|h| h.id == id))
            .map(|h| parse_hex_color(&h.color, 0x0284c7));

        let state = SftpState {
            host_id: resolved_host.clone(),
            local_dir: home_dir.clone(),
            local_entries,
            local_history: vec![home_dir],
            local_history_idx: 0,
            selected_local: None,
            local_sort: (SftpSortField::Name, true),
            drives: detect_local_drives(),
            remote_dir: "/".to_string(),
            remote_entries: Vec::new(),
            remote_history: vec!["/".to_string()],
            remote_history_idx: 0,
            selected_remote: None,
            remote_sort: (SftpSortField::Name, true),
            search_open: false,
            mkdir_open: false,
            filter_input,
            mkdir_input,
            preview_file: None,
            status: "就绪".into(),
        };

        self.tabs.push(WorkspaceTab {
            id: tab_id,
            title: host_label.into(),
            kind: SessionKind::Sftp,
            icon_path: ICON_FOLDER,
            accent_override: host_accent,
            body: TabBody::Sftp(state),
        });
        self.active_tab_id = Some(tab_id);
        self.snapshot_open_sessions();
        if resolved_host.is_some() {
            self.sftp_refresh_remote(tab_id, cx);
        } else {
            self.snapshot_open_sessions();
            cx.notify();
        }
    }

    pub(crate) fn is_plugin_enabled(&self, plugin_id: &str) -> bool {
        !self.settings.disabled_plugins.iter().any(|id| id == plugin_id)
    }

    pub(crate) fn toggle_plugin(&mut self, plugin_id: &str, cx: &mut Context<Self>) {
        if let Some(pos) = self
            .settings
            .disabled_plugins
            .iter()
            .position(|id| id == plugin_id)
        {
            self.settings.disabled_plugins.remove(pos);
        } else {
            self.settings.disabled_plugins.push(plugin_id.to_string());
        }
        self.persist_settings();
        cx.notify();
    }

    pub(crate) fn reload_plugins(&mut self, cx: &mut Context<Self>) {
        self.plugins = list_all_plugins();
        let msg = format!("已刷新，当前共加载 {} 个插件", self.plugins.len());
        self.plugin_status = Some(msg.clone());
        self.status_message = msg.into();
        cx.notify();
    }

    pub(crate) fn create_plugin_template(&mut self, cx: &mut Context<Self>) {
        let count = self.plugins.iter().filter(|p| !p.builtin).count() + 1;
        let slug = format!("custom-plugin-{count}");
        match scaffold_external_plugin(&slug) {
            Ok(dir) => {
                self.plugins = list_all_plugins();
                let msg = format!("已新建外置插件模板: {}", dir.display());
                self.plugin_status = Some(msg.clone());
                self.status_message = msg.into();
                let _ = self.storage.append_log(
                    "INFO",
                    "plugin",
                    &format!("Scaffolded external plugin org.hypershell.{slug}"),
                    Some(&dir.display().to_string()),
                );
            }
            Err(e) => {
                let msg = format!("新建插件失败: {e:#}");
                self.plugin_status = Some(msg.clone());
                self.status_message = msg.into();
            }
        }
        cx.notify();
    }

    pub(crate) fn run_plugin_async(&mut self, plugin: PluginDescriptor, cx: &mut Context<Self>) {
        let storage = self.storage.clone();
        let start_msg = format!("正在运行插件 {}...", plugin.name);
        self.plugin_status = Some(start_msg.clone());
        self.status_message = start_msg.into();
        cx.notify();
        cx.spawn(async move |this, cx| {
            let result = cx
                .background_executor()
                .spawn(async move { run_external_plugin(&plugin) })
                .await;
            let _ = this.update(cx, |this, cx| {
                match result {
                    Ok(out) => {
                        let summary = out.lines().next().unwrap_or("插件运行完成").to_string();
                        let _ = storage.append_log("INFO", "plugin", &summary, Some(&out));
                        this.plugin_status = Some(format!("运行输出: {summary}"));
                        this.status_message = summary.into();
                    }
                    Err(e) => {
                        let msg = format!("插件运行失败: {e:#}");
                        let _ = storage.append_log("ERROR", "plugin", &msg, None);
                        this.plugin_status = Some(msg.clone());
                        this.status_message = msg.into();
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }

    pub(crate) fn install_plugin_from_dialog(&mut self, cx: &mut Context<Self>) {
        let storage = self.storage.clone();
        self.plugin_status = Some("正在打开文件选择器，请选择 .hsplugin / .zip 插件包...".into());
        self.status_message = "请选择 .hsplugin 插件包...".into();
        cx.notify();
        let rx = cx.prompt_for_paths(PathPromptOptions {
            files: true,
            directories: false,
            multiple: false,
            prompt: Some("选择 HyperShell 外置插件包 (.hsplugin / .zip)".into()),
        });
        cx.spawn(async move |this, cx| {
            let picked = match rx.await {
                Ok(Ok(Some(mut paths))) => paths.pop(),
                _ => None,
            };
            let Some(path) = picked else {
                let _ = this.update(cx, |this, cx| {
                    this.plugin_status = Some("已取消安装插件".into());
                    this.status_message = "已取消安装插件".into();
                    cx.notify();
                });
                return;
            };
            let res = cx
                .background_executor()
                .spawn(async move { install_external_plugin(&path) })
                .await;
            let _ = this.update(cx, |this, cx| {
                match res {
                    Ok(desc) => {
                        this.plugins = list_all_plugins();
                        let msg = format!("已安装外置插件: {} ({}) v{}", desc.name, desc.id, desc.version);
                        let _ = storage.append_log("INFO", "plugin", &msg, None);
                        this.plugin_status = Some(msg.clone());
                        this.status_message = msg.into();
                    }
                    Err(e) => {
                        let msg = format!("安装插件失败: {e:#}");
                        let _ = storage.append_log("ERROR", "plugin", &msg, None);
                        this.plugin_status = Some(msg.clone());
                        this.status_message = msg.into();
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }

    pub(crate) fn pack_plugin_async(&mut self, plugin: PluginDescriptor, cx: &mut Context<Self>) {
        let Some(root_dir) = plugin.root_dir.clone() else {
            let msg = "仅支持打包外置目录插件".to_string();
            self.plugin_status = Some(msg.clone());
            self.status_message = msg.into();
            cx.notify();
            return;
        };
        let storage = self.storage.clone();
        let pname = plugin.name.clone();
        let msg = format!("正在打包插件 {pname}...");
        self.plugin_status = Some(msg.clone());
        self.status_message = msg.into();
        cx.notify();
        cx.spawn(async move |this, cx| {
            let res = cx
                .background_executor()
                .spawn(async move { package_external_plugin(&root_dir, None) })
                .await;
            let _ = this.update(cx, |this, cx| {
                match res {
                    Ok(out) => {
                        let msg = format!("打包成功: {}", out.display());
                        let _ = storage.append_log("INFO", "plugin", &msg, None);
                        this.plugin_status = Some(msg.clone());
                        this.status_message = msg.into();
                    }
                    Err(e) => {
                        let msg = format!("打包失败: {e:#}");
                        let _ = storage.append_log("ERROR", "plugin", &msg, None);
                        this.plugin_status = Some(msg.clone());
                        this.status_message = msg.into();
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }

    pub(crate) fn uninstall_plugin_by_id(&mut self, plugin_id: String, cx: &mut Context<Self>) {
        match uninstall_external_plugin(&plugin_id) {
            Ok(()) => {
                self.plugins = list_all_plugins();
                let msg = format!("已卸载外置插件: {plugin_id}");
                let _ = self.storage.append_log("INFO", "plugin", &msg, None);
                self.plugin_status = Some(msg.clone());
                self.status_message = msg.into();
            }
            Err(e) => {
                let msg = format!("卸载插件失败: {e:#}");
                self.plugin_status = Some(msg.clone());
                self.status_message = msg.into();
            }
        }
        cx.notify();
    }

    pub(crate) fn open_plugins_folder(&mut self, cx: &mut Context<Self>) {
        let dir = hypershell_plugins::external_plugins_dir();
        let _ = fs::create_dir_all(&dir);
        #[cfg(windows)]
        let _ = std::process::Command::new("explorer.exe").arg(&dir).spawn();
        #[cfg(not(windows))]
        let _ = std::process::Command::new("xdg-open").arg(&dir).spawn();
        self.plugin_status = Some(format!("已打开外置插件目录: {}", dir.display()));
        cx.notify();
    }

    pub(crate) fn open_singleton_tab(
        &mut self,
        kind: SessionKind,
        title: &'static str,
        icon_path: &'static str,
        cx: &mut Context<Self>,
    ) {
        if kind == SessionKind::Sftp {
            self.open_sftp_tab(None, cx);
            return;
        }
        if let Some(existing) = self.tabs.iter().find(|t| t.kind == kind) {
            self.active_tab_id = Some(existing.id);
            if kind == SessionKind::Logs {
                self.refresh_logs(cx);
            }
            cx.notify();
            return;
        }
        let tab_id = self.next_tab_id;
        self.next_tab_id += 1;
        let body = match kind {
            SessionKind::Monitor => TabBody::Monitor,
            SessionKind::Ops => TabBody::Ops,
            SessionKind::Plugins => TabBody::Plugins,
            SessionKind::Logs => TabBody::Logs,
            _ => return,
        };
        self.tabs.push(WorkspaceTab {
            id: tab_id,
            title: t(self.settings.locale, title).into(),
            kind,
            icon_path,
            accent_override: None,
            body,
        });
        self.active_tab_id = Some(tab_id);
        if kind == SessionKind::Logs {
            self.refresh_logs(cx);
        }
        cx.notify();
    }

    pub(crate) fn select_tab(&mut self, tab_id: usize, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(tab) = self.tabs.iter().find(|t| t.id == tab_id) {
            if self.split_tab_id == Some(tab_id) {
                self.split_tab_id = self.active_tab_id;
            }
            self.active_tab_id = Some(tab_id);
            if let TabBody::Terminal { ref view, .. } = tab.body {
                view.read(cx).focus_handle().focus(window);
            }
            if tab.kind == SessionKind::Logs {
                self.logs = self.storage.list_logs(200).unwrap_or_default();
            }
            self.snapshot_open_sessions();
            cx.notify();
        }
    }

    pub(crate) fn close_tab(&mut self, tab_id: usize, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(idx) = self.tabs.iter().position(|t| t.id == tab_id) {
            let mut removed = self.tabs.remove(idx);
            if let TabBody::Terminal { ref mut child, .. } = removed.body {
                if let Some(mut proc_handle) = child.take() {
                    std::thread::spawn(move || {
                        let _ = proc_handle.kill();
                    });
                }
            }
            if self.split_tab_id == Some(tab_id) {
                self.split_tab_id = None;
            }
            if self.active_tab_id == Some(tab_id) {
                let next_active = self
                    .tabs
                    .get(idx)
                    .or_else(|| idx.checked_sub(1).and_then(|i| self.tabs.get(i)));
                self.active_tab_id = next_active.map(|t| t.id);
                if self.split_tab_id == self.active_tab_id {
                    self.split_tab_id = None;
                }
                if let Some(tab) = next_active {
                    if let TabBody::Terminal { ref view, .. } = tab.body {
                        view.read(cx).focus_handle().focus(window);
                    }
                }
            }
            self.snapshot_open_sessions();
            cx.notify();
        }
    }

    pub(crate) fn toggle_split(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(split_id) = self.split_tab_id {
            self.close_tab(split_id, window, cx);
            return;
        }
        if let Some(default_shell) = self.local_shells.first().cloned() {
            self.open_local_tab(default_shell, true, window, cx);
        }
    }

    pub(crate) fn rescan_local_shells(&mut self, cx: &mut Context<Self>) {
        self.local_shells = detect_local_shells();
        self.status_message = format!(
            "{} ({})",
            t(self.settings.locale, "Local"),
            self.local_shells.len()
        )
        .into();
        cx.notify();
    }

    pub(crate) fn apply_theme_to_terminals(&mut self, cx: &mut Context<Self>) {
        let palette = theme_by_id(self.settings.theme).terminal;
        for tab in &self.tabs {
            if let TabBody::Terminal { ref view, .. } = tab.body {
                view.update(cx, |v, cx| v.set_palette(palette, cx));
            }
        }
    }

    pub(crate) fn toggle_dark_light(&mut self, cx: &mut Context<Self>) {
        let current = theme_by_id(self.settings.theme);
        self.settings.theme = match current.variant {
            ThemeVariant::Dark => self.settings.preferred_light_theme,
            ThemeVariant::Light => self.settings.preferred_dark_theme,
        };
        self.persist_settings();
        self.apply_theme_to_terminals(cx);
        cx.notify();
    }

    pub(crate) fn set_theme(&mut self, id: hypershell_core::ThemeId, cx: &mut Context<Self>) {
        let next = theme_by_id(id);
        self.settings.theme = next.id;
        match next.variant {
            ThemeVariant::Dark => self.settings.preferred_dark_theme = next.id,
            ThemeVariant::Light => self.settings.preferred_light_theme = next.id,
        }
        self.persist_settings();
        self.apply_theme_to_terminals(cx);
        self.status_message =
            format!("{}: {}", t(self.settings.locale, "Theme"), next.label).into();
        cx.notify();
    }

    pub(crate) fn toggle_locale(&mut self, cx: &mut Context<Self>) {
        self.settings.locale = match self.settings.locale {
            Locale::ZhCn => Locale::En,
            Locale::En => Locale::ZhCn,
        };
        self.persist_settings();
        cx.notify();
    }

    pub(crate) fn reload_ssh_hosts(&mut self, cx: &mut Context<Self>) {
        self.ssh_hosts = self.storage.list_hosts().unwrap_or_default();
        self.status_message = format!(
            "{} ({})",
            t(self.settings.locale, "Hosts"),
            self.ssh_hosts.len()
        )
        .into();
        cx.notify();
    }

    pub(crate) fn refresh_logs(&mut self, cx: &mut Context<Self>) {
        self.logs = self.storage.list_logs(200).unwrap_or_default();
        cx.notify();
    }

    pub(crate) fn clear_logs(&mut self, cx: &mut Context<Self>) {
        let _ = self.storage.clear_logs();
        self.logs.clear();
        cx.notify();
    }

    pub(crate) fn open_host_form(
        &mut self,
        existing: Option<&SshHostEntry>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let name = cx.new(|cx| {
            TextInput::new("Production Server", cx)
                .with_value(existing.map(|h| h.name.clone()).unwrap_or_default())
        });
        let hostname = cx.new(|cx| {
            TextInput::new("192.168.1.10", cx)
                .with_value(existing.map(|h| h.hostname.clone()).unwrap_or_default())
        });
        let port = cx.new(|cx| {
            TextInput::new("22", cx)
                .with_value(existing.map(|h| h.port.to_string()).unwrap_or_else(|| "22".into()))
        });
        let username = cx.new(|cx| {
            TextInput::new("root", cx)
                .with_value(existing.map(|h| h.username.clone()).unwrap_or_else(|| "root".into()))
        });
        let group = cx.new(|cx| {
            TextInput::new("UNGROUPED", cx).with_value(
                existing
                    .map(|h| h.group_name.clone())
                    .unwrap_or_else(|| "UNGROUPED".into()),
            )
        });
        let password = cx.new(|cx| {
            TextInput::new("Optional password", cx)
                .password()
                .with_value(
                    existing
                        .and_then(|h| h.password.clone())
                        .unwrap_or_default(),
                )
        });
        let identity_file = cx.new(|cx| {
            TextInput::new("~/.ssh/id_ed25519", cx).with_value(
                existing
                    .and_then(|h| h.identity_file.clone())
                    .unwrap_or_default(),
            )
        });
        name.read(cx).focus_handle().focus(window);
        self.modal = ActiveModal::HostForm(HostFormState {
            editing_id: existing.map(|h| h.id.clone()),
            name,
            hostname,
            port,
            username,
            group,
            password,
            identity_file,
            color: existing
                .map(|h| h.color.clone())
                .unwrap_or_else(|| "#059669".into()),
        });
        cx.notify();
    }

    pub(crate) fn save_host_form(&mut self, cx: &mut Context<Self>) {
        if let ActiveModal::HostForm(ref form) = self.modal {
            let name = form.name.read(cx).value().trim().to_string();
            let hostname = form.hostname.read(cx).value().trim().to_string();
            if name.is_empty() || hostname.is_empty() {
                self.status_message = "Name and Hostname are required".into();
                cx.notify();
                return;
            }
            let port = form.port.read(cx).value().trim().parse::<u16>().unwrap_or(22);
            let username = {
                let u = form.username.read(cx).value().trim().to_string();
                if u.is_empty() { "root".into() } else { u }
            };
            let group_name = {
                let g = form.group.read(cx).value().trim().to_string();
                if g.is_empty() { "UNGROUPED".into() } else { g }
            };
            let password = {
                let p = form.password.read(cx).value().to_string();
                if p.is_empty() { None } else { Some(p) }
            };
            let identity_file = {
                let f = form.identity_file.read(cx).value().trim().to_string();
                if f.is_empty() { None } else { Some(f) }
            };
            let entry = SshHostEntry {
                id: form
                    .editing_id
                    .clone()
                    .unwrap_or_else(|| Uuid::new_v4().to_string()),
                name: name.clone(),
                hostname,
                port,
                username,
                group_name,
                color: form.color.clone(),
                password,
                identity_file,
                passphrase: None,
            };
            let _ = self.storage.upsert_host(&entry);
            let _ = self
                .storage
                .append_log("INFO", "ssh", &format!("Saved host: {name}"), None);
            self.ssh_hosts = self.storage.list_hosts().unwrap_or_default();
            if self.ops_state.host_id.is_none() {
                self.ops_state.host_id = Some(entry.id);
            }
            self.modal = ActiveModal::None;
            self.status_message = format!("Saved host: {name}").into();
            self.snapshot_open_sessions();
            cx.notify();
        }
    }

    pub(crate) fn delete_editing_host(&mut self, cx: &mut Context<Self>) {
        if let ActiveModal::HostForm(ref form) = self.modal {
            if let Some(ref id) = form.editing_id {
                let _ = self.storage.delete_host(id);
                let _ = self
                    .storage
                    .append_log("WARN", "ssh", &format!("Deleted host id={id}"), None);
                self.ssh_hosts = self.storage.list_hosts().unwrap_or_default();
            }
            self.modal = ActiveModal::None;
            self.snapshot_open_sessions();
            cx.notify();
        }
    }

    pub(crate) fn toggle_mcp_server(&mut self, cx: &mut Context<Self>) {
        if let Some(mut handle) = self.mcp_handle.take() {
            handle.stop();
            self.settings.mcp.enabled = false;
            let _ = self.storage.append_log("INFO", "mcp", "MCP server stopped", None);
        } else {
            self.settings.mcp.enabled = true;
            self.mcp_handle = Some(spawn_mcp_server_background(
                self.storage.clone(),
                self.settings.mcp.clone(),
            ));
        }
        self.persist_settings();
        cx.notify();
    }

    pub(crate) fn sftp_state_mut(&mut self, tab_id: usize) -> Option<&mut SftpState> {
        self.tabs.iter_mut().find(|t| t.id == tab_id).and_then(|t| match &mut t.body {
            TabBody::Sftp(state) => Some(state),
            _ => None,
        })
    }

    pub(crate) fn sftp_refresh_remote(&mut self, tab_id: usize, cx: &mut Context<Self>) {
        let Some((host_id, remote_dir)) = self
            .sftp_state_mut(tab_id)
            .map(|s| (s.host_id.clone(), s.remote_dir.clone()))
        else {
            return;
        };
        let Some(host_id) = host_id else {
            if let Some(s) = self.sftp_state_mut(tab_id) {
                s.status = "No SSH host selected".into();
            }
            cx.notify();
            return;
        };
        let Some(host) = self.ssh_hosts.iter().find(|h| h.id == host_id).cloned() else {
            return;
        };
        if let Some(tab) = self.tabs.iter_mut().find(|t| t.id == tab_id) {
            tab.title = format!("SFTP · {}", host.name).into();
        }
        if let Some(s) = self.sftp_state_mut(tab_id) {
            s.status = format!("Loading {}...", remote_dir);
        }
        cx.notify();

        let storage = self.storage.clone();
        let dir_clone = remote_dir.clone();
        cx.spawn(async move |this, cx| {
            let res = cx
                .background_executor()
                .spawn(async move { sftp_list_dir(&host, &dir_clone) })
                .await;
            let _ = this.update(cx, |this, cx| {
                match res {
                    Ok(entries) => {
                        if let Some(s) = this.sftp_state_mut(tab_id) {
                            s.status = format!("{} items in {}", entries.len(), remote_dir);
                            s.remote_entries = entries;
                        }
                    }
                    Err(err) => {
                        let msg = format!("SFTP error: {err:#}");
                        let _ = storage.append_log("ERROR", "sftp", &msg, None);
                        if let Some(s) = this.sftp_state_mut(tab_id) {
                            s.status = msg;
                        }
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }

    pub(crate) fn sftp_upload_local_file(
        &mut self,
        tab_id: usize,
        local_path: PathBuf,
        cx: &mut Context<Self>,
    ) {
        let Some((Some(host_id), remote_dir)) = self
            .sftp_state_mut(tab_id)
            .map(|s| (s.host_id.clone(), s.remote_dir.clone()))
        else {
            return;
        };
        let Some(host) = self.ssh_hosts.iter().find(|h| h.id == host_id).cloned() else {
            return;
        };
        let file_name = local_path
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_else(|| "upload.bin".into());
        let base = remote_dir.trim_end_matches('/');
        let remote_path = if base.is_empty() {
            format!("/{file_name}")
        } else {
            format!("{base}/{file_name}")
        };
        if let Some(s) = self.sftp_state_mut(tab_id) {
            s.status = format!("Uploading {file_name}...");
        }
        cx.notify();

        let storage = self.storage.clone();
        cx.spawn(async move |this, cx| {
            let res = cx
                .background_executor()
                .spawn(async move { sftp_upload_file(&host, &local_path, &remote_path) })
                .await;
            let _ = this.update(cx, |this, cx| match res {
                Ok(bytes) => {
                    let msg = format!("Uploaded {file_name} ({bytes} B)");
                    let _ = storage.append_log("INFO", "sftp", &msg, None);
                    if let Some(s) = this.sftp_state_mut(tab_id) {
                        s.status = msg;
                    }
                    this.sftp_refresh_remote(tab_id, cx);
                }
                Err(err) => {
                    if let Some(s) = this.sftp_state_mut(tab_id) {
                        s.status = format!("Upload failed: {err:#}");
                    }
                    cx.notify();
                }
            });
        })
        .detach();
    }

    pub(crate) fn sftp_download_remote_file(
        &mut self,
        tab_id: usize,
        remote_path: String,
        name: String,
        cx: &mut Context<Self>,
    ) {
        let Some((Some(host_id), local_dir)) = self
            .sftp_state_mut(tab_id)
            .map(|s| (s.host_id.clone(), s.local_dir.clone()))
        else {
            return;
        };
        let Some(host) = self.ssh_hosts.iter().find(|h| h.id == host_id).cloned() else {
            return;
        };
        let local_dest = local_dir.join(&name);
        if let Some(s) = self.sftp_state_mut(tab_id) {
            s.status = format!("Downloading {name}...");
        }
        cx.notify();

        let storage = self.storage.clone();
        cx.spawn(async move |this, cx| {
            let res = cx
                .background_executor()
                .spawn(async move { sftp_download_file(&host, &remote_path, &local_dest) })
                .await;
            let _ = this.update(cx, |this, cx| {
                match res {
                    Ok(bytes) => {
                        let msg = format!("Downloaded {name} ({bytes} B)");
                        let _ = storage.append_log("INFO", "sftp", &msg, None);
                        if let Some(s) = this.sftp_state_mut(tab_id) {
                            s.status = msg;
                            s.local_entries = list_local_dir(&s.local_dir);
                        }
                    }
                    Err(err) => {
                        if let Some(s) = this.sftp_state_mut(tab_id) {
                            s.status = format!("Download failed: {err:#}");
                        }
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }

    pub(crate) fn sftp_delete_remote(
        &mut self,
        tab_id: usize,
        remote_path: String,
        is_dir: bool,
        cx: &mut Context<Self>,
    ) {
        let Some(Some(host_id)) = self.sftp_state_mut(tab_id).map(|s| s.host_id.clone()) else {
            return;
        };
        let Some(host) = self.ssh_hosts.iter().find(|h| h.id == host_id).cloned() else {
            return;
        };
        if let Some(s) = self.sftp_state_mut(tab_id) {
            s.status = format!("Deleting {remote_path}...");
        }
        cx.notify();

        let path_for_msg = remote_path.clone();
        cx.spawn(async move |this, cx| {
            let res = cx
                .background_executor()
                .spawn(async move { sftp_remove(&host, &remote_path, is_dir) })
                .await;
            let _ = this.update(cx, |this, cx| match res {
                Ok(()) => {
                    if let Some(s) = this.sftp_state_mut(tab_id) {
                        s.status = format!("Deleted {path_for_msg}");
                    }
                    this.sftp_refresh_remote(tab_id, cx);
                }
                Err(err) => {
                    if let Some(s) = this.sftp_state_mut(tab_id) {
                        s.status = format!("Delete failed: {err:#}");
                    }
                    cx.notify();
                }
            });
        })
        .detach();
    }

    pub(crate) fn sftp_mkdir_remote(&mut self, tab_id: usize, cx: &mut Context<Self>) {
        let Some((Some(host_id), remote_dir, new_name)) =
            self.tabs.iter().find(|t| t.id == tab_id).and_then(|t| match &t.body {
                TabBody::Sftp(s) => Some((
                    s.host_id.clone(),
                    s.remote_dir.clone(),
                    s.mkdir_input.read(cx).value().trim().to_string(),
                )),
                _ => None,
            })
        else {
            return;
        };
        if new_name.is_empty() {
            return;
        }
        let Some(host) = self.ssh_hosts.iter().find(|h| h.id == host_id).cloned() else {
            return;
        };
        let base = remote_dir.trim_end_matches('/');
        let target = if base.is_empty() {
            format!("/{new_name}")
        } else {
            format!("{base}/{new_name}")
        };
        if let Some(s) = self.sftp_state_mut(tab_id) {
            s.mkdir_input.update(cx, |inp, cx| inp.set_value("", cx));
            s.status = format!("Creating folder {target}...");
        }
        cx.notify();

        let target_msg = target.clone();
        cx.spawn(async move |this, cx| {
            let res = cx
                .background_executor()
                .spawn(async move { sftp_mkdir(&host, &target) })
                .await;
            let _ = this.update(cx, |this, cx| match res {
                Ok(()) => {
                    if let Some(s) = this.sftp_state_mut(tab_id) {
                        s.status = format!("Created folder {target_msg}");
                    }
                    this.sftp_refresh_remote(tab_id, cx);
                }
                Err(e) => {
                    if let Some(s) = this.sftp_state_mut(tab_id) {
                        s.status = format!("mkdir failed: {e:#}");
                    }
                    cx.notify();
                }
            });
        })
        .detach();
    }

    pub(crate) fn sftp_preview_remote_file(
        &mut self,
        tab_id: usize,
        remote_path: String,
        cx: &mut Context<Self>,
    ) {
        let Some(Some(host_id)) = self.sftp_state_mut(tab_id).map(|s| s.host_id.clone()) else {
            return;
        };
        let Some(host) = self.ssh_hosts.iter().find(|h| h.id == host_id).cloned() else {
            return;
        };
        if let Some(s) = self.sftp_state_mut(tab_id) {
            s.status = format!("Reading {remote_path}...");
        }
        cx.notify();

        let path_label = remote_path.clone();
        cx.spawn(async move |this, cx| {
            let res = cx
                .background_executor()
                .spawn(async move { sftp_read_file(&host, &remote_path) })
                .await;
            let _ = this.update(cx, |this, cx| {
                match res {
                    Ok(bytes) => {
                        let truncated = if bytes.len() > 65536 {
                            format!(
                                "{}\n\n... [truncated, {} bytes total]",
                                String::from_utf8_lossy(&bytes[..65536]),
                                bytes.len()
                            )
                        } else {
                            String::from_utf8_lossy(&bytes).into_owned()
                        };
                        if let Some(s) = this.sftp_state_mut(tab_id) {
                            s.status = format!("Previewing {path_label} ({} B)", bytes.len());
                            s.preview_file = Some((path_label, truncated));
                        }
                    }
                    Err(e) => {
                        if let Some(s) = this.sftp_state_mut(tab_id) {
                            s.status = format!("Read failed: {e:#}");
                        }
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }

    pub(crate) fn start_monitor_timer(&self, cx: &mut Context<Self>) {
        cx.spawn(async move |this, cx| {
            loop {
                let (interval, should_poll) = this
                    .read_with(cx, |this, _cx| {
                        let has_monitor_view = this
                            .tabs
                            .iter()
                            .any(|t| t.kind == SessionKind::Monitor)
                            || matches!(this.right_sidebar, RightSidebarMode::HostMonitor(_));
                        (
                            this.monitor_state.interval_secs.max(2),
                            has_monitor_view
                                && !this.monitor_state.paused
                                && !this.monitor_state.watched_host_ids.is_empty(),
                        )
                    })
                    .unwrap_or((5, false));

                cx.background_executor()
                    .timer(std::time::Duration::from_secs(interval))
                    .await;

                if should_poll {
                    let ok = this.update(cx, |this, cx| {
                        if !this.monitor_state.paused
                            && !this.monitor_state.watched_host_ids.is_empty()
                        {
                            this.monitor_refresh_all(cx);
                        }
                    });
                    if ok.is_err() {
                        break;
                    }
                }
            }
        })
        .detach();
    }

    pub(crate) fn on_global_key_down(
        &mut self,
        event: &KeyDownEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let ks = &event.keystroke;
        if ks.key == "escape" {
            if self.context_menu.is_some() {
                self.context_menu = None;
                cx.notify();
                return;
            }
            if !matches!(self.modal, ActiveModal::None) {
                self.modal = ActiveModal::None;
                cx.notify();
                return;
            }
        }
        if (ks.modifiers.control && ks.modifiers.shift && ks.key.eq_ignore_ascii_case("p"))
            || (ks.modifiers.control && !ks.modifiers.shift && ks.key.eq_ignore_ascii_case("k"))
        {
            let input = cx.new(|cx| TextInput::new("搜索本地终端、SSH 主机...", cx));
            input.read(cx).focus_handle().focus(window);
            self.modal = ActiveModal::QuickSearch(input);
            cx.notify();
            return;
        }
        if ks.modifiers.control && !ks.modifiers.shift && ks.key.eq_ignore_ascii_case("t") {
            if let Some(shell) = self.local_shells.first().cloned() {
                self.open_local_tab(shell, false, window, cx);
            }
            return;
        }
        if ks.modifiers.control && !ks.modifiers.shift && ks.key.eq_ignore_ascii_case("w") {
            if let Some(tab_id) = self.active_tab_id {
                self.close_tab(tab_id, window, cx);
            }
        }
    }

    pub(crate) fn monitor_refresh_all(&mut self, cx: &mut Context<Self>) {
        if self.monitor_state.is_refreshing {
            return;
        }
        let targets: Vec<SshHostEntry> = self
            .monitor_state
            .watched_host_ids
            .iter()
            .filter_map(|id| self.ssh_hosts.iter().find(|h| &h.id == id).cloned())
            .collect();
        self.monitor_state.is_refreshing = true;
        self.monitor_state.status = format!("Refreshing {} host(s)...", targets.len());
        cx.notify();

        cx.spawn(async move |this, cx| {
            let snaps = cx
                .background_executor()
                .spawn(async move {
                    let mut out = Vec::new();
                    for host in targets {
                        match fetch_host_metrics(&host) {
                            Ok(m) => out.push(MonitorHostSnapshot {
                                host_name: host.name.clone(),
                                metrics: Some(m),
                                error: None,
                            }),
                            Err(e) => out.push(MonitorHostSnapshot {
                                host_name: host.name.clone(),
                                metrics: None,
                                error: Some(format!("{e:#}")),
                            }),
                        }
                    }
                    out
                })
                .await;
            let _ = this.update(cx, |this, cx| {
                this.monitor_state.is_refreshing = false;
                this.monitor_state.status = format!("Refreshed {} host(s)", snaps.len());
                this.monitor_state.snapshots = snaps;
                cx.notify();
            });
        })
        .detach();
    }

    pub(crate) fn ops_refresh(&mut self, cx: &mut Context<Self>) {
        let Some(host_id) = self.ops_state.host_id.clone() else {
            self.ops_state.status = "Select an SSH host first".into();
            cx.notify();
            return;
        };
        let Some(host) = self.ssh_hosts.iter().find(|h| h.id == host_id).cloned() else {
            return;
        };
        let sub_tab = self.ops_state.sub_tab;
        if sub_tab == OpsSubTab::Tunnels {
            self.tunnels = self.storage.list_tunnels().unwrap_or_default();
            self.ops_state.status = format!("{} saved tunnels", self.tunnels.len());
            cx.notify();
            return;
        }
        self.ops_state.status = "Loading...".into();
        cx.notify();

        cx.spawn(async move |this, cx| match sub_tab {
            OpsSubTab::Processes => {
                let res = cx
                    .background_executor()
                    .spawn(async move { fetch_processes(&host) })
                    .await;
                let _ = this.update(cx, |this, cx| {
                    match res {
                        Ok(list) => {
                            this.ops_state.status = format!("{} processes", list.len());
                            this.ops_state.processes = list;
                        }
                        Err(e) => this.ops_state.status = format!("Error: {e:#}"),
                    }
                    cx.notify();
                });
            }
            OpsSubTab::Ports => {
                let res = cx
                    .background_executor()
                    .spawn(async move { fetch_ports(&host) })
                    .await;
                let _ = this.update(cx, |this, cx| {
                    match res {
                        Ok(list) => {
                            this.ops_state.status = format!("{} listening ports", list.len());
                            this.ops_state.ports = list;
                        }
                        Err(e) => this.ops_state.status = format!("Error: {e:#}"),
                    }
                    cx.notify();
                });
            }
            OpsSubTab::Docker => {
                let res = cx
                    .background_executor()
                    .spawn(async move { fetch_docker_containers(&host) })
                    .await;
                let _ = this.update(cx, |this, cx| {
                    match res {
                        Ok(list) => {
                            this.ops_state.status = format!("{} containers", list.len());
                            this.ops_state.containers = list;
                        }
                        Err(e) => this.ops_state.status = format!("Docker error: {e:#}"),
                    }
                    cx.notify();
                });
            }
            OpsSubTab::Tunnels => {}
        })
        .detach();
    }

    pub(crate) fn ops_inspect_pid(&mut self, pid: u32, cx: &mut Context<Self>) {
        let Some(host_id) = self.ops_state.host_id.clone() else {
            return;
        };
        let Some(host) = self.ssh_hosts.iter().find(|h| h.id == host_id).cloned() else {
            return;
        };
        self.ops_state.selected_pid_detail = Some(format!("Inspecting PID {pid}..."));
        cx.notify();
        cx.spawn(async move |this, cx| {
            let res = cx
                .background_executor()
                .spawn(async move { fetch_process_cwd(&host, pid) })
                .await;
            let _ = this.update(cx, |this, cx| {
                this.ops_state.selected_pid_detail = Some(match res {
                    Ok(info) => format!("PID {pid}: {info}"),
                    Err(e) => format!("PID {pid}: {e:#}"),
                });
                cx.notify();
            });
        })
        .detach();
    }

    pub(crate) fn ops_kill_pid(&mut self, pid: u32, force: bool, cx: &mut Context<Self>) {
        let Some(host_id) = self.ops_state.host_id.clone() else {
            return;
        };
        let Some(host) = self.ssh_hosts.iter().find(|h| h.id == host_id).cloned() else {
            return;
        };
        self.ops_state.status = format!("Sending signal to PID {pid}...");
        cx.notify();
        cx.spawn(async move |this, cx| {
            let res = cx
                .background_executor()
                .spawn(async move { kill_remote_process(&host, pid, force) })
                .await;
            let _ = this.update(cx, |this, cx| match res {
                Ok(msg) => {
                    this.ops_state.status = msg;
                    this.ops_refresh(cx);
                }
                Err(e) => {
                    this.ops_state.status = format!("Kill failed: {e:#}");
                    cx.notify();
                }
            });
        })
        .detach();
    }

    pub(crate) fn ops_docker_action(
        &mut self,
        container_id: String,
        action: &'static str,
        cx: &mut Context<Self>,
    ) {
        let Some(host_id) = self.ops_state.host_id.clone() else {
            return;
        };
        let Some(host) = self.ssh_hosts.iter().find(|h| h.id == host_id).cloned() else {
            return;
        };
        self.ops_state.status = format!("Running docker {action}...");
        cx.notify();
        cx.spawn(async move |this, cx| {
            let res = cx
                .background_executor()
                .spawn(async move { docker_action(&host, &container_id, action) })
                .await;
            let _ = this.update(cx, |this, cx| match res {
                Ok(msg) => {
                    this.ops_state.status = msg;
                    this.ops_refresh(cx);
                }
                Err(e) => {
                    this.ops_state.status = format!("Docker {action} failed: {e:#}");
                    cx.notify();
                }
            });
        })
        .detach();
    }

    pub(crate) fn toggle_tunnel(&mut self, profile: TunnelProfile, cx: &mut Context<Self>) {
        if let Some(mut handle) = self.active_tunnels.remove(&profile.id) {
            handle.stop();
            self.ops_state.status = format!("Stopped tunnel {}", profile.name);
            let _ = self
                .storage
                .append_log("INFO", "tunnel", &self.ops_state.status, None);
            cx.notify();
            return;
        }
        let Some(host) = self.ssh_hosts.iter().find(|h| h.id == profile.host_id).cloned() else {
            self.ops_state.status = "Tunnel host not found".into();
            cx.notify();
            return;
        };
        match start_local_tunnel(host, profile.clone()) {
            Ok(handle) => {
                self.ops_state.status = format!(
                    "Tunnel {} active: {}:{} -> {}:{}",
                    profile.name,
                    profile.local_host,
                    profile.local_port,
                    profile.remote_host,
                    profile.remote_port
                );
                let _ = self
                    .storage
                    .append_log("INFO", "tunnel", &self.ops_state.status, None);
                self.active_tunnels.insert(profile.id, handle);
            }
            Err(e) => {
                self.ops_state.status = format!("Tunnel start failed: {e:#}");
            }
        }
        cx.notify();
    }

    pub(crate) fn create_sample_tunnel(&mut self, cx: &mut Context<Self>) {
        let Some(host_id) = self.ops_state.host_id.clone() else {
            return;
        };
        let next_port = 18080 + (self.tunnels.len() as u16);
        let profile = TunnelProfile {
            id: Uuid::new_v4().to_string(),
            host_id,
            name: format!("Local Forward :{next_port}"),
            local_host: "127.0.0.1".into(),
            local_port: next_port,
            remote_host: "127.0.0.1".into(),
            remote_port: 80,
        };
        let _ = self.storage.upsert_tunnel(&profile);
        self.tunnels = self.storage.list_tunnels().unwrap_or_default();
        self.ops_state.status = format!("Added tunnel {}", profile.name);
        cx.notify();
    }

    pub(crate) fn toggle_active_transcript(&mut self, cx: &mut Context<Self>) {
        let Some(active_id) = self.active_tab_id else {
            return;
        };
        let Some(tab) = self.tabs.iter().find(|t| t.id == active_id) else {
            return;
        };
        if let TabBody::Terminal { view, .. } = &tab.body {
            let term = view.read(cx);
            if term.is_logging_transcript() {
                term.set_transcript_file(None);
                self.status_message = "已停止文本记录".into();
            } else {
                let dir = hypershell_data_dir().join("transcripts");
                let _ = fs::create_dir_all(&dir);
                let safe_title: String = tab
                    .title
                    .chars()
                    .map(|c| if c.is_alphanumeric() || c == '-' || c == '_' { c } else { '_' })
                    .collect();
                let ts = std::time::SystemTime::now()
                    .duration_since(std::time::UNIX_EPOCH)
                    .map(|d| d.as_secs())
                    .unwrap_or(0);
                let path = dir.join(format!("{safe_title}-{ts}.log"));
                if let Ok(file) = fs::File::create(&path) {
                    term.set_transcript_file(Some(file));
                    self.status_message = format!("开始文本记录: {}", path.display()).into();
                }
            }
            cx.notify();
        }
    }

    pub(crate) fn toggle_active_recording(&mut self, cx: &mut Context<Self>) {
        let Some(active_id) = self.active_tab_id else {
            return;
        };
        let Some(tab) = self.tabs.iter().find(|t| t.id == active_id) else {
            return;
        };
        if let TabBody::Terminal { view, .. } = &tab.body {
            let term = view.read(cx);
            if term.is_recording() {
                term.set_recording_file(None);
                self.status_message = "已停止会话录制，可在右上角「浏览录制」中查看".into();
            } else {
                let dir = hypershell_data_dir().join("recordings");
                let _ = fs::create_dir_all(&dir);
                let safe_title: String = tab
                    .title
                    .chars()
                    .map(|c| if c.is_alphanumeric() || c == '-' || c == '_' { c } else { '_' })
                    .collect();
                let ts = std::time::SystemTime::now()
                    .duration_since(std::time::UNIX_EPOCH)
                    .map(|d| d.as_secs())
                    .unwrap_or(0);
                let path = dir.join(format!("{safe_title}-{ts}.rec"));
                if let Ok(file) = fs::File::create(&path) {
                    term.set_recording_file(Some(file));
                    self.status_message = format!("正在录制会话: {}", path.display()).into();
                }
            }
            cx.notify();
        }
    }
}

impl Render for HyperShellWorkspace {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = theme_by_id(self.settings.theme);
        let locale = self.settings.locale;
        let is_maximized = window.is_maximized();

        let active_tab_idx = self
            .active_tab_id
            .and_then(|id| self.tabs.iter().position(|t| t.id == id));
        let split_tab_idx = self
            .split_tab_id
            .and_then(|id| self.tabs.iter().position(|t| t.id == id));

        let active_kind_badge = match active_tab_idx.map(|i| self.tabs[i].kind) {
            Some(SessionKind::Local) => "LOCAL",
            Some(SessionKind::Ssh) => "SSH",
            Some(SessionKind::Sftp) => "SFTP",
            Some(SessionKind::Monitor) => "MONITOR",
            Some(SessionKind::Ops) => "OPS",
            Some(SessionKind::Plugins) => "PLUGINS",
            Some(SessionKind::Logs) => "LOGS",
            None => "IDLE",
        };
        let active_title_label = active_tab_idx
            .map(|i| self.tabs[i].title.clone())
            .unwrap_or_else(|| self.status_message.clone());
        let resolved_font = active_tab_idx
            .and_then(|i| match &self.tabs[i].body {
                TabBody::Terminal { view, .. } => Some(view.read(cx).resolved_font_name()),
                _ => None,
            })
            .unwrap_or_else(|| {
                if self.mcp_handle.is_some() {
                    SharedString::from(format!("MCP :{}", self.settings.mcp.port))
                } else {
                    SharedString::from("—")
                }
            });

        // ── 0. Custom Seamless Frameless Title Bar (34px) ──
        let title_bar = div()
            .h(px(34.0))
            .w_full()
            .flex_shrink_0()
            .flex()
            .items_center()
            .justify_between()
            .bg(rgb(theme.bg_titlebar))
            .border_b_1()
            .border_color(rgb(theme.border))
            .child(
                div()
                    .w(px(196.0))
                    .h_full()
                    .window_control_area(WindowControlArea::Drag),
            )
            .child(
                div()
                    .flex_1()
                    .h_full()
                    .flex()
                    .items_center()
                    .justify_center()
                    .window_control_area(WindowControlArea::Drag)
                    .text_xs()
                    .text_color(rgb(theme.text_secondary))
                    .child("HyperShell"),
            )
            .child(
                div()
                    .h_full()
                    .flex()
                    .items_center()
                    .child(
                        div()
                            .id("tb-dark-light")
                            .w(px(34.0))
                            .h_full()
                            .flex()
                            .items_center()
                            .justify_center()
                            .cursor_pointer()
                            .tooltip(text_tooltip(
                                "切换深色/浅色主题",
                                theme.bg_surface,
                                theme.border,
                                theme.text_primary,
                            ))
                            .hover(move |s| s.bg(rgb(theme.bg_hover)))
                            .on_mouse_down(
                                MouseButton::Left,
                                cx.listener(|this, _ev, _window, cx| {
                                    this.toggle_dark_light(cx);
                                }),
                            )
                            .child(icon(
                                match theme.variant {
                                    ThemeVariant::Dark => ICON_SUN,
                                    ThemeVariant::Light => ICON_MOON,
                                },
                                14.0,
                                theme.text_secondary,
                            )),
                    )
                    .child(
                        div()
                            .id("win-min")
                            .w(px(38.0))
                            .h_full()
                            .flex()
                            .items_center()
                            .justify_center()
                            .cursor_pointer()
                            .tooltip(text_tooltip(
                                "最小化",
                                theme.bg_surface,
                                theme.border,
                                theme.text_primary,
                            ))
                            .hover(move |s| s.bg(rgb(theme.bg_hover)))
                            .window_control_area(WindowControlArea::Min)
                            .child(icon(ICON_MINIMIZE, 13.0, theme.text_secondary)),
                    )
                    .child(
                        div()
                            .id("win-max")
                            .w(px(38.0))
                            .h_full()
                            .flex()
                            .items_center()
                            .justify_center()
                            .cursor_pointer()
                            .tooltip(text_tooltip(
                                "最大化 / 还原",
                                theme.bg_surface,
                                theme.border,
                                theme.text_primary,
                            ))
                            .hover(move |s| s.bg(rgb(theme.bg_hover)))
                            .window_control_area(WindowControlArea::Max)
                            .child(icon(
                                if is_maximized { ICON_RESTORE } else { ICON_MAXIMIZE },
                                12.0,
                                theme.text_secondary,
                            )),
                    )
                    .child(
                        div()
                            .id("win-close")
                            .w(px(40.0))
                            .h_full()
                            .flex()
                            .items_center()
                            .justify_center()
                            .cursor_pointer()
                            .tooltip(text_tooltip(
                                "关闭窗口",
                                theme.bg_surface,
                                theme.border,
                                theme.text_primary,
                            ))
                            .hover(|s| s.bg(rgb(0xe81123)))
                            .window_control_area(WindowControlArea::Close)
                            .child(icon(ICON_CLOSE, 13.0, theme.text_secondary)),
                    ),
            );

        // ── 1. Left Activity Bar (42px, exact Electron order + tooltips) ──
        let activity_bar = div()
            .w(px(42.0))
            .flex_shrink_0()
            .h_full()
            .flex()
            .flex_col()
            .items_center()
            .justify_between()
            .py(px(8.0))
            .bg(rgb(theme.bg_sidebar))
            .border_r_1()
            .border_color(rgb(theme.border))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .items_center()
                    .gap(px(4.0))
                    .child(
                        div()
                            .id("act-sidebar")
                            .w(px(30.0))
                            .h(px(30.0))
                            .rounded(px(6.0))
                            .flex()
                            .items_center()
                            .justify_center()
                            .cursor_pointer()
                            .tooltip(text_tooltip(
                                "展开/收起主侧边栏",
                                theme.bg_surface,
                                theme.border,
                                theme.text_primary,
                            ))
                            .bg(if self.sidebar_open {
                                rgb(theme.bg_active)
                            } else {
                                rgb(theme.bg_sidebar)
                            })
                            .hover(move |s| s.bg(rgb(theme.bg_hover)))
                            .on_mouse_down(
                                MouseButton::Left,
                                cx.listener(|this, _ev, _window, cx| {
                                    this.sidebar_open = !this.sidebar_open;
                                    cx.notify();
                                }),
                            )
                            .child(icon(
                                ICON_SERVER,
                                16.0,
                                if self.sidebar_open {
                                    theme.text_primary
                                } else {
                                    theme.text_secondary
                                },
                            )),
                    )
                    .child(
                        div()
                            .id("act-search")
                            .w(px(30.0))
                            .h(px(30.0))
                            .rounded(px(6.0))
                            .flex()
                            .items_center()
                            .justify_center()
                            .cursor_pointer()
                            .tooltip(text_tooltip(
                                "快捷连接 (Ctrl+K)",
                                theme.bg_surface,
                                theme.border,
                                theme.text_primary,
                            ))
                            .hover(move |s| s.bg(rgb(theme.bg_hover)))
                            .on_mouse_down(
                                MouseButton::Left,
                                cx.listener(|this, _ev, window, cx| {
                                    let input = cx.new(|cx| TextInput::new("搜索本地终端、SSH 主机...", cx));
                                    input.read(cx).focus_handle().focus(window);
                                    this.modal = ActiveModal::QuickSearch(input);
                                    cx.notify();
                                }),
                            )
                            .child(icon(ICON_SEARCH, 15.0, theme.text_secondary)),
                    )
                    .child(
                        div()
                            .id("act-workspaces")
                            .w(px(30.0))
                            .h(px(30.0))
                            .rounded(px(6.0))
                            .flex()
                            .items_center()
                            .justify_center()
                            .cursor_pointer()
                            .tooltip(text_tooltip(
                                "工作区",
                                theme.bg_surface,
                                theme.border,
                                theme.text_primary,
                            ))
                            .hover(move |s| s.bg(rgb(theme.bg_hover)))
                            .on_mouse_down(
                                MouseButton::Left,
                                cx.listener(|this, _ev, window, cx| {
                                    let input = cx.new(|cx| TextInput::new("输入工作区名称...", cx));
                                    input.read(cx).focus_handle().focus(window);
                                    this.modal = ActiveModal::Workspaces(input);
                                    cx.notify();
                                }),
                            )
                            .child(icon(ICON_GRID, 15.0, theme.text_secondary)),
                    )
                    .child(if self.is_plugin_enabled("org.hypershell.host-monitor") {
                        div()
                            .id("act-monitor")
                            .w(px(30.0))
                            .h(px(30.0))
                            .rounded(px(6.0))
                            .flex()
                            .items_center()
                            .justify_center()
                            .cursor_pointer()
                            .tooltip(text_tooltip(
                                "主机性能监控",
                                theme.bg_surface,
                                theme.border,
                                theme.text_primary,
                            ))
                            .hover(move |s| s.bg(rgb(theme.bg_hover)))
                            .on_mouse_down(
                                MouseButton::Left,
                                cx.listener(|this, _ev, _window, cx| {
                                    this.open_singleton_tab(
                                        SessionKind::Monitor,
                                        "主机性能监控",
                                        ICON_ACTIVITY,
                                        cx,
                                    );
                                }),
                            )
                            .child(icon(ICON_ACTIVITY, 15.0, theme.text_secondary))
                    } else {
                        div().id("act-monitor-hidden")
                    }),
            )
            .child(
                div()
                    .flex()
                    .flex_col()
                    .items_center()
                    .gap(px(4.0))
                    .child(
                        div()
                            .id("act-plugins")
                            .w(px(30.0))
                            .h(px(30.0))
                            .rounded(px(6.0))
                            .flex()
                            .items_center()
                            .justify_center()
                            .cursor_pointer()
                            .tooltip(text_tooltip(
                                "插件管理",
                                theme.bg_surface,
                                theme.border,
                                theme.text_primary,
                            ))
                            .hover(move |s| s.bg(rgb(theme.bg_hover)))
                            .on_mouse_down(
                                MouseButton::Left,
                                cx.listener(|this, _ev, _window, cx| {
                                    this.open_singleton_tab(
                                        SessionKind::Plugins,
                                        "插件管理",
                                        ICON_PUZZLE,
                                        cx,
                                    );
                                }),
                            )
                            .child(icon(ICON_PUZZLE, 15.0, theme.text_secondary)),
                    )
                    .child(
                        div()
                            .id("act-logs")
                            .w(px(30.0))
                            .h(px(30.0))
                            .rounded(px(6.0))
                            .flex()
                            .items_center()
                            .justify_center()
                            .cursor_pointer()
                            .tooltip(text_tooltip(
                                "系统日志",
                                theme.bg_surface,
                                theme.border,
                                theme.text_primary,
                            ))
                            .hover(move |s| s.bg(rgb(theme.bg_hover)))
                            .on_mouse_down(
                                MouseButton::Left,
                                cx.listener(|this, _ev, _window, cx| {
                                    this.open_singleton_tab(
                                        SessionKind::Logs,
                                        "系统日志",
                                        ICON_LOGS,
                                        cx,
                                    );
                                }),
                            )
                            .child(icon(ICON_LOGS, 15.0, theme.text_secondary)),
                    )
                    .child(
                        div()
                            .id("act-settings")
                            .w(px(30.0))
                            .h(px(30.0))
                            .rounded(px(6.0))
                            .flex()
                            .items_center()
                            .justify_center()
                            .cursor_pointer()
                            .tooltip(text_tooltip(
                                "设置",
                                theme.bg_surface,
                                theme.border,
                                theme.text_primary,
                            ))
                            .hover(move |s| s.bg(rgb(theme.bg_hover)))
                            .on_mouse_down(
                                MouseButton::Left,
                                cx.listener(|this, _ev, _window, cx| {
                                    this.modal = ActiveModal::Settings(SettingsSection::General);
                                    cx.notify();
                                }),
                            )
                            .child(icon(ICON_SETTINGS, 15.0, theme.text_secondary)),
                    ),
            );

        // ── 2. Collapsible Primary Sidebar (240px) ──
        let default_shell_for_new = self.local_shells.first().cloned();
        let sidebar_el = if self.sidebar_open {
            let mut sidebar = div()
                .w(px(240.0))
                .flex_shrink_0()
                .h_full()
                .flex()
                .flex_col()
                .bg(rgb(theme.bg_sidebar))
                .border_r_1()
                .border_color(rgb(theme.border));

            sidebar = sidebar.child(
                div()
                    .h(px(38.0))
                    .px(px(12.0))
                    .flex()
                    .items_center()
                    .justify_center()
                    .border_b_1()
                    .border_color(rgb(theme.border))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .text_sm()
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(div().text_color(rgb(theme.text_primary)).child("HyperShell"))
                            .child(div().text_color(rgb(theme.accent)).child(">_")),
                    ),
            );

            let mut body = div()
                .id("sidebar-body-scroll")
                .flex_1()
                .min_h_0()
                .flex()
                .flex_col()
                .p(px(10.0))
                .gap(px(12.0))
                .overflow_y_scroll();

            // Section 1: Local Shells
            let mut local_section = div().flex().flex_col().gap(px(4.0)).child(
                div()
                    .id("toggle-local-section")
                    .px(px(4.0))
                    .py(px(2.0))
                    .rounded(px(4.0))
                    .flex()
                    .items_center()
                    .gap(px(5.0))
                    .cursor_pointer()
                    .hover(move |s| s.bg(rgb(theme.bg_hover)))
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(|this, _ev, _window, cx| {
                            this.local_expanded = !this.local_expanded;
                            cx.notify();
                        }),
                    )
                    .child(icon(
                        if self.local_expanded {
                            ICON_CHEVRON_DOWN
                        } else {
                            ICON_CHEVRON_RIGHT
                        },
                        12.0,
                        theme.text_muted,
                    ))
                    .child(
                        div()
                            .text_xs()
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(rgb(theme.text_secondary))
                            .child(t(locale, "Local")),
                    ),
            );

            if self.local_expanded {
                local_section = local_section.child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(6.0))
                        .px(px(4.0))
                        .pb(px(4.0))
                        .child(
                            div()
                                .id("btn-new-local")
                                .px(px(8.0))
                                .py(px(3.0))
                                .rounded(px(5.0))
                                .bg(rgb(theme.bg_surface))
                                .border_1()
                                .border_color(rgb(theme.border))
                                .text_xs()
                                .text_color(rgb(theme.text_secondary))
                                .cursor_pointer()
                                .hover(move |s| s.bg(rgb(theme.bg_hover)))
                                .on_mouse_down(
                                    MouseButton::Left,
                                    cx.listener(move |this, _ev, window, cx| {
                                        if let Some(shell) = default_shell_for_new.clone() {
                                            this.open_local_tab(shell, false, window, cx);
                                        }
                                    }),
                                )
                                .child(t(locale, "New")),
                        )
                        .child(
                            div()
                                .id("btn-rescan-local")
                                .px(px(8.0))
                                .py(px(3.0))
                                .rounded(px(5.0))
                                .bg(rgb(theme.bg_surface))
                                .border_1()
                                .border_color(rgb(theme.border))
                                .text_xs()
                                .text_color(rgb(theme.text_secondary))
                                .cursor_pointer()
                                .hover(move |s| s.bg(rgb(theme.bg_hover)))
                                .on_mouse_down(
                                    MouseButton::Left,
                                    cx.listener(|this, _ev, _window, cx| {
                                        this.rescan_local_shells(cx);
                                    }),
                                )
                                .child(t(locale, "Rescan")),
                        )
                        .child(
                            div()
                                .id("btn-show-hidden-local")
                                .px(px(8.0))
                                .py(px(3.0))
                                .rounded(px(5.0))
                                .bg(rgb(if self.show_hidden_shells {
                                    theme.bg_active
                                } else {
                                    theme.bg_surface
                                }))
                                .border_1()
                                .border_color(rgb(if self.show_hidden_shells {
                                    theme.accent
                                } else {
                                    theme.border
                                }))
                                .text_xs()
                                .text_color(rgb(if self.show_hidden_shells {
                                    theme.accent
                                } else {
                                    theme.text_secondary
                                }))
                                .cursor_pointer()
                                .hover(move |s| s.bg(rgb(theme.bg_hover)))
                                .on_mouse_down(
                                    MouseButton::Left,
                                    cx.listener(|this, _ev, _window, cx| {
                                        this.show_hidden_shells = !this.show_hidden_shells;
                                        cx.notify();
                                    }),
                                )
                                .child("显示隐藏项"),
                        ),
                );

                for (idx, profile) in self.local_shells.iter().enumerate() {
                    let is_hidden = self.settings.hidden_local_shells.contains(&profile.id);
                    if is_hidden && !self.show_hidden_shells {
                        continue;
                    }
                    let profile_clone = profile.clone();
                    let shell_id_ctx = profile.id.clone();
                    local_section = local_section.child(
                        div()
                            .id(("local-shell", idx))
                            .px(px(8.0))
                            .py(px(6.0))
                            .rounded(px(6.0))
                            .flex()
                            .items_center()
                            .gap(px(9.0))
                            .cursor_pointer()
                            .hover(move |s| s.bg(rgb(theme.bg_hover)))
                            .on_mouse_down(
                                MouseButton::Left,
                                cx.listener(move |this, _ev, window, cx| {
                                    this.open_local_tab(profile_clone.clone(), false, window, cx);
                                }),
                            )
                            .on_mouse_down(
                                MouseButton::Right,
                                cx.listener(move |this, ev: &MouseDownEvent, _window, cx| {
                                    cx.stop_propagation();
                                    this.show_context_menu(
                                        ev.position,
                                        vec![
                                            ContextMenuItem {
                                                label: "连接".into(),
                                                danger: false,
                                                separator_before: false,
                                                action: ContextAction::OpenLocalShell(
                                                    shell_id_ctx.clone(),
                                                    false,
                                                ),
                                            },
                                            ContextMenuItem {
                                                label: if is_hidden {
                                                    "取消隐藏本地终端配置".into()
                                                } else {
                                                    "隐藏本地终端配置".into()
                                                },
                                                danger: false,
                                                separator_before: true,
                                                action: ContextAction::ToggleHideLocalShell(
                                                    shell_id_ctx.clone(),
                                                ),
                                            },
                                        ],
                                        cx,
                                    );
                                }),
                            )
                            .child(icon(shell_icon(&profile.id), 14.0, theme.text_muted))
                            .child(
                                div()
                                    .text_xs()
                                    .text_color(rgb(if is_hidden {
                                        theme.text_muted
                                    } else {
                                        theme.text_primary
                                    }))
                                    .child(profile.label.clone()),
                            ),
                    );
                }
            }
            body = body.child(local_section);

            // Section 2: SSH Hosts
            let mut ssh_section = div().flex().flex_col().gap(px(4.0)).child(
                div()
                    .px(px(4.0))
                    .py(px(2.0))
                    .flex()
                    .items_center()
                    .justify_between()
                    .child(
                        div()
                            .id("toggle-ssh-section")
                            .flex()
                            .items_center()
                            .gap(px(5.0))
                            .cursor_pointer()
                            .on_mouse_down(
                                MouseButton::Left,
                                cx.listener(|this, _ev, _window, cx| {
                                    this.ssh_expanded = !this.ssh_expanded;
                                    cx.notify();
                                }),
                            )
                            .child(icon(
                                if self.ssh_expanded {
                                    ICON_CHEVRON_DOWN
                                } else {
                                    ICON_CHEVRON_RIGHT
                                },
                                12.0,
                                theme.text_muted,
                            ))
                            .child(
                                div()
                                    .text_xs()
                                    .font_weight(FontWeight::MEDIUM)
                                    .text_color(rgb(theme.text_secondary))
                                    .child(t(locale, "Hosts")),
                            ),
                    )
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(2.0))
                            .child(
                                div()
                                    .id("search-ssh-hosts")
                                    .w(px(22.0))
                                    .h(px(22.0))
                                    .rounded(px(4.0))
                                    .flex()
                                    .items_center()
                                    .justify_center()
                                    .cursor_pointer()
                                    .hover(move |s| s.bg(rgb(theme.bg_hover)))
                                    .on_mouse_down(
                                        MouseButton::Left,
                                        cx.listener(|this, _ev, window, cx| {
                                            this.host_search_open = !this.host_search_open;
                                            if this.host_search_open {
                                                this.host_search_input
                                                    .read(cx)
                                                    .focus_handle()
                                                    .focus(window);
                                            } else {
                                                this.host_search_input
                                                    .update(cx, |i, cx| i.set_value("", cx));
                                            }
                                            cx.notify();
                                        }),
                                    )
                                    .child(icon(
                                        ICON_SEARCH,
                                        12.0,
                                        if self.host_search_open {
                                            theme.accent
                                        } else {
                                            theme.text_muted
                                        },
                                    )),
                            )
                            .child(
                                div()
                                    .id("reload-ssh-hosts")
                                    .w(px(22.0))
                                    .h(px(22.0))
                                    .rounded(px(4.0))
                                    .flex()
                                    .items_center()
                                    .justify_center()
                                    .cursor_pointer()
                                    .hover(move |s| s.bg(rgb(theme.bg_hover)))
                                    .on_mouse_down(
                                        MouseButton::Left,
                                        cx.listener(|this, _ev, _window, cx| {
                                            this.reload_ssh_hosts(cx);
                                        }),
                                    )
                                    .child(icon(ICON_REFRESH, 12.0, theme.text_muted)),
                            )
                            .child(
                                div()
                                    .id("add-ssh-host-btn")
                                    .w(px(22.0))
                                    .h(px(22.0))
                                    .rounded(px(4.0))
                                    .flex()
                                    .items_center()
                                    .justify_center()
                                    .cursor_pointer()
                                    .hover(move |s| s.bg(rgb(theme.bg_hover)))
                                    .on_mouse_down(
                                        MouseButton::Left,
                                        cx.listener(|this, _ev, window, cx| {
                                            this.open_host_form(None, window, cx);
                                        }),
                                    )
                                    .child(icon(ICON_PLUS, 13.0, theme.text_muted)),
                            ),
                    ),
            );

            if self.ssh_expanded {
                if self.host_search_open {
                    ssh_section = ssh_section.child(
                        div()
                            .px(px(4.0))
                            .pb(px(4.0))
                            .child(self.host_search_input.clone()),
                    );
                }

                let host_query = self.host_search_input.read(cx).value().to_ascii_lowercase();
                let filtered_hosts: Vec<&SshHostEntry> = self
                    .ssh_hosts
                    .iter()
                    .filter(|h| {
                        host_query.is_empty()
                            || h.name.to_ascii_lowercase().contains(&host_query)
                            || h.hostname.to_ascii_lowercase().contains(&host_query)
                    })
                    .collect();

                ssh_section = ssh_section.child(
                    div()
                        .px(px(6.0))
                        .pt(px(2.0))
                        .pb(px(2.0))
                        .text_size(px(10.0))
                        .text_color(rgb(theme.text_muted))
                        .child(format!(
                            "{} · {}",
                            t(locale, "UNGROUPED"),
                            filtered_hosts.len()
                        )),
                );

                for (idx, host) in filtered_hosts.into_iter().enumerate() {
                    let host_for_open = host.clone();
                    let host_id_ctx = host.id.clone();
                    let host_name_ctx = host.name.clone();
                    let host_for_edit_port = host.port;
                    let host_for_edit_user = host.username.clone();
                    let host_for_edit_hostname = host.hostname.clone();
                    let ssh_addr_ctx = format!("{}@{}:{}", host.username, host.hostname, host.port);
                    let custom_bar_color = {
                        let c = parse_hex_color(&host.color, theme.success);
                        if c != theme.success && c != 0x059669 {
                            Some(c)
                        } else {
                            None
                        }
                    };
                    ssh_section = ssh_section.child(
                        div()
                            .id(("ssh-host", idx))
                            .px(px(6.0))
                            .py(px(6.0))
                            .rounded(px(6.0))
                            .flex()
                            .items_center()
                            .gap(px(7.0))
                            .cursor_pointer()
                            .hover(move |s| s.bg(rgb(theme.bg_hover)))
                            .on_mouse_down(
                                MouseButton::Left,
                                cx.listener(move |this, _ev, window, cx| {
                                    this.open_ssh_tab(host_for_open.clone(), window, cx);
                                }),
                            )
                            .on_mouse_down(
                                MouseButton::Right,
                                cx.listener(move |this, ev: &MouseDownEvent, _window, cx| {
                                    cx.stop_propagation();
                                    let hid = host_id_ctx.clone();
                                    let ssh_cmd = format!("ssh -p {} {}@{}", host_for_edit_port, host_for_edit_user, host_for_edit_hostname);
                                    this.show_host_context_menu(
                                        ev.position,
                                        hid.clone(),
                                        vec![
                                            ContextMenuItem {
                                                label: "连接".into(),
                                                danger: false,
                                                separator_before: false,
                                                action: ContextAction::OpenSshHost(hid.clone()),
                                            },
                                            ContextMenuItem {
                                                label: "编辑主机".into(),
                                                danger: false,
                                                separator_before: true,
                                                action: ContextAction::EditHost(hid.clone()),
                                            },
                                            ContextMenuItem {
                                                label: "复制主机名".into(),
                                                danger: false,
                                                separator_before: false,
                                                action: ContextAction::CopyText(host_name_ctx.clone()),
                                            },
                                            ContextMenuItem {
                                                label: "复制地址".into(),
                                                danger: false,
                                                separator_before: false,
                                                action: ContextAction::CopyText(ssh_addr_ctx.clone()),
                                            },
                                            ContextMenuItem {
                                                label: "复制 SSH 命令".into(),
                                                danger: false,
                                                separator_before: false,
                                                action: ContextAction::CopyText(ssh_cmd),
                                            },
                                            ContextMenuItem {
                                                label: "复制主机".into(),
                                                danger: false,
                                                separator_before: false,
                                                action: ContextAction::DuplicateHost(hid.clone()),
                                            },
                                            ContextMenuItem {
                                                label: "SFTP 文件管理".into(),
                                                danger: false,
                                                separator_before: true,
                                                action: ContextAction::OpenSftpHost(hid.clone()),
                                            },
                                            ContextMenuItem {
                                                label: "Docker 管理".into(),
                                                danger: false,
                                                separator_before: false,
                                                action: ContextAction::OpenOpsHost(
                                                    hid.clone(),
                                                    OpsSubTab::Docker,
                                                ),
                                            },
                                            ContextMenuItem {
                                                label: "进程与端口管理".into(),
                                                danger: false,
                                                separator_before: false,
                                                action: ContextAction::OpenOpsHost(
                                                    hid.clone(),
                                                    OpsSubTab::Processes,
                                                ),
                                            },
                                            ContextMenuItem {
                                                label: "连接历史".into(),
                                                danger: false,
                                                separator_before: true,
                                                action: ContextAction::OpenLogs,
                                            },
                                            ContextMenuItem {
                                                label: "删除".into(),
                                                danger: true,
                                                separator_before: true,
                                                action: ContextAction::DeleteHost(hid.clone()),
                                            },
                                            ContextMenuItem {
                                                label: "重命名".into(),
                                                danger: false,
                                                separator_before: false,
                                                action: ContextAction::EditHost(hid.clone()),
                                            },
                                            ContextMenuItem {
                                                label: "属性".into(),
                                                danger: false,
                                                separator_before: false,
                                                action: ContextAction::ShowHostInfo(hid),
                                            },
                                        ],
                                        cx,
                                    );
                                }),
                            )
                            .child(
                                div()
                                    .w(px(3.0))
                                    .h(px(16.0))
                                    .rounded_full()
                                    .flex_shrink_0()
                                    .bg(rgb(custom_bar_color.unwrap_or(theme.bg_sidebar))),
                            )
                            .child(
                                div()
                                    .w(px(7.0))
                                    .h(px(7.0))
                                    .rounded_full()
                                    .flex_shrink_0()
                                    .bg(rgb(theme.success)),
                            )
                            .child(
                                div()
                                    .min_w_0()
                                    .flex_1()
                                    .text_xs()
                                    .font_weight(FontWeight::MEDIUM)
                                    .text_color(rgb(theme.text_primary))
                                    .child(host.name.clone()),
                            ),
                    );
                }
            }
            body = body.child(ssh_section);

            sidebar = sidebar.child(body);

            // Electron-style Session Recovery banner right above footer
            if !self.recoverable_sessions.is_empty() && self.tabs.is_empty() {
                let count = self.recoverable_sessions.len();
                sidebar = sidebar.child(
                    div()
                        .px(px(12.0))
                        .py(px(10.0))
                        .border_t_1()
                        .border_color(rgb(theme.border))
                        .flex()
                        .flex_col()
                        .gap(px(8.0))
                        .child(
                            div()
                                .text_xs()
                                .text_color(rgb(theme.text_secondary))
                                .child(format!("恢复上次会话中的 {count} 个会话？")),
                        )
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap(px(8.0))
                                .child(
                                    div()
                                        .id("btn-recover-sessions")
                                        .px(px(12.0))
                                        .py(px(4.0))
                                        .rounded(px(5.0))
                                        .bg(rgb(theme.bg_active))
                                        .border_1()
                                        .border_color(rgb(theme.accent))
                                        .text_xs()
                                        .text_color(rgb(theme.accent))
                                        .cursor_pointer()
                                        .on_mouse_down(
                                            MouseButton::Left,
                                            cx.listener(|this, _ev, window, cx| {
                                                this.restore_saved_sessions(window, cx);
                                            }),
                                        )
                                        .child("恢复"),
                                )
                                .child(
                                    div()
                                        .id("btn-dismiss-sessions")
                                        .px(px(8.0))
                                        .py(px(4.0))
                                        .rounded(px(5.0))
                                        .text_xs()
                                        .text_color(rgb(theme.text_muted))
                                        .cursor_pointer()
                                        .hover(move |s| s.bg(rgb(theme.bg_hover)))
                                        .on_mouse_down(
                                            MouseButton::Left,
                                            cx.listener(|this, _ev, _window, cx| {
                                                this.dismiss_saved_sessions(cx);
                                            }),
                                        )
                                        .child("忽略"),
                                ),
                        ),
                );
            }

            sidebar = sidebar.child(
                div()
                    .h(px(28.0))
                    .px(px(12.0))
                    .border_t_1()
                    .border_color(rgb(theme.border))
                    .flex()
                    .items_center()
                    .justify_end()
                    .text_size(px(11.0))
                    .text_color(rgb(theme.text_muted))
                    .child("HyperShell>_ v0.4.0"),
            );

            Some(sidebar)
        } else {
            None
        };

        // ── 3. Sleek Tab Bar (38px) ──
        let mut tabs_strip = div()
            .flex_1()
            .min_w_0()
            .h_full()
            .flex()
            .items_end()
            .gap(px(2.0))
            .pl(px(4.0));

        for tab in &self.tabs {
            let tab_id = tab.id;
            let is_active = self.active_tab_id == Some(tab_id);
            let is_split = self.split_tab_id == Some(tab_id);
            let tab_accent = tab.accent_override.unwrap_or(theme.accent);
            let icon_color = if is_active {
                tab_accent
            } else {
                theme.text_muted
            };
            tabs_strip = tabs_strip.child(
                div()
                    .id(("tab", tab_id))
                    .h(px(34.0))
                    .px(px(12.0))
                    .rounded_t(px(6.0))
                    .flex()
                    .items_center()
                    .gap(px(7.0))
                    .cursor_pointer()
                    .bg(if is_active {
                        rgb(theme.bg_tab_active)
                    } else if is_split {
                        rgb(theme.bg_active)
                    } else {
                        rgb(theme.bg_sidebar)
                    })
                    .border_t_2()
                    .border_color(if is_active {
                        rgb(tab_accent)
                    } else {
                        rgb(theme.bg_sidebar)
                    })
                    .hover(move |s| {
                        if is_active {
                            s
                        } else {
                            s.bg(rgb(theme.bg_hover))
                        }
                    })
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(move |this, _ev, window, cx| {
                            this.select_tab(tab_id, window, cx);
                        }),
                    )
                    .on_mouse_down(
                        MouseButton::Right,
                        cx.listener(move |this, ev: &MouseDownEvent, _window, cx| {
                            cx.stop_propagation();
                            this.show_tab_context_menu(
                                ev.position,
                                tab_id,
                                vec![
                                    ContextMenuItem {
                                        label: "关闭标签页   Ctrl+W".into(),
                                        danger: false,
                                        separator_before: false,
                                        action: ContextAction::CloseTab(tab_id),
                                    },
                                    ContextMenuItem {
                                        label: "关闭其他标签页".into(),
                                        danger: false,
                                        separator_before: false,
                                        action: ContextAction::CloseOtherTabs(tab_id),
                                    },
                                    ContextMenuItem {
                                        label: "关闭右侧标签页".into(),
                                        danger: false,
                                        separator_before: false,
                                        action: ContextAction::CloseTabsRight(tab_id),
                                    },
                                    ContextMenuItem {
                                        label: "向右拆分".into(),
                                        danger: false,
                                        separator_before: true,
                                        action: ContextAction::SplitTabRight(tab_id),
                                    },
                                    ContextMenuItem {
                                        label: "向下拆分".into(),
                                        danger: false,
                                        separator_before: false,
                                        action: ContextAction::SplitTabDown(tab_id),
                                    },
                                ],
                                cx,
                            );
                        }),
                    )
                    .child(icon(tab.icon_path, 13.0, icon_color))
                    .child(
                        div()
                            .text_xs()
                            .font_weight(if is_active {
                                FontWeight::MEDIUM
                            } else {
                                FontWeight::NORMAL
                            })
                            .text_color(if is_active {
                                rgb(tab.accent_override.unwrap_or(theme.text_primary))
                            } else {
                                rgb(theme.text_secondary)
                            })
                            .child(tab.title.clone()),
                    )
                    .child(
                        div()
                            .id(("close-tab", tab_id))
                            .w(px(18.0))
                            .h(px(18.0))
                            .rounded(px(4.0))
                            .flex()
                            .items_center()
                            .justify_center()
                            .hover(move |s| s.bg(rgb(theme.bg_hover)))
                            .on_mouse_down(
                                MouseButton::Left,
                                cx.listener(move |this, _ev, window, cx| {
                                    cx.stop_propagation();
                                    this.close_tab(tab_id, window, cx);
                                }),
                            )
                            .child(icon(ICON_CLOSE, 11.0, theme.text_muted)),
                    ),
            );
        }

        tabs_strip = tabs_strip.child(
            div()
                .id("new-tab-btn")
                .mb(px(5.0))
                .ml(px(4.0))
                .w(px(24.0))
                .h(px(24.0))
                .rounded(px(5.0))
                .flex()
                .items_center()
                .justify_center()
                .cursor_pointer()
                .tooltip(text_tooltip(
                    "新建标签页 (本地终端 / SSH 主机)",
                    theme.bg_surface,
                    theme.border,
                    theme.text_primary,
                ))
                .hover(move |s| s.bg(rgb(theme.bg_hover)))
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(|this, ev: &MouseDownEvent, _window, cx| {
                        cx.stop_propagation();
                        let mut items = Vec::new();
                        for sh in &this.local_shells {
                            if !this.settings.hidden_local_shells.contains(&sh.id) {
                                items.push(ContextMenuItem {
                                    label: format!(">_  {}", sh.label),
                                    danger: false,
                                    separator_before: false,
                                    action: ContextAction::OpenLocalShell(sh.id.clone(), false),
                                });
                            }
                        }
                        for (i, host) in this.ssh_hosts.iter().enumerate() {
                            items.push(ContextMenuItem {
                                label: format!("●  {}", host.name),
                                danger: false,
                                separator_before: i == 0 && !items.is_empty(),
                                action: ContextAction::OpenSshHost(host.id.clone()),
                            });
                        }
                        this.show_context_menu(ev.position, items, cx);
                    }),
                )
                .child(icon(ICON_PLUS, 13.0, theme.text_secondary)),
        );

        let is_qcmd_open = matches!(self.right_sidebar, RightSidebarMode::QuickCommands);
        let tab_bar = div()
            .h(px(38.0))
            .w_full()
            .flex_shrink_0()
            .flex()
            .items_center()
            .justify_between()
            .bg(rgb(theme.bg_sidebar))
            .border_b_1()
            .border_color(rgb(theme.border))
            .child(tabs_strip)
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(4.0))
                    .pr(px(10.0))
                    .child(
                        div()
                            .id("tabbar-recordings")
                            .w(px(26.0))
                            .h(px(26.0))
                            .rounded(px(5.0))
                            .flex()
                            .items_center()
                            .justify_center()
                            .cursor_pointer()
                            .tooltip(text_tooltip(
                                "浏览录制",
                                theme.bg_surface,
                                theme.border,
                                theme.text_primary,
                            ))
                            .hover(move |s| s.bg(rgb(theme.bg_hover)))
                            .on_mouse_down(
                                MouseButton::Left,
                                cx.listener(|this, _ev, _window, cx| {
                                    this.modal = ActiveModal::Recordings(None);
                                    cx.notify();
                                }),
                            )
                            .child(icon(ICON_FOLDER, 14.0, theme.text_muted)),
                    )
                    .child(
                        div()
                            .id("tabbar-broadcast")
                            .w(px(26.0))
                            .h(px(26.0))
                            .rounded(px(5.0))
                            .flex()
                            .items_center()
                            .justify_center()
                            .cursor_pointer()
                            .tooltip(text_tooltip(
                                "命令广播",
                                theme.bg_surface,
                                theme.border,
                                theme.text_primary,
                            ))
                            .bg(if self.broadcast_enabled {
                                rgb(theme.bg_active)
                            } else {
                                rgb(theme.bg_sidebar)
                            })
                            .hover(move |s| s.bg(rgb(theme.bg_hover)))
                            .on_mouse_down(
                                MouseButton::Left,
                                cx.listener(|this, _ev, _window, cx| {
                                    this.broadcast_enabled = !this.broadcast_enabled;
                                    if this.broadcast_enabled {
                                        this.broadcast_target_tabs = this
                                            .tabs
                                            .iter()
                                            .filter(|t| {
                                                matches!(t.kind, SessionKind::Local | SessionKind::Ssh)
                                            })
                                            .map(|t| t.id)
                                            .collect();
                                    }
                                    cx.notify();
                                }),
                            )
                            .child(icon(
                                ICON_BROADCAST,
                                14.0,
                                if self.broadcast_enabled {
                                    theme.accent
                                } else {
                                    theme.text_muted
                                },
                            )),
                    )
                    .child(
                        div()
                            .id("tabbar-quick-cmds")
                            .w(px(26.0))
                            .h(px(26.0))
                            .rounded(px(5.0))
                            .flex()
                            .items_center()
                            .justify_center()
                            .cursor_pointer()
                            .tooltip(text_tooltip(
                                "快捷指令中心",
                                theme.bg_surface,
                                theme.border,
                                theme.text_primary,
                            ))
                            .bg(if is_qcmd_open {
                                rgb(theme.bg_active)
                            } else {
                                rgb(theme.bg_sidebar)
                            })
                            .hover(move |s| s.bg(rgb(theme.bg_hover)))
                            .on_mouse_down(
                                MouseButton::Left,
                                cx.listener(|this, _ev, _window, cx| {
                                    this.right_sidebar = if matches!(
                                        this.right_sidebar,
                                        RightSidebarMode::QuickCommands
                                    ) {
                                        RightSidebarMode::None
                                    } else {
                                        RightSidebarMode::QuickCommands
                                    };
                                    cx.notify();
                                }),
                            )
                            .child(icon(
                                ICON_LIST,
                                14.0,
                                if is_qcmd_open {
                                    theme.accent
                                } else {
                                    theme.text_muted
                                },
                            )),
                    ),
            );

        // ── 4. Main Content Area (Terminal / SFTP / Monitor / Ops / Logs) ──
        let main_area = match active_tab_idx {
            Some(idx) => match &self.tabs[idx].body {
                TabBody::Terminal { view, host_id, .. } => {
                    let primary = view.clone();
                    let is_logging = primary.read(cx).is_logging_transcript();
                    let is_recording = primary.read(cx).is_recording();
                    let ssh_host_id = host_id.clone();
                    let mut pane = if let Some(s_idx) = split_tab_idx {
                        if let TabBody::Terminal { view: ref sec, .. } = self.tabs[s_idx].body {
                            if self.split_vertical {
                                div()
                                    .relative()
                                    .flex_1()
                                    .min_h_0()
                                    .w_full()
                                    .flex()
                                    .flex_col()
                                    .child(div().flex_1().min_h_0().w_full().child(primary))
                                    .child(div().h(px(1.0)).w_full().bg(rgb(theme.border)))
                                    .child(div().flex_1().min_h_0().w_full().child(sec.clone()))
                            } else {
                                div()
                                    .relative()
                                    .flex_1()
                                    .min_h_0()
                                    .w_full()
                                    .flex()
                                    .flex_row()
                                    .child(div().flex_1().h_full().child(primary))
                                    .child(div().w(px(1.0)).h_full().bg(rgb(theme.border)))
                                    .child(div().flex_1().h_full().child(sec.clone()))
                            }
                        } else {
                            div().relative().flex_1().min_h_0().w_full().child(primary)
                        }
                    } else {
                        div().relative().flex_1().min_h_0().w_full().child(primary)
                    };

                    // Electron-style floating 6-button toolbar in top-right of terminal
                    let mut float_bar = div()
                        .absolute()
                        .top(px(8.0))
                        .right(px(12.0))
                        .px(px(6.0))
                        .py(px(4.0))
                        .rounded(px(7.0))
                        .bg(rgb(theme.bg_surface))
                        .border_1()
                        .border_color(rgb(theme.border))
                        .shadow_sm()
                        .flex()
                        .items_center()
                        .gap(px(4.0))
                        .child(
                            div()
                                .id("term-float-transcript")
                                .w(px(26.0))
                                .h(px(24.0))
                                .rounded(px(4.0))
                                .flex()
                                .items_center()
                                .justify_center()
                                .cursor_pointer()
                                .tooltip(text_tooltip(
                                    if is_logging {
                                        "停止文本记录"
                                    } else {
                                        "开始文本记录"
                                    },
                                    theme.bg_surface,
                                    theme.border,
                                    theme.text_primary,
                                ))
                                .bg(if is_logging {
                                    rgb(theme.bg_active)
                                } else {
                                    rgb(theme.bg_surface)
                                })
                                .hover(move |s| s.bg(rgb(theme.bg_hover)))
                                .on_mouse_down(
                                    MouseButton::Left,
                                    cx.listener(|this, _ev, _window, cx| {
                                        this.toggle_active_transcript(cx);
                                    }),
                                )
                                .child(icon(
                                    ICON_TEXT_LOG,
                                    13.0,
                                    if is_logging {
                                        theme.accent
                                    } else {
                                        theme.text_secondary
                                    },
                                )),
                        );

                    if let Some(ref hid) = ssh_host_id {
                        let hid_sftp = hid.clone();
                        float_bar = float_bar.child(
                            div()
                                .id("term-float-sftp")
                                .w(px(26.0))
                                .h(px(24.0))
                                .rounded(px(4.0))
                                .flex()
                                .items_center()
                                .justify_center()
                                .cursor_pointer()
                                .tooltip(text_tooltip(
                                    "在当前目录打开 SFTP",
                                    theme.bg_surface,
                                    theme.border,
                                    theme.text_primary,
                                ))
                                .hover(move |s| s.bg(rgb(theme.bg_hover)))
                                .on_mouse_down(
                                    MouseButton::Left,
                                    cx.listener(move |this, _ev, _window, cx| {
                                        this.open_sftp_tab(Some(hid_sftp.clone()), cx);
                                    }),
                                )
                                .child(icon(ICON_FOLDER, 13.0, theme.text_secondary)),
                        );
                    }

                    float_bar = float_bar.child(
                        div()
                            .id("term-float-record")
                            .w(px(26.0))
                            .h(px(24.0))
                            .rounded(px(4.0))
                            .flex()
                            .items_center()
                            .justify_center()
                            .cursor_pointer()
                            .tooltip(text_tooltip(
                                if is_recording {
                                    "停止录制"
                                } else {
                                    "录制"
                                },
                                theme.bg_surface,
                                theme.border,
                                theme.text_primary,
                            ))
                            .bg(if is_recording {
                                rgb(theme.bg_active)
                            } else {
                                rgb(theme.bg_surface)
                            })
                            .hover(move |s| s.bg(rgb(theme.bg_hover)))
                            .on_mouse_down(
                                MouseButton::Left,
                                cx.listener(|this, _ev, _window, cx| {
                                    this.toggle_active_recording(cx);
                                }),
                            )
                            .child(icon(
                                ICON_RECORD,
                                12.0,
                                if is_recording {
                                    theme.danger
                                } else {
                                    theme.text_secondary
                                },
                            )),
                    );

                    if let Some(hid) = ssh_host_id {
                        let hid_dk = hid.clone();
                        let hid_mon = hid.clone();
                        let hid_proc = hid;
                        let is_mon_open = matches!(
                            &self.right_sidebar,
                            RightSidebarMode::HostMonitor(id) if id == &hid_mon
                        );
                        float_bar = float_bar
                            .child(
                                div()
                                    .id("term-float-docker")
                                    .w(px(26.0))
                                    .h(px(24.0))
                                    .rounded(px(4.0))
                                    .flex()
                                    .items_center()
                                    .justify_center()
                                    .cursor_pointer()
                                    .tooltip(text_tooltip(
                                        "容器管理",
                                        theme.bg_surface,
                                        theme.border,
                                        theme.text_primary,
                                    ))
                                    .hover(move |s| s.bg(rgb(theme.bg_hover)))
                                    .on_mouse_down(
                                        MouseButton::Left,
                                        cx.listener(move |this, _ev, window, cx| {
                                            this.execute_context_action(
                                                ContextAction::OpenOpsHost(
                                                    hid_dk.clone(),
                                                    OpsSubTab::Docker,
                                                ),
                                                window,
                                                cx,
                                            );
                                        }),
                                    )
                                    .child(icon(ICON_DOCKER, 13.0, theme.text_secondary)),
                            )
                            .child(
                                div()
                                    .id("term-float-mon")
                                    .w(px(26.0))
                                    .h(px(24.0))
                                    .rounded(px(4.0))
                                    .flex()
                                    .items_center()
                                    .justify_center()
                                    .cursor_pointer()
                                    .tooltip(text_tooltip(
                                        "主机性能监控 (打开右侧边栏)",
                                        theme.bg_surface,
                                        theme.border,
                                        theme.text_primary,
                                    ))
                                    .bg(if is_mon_open {
                                        rgb(theme.bg_active)
                                    } else {
                                        rgb(theme.bg_surface)
                                    })
                                    .hover(move |s| s.bg(rgb(theme.bg_hover)))
                                    .on_mouse_down(
                                        MouseButton::Left,
                                        cx.listener(move |this, _ev, _window, cx| {
                                            if matches!(
                                                &this.right_sidebar,
                                                RightSidebarMode::HostMonitor(id) if id == &hid_mon
                                            ) {
                                                this.right_sidebar = RightSidebarMode::None;
                                            } else {
                                                if !this
                                                    .monitor_state
                                                    .watched_host_ids
                                                    .contains(&hid_mon)
                                                {
                                                    this.monitor_state
                                                        .watched_host_ids
                                                        .push(hid_mon.clone());
                                                }
                                                this.right_sidebar =
                                                    RightSidebarMode::HostMonitor(hid_mon.clone());
                                                this.monitor_refresh_all(cx);
                                            }
                                            cx.notify();
                                        }),
                                    )
                                    .child(icon(
                                        ICON_ACTIVITY,
                                        13.0,
                                        if is_mon_open {
                                            theme.accent
                                        } else {
                                            theme.text_secondary
                                        },
                                    )),
                            )
                            .child(
                                div()
                                    .id("term-float-proc")
                                    .w(px(26.0))
                                    .h(px(24.0))
                                    .rounded(px(4.0))
                                    .flex()
                                    .items_center()
                                    .justify_center()
                                    .cursor_pointer()
                                    .tooltip(text_tooltip(
                                        "进程与端口管理",
                                        theme.bg_surface,
                                        theme.border,
                                        theme.text_primary,
                                    ))
                                    .hover(move |s| s.bg(rgb(theme.bg_hover)))
                                    .on_mouse_down(
                                        MouseButton::Left,
                                        cx.listener(move |this, _ev, window, cx| {
                                            this.execute_context_action(
                                                ContextAction::OpenOpsHost(
                                                    hid_proc.clone(),
                                                    OpsSubTab::Processes,
                                                ),
                                                window,
                                                cx,
                                            );
                                        }),
                                    )
                                    .child(icon(ICON_NETWORK, 13.0, theme.text_secondary)),
                            );
                    }

                    pane = pane.child(float_bar);
                    pane
                }
                TabBody::Sftp(state) => {
                    let tab_id = self.tabs[idx].id;
                    self.render_sftp_panel(tab_id, state, theme, locale, cx)
                }
                TabBody::Monitor => self.render_monitor_panel(theme, locale, cx),
                TabBody::Ops => self.render_ops_panel(theme, locale, cx),
                TabBody::Plugins => self.render_plugins_panel(theme, locale, cx),
                TabBody::Logs => self.render_logs_panel(theme, locale, cx),
            },
            None => {
                // 1:1 Electron HyperShell Welcome Screen
                let mut shell_chips = div()
                    .max_w(px(540.0))
                    .flex()
                    .flex_wrap()
                    .items_center()
                    .justify_center()
                    .gap(px(10.0));
                for (idx, shell) in self.local_shells.iter().enumerate() {
                    let s_clone = shell.clone();
                    shell_chips = shell_chips.child(
                        div()
                            .id(("welcome-shell-chip", idx))
                            .px(px(14.0))
                            .py(px(7.0))
                            .rounded(px(99.0))
                            .bg(rgb(theme.bg_surface))
                            .border_1()
                            .border_color(rgb(theme.border))
                            .flex()
                            .items_center()
                            .gap(px(7.0))
                            .cursor_pointer()
                            .hover(move |s| s.bg(rgb(theme.bg_hover)).border_color(rgb(theme.accent)))
                            .on_mouse_down(
                                MouseButton::Left,
                                cx.listener(move |this, _ev, window, cx| {
                                    this.open_local_tab(s_clone.clone(), false, window, cx);
                                }),
                            )
                            .child(icon(shell_icon(&shell.id), 14.0, theme.text_secondary))
                            .child(
                                div()
                                    .text_xs()
                                    .text_color(rgb(theme.text_primary))
                                    .child(shell.label.clone()),
                            ),
                    );
                }

                div()
                    .flex_1()
                    .min_h_0()
                    .w_full()
                    .flex()
                    .flex_col()
                    .items_center()
                    .justify_center()
                    .gap(px(18.0))
                    .bg(rgb(theme.bg_surface))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .text_size(px(40.0))
                            .font_weight(FontWeight::BOLD)
                            .child(div().text_color(rgb(theme.text_primary)).child("HyperShell"))
                            .child(div().text_color(rgb(theme.accent)).child(">_|")),
                    )
                    .child(
                        div()
                            .text_xs()
                            .text_color(rgb(theme.text_muted))
                            .child("Click to connect"),
                    )
                    .child(shell_chips)
                    .child(
                        div()
                            .pt(px(8.0))
                            .flex()
                            .items_center()
                            .gap(px(6.0))
                            .text_xs()
                            .text_color(rgb(theme.text_muted))
                            .child("or press")
                            .child(
                                div()
                                    .px(px(6.0))
                                    .py(px(2.0))
                                    .rounded(px(4.0))
                                    .bg(rgb(theme.bg_canvas))
                                    .border_1()
                                    .border_color(rgb(theme.border))
                                    .text_size(px(11.0))
                                    .text_color(rgb(theme.text_secondary))
                                    .child("Ctrl+K"),
                            )
                            .child("to search hosts"),
                    )
            }
        };

        // ── 5. Bottom Status Bar (24px) ──
        let status_left = if active_tab_idx.is_none() {
            div()
                .flex()
                .items_center()
                .gap(px(8.0))
                .child(div().text_color(rgb(theme.text_muted)).child("无活动会话"))
        } else {
            div()
                .flex()
                .items_center()
                .gap(px(8.0))
                .child(
                    div()
                        .w(px(6.0))
                        .h(px(6.0))
                        .rounded_full()
                        .bg(rgb(theme.success)),
                )
                .child(
                    div()
                        .text_color(rgb(theme.text_secondary))
                        .child(active_title_label),
                )
                .child(
                    div()
                        .px(px(5.0))
                        .py(px(0.5))
                        .rounded(px(3.0))
                        .bg(rgb(theme.bg_surface))
                        .border_1()
                        .border_color(rgb(theme.border))
                        .text_size(px(10.0))
                        .text_color(rgb(theme.text_secondary))
                        .child(active_kind_badge),
                )
                .child(div().text_color(rgb(theme.text_muted)).child(resolved_font))
        };

        let status_bar = div()
            .h(px(24.0))
            .w_full()
            .flex_shrink_0()
            .px(px(10.0))
            .flex()
            .items_center()
            .justify_between()
            .bg(rgb(theme.bg_sidebar))
            .border_t_1()
            .border_color(rgb(theme.border))
            .text_size(px(11.0))
            .text_color(rgb(theme.text_muted))
            .child(status_left)
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(10.0))
                    .child(
                        div()
                            .text_color(if self.mcp_handle.is_some() {
                                rgb(theme.success)
                            } else {
                                rgb(theme.text_muted)
                            })
                            .child(if self.mcp_handle.is_some() {
                                format!("● MCP :{}", self.settings.mcp.port)
                            } else {
                                "○ MCP".into()
                            }),
                    )
                    .child(format!(
                        "{} {}",
                        self.tabs.len(),
                        t(locale, "sessions")
                    )),
            );

        let mut middle_row = div()
            .flex_1()
            .min_h_0()
            .w_full()
            .flex()
            .flex_row()
            .child(activity_bar);

        if let Some(sb) = sidebar_el {
            middle_row = middle_row.child(sb);
        }

        let mut center_col = div()
            .flex_1()
            .min_w_0()
            .h_full()
            .flex()
            .flex_col();

        if let Some(bcast) = self.render_broadcast_bar(theme, cx) {
            center_col = center_col.child(bcast);
        }

        center_col = center_col.child(tab_bar).child(main_area);
        middle_row = middle_row.child(center_col);

        if let Some(right_sb) = self.render_right_sidebar(theme, locale, cx) {
            middle_row = middle_row.child(right_sb);
        }

        let mut root = div()
            .relative()
            .size_full()
            .flex()
            .flex_col()
            .bg(rgb(theme.bg_canvas))
            .text_color(rgb(theme.text_primary))
            .on_key_down(cx.listener(Self::on_global_key_down))
            .child(title_bar)
            .child(middle_row)
            .child(status_bar);

        if let Some(modal_overlay) = self.render_active_modal(theme, locale, cx) {
            root = root.child(modal_overlay);
        }

        if let Some(ctx_menu) = self.render_context_menu(theme, window, cx) {
            root = root.child(ctx_menu);
        }

        root
    }
}
