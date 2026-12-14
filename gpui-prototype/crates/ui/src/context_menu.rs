use crate::icons::{
    ICON_ACTIVITY, ICON_COPY, ICON_DOCKER, ICON_EDIT, ICON_FOLDER, ICON_NETWORK, ICON_PLAY,
    ICON_REFRESH, ICON_SETTINGS, ICON_TERMINAL, ICON_TRASH, icon,
};
use crate::workspace::{HyperShellWorkspace, parse_hex_color};

fn menu_icon_for(label: &str) -> Option<&'static str> {
    let l = label.trim();
    Some(match l {
        s if s.starts_with("连接历史") => ICON_REFRESH,
        s if s.starts_with("连接") => ICON_PLAY,
        s if s.starts_with("编辑") || s.starts_with("重命名") => ICON_EDIT,
        s if s.starts_with("复制 SSH") => ICON_TERMINAL,
        s if s.starts_with("复制") => ICON_COPY,
        s if s.starts_with("SFTP") => ICON_FOLDER,
        s if s.starts_with("Docker") => ICON_DOCKER,
        s if s.starts_with("进程") => ICON_NETWORK,
        s if s.starts_with("删除") => ICON_TRASH,
        s if s.starts_with("属性") => ICON_SETTINGS,
        s if s.starts_with("添加到主机监控") => ICON_ACTIVITY,
        _ => return None,
    })
}
use gpui::{
    Context, Div, InteractiveElement, MouseButton, ParentElement, Pixels, Point,
    StatefulInteractiveElement, Styled, Window, div, px, rgb,
};
use hypershell_core::AppTheme;
use uuid::Uuid;

const MENU_COLORS: &[&str] = &[
    "#ef4444", "#f97316", "#d97706", "#059669", "#2563eb", "#0891b2", "#7c3aed", "#db2777",
];

#[derive(Clone)]
pub(crate) enum ContextAction {
    // Host actions
    OpenSshHost(String),
    OpenSftpHost(String),
    OpenOpsHost(String, crate::workspace::OpsSubTab),
    #[allow(dead_code)]
    AddMonitorHost(String),
    EditHost(String),
    DuplicateHost(String),
    SetHostColor(String, String),
    CopyText(String),
    OpenLogs,
    ShowHostInfo(String),
    DeleteHost(String),
    // Local shell actions
    OpenLocalShell(String, bool),
    ToggleHideLocalShell(String),
    // Tab actions
    CloseTab(usize),
    CloseOtherTabs(usize),
    CloseTabsRight(usize),
    SplitTabRight(usize),
    SplitTabDown(usize),
    SetTabColor(usize, Option<u32>),
    // SFTP actions
    SftpEnterOrPreview(usize, String, bool),
    SftpDownload(usize, String, String),
    SftpUpload(usize, std::path::PathBuf),
    SftpDelete(usize, String, bool),
    // Process & Port actions
    OpsInspectPid(u32),
    OpsJumpToPid(u32),
    OpsKillPid(u32, bool),
}

#[derive(Clone)]
pub(crate) struct ContextMenuItem {
    pub label: String,
    pub danger: bool,
    pub separator_before: bool,
    pub action: ContextAction,
}

#[derive(Clone)]
pub(crate) struct ContextMenuState {
    pub position: Point<Pixels>,
    pub items: Vec<ContextMenuItem>,
    pub color_picker_host_id: Option<String>,
    pub color_picker_tab_id: Option<usize>,
}

impl HyperShellWorkspace {
    pub(crate) fn show_context_menu(
        &mut self,
        position: Point<Pixels>,
        items: Vec<ContextMenuItem>,
        cx: &mut Context<Self>,
    ) {
        self.context_menu = Some(ContextMenuState {
            position,
            items,
            color_picker_host_id: None,
            color_picker_tab_id: None,
        });
        cx.notify();
    }

    pub(crate) fn show_host_context_menu(
        &mut self,
        position: Point<Pixels>,
        host_id: String,
        items: Vec<ContextMenuItem>,
        cx: &mut Context<Self>,
    ) {
        self.context_menu = Some(ContextMenuState {
            position,
            items,
            color_picker_host_id: Some(host_id),
            color_picker_tab_id: None,
        });
        cx.notify();
    }

    pub(crate) fn show_tab_context_menu(
        &mut self,
        position: Point<Pixels>,
        tab_id: usize,
        items: Vec<ContextMenuItem>,
        cx: &mut Context<Self>,
    ) {
        self.context_menu = Some(ContextMenuState {
            position,
            items,
            color_picker_host_id: None,
            color_picker_tab_id: Some(tab_id),
        });
        cx.notify();
    }

    pub(crate) fn execute_context_action(
        &mut self,
        action: ContextAction,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.context_menu = None;
        match action {
            ContextAction::OpenSshHost(host_id) => {
                if let Some(host) = self.ssh_hosts.iter().find(|h| h.id == host_id).cloned() {
                    self.open_ssh_tab(host, window, cx);
                }
            }
            ContextAction::OpenSftpHost(host_id) => {
                self.open_sftp_tab(Some(host_id), cx);
            }
            ContextAction::OpenOpsHost(host_id, sub_tab) => {
                self.ops_state.host_id = Some(host_id);
                self.ops_state.sub_tab = sub_tab;
                self.open_singleton_tab(
                    crate::workspace::SessionKind::Ops,
                    "Ops Center",
                    crate::icons::ICON_BOX,
                    cx,
                );
                self.ops_refresh(cx);
            }
            ContextAction::AddMonitorHost(host_id) => {
                if !self.monitor_state.watched_host_ids.contains(&host_id) {
                    self.monitor_state.watched_host_ids.push(host_id);
                }
                self.open_singleton_tab(
                    crate::workspace::SessionKind::Monitor,
                    "Host Monitor",
                    crate::icons::ICON_ACTIVITY,
                    cx,
                );
                self.monitor_refresh_all(cx);
            }
            ContextAction::EditHost(host_id) => {
                if let Some(host) = self.ssh_hosts.iter().find(|h| h.id == host_id).cloned() {
                    self.open_host_form(Some(&host), window, cx);
                }
            }
            ContextAction::DuplicateHost(host_id) => {
                if let Some(mut host) = self.ssh_hosts.iter().find(|h| h.id == host_id).cloned() {
                    host.id = Uuid::new_v4().to_string();
                    host.name = format!("{} (副本)", host.name);
                    let _ = self.storage.upsert_host(&host);
                    self.ssh_hosts = self.storage.list_hosts().unwrap_or_default();
                    self.status_message = format!("已复制主机: {}", host.name).into();
                }
            }
            ContextAction::SetHostColor(host_id, hex) => {
                if let Some(mut host) = self.ssh_hosts.iter().find(|h| h.id == host_id).cloned() {
                    host.color = hex;
                    let _ = self.storage.upsert_host(&host);
                    self.ssh_hosts = self.storage.list_hosts().unwrap_or_default();
                    self.status_message = format!("已更新 {} 颜色标记", host.name).into();
                }
            }
            ContextAction::OpenLogs => {
                self.open_singleton_tab(
                    crate::workspace::SessionKind::Logs,
                    "系统日志",
                    crate::icons::ICON_LOGS,
                    cx,
                );
            }
            ContextAction::ShowHostInfo(host_id) => {
                if let Some(h) = self.ssh_hosts.iter().find(|h| h.id == host_id) {
                    self.status_message = format!(
                        "属性 · {} — {}@{}:{} · 分组 {}",
                        h.name, h.username, h.hostname, h.port, h.group_name
                    )
                    .into();
                }
            }
            ContextAction::CopyText(text) => {
                if let Ok(mut cb) = arboard::Clipboard::new() {
                    let _ = cb.set_text(text.clone());
                    self.status_message = format!("已复制: {text}").into();
                }
            }
            ContextAction::DeleteHost(host_id) => {
                let _ = self.storage.delete_host(&host_id);
                self.ssh_hosts = self.storage.list_hosts().unwrap_or_default();
                self.status_message = "已删除主机".into();
            }
            ContextAction::OpenLocalShell(shell_id, as_split) => {
                if let Some(shell) = self
                    .local_shells
                    .iter()
                    .find(|s| s.id == shell_id)
                    .cloned()
                {
                    self.open_local_tab(shell, as_split, window, cx);
                }
            }
            ContextAction::ToggleHideLocalShell(shell_id) => {
                if let Some(pos) = self
                    .settings
                    .hidden_local_shells
                    .iter()
                    .position(|id| id == &shell_id)
                {
                    self.settings.hidden_local_shells.remove(pos);
                } else {
                    self.settings.hidden_local_shells.push(shell_id);
                }
                self.persist_settings();
            }
            ContextAction::CloseTab(tab_id) => {
                self.close_tab(tab_id, window, cx);
            }
            ContextAction::CloseOtherTabs(keep_id) => {
                let ids: Vec<usize> = self
                    .tabs
                    .iter()
                    .map(|t| t.id)
                    .filter(|&id| id != keep_id)
                    .collect();
                for id in ids {
                    self.close_tab(id, window, cx);
                }
            }
            ContextAction::CloseTabsRight(pivot_id) => {
                if let Some(pos) = self.tabs.iter().position(|t| t.id == pivot_id) {
                    let ids: Vec<usize> = self.tabs[pos + 1..].iter().map(|t| t.id).collect();
                    for id in ids {
                        self.close_tab(id, window, cx);
                    }
                }
            }
            ContextAction::SplitTabRight(tab_id) => {
                self.split_vertical = false;
                self.select_tab(tab_id, window, cx);
                self.toggle_split(window, cx);
            }
            ContextAction::SplitTabDown(tab_id) => {
                self.split_vertical = true;
                self.select_tab(tab_id, window, cx);
                self.toggle_split(window, cx);
            }
            ContextAction::SetTabColor(tab_id, color) => {
                if let Some(tab) = self.tabs.iter_mut().find(|t| t.id == tab_id) {
                    tab.accent_override = color;
                    self.status_message = "已更新标签颜色".into();
                }
            }
            ContextAction::SftpEnterOrPreview(tab_id, rpath, is_dir) => {
                if is_dir {
                    if let Some(s) = self.sftp_state_mut(tab_id) {
                        s.remote_dir = rpath;
                    }
                    self.sftp_refresh_remote(tab_id, cx);
                } else {
                    self.sftp_preview_remote_file(tab_id, rpath, cx);
                }
            }
            ContextAction::SftpDownload(tab_id, rpath, name) => {
                self.sftp_download_remote_file(tab_id, rpath, name, cx);
            }
            ContextAction::SftpUpload(tab_id, local_path) => {
                self.sftp_upload_local_file(tab_id, local_path, cx);
            }
            ContextAction::SftpDelete(tab_id, rpath, is_dir) => {
                self.sftp_delete_remote(tab_id, rpath, is_dir, cx);
            }
            ContextAction::OpsInspectPid(pid) => {
                self.ops_state.selected_pid = Some(pid);
                self.ops_inspect_pid(pid, cx);
            }
            ContextAction::OpsJumpToPid(pid) => {
                self.ops_state.sub_tab = crate::workspace::OpsSubTab::Processes;
                self.ops_state.selected_pid = Some(pid);
                self.ops_state
                    .filter_input
                    .update(cx, |inp, cx| inp.set_value(pid.to_string(), cx));
                self.ops_refresh(cx);
                self.ops_inspect_pid(pid, cx);
            }
            ContextAction::OpsKillPid(pid, force) => {
                self.ops_kill_pid(pid, force, cx);
            }
        }
        cx.notify();
    }

    pub(crate) fn render_context_menu(
        &self,
        theme: &AppTheme,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> Option<Div> {
        let menu = self.context_menu.as_ref()?;
        let viewport = window.viewport_size();
        let menu_w = 216.0f32;
        let sep_count = menu.items.iter().filter(|i| i.separator_before).count() as f32;
        let extra_h = if menu.color_picker_host_id.is_some() || menu.color_picker_tab_id.is_some() {
            64.0
        } else {
            0.0
        };
        let est_h = (menu.items.len() as f32) * 32.0 + sep_count * 8.0 + 20.0 + extra_h;
        let vw: f32 = viewport.width.into();
        let vh: f32 = viewport.height.into();
        let max_menu_h = (vh - 48.0).max(160.0);
        let actual_h = est_h.min(max_menu_h);
        let raw_x: f32 = menu.position.x.into();
        let raw_y: f32 = menu.position.y.into();
        let left = raw_x.min((vw - menu_w - 10.0).max(8.0)).max(6.0);
        let top = if raw_y + actual_h + 32.0 > vh {
            (vh - actual_h - 32.0).max(8.0)
        } else {
            raw_y.max(8.0)
        };

        let mut list = div()
            .id("ctx-menu-scroll")
            .absolute()
            .left(px(left))
            .top(px(top))
            .w(px(menu_w))
            .max_h(px(max_menu_h))
            .py(px(5.0))
            .rounded(px(8.0))
            .bg(rgb(theme.bg_surface))
            .border_1()
            .border_color(rgb(theme.border))
            .shadow_md()
            .flex()
            .flex_col()
            .overflow_y_scroll()
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation());

        let mut host_color_rendered = false;
        for (idx, item) in menu.items.iter().enumerate() {
            // Render host color picker right before "连接历史" to match Electron host menu order
            if !host_color_rendered && item.label == "连接历史" {
                if let Some(ref hid) = menu.color_picker_host_id {
                    host_color_rendered = true;
                    let mut dots = div().flex().items_center().gap(px(6.0)).px(px(12.0)).pb(px(4.0));
                    for (c_idx, hex) in MENU_COLORS.iter().enumerate() {
                        let c = parse_hex_color(hex, theme.success);
                        let host_id_c = hid.clone();
                        let hex_owned = (*hex).to_string();
                        dots = dots.child(
                            div()
                                .id(("ctx-color", c_idx))
                                .w(px(15.0))
                                .h(px(15.0))
                                .rounded_full()
                                .bg(rgb(c))
                                .cursor_pointer()
                                .on_mouse_down(
                                    MouseButton::Left,
                                    cx.listener(move |this, _ev, window, cx| {
                                        cx.stop_propagation();
                                        this.execute_context_action(
                                            ContextAction::SetHostColor(
                                                host_id_c.clone(),
                                                hex_owned.clone(),
                                            ),
                                            window,
                                            cx,
                                        );
                                    }),
                                ),
                        );
                    }
                    let host_id_clear = hid.clone();
                    dots = dots.child(
                        div()
                            .id("ctx-color-clear")
                            .w(px(16.0))
                            .h(px(16.0))
                            .rounded_full()
                            .border_1()
                            .border_color(rgb(theme.text_muted))
                            .flex()
                            .items_center()
                            .justify_center()
                            .text_size(px(10.0))
                            .text_color(rgb(theme.text_muted))
                            .cursor_pointer()
                            .on_mouse_down(
                                MouseButton::Left,
                                cx.listener(move |this, _ev, window, cx| {
                                    cx.stop_propagation();
                                    this.execute_context_action(
                                        ContextAction::SetHostColor(
                                            host_id_clear.clone(),
                                            "#059669".into(),
                                        ),
                                        window,
                                        cx,
                                    );
                                }),
                            )
                            .child("×"),
                    );
                    list = list
                        .child(div().my(px(3.0)).h(px(1.0)).w_full().bg(rgb(theme.border)))
                        .child(
                            div()
                                .px(px(12.0))
                                .pb(px(4.0))
                                .text_size(px(10.0))
                                .text_color(rgb(theme.text_muted))
                                .child("颜色标记"),
                        )
                        .child(dots);
                }
            }
            if item.separator_before {
                list = list.child(div().my(px(3.0)).h(px(1.0)).w_full().bg(rgb(theme.border)));
            }
            let action = item.action.clone();
            let text_col = if item.danger {
                theme.danger
            } else {
                theme.text_primary
            };
            list = list.child(
                div()
                    .id(("ctx-item", idx))
                    .mx(px(4.0))
                    .px(px(10.0))
                    .py(px(5.0))
                    .rounded(px(4.0))
                    .text_xs()
                    .text_color(rgb(text_col))
                    .cursor_pointer()
                    .hover(move |s| s.bg(rgb(theme.bg_hover)))
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(move |this, _ev, window, cx| {
                            cx.stop_propagation();
                            this.execute_context_action(action.clone(), window, cx);
                        }),
                    )
                    .flex()
                    .items_center()
                    .gap(px(10.0))
                    .child(
                        div()
                            .w(px(14.0))
                            .flex_shrink_0()
                            .flex()
                            .items_center()
                            .justify_center()
                            .children(
                                menu_icon_for(&item.label)
                                    .map(|p| icon(p, 13.0, text_col)),
                            ),
                    )
                    .child(item.label.clone()),
            );
        }

        // Inline 8-color dot picker fallback if not already rendered inline
        if !host_color_rendered {
        if let Some(ref hid) = menu.color_picker_host_id {
            let mut dots = div().flex().items_center().gap(px(6.0)).px(px(12.0)).pb(px(4.0));
            for (c_idx, hex) in MENU_COLORS.iter().enumerate() {
                let c = parse_hex_color(hex, theme.success);
                let host_id_c = hid.clone();
                let hex_owned = (*hex).to_string();
                dots = dots.child(
                    div()
                        .id(("ctx-color", c_idx))
                        .w(px(15.0))
                        .h(px(15.0))
                        .rounded_full()
                        .bg(rgb(c))
                        .cursor_pointer()
                        .on_mouse_down(
                            MouseButton::Left,
                            cx.listener(move |this, _ev, window, cx| {
                                cx.stop_propagation();
                                this.execute_context_action(
                                    ContextAction::SetHostColor(
                                        host_id_c.clone(),
                                        hex_owned.clone(),
                                    ),
                                    window,
                                    cx,
                                );
                            }),
                        ),
                );
            }
            let host_id_clear = hid.clone();
            dots = dots.child(
                div()
                    .id("ctx-color-clear")
                    .w(px(16.0))
                    .h(px(16.0))
                    .rounded_full()
                    .border_1()
                    .border_color(rgb(theme.text_muted))
                    .flex()
                    .items_center()
                    .justify_center()
                    .text_size(px(10.0))
                    .text_color(rgb(theme.text_muted))
                    .cursor_pointer()
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(move |this, _ev, window, cx| {
                            cx.stop_propagation();
                            this.execute_context_action(
                                ContextAction::SetHostColor(
                                    host_id_clear.clone(),
                                    "#059669".into(),
                                ),
                                window,
                                cx,
                            );
                        }),
                    )
                    .child("×"),
            );

            list = list
                .child(div().my(px(3.0)).h(px(1.0)).w_full().bg(rgb(theme.border)))
                .child(
                    div()
                        .px(px(12.0))
                        .pb(px(4.0))
                        .text_size(px(10.0))
                        .text_color(rgb(theme.text_muted))
                        .child("颜色标记"),
                )
                .child(dots);
        }
        }

        if let Some(tid) = menu.color_picker_tab_id {
            let mut dots = div().flex().items_center().gap(px(6.0)).px(px(12.0)).pb(px(4.0));
            for (c_idx, hex) in MENU_COLORS.iter().enumerate() {
                let c = parse_hex_color(hex, theme.accent);
                dots = dots.child(
                    div()
                        .id(("ctx-tab-color", c_idx))
                        .w(px(15.0))
                        .h(px(15.0))
                        .rounded_full()
                        .bg(rgb(c))
                        .cursor_pointer()
                        .on_mouse_down(
                            MouseButton::Left,
                            cx.listener(move |this, _ev, window, cx| {
                                cx.stop_propagation();
                                this.execute_context_action(
                                    ContextAction::SetTabColor(tid, Some(c)),
                                    window,
                                    cx,
                                );
                            }),
                        ),
                );
            }
            dots = dots.child(
                div()
                    .id("ctx-tab-color-clear")
                    .w(px(16.0))
                    .h(px(16.0))
                    .rounded_full()
                    .border_1()
                    .border_color(rgb(theme.text_muted))
                    .flex()
                    .items_center()
                    .justify_center()
                    .text_size(px(10.0))
                    .text_color(rgb(theme.text_muted))
                    .cursor_pointer()
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(move |this, _ev, window, cx| {
                            cx.stop_propagation();
                            this.execute_context_action(
                                ContextAction::SetTabColor(tid, None),
                                window,
                                cx,
                            );
                        }),
                    )
                    .child("×"),
            );

            list = list
                .child(div().my(px(3.0)).h(px(1.0)).w_full().bg(rgb(theme.border)))
                .child(
                    div()
                        .px(px(12.0))
                        .pb(px(4.0))
                        .text_size(px(10.0))
                        .text_color(rgb(theme.text_muted))
                        .child("更改标签颜色"),
                )
                .child(dots);
        }

        Some(
            div()
                .absolute()
                .inset_0()
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(|this, _ev, _window, cx| {
                        this.context_menu = None;
                        cx.notify();
                    }),
                )
                .on_mouse_down(
                    MouseButton::Right,
                    cx.listener(|this, _ev, _window, cx| {
                        this.context_menu = None;
                        cx.notify();
                    }),
                )
                .child(list),
        )
    }
}
