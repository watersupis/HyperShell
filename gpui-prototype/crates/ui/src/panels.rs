use crate::icons::{
    ICON_ACTIVITY, ICON_BOX, ICON_CPU, ICON_DOWNLOAD, ICON_FILE, ICON_FOLDER, ICON_LOGS,
    ICON_NETWORK, ICON_SERVER, ICON_TRASH, ICON_UPLOAD, icon,
};
use crate::workspace::{HyperShellWorkspace, LogFilter, OpsSubTab, SftpState, list_local_dir};
use gpui::{
    Context, Div, FontWeight, InteractiveElement, MouseButton, ParentElement,
    StatefulInteractiveElement, Styled, div, px, rgb,
};
use hypershell_core::{AppTheme, Locale, t};

fn pill_button(id: impl Into<gpui::ElementId>, label: &str, theme: &AppTheme, active: bool) -> gpui::Stateful<Div> {
    div()
        .id(id)
        .px(px(10.0))
        .py(px(4.0))
        .rounded(px(5.0))
        .border_1()
        .border_color(rgb(if active { theme.accent } else { theme.border }))
        .bg(rgb(if active { theme.bg_active } else { theme.bg_surface }))
        .text_xs()
        .text_color(rgb(if active {
            theme.accent
        } else {
            theme.text_primary
        }))
        .cursor_pointer()
        .child(label.to_string())
}

impl HyperShellWorkspace {
    pub(crate) fn render_sftp_panel(
        &self,
        tab_id: usize,
        sftp_state: &SftpState,
        theme: &AppTheme,
        locale: Locale,
        cx: &mut Context<Self>,
    ) -> Div {
        let mut host_pills = div().flex().items_center().gap(px(6.0));
        for (idx, host) in self.ssh_hosts.iter().enumerate() {
            let hid = host.id.clone();
            let active = sftp_state.host_id.as_deref() == Some(host.id.as_str());
            host_pills = host_pills.child(
                pill_button(("sftp-host", idx), &host.name, theme, active).on_mouse_down(
                    MouseButton::Left,
                    cx.listener(move |this, _ev, _window, cx| {
                        if let Some(s) = this.sftp_state_mut(tab_id) {
                            s.host_id = Some(hid.clone());
                        }
                        this.sftp_refresh_remote(tab_id, cx);
                    }),
                ),
            );
        }

        let open_term_host = sftp_state
            .host_id
            .as_deref()
            .and_then(|id| self.ssh_hosts.iter().find(|h| h.id == id))
            .cloned();

        // Left pane: Local files (scrollable!)
        let mut local_rows = div()
            .id(("sftp-local-scroll", tab_id))
            .flex_1()
            .min_h_0()
            .flex()
            .flex_col()
            .gap(px(2.0))
            .overflow_y_scroll();
        if let Some(parent) = sftp_state.local_dir.parent().map(|p| p.to_path_buf()) {
            local_rows = local_rows.child(
                div()
                    .id("sftp-local-up")
                    .px(px(8.0))
                    .py(px(5.0))
                    .rounded(px(4.0))
                    .flex()
                    .items_center()
                    .gap(px(6.0))
                    .cursor_pointer()
                    .hover(move |s| s.bg(rgb(theme.bg_hover)))
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(move |this, _ev, _window, cx| {
                            if let Some(s) = this.sftp_state_mut(tab_id) {
                                s.local_dir = parent.clone();
                                s.local_entries = list_local_dir(&s.local_dir);
                            }
                            cx.notify();
                        }),
                    )
                    .child(icon(ICON_FOLDER, 13.0, theme.accent))
                    .child(div().text_xs().text_color(rgb(theme.text_secondary)).child("..")),
            );
        }
        for (idx, entry) in sftp_state.local_entries.iter().enumerate() {
            let path = entry.path.clone();
            let is_dir = entry.is_dir;
            let upload_path = entry.path.clone();
            local_rows = local_rows.child(
                div()
                    .id(("sftp-local-row", idx))
                    .px(px(8.0))
                    .py(px(5.0))
                    .rounded(px(4.0))
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap(px(6.0))
                    .cursor_pointer()
                    .hover(move |s| s.bg(rgb(theme.bg_hover)))
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(move |this, _ev, _window, cx| {
                            if is_dir {
                                if let Some(s) = this.sftp_state_mut(tab_id) {
                                    s.local_dir = path.clone();
                                    s.local_entries = list_local_dir(&s.local_dir);
                                }
                                cx.notify();
                            }
                        }),
                    )
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(6.0))
                            .min_w_0()
                            .flex_1()
                            .child(icon(
                                if is_dir { ICON_FOLDER } else { ICON_FILE },
                                13.0,
                                if is_dir { theme.accent } else { theme.text_muted },
                            ))
                            .child(
                                div()
                                    .text_xs()
                                    .text_color(rgb(theme.text_primary))
                                    .child(entry.name.clone()),
                            ),
                    )
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(6.0))
                            .child(
                                div()
                                    .text_size(px(10.0))
                                    .text_color(rgb(theme.text_muted))
                                    .child(if is_dir {
                                        "DIR".into()
                                    } else {
                                        format!("{} B", entry.size)
                                    }),
                            )
                            .when(!is_dir, |d| {
                                d.child(
                                    div()
                                        .id(("sftp-upload", idx))
                                        .p(px(3.0))
                                        .rounded(px(4.0))
                                        .hover(move |s| s.bg(rgb(theme.bg_active)))
                                        .on_mouse_down(
                                            MouseButton::Left,
                                            cx.listener(move |this, _ev, _window, cx| {
                                                cx.stop_propagation();
                                                this.sftp_upload_local_file(
                                                    tab_id,
                                                    upload_path.clone(),
                                                    cx,
                                                );
                                            }),
                                        )
                                        .child(icon(ICON_UPLOAD, 12.0, theme.accent)),
                                )
                            }),
                    ),
            );
        }

        // Right pane: Remote SFTP files (scrollable!)
        let mut remote_rows = div()
            .id(("sftp-remote-scroll", tab_id))
            .flex_1()
            .min_h_0()
            .flex()
            .flex_col()
            .gap(px(2.0))
            .overflow_y_scroll();
        if sftp_state.remote_dir != "/" {
            let parent = sftp_state
                .remote_dir
                .trim_end_matches('/')
                .rsplit_once('/')
                .map(|(p, _)| if p.is_empty() { "/".to_string() } else { p.to_string() })
                .unwrap_or_else(|| "/".to_string());
            remote_rows = remote_rows.child(
                div()
                    .id("sftp-remote-up")
                    .px(px(8.0))
                    .py(px(5.0))
                    .rounded(px(4.0))
                    .flex()
                    .items_center()
                    .gap(px(6.0))
                    .cursor_pointer()
                    .hover(move |s| s.bg(rgb(theme.bg_hover)))
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(move |this, _ev, _window, cx| {
                            if let Some(s) = this.sftp_state_mut(tab_id) {
                                s.remote_dir = parent.clone();
                            }
                            this.sftp_refresh_remote(tab_id, cx);
                        }),
                    )
                    .child(icon(ICON_FOLDER, 13.0, theme.accent))
                    .child(div().text_xs().text_color(rgb(theme.text_secondary)).child("..")),
            );
        }
        for (idx, entry) in sftp_state.remote_entries.iter().enumerate() {
            let rpath = entry.path.clone();
            let dl_path = entry.path.clone();
            let del_path = entry.path.clone();
            let name = entry.name.clone();
            let is_dir = entry.is_dir;
            remote_rows = remote_rows.child(
                div()
                    .id(("sftp-remote-row", idx))
                    .px(px(8.0))
                    .py(px(5.0))
                    .rounded(px(4.0))
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap(px(6.0))
                    .cursor_pointer()
                    .hover(move |s| s.bg(rgb(theme.bg_hover)))
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(move |this, _ev, _window, cx| {
                            if is_dir {
                                if let Some(s) = this.sftp_state_mut(tab_id) {
                                    s.remote_dir = rpath.clone();
                                }
                                this.sftp_refresh_remote(tab_id, cx);
                            }
                        }),
                    )
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(6.0))
                            .min_w_0()
                            .flex_1()
                            .child(icon(
                                if is_dir { ICON_FOLDER } else { ICON_FILE },
                                13.0,
                                if is_dir { theme.accent } else { theme.text_muted },
                            ))
                            .child(
                                div()
                                    .text_xs()
                                    .text_color(rgb(theme.text_primary))
                                    .child(entry.name.clone()),
                            ),
                    )
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(6.0))
                            .child(
                                div()
                                    .text_size(px(10.0))
                                    .text_color(rgb(theme.text_muted))
                                    .child(if is_dir {
                                        "DIR".into()
                                    } else {
                                        format!("{} B", entry.size)
                                    }),
                            )
                            .when(!is_dir, |d| {
                                d.child(
                                    div()
                                        .id(("sftp-dl", idx))
                                        .p(px(3.0))
                                        .rounded(px(4.0))
                                        .hover(move |s| s.bg(rgb(theme.bg_active)))
                                        .on_mouse_down(
                                            MouseButton::Left,
                                            cx.listener(move |this, _ev, _window, cx| {
                                                cx.stop_propagation();
                                                this.sftp_download_remote_file(
                                                    tab_id,
                                                    dl_path.clone(),
                                                    name.clone(),
                                                    cx,
                                                );
                                            }),
                                        )
                                        .child(icon(ICON_DOWNLOAD, 12.0, theme.success)),
                                )
                            })
                            .child(
                                div()
                                    .id(("sftp-del", idx))
                                    .p(px(3.0))
                                    .rounded(px(4.0))
                                    .hover(move |s| s.bg(rgb(theme.bg_active)))
                                    .on_mouse_down(
                                        MouseButton::Left,
                                        cx.listener(move |this, _ev, _window, cx| {
                                            cx.stop_propagation();
                                            this.sftp_delete_remote(
                                                tab_id,
                                                del_path.clone(),
                                                is_dir,
                                                cx,
                                            );
                                        }),
                                    )
                                    .child(icon(ICON_TRASH, 12.0, theme.danger)),
                            ),
                    ),
            );
        }

        div()
            .flex_1()
            .min_h_0()
            .w_full()
            .flex()
            .flex_col()
            .p(px(14.0))
            .gap(px(10.0))
            .bg(rgb(theme.bg_canvas))
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(10.0))
                            .child(
                                div()
                                    .text_sm()
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(rgb(theme.text_primary))
                                    .child(t(locale, "SFTP File Manager")),
                            )
                            .child(host_pills),
                    )
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(6.0))
                            .when(open_term_host.is_some(), |d| {
                                let host_clone = open_term_host.clone().unwrap();
                                d.child(
                                    pill_button("sftp-open-term", t(locale, "Terminal"), theme, false)
                                        .on_mouse_down(
                                            MouseButton::Left,
                                            cx.listener(move |this, _ev, window, cx| {
                                                this.open_ssh_tab(host_clone.clone(), window, cx);
                                            }),
                                        ),
                                )
                            })
                            .child(
                                pill_button("sftp-refresh-btn", t(locale, "Refresh"), theme, true)
                                    .on_mouse_down(
                                        MouseButton::Left,
                                        cx.listener(move |this, _ev, _window, cx| {
                                            if let Some(s) = this.sftp_state_mut(tab_id) {
                                                s.local_entries = list_local_dir(&s.local_dir);
                                            }
                                            this.sftp_refresh_remote(tab_id, cx);
                                        }),
                                    ),
                            ),
                    ),
            )
            .child(
                div()
                    .text_xs()
                    .text_color(rgb(theme.text_muted))
                    .child(sftp_state.status.clone()),
            )
            .child(
                div()
                    .flex_1()
                    .min_h_0()
                    .flex()
                    .flex_row()
                    .gap(px(10.0))
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .h_full()
                            .p(px(10.0))
                            .rounded(px(8.0))
                            .bg(rgb(theme.bg_surface))
                            .border_1()
                            .border_color(rgb(theme.border))
                            .flex()
                            .flex_col()
                            .gap(px(6.0))
                            .child(
                                div()
                                    .text_xs()
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(rgb(theme.text_secondary))
                                    .child(format!(
                                        "{}: {}",
                                        t(locale, "Local Files"),
                                        sftp_state.local_dir.display()
                                    )),
                            )
                            .child(local_rows),
                    )
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .h_full()
                            .p(px(10.0))
                            .rounded(px(8.0))
                            .bg(rgb(theme.bg_surface))
                            .border_1()
                            .border_color(rgb(theme.border))
                            .flex()
                            .flex_col()
                            .gap(px(6.0))
                            .child(
                                div()
                                    .text_xs()
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(rgb(theme.text_secondary))
                                    .child(format!(
                                        "{}: {}",
                                        t(locale, "Remote Files"),
                                        sftp_state.remote_dir
                                    )),
                            )
                            .child(remote_rows),
                    ),
            )
    }

    pub(crate) fn render_monitor_panel(
        &self,
        theme: &AppTheme,
        locale: Locale,
        cx: &mut Context<Self>,
    ) -> Div {
        let mut add_host_pills = div().flex().items_center().gap(px(6.0));
        for (idx, host) in self.ssh_hosts.iter().enumerate() {
            let hid = host.id.clone();
            let watched = self.monitor_state.watched_host_ids.contains(&host.id);
            add_host_pills = add_host_pills.child(
                pill_button(("mon-toggle", idx), &host.name, theme, watched).on_mouse_down(
                    MouseButton::Left,
                    cx.listener(move |this, _ev, _window, cx| {
                        if let Some(pos) = this
                            .monitor_state
                            .watched_host_ids
                            .iter()
                            .position(|id| id == &hid)
                        {
                            this.monitor_state.watched_host_ids.remove(pos);
                        } else {
                            this.monitor_state.watched_host_ids.push(hid.clone());
                        }
                        this.monitor_refresh_all(cx);
                    }),
                ),
            );
        }

        let mut cards = div().flex_1().flex().flex_col().gap(px(10.0));
        if self.monitor_state.snapshots.is_empty() {
            cards = cards.child(
                div()
                    .p(px(24.0))
                    .rounded(px(8.0))
                    .border_1()
                    .border_color(rgb(theme.border))
                    .bg(rgb(theme.bg_surface))
                    .flex()
                    .items_center()
                    .justify_center()
                    .text_xs()
                    .text_color(rgb(theme.text_muted))
                    .child(self.monitor_state.status.clone()),
            );
        } else {
            for snap in &self.monitor_state.snapshots {
                let mut card = div()
                    .p(px(12.0))
                    .rounded(px(8.0))
                    .border_1()
                    .border_color(rgb(theme.border))
                    .bg(rgb(theme.bg_surface))
                    .flex()
                    .flex_col()
                    .gap(px(8.0))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .justify_between()
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap(px(8.0))
                                    .child(icon(ICON_SERVER, 14.0, theme.accent))
                                    .child(
                                        div()
                                            .text_sm()
                                            .font_weight(FontWeight::SEMIBOLD)
                                            .text_color(rgb(theme.text_primary))
                                            .child(snap.host_name.clone()),
                                    ),
                            )
                            .child(
                                div()
                                    .text_xs()
                                    .text_color(rgb(theme.text_muted))
                                    .child(
                                        snap.metrics
                                            .as_ref()
                                            .map(|m| format!("Load: {}  |  Up: {}", m.load_avg, m.uptime))
                                            .unwrap_or_else(|| "Offline".into()),
                                    ),
                            ),
                    );

                if let Some(ref m) = snap.metrics {
                    let mem_pct = if m.mem_total_mb > 0 {
                        (m.mem_used_mb as f32 / m.mem_total_mb as f32) * 100.0
                    } else {
                        0.0
                    };
                    card = card.child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(16.0))
                            .text_xs()
                            .child(
                                div()
                                    .flex_1()
                                    .child(format!("CPU: {:.1}%", m.cpu_percent)),
                            )
                            .child(div().flex_1().child(format!(
                                "MEM: {} / {} MB ({:.0}%)",
                                m.mem_used_mb, m.mem_total_mb, mem_pct
                            )))
                            .child(
                                div()
                                    .flex_1()
                                    .child(format!("DISK (/): {:.0}%", m.disk_percent)),
                            ),
                    );
                } else if let Some(ref err) = snap.error {
                    card = card.child(
                        div()
                            .text_xs()
                            .text_color(rgb(theme.danger))
                            .child(err.clone()),
                    );
                }
                cards = cards.child(card);
            }
        }

        div()
            .flex_1()
            .min_h_0()
            .w_full()
            .flex()
            .flex_col()
            .p(px(14.0))
            .gap(px(12.0))
            .bg(rgb(theme.bg_canvas))
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(8.0))
                            .child(icon(ICON_ACTIVITY, 16.0, theme.accent))
                            .child(
                                div()
                                    .text_sm()
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(rgb(theme.text_primary))
                                    .child(t(locale, "Host Monitor")),
                            ),
                    )
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(6.0))
                            .child(
                                pill_button("mon-refresh", t(locale, "Refresh"), theme, true)
                                    .on_mouse_down(
                                        MouseButton::Left,
                                        cx.listener(|this, _ev, _window, cx| {
                                            this.monitor_refresh_all(cx);
                                        }),
                                    ),
                            ),
                    ),
            )
            .child(add_host_pills)
            .child(cards)
    }

    pub(crate) fn render_ops_panel(
        &self,
        theme: &AppTheme,
        locale: Locale,
        cx: &mut Context<Self>,
    ) -> Div {
        let mut host_pills = div().flex().items_center().gap(px(6.0));
        for (idx, host) in self.ssh_hosts.iter().enumerate() {
            let hid = host.id.clone();
            let active = self.ops_state.host_id.as_deref() == Some(host.id.as_str());
            host_pills = host_pills.child(
                pill_button(("ops-host", idx), &host.name, theme, active).on_mouse_down(
                    MouseButton::Left,
                    cx.listener(move |this, _ev, _window, cx| {
                        this.ops_state.host_id = Some(hid.clone());
                        this.ops_refresh(cx);
                    }),
                ),
            );
        }

        let sub_tabs = div()
            .flex()
            .items_center()
            .gap(px(6.0))
            .child(
                pill_button(
                    "ops-tab-proc",
                    t(locale, "Processes"),
                    theme,
                    self.ops_state.sub_tab == OpsSubTab::Processes,
                )
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(|this, _ev, _window, cx| {
                        this.ops_state.sub_tab = OpsSubTab::Processes;
                        this.ops_refresh(cx);
                    }),
                ),
            )
            .child(
                pill_button(
                    "ops-tab-ports",
                    t(locale, "Ports"),
                    theme,
                    self.ops_state.sub_tab == OpsSubTab::Ports,
                )
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(|this, _ev, _window, cx| {
                        this.ops_state.sub_tab = OpsSubTab::Ports;
                        this.ops_refresh(cx);
                    }),
                ),
            )
            .child(
                pill_button(
                    "ops-tab-docker",
                    t(locale, "Docker"),
                    theme,
                    self.ops_state.sub_tab == OpsSubTab::Docker,
                )
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(|this, _ev, _window, cx| {
                        this.ops_state.sub_tab = OpsSubTab::Docker;
                        this.ops_refresh(cx);
                    }),
                ),
            )
            .child(
                pill_button(
                    "ops-tab-tunnels",
                    t(locale, "Tunnels"),
                    theme,
                    self.ops_state.sub_tab == OpsSubTab::Tunnels,
                )
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(|this, _ev, _window, cx| {
                        this.ops_state.sub_tab = OpsSubTab::Tunnels;
                        this.ops_refresh(cx);
                    }),
                ),
            );

        let mut content = div()
            .flex_1()
            .min_h_0()
            .p(px(10.0))
            .rounded(px(8.0))
            .bg(rgb(theme.bg_surface))
            .border_1()
            .border_color(rgb(theme.border))
            .flex()
            .flex_col()
            .gap(px(4.0))
            .overflow_hidden();

        match self.ops_state.sub_tab {
            OpsSubTab::Processes => {
                if let Some(ref detail) = self.ops_state.selected_pid_detail {
                    content = content.child(
                        div()
                            .px(px(8.0))
                            .py(px(5.0))
                            .rounded(px(4.0))
                            .bg(rgb(theme.bg_active))
                            .text_xs()
                            .text_color(rgb(theme.accent))
                            .child(detail.clone()),
                    );
                }
                for (idx, p) in self.ops_state.processes.iter().take(28).enumerate() {
                    let pid = p.pid;
                    content = content.child(
                        div()
                            .id(("proc-row", idx))
                            .px(px(8.0))
                            .py(px(4.0))
                            .rounded(px(4.0))
                            .flex()
                            .items_center()
                            .justify_between()
                            .gap(px(8.0))
                            .text_xs()
                            .hover(move |s| s.bg(rgb(theme.bg_hover)))
                            .on_mouse_down(
                                MouseButton::Left,
                                cx.listener(move |this, _ev, _window, cx| {
                                    this.ops_inspect_pid(pid, cx);
                                }),
                            )
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap(px(10.0))
                                    .min_w_0()
                                    .flex_1()
                                    .child(div().w(px(56.0)).text_color(rgb(theme.accent)).child(p.pid.to_string()))
                                    .child(div().w(px(64.0)).text_color(rgb(theme.text_secondary)).child(p.user.clone()))
                                    .child(div().w(px(46.0)).child(format!("{}%", p.cpu)))
                                    .child(div().w(px(46.0)).child(format!("{}%", p.mem)))
                                    .child(div().flex_1().text_color(rgb(theme.text_primary)).child(p.command.clone())),
                            )
                            .child(
                                div()
                                    .id(("kill-proc", idx))
                                    .px(px(6.0))
                                    .py(px(2.0))
                                    .rounded(px(4.0))
                                    .border_1()
                                    .border_color(rgb(theme.danger))
                                    .text_size(px(10.0))
                                    .text_color(rgb(theme.danger))
                                    .cursor_pointer()
                                    .on_mouse_down(
                                        MouseButton::Left,
                                        cx.listener(move |this, _ev, _window, cx| {
                                            cx.stop_propagation();
                                            this.ops_kill_pid(pid, false, cx);
                                        }),
                                    )
                                    .child("TERM"),
                            ),
                    );
                }
            }
            OpsSubTab::Ports => {
                for (idx, port) in self.ops_state.ports.iter().take(28).enumerate() {
                    content = content.child(
                        div()
                            .id(("port-row", idx))
                            .px(px(8.0))
                            .py(px(4.0))
                            .rounded(px(4.0))
                            .flex()
                            .items_center()
                            .gap(px(10.0))
                            .text_xs()
                            .hover(move |s| s.bg(rgb(theme.bg_hover)))
                            .child(div().w(px(48.0)).text_color(rgb(theme.accent)).child(port.proto.clone()))
                            .child(div().w(px(130.0)).child(port.local_addr.clone()))
                            .child(div().w(px(64.0)).font_weight(FontWeight::SEMIBOLD).child(port.port.clone()))
                            .child(div().w(px(120.0)).text_color(rgb(theme.text_primary)).child(port.program.clone()))
                            .child(div().w(px(80.0)).text_color(rgb(theme.text_muted)).child(format!("PID {}", port.pid)))
                            .child(div().text_color(rgb(theme.success)).child(port.state.clone())),
                    );
                }
            }
            OpsSubTab::Docker => {
                for (idx, c) in self.ops_state.containers.iter().take(24).enumerate() {
                    let cid_start = c.id.clone();
                    let cid_stop = c.id.clone();
                    let cid_restart = c.id.clone();
                    let running = c.state.eq_ignore_ascii_case("running");
                    content = content.child(
                        div()
                            .id(("docker-row", idx))
                            .px(px(8.0))
                            .py(px(6.0))
                            .rounded(px(5.0))
                            .flex()
                            .items_center()
                            .justify_between()
                            .gap(px(8.0))
                            .text_xs()
                            .hover(move |s| s.bg(rgb(theme.bg_hover)))
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap(px(10.0))
                                    .child(icon(ICON_BOX, 13.0, if running { theme.success } else { theme.text_muted }))
                                    .child(div().font_weight(FontWeight::SEMIBOLD).child(c.name.clone()))
                                    .child(div().text_color(rgb(theme.text_secondary)).child(c.image.clone()))
                                    .child(div().text_color(rgb(theme.text_muted)).child(c.status.clone())),
                            )
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap(px(4.0))
                                    .child(
                                        pill_button(("dk-start", idx), t(locale, "Start"), theme, false)
                                            .on_mouse_down(
                                                MouseButton::Left,
                                                cx.listener(move |this, _ev, _window, cx| {
                                                    this.ops_docker_action(cid_start.clone(), "start", cx);
                                                }),
                                            ),
                                    )
                                    .child(
                                        pill_button(("dk-stop", idx), t(locale, "Stop"), theme, false)
                                            .on_mouse_down(
                                                MouseButton::Left,
                                                cx.listener(move |this, _ev, _window, cx| {
                                                    this.ops_docker_action(cid_stop.clone(), "stop", cx);
                                                }),
                                            ),
                                    )
                                    .child(
                                        pill_button(("dk-restart", idx), t(locale, "Restart"), theme, false)
                                            .on_mouse_down(
                                                MouseButton::Left,
                                                cx.listener(move |this, _ev, _window, cx| {
                                                    this.ops_docker_action(cid_restart.clone(), "restart", cx);
                                                }),
                                            ),
                                    ),
                            ),
                    );
                }
            }
            OpsSubTab::Tunnels => {
                content = content.child(
                    div()
                        .pb(px(6.0))
                        .flex()
                        .items_center()
                        .justify_between()
                        .child(
                            div()
                                .text_xs()
                                .text_color(rgb(theme.text_secondary))
                                .child("SSH Local Port Forwarding (russh direct-tcpip)"),
                        )
                        .child(
                            pill_button("add-tunnel-btn", "+ Add Tunnel", theme, true).on_mouse_down(
                                MouseButton::Left,
                                cx.listener(|this, _ev, _window, cx| {
                                    this.create_sample_tunnel(cx);
                                }),
                            ),
                        ),
                );
                for (idx, tun) in self.tunnels.iter().enumerate() {
                    let active = self.active_tunnels.contains_key(&tun.id);
                    let tun_toggle = tun.clone();
                    let tun_del = tun.id.clone();
                    content = content.child(
                        div()
                            .id(("tun-row", idx))
                            .px(px(8.0))
                            .py(px(6.0))
                            .rounded(px(5.0))
                            .flex()
                            .items_center()
                            .justify_between()
                            .text_xs()
                            .hover(move |s| s.bg(rgb(theme.bg_hover)))
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap(px(8.0))
                                    .child(icon(ICON_NETWORK, 13.0, if active { theme.success } else { theme.text_muted }))
                                    .child(div().font_weight(FontWeight::SEMIBOLD).child(tun.name.clone()))
                                    .child(div().text_color(rgb(theme.text_secondary)).child(format!(
                                        "{}:{} -> {}:{}",
                                        tun.local_host, tun.local_port, tun.remote_host, tun.remote_port
                                    ))),
                            )
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap(px(6.0))
                                    .child(
                                        pill_button(
                                            ("tun-toggle", idx),
                                            if active { t(locale, "Stop") } else { t(locale, "Start") },
                                            theme,
                                            active,
                                        )
                                        .on_mouse_down(
                                            MouseButton::Left,
                                            cx.listener(move |this, _ev, _window, cx| {
                                                this.toggle_tunnel(tun_toggle.clone(), cx);
                                            }),
                                        ),
                                    )
                                    .child(
                                        div()
                                            .id(("tun-del", idx))
                                            .p(px(4.0))
                                            .cursor_pointer()
                                            .on_mouse_down(
                                                MouseButton::Left,
                                                cx.listener(move |this, _ev, _window, cx| {
                                                    let _ = this.storage.delete_tunnel(&tun_del);
                                                    this.tunnels = this.storage.list_tunnels().unwrap_or_default();
                                                    cx.notify();
                                                }),
                                            )
                                            .child(icon(ICON_TRASH, 12.0, theme.danger)),
                                    ),
                            ),
                    );
                }
            }
        }

        div()
            .flex_1()
            .min_h_0()
            .w_full()
            .flex()
            .flex_col()
            .p(px(14.0))
            .gap(px(10.0))
            .bg(rgb(theme.bg_canvas))
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(10.0))
                            .child(icon(ICON_CPU, 16.0, theme.accent))
                            .child(
                                div()
                                    .text_sm()
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(rgb(theme.text_primary))
                                    .child(t(locale, "Ops Center")),
                            )
                            .child(host_pills),
                    )
                    .child(
                        pill_button("ops-refresh", t(locale, "Refresh"), theme, true)
                            .on_mouse_down(
                                MouseButton::Left,
                                cx.listener(|this, _ev, _window, cx| {
                                    this.ops_refresh(cx);
                                }),
                            ),
                    ),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .child(sub_tabs)
                    .child(
                        div()
                            .text_xs()
                            .text_color(rgb(theme.text_muted))
                            .child(self.ops_state.status.clone()),
                    ),
            )
            .child(content)
    }

    pub(crate) fn render_logs_panel(
        &self,
        theme: &AppTheme,
        locale: Locale,
        cx: &mut Context<Self>,
    ) -> Div {
        let filtered: Vec<_> = self
            .logs
            .iter()
            .filter(|log| match self.log_filter {
                LogFilter::All => true,
                LogFilter::Mcp => log.source == "mcp",
                LogFilter::Ssh => log.source == "ssh" || log.source == "sftp",
                LogFilter::Error => log.level == "ERROR" || log.level == "WARN",
            })
            .take(40)
            .collect();

        let mut rows = div()
            .flex_1()
            .min_h_0()
            .p(px(10.0))
            .rounded(px(8.0))
            .bg(rgb(theme.bg_surface))
            .border_1()
            .border_color(rgb(theme.border))
            .flex()
            .flex_col()
            .gap(px(4.0))
            .overflow_hidden();

        for log in filtered {
            let level_color = match log.level.as_str() {
                "ERROR" => theme.danger,
                "WARN" => theme.warning,
                _ => theme.success,
            };
            rows = rows.child(
                div()
                    .px(px(8.0))
                    .py(px(5.0))
                    .rounded(px(4.0))
                    .flex()
                    .items_center()
                    .gap(px(10.0))
                    .text_xs()
                    .hover(move |s| s.bg(rgb(theme.bg_hover)))
                    .child(
                        div()
                            .w(px(130.0))
                            .text_color(rgb(theme.text_muted))
                            .child(log.timestamp.clone()),
                    )
                    .child(
                        div()
                            .w(px(46.0))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(rgb(level_color))
                            .child(log.level.clone()),
                    )
                    .child(
                        div()
                            .px(px(5.0))
                            .py(px(1.0))
                            .rounded(px(3.0))
                            .bg(rgb(theme.bg_active))
                            .text_size(px(10.0))
                            .text_color(rgb(theme.accent))
                            .child(log.source.clone()),
                    )
                    .child(
                        div()
                            .flex_1()
                            .text_color(rgb(theme.text_primary))
                            .child(log.message.clone()),
                    ),
            );
        }

        div()
            .flex_1()
            .min_h_0()
            .w_full()
            .flex()
            .flex_col()
            .p(px(14.0))
            .gap(px(10.0))
            .bg(rgb(theme.bg_canvas))
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(8.0))
                            .child(icon(ICON_LOGS, 16.0, theme.accent))
                            .child(
                                div()
                                    .text_sm()
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(rgb(theme.text_primary))
                                    .child(t(locale, "System Logs")),
                            ),
                    )
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(6.0))
                            .child(
                                pill_button("log-all", "All", theme, self.log_filter == LogFilter::All)
                                    .on_mouse_down(
                                        MouseButton::Left,
                                        cx.listener(|this, _ev, _window, cx| {
                                            this.log_filter = LogFilter::All;
                                            cx.notify();
                                        }),
                                    ),
                            )
                            .child(
                                pill_button("log-mcp", "MCP", theme, self.log_filter == LogFilter::Mcp)
                                    .on_mouse_down(
                                        MouseButton::Left,
                                        cx.listener(|this, _ev, _window, cx| {
                                            this.log_filter = LogFilter::Mcp;
                                            cx.notify();
                                        }),
                                    ),
                            )
                            .child(
                                pill_button("log-ssh", "SSH/SFTP", theme, self.log_filter == LogFilter::Ssh)
                                    .on_mouse_down(
                                        MouseButton::Left,
                                        cx.listener(|this, _ev, _window, cx| {
                                            this.log_filter = LogFilter::Ssh;
                                            cx.notify();
                                        }),
                                    ),
                            )
                            .child(
                                pill_button("log-err", "Errors", theme, self.log_filter == LogFilter::Error)
                                    .on_mouse_down(
                                        MouseButton::Left,
                                        cx.listener(|this, _ev, _window, cx| {
                                            this.log_filter = LogFilter::Error;
                                            cx.notify();
                                        }),
                                    ),
                            )
                            .child(
                                pill_button("log-refresh", t(locale, "Refresh"), theme, true)
                                    .on_mouse_down(
                                        MouseButton::Left,
                                        cx.listener(|this, _ev, _window, cx| {
                                            this.refresh_logs(cx);
                                        }),
                                    ),
                            )
                            .child(
                                pill_button("log-clear", t(locale, "Clear"), theme, false)
                                    .on_mouse_down(
                                        MouseButton::Left,
                                        cx.listener(|this, _ev, _window, cx| {
                                            this.clear_logs(cx);
                                        }),
                                    ),
                            ),
                    ),
            )
            .child(rows)
    }
}

trait DivWhenExt: Sized {
    fn when(self, condition: bool, f: impl FnOnce(Self) -> Self) -> Self;
}

impl DivWhenExt for Div {
    fn when(self, condition: bool, f: impl FnOnce(Self) -> Self) -> Self {
        if condition { f(self) } else { self }
    }
}
