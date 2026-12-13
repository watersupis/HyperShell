use crate::workspace::HyperShellWorkspace;
use gpui::{
    Context, Div, InteractiveElement, MouseButton, ParentElement, Pixels, Point, Styled, Window,
    div, px, rgb,
};
use hypershell_core::AppTheme;

#[derive(Clone)]
pub(crate) enum ContextAction {
    // Host actions
    OpenSshHost(String),
    OpenSftpHost(String),
    OpenOpsHost(String, crate::workspace::OpsSubTab),
    AddMonitorHost(String),
    EditHost(String),
    CopyText(String),
    DeleteHost(String),
    // Local shell actions
    OpenLocalShell(String, bool),
    // Tab actions
    CloseTab(usize),
    CloseOtherTabs(usize),
    CloseTabsRight(usize),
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
}

impl HyperShellWorkspace {
    pub(crate) fn show_context_menu(
        &mut self,
        position: Point<Pixels>,
        items: Vec<ContextMenuItem>,
        cx: &mut Context<Self>,
    ) {
        self.context_menu = Some(ContextMenuState { position, items });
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
        let menu_w = 196.0f32;
        let est_h = (menu.items.len() as f32) * 30.0 + 16.0;
        let vw: f32 = viewport.width.into();
        let vh: f32 = viewport.height.into();
        let raw_x: f32 = menu.position.x.into();
        let raw_y: f32 = menu.position.y.into();
        let left = raw_x.min((vw - menu_w - 8.0).max(8.0)).max(4.0);
        let top = raw_y.min((vh - est_h - 8.0).max(8.0)).max(4.0);

        let mut list = div()
            .absolute()
            .left(px(left))
            .top(px(top))
            .w(px(menu_w))
            .py(px(4.0))
            .rounded(px(7.0))
            .bg(rgb(theme.bg_surface))
            .border_1()
            .border_color(rgb(theme.border))
            .shadow_md()
            .flex()
            .flex_col()
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation());

        for (idx, item) in menu.items.iter().enumerate() {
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
                    .child(item.label.clone()),
            );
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
