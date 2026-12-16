use crate::context_menu::{ContextAction, ContextMenuItem};
use crate::icons::{
    ICON_ACTIVITY, ICON_BOX, ICON_CHEVRON_DOWN, ICON_CHEVRON_RIGHT, ICON_CLOSE, ICON_CPU,
    ICON_DOWNLOAD, ICON_FILE, ICON_FOLDER, ICON_LOGS, ICON_NETWORK, ICON_SERVER, ICON_TRASH,
    ICON_UPLOAD, icon,
};
use crate::workspace::{HyperShellWorkspace, LogFilter, OpsSubTab, SftpState, list_local_dir};
use gpui::{
    Context, Div, FontWeight, InteractiveElement, MouseButton, MouseDownEvent, ParentElement,
    StatefulInteractiveElement, Styled, div, px, rgb,
};
use hypershell_core::{AppTheme, Locale, t};
use hypershell_plugins::external_plugins_dir;

fn format_size(bytes: u64) -> String {
    if bytes < 1024 {
        format!("{bytes} B")
    } else if bytes < 1024 * 1024 {
        format!("{:.1} KB", bytes as f64 / 1024.0)
    } else if bytes < 1024 * 1024 * 1024 {
        format!("{:.1} MB", bytes as f64 / (1024.0 * 1024.0))
    } else {
        format!("{:.2} GB", bytes as f64 / (1024.0 * 1024.0 * 1024.0))
    }
}

fn progress_bar(percent: f32, theme: &AppTheme) -> Div {
    let clamped = percent.clamp(0.0, 100.0);
    let fill_color = if clamped >= 85.0 {
        theme.danger
    } else if clamped >= 60.0 {
        theme.warning
    } else {
        theme.success
    };
    div()
        .h(px(6.0))
        .w_full()
        .rounded(px(99.0))
        .bg(rgb(theme.bg_hover))
        .overflow_hidden()
        .child(
            div()
                .h_full()
                .w(gpui::relative(clamped / 100.0))
                .rounded(px(99.0))
                .bg(rgb(fill_color)),
        )
}

fn pill_button(
    id: impl Into<gpui::ElementId>,
    label: &str,
    theme: &AppTheme,
    active: bool,
) -> gpui::Stateful<Div> {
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
        let filter_query = sftp_state.filter_input.read(cx).value().to_ascii_lowercase();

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

        // Clickable Remote Path Breadcrumbs
        let mut breadcrumbs = div().flex().items_center().gap(px(2.0)).text_xs().child(
            div()
                .id("sftp-crumb-root")
                .px(px(5.0))
                .py(px(1.0))
                .rounded(px(4.0))
                .cursor_pointer()
                .text_color(rgb(theme.accent))
                .hover(move |s| s.bg(rgb(theme.bg_hover)))
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(move |this, _ev, _window, cx| {
                        if let Some(s) = this.sftp_state_mut(tab_id) {
                            s.remote_dir = "/".into();
                        }
                        this.sftp_refresh_remote(tab_id, cx);
                    }),
                )
                .child("/"),
        );
        let mut acc = String::new();
        for (c_idx, part) in sftp_state
            .remote_dir
            .split('/')
            .filter(|p| !p.is_empty())
            .enumerate()
        {
            acc.push('/');
            acc.push_str(part);
            let target = acc.clone();
            breadcrumbs = breadcrumbs
                .child(div().text_color(rgb(theme.text_muted)).child("›"))
                .child(
                    div()
                        .id(("sftp-crumb", c_idx))
                        .px(px(5.0))
                        .py(px(1.0))
                        .rounded(px(4.0))
                        .cursor_pointer()
                        .text_color(rgb(theme.text_primary))
                        .hover(move |s| s.bg(rgb(theme.bg_hover)))
                        .on_mouse_down(
                            MouseButton::Left,
                            cx.listener(move |this, _ev, _window, cx| {
                                if let Some(s) = this.sftp_state_mut(tab_id) {
                                    s.remote_dir = target.clone();
                                }
                                this.sftp_refresh_remote(tab_id, cx);
                            }),
                        )
                        .child(part.to_string()),
                );
        }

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
            if !filter_query.is_empty()
                && !entry.name.to_ascii_lowercase().contains(&filter_query)
            {
                continue;
            }
            let path = entry.path.clone();
            let path_ctx = entry.path.clone();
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
                    .on_mouse_down(
                        MouseButton::Right,
                        cx.listener(move |this, ev: &MouseDownEvent, _window, cx| {
                            cx.stop_propagation();
                            let mut items = Vec::new();
                            if !is_dir {
                                items.push(ContextMenuItem {
                                    label: "上传到远程目录".into(),
                                    danger: false,
                                    separator_before: false,
                                    action: ContextAction::SftpUpload(tab_id, path_ctx.clone()),
                                });
                            }
                            items.push(ContextMenuItem {
                                label: "复制本地路径".into(),
                                danger: false,
                                separator_before: false,
                                action: ContextAction::CopyText(path_ctx.display().to_string()),
                            });
                            this.show_context_menu(ev.position, items, cx);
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
                                        format_size(entry.size)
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
            if !filter_query.is_empty()
                && !entry.name.to_ascii_lowercase().contains(&filter_query)
            {
                continue;
            }
            let rpath = entry.path.clone();
            let rpath_ctx = entry.path.clone();
            let dl_path = entry.path.clone();
            let del_path = entry.path.clone();
            let name = entry.name.clone();
            let name_ctx = entry.name.clone();
            let host_id_ctx = sftp_state.host_id.clone();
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
                            } else {
                                this.sftp_preview_remote_file(tab_id, rpath.clone(), cx);
                            }
                        }),
                    )
                    .on_mouse_down(
                        MouseButton::Right,
                        cx.listener(move |this, ev: &MouseDownEvent, _window, cx| {
                            cx.stop_propagation();
                            let mut items = vec![ContextMenuItem {
                                label: if is_dir {
                                    "进入目录".into()
                                } else {
                                    "预览文件内容".into()
                                },
                                danger: false,
                                separator_before: false,
                                action: ContextAction::SftpEnterOrPreview(
                                    tab_id,
                                    rpath_ctx.clone(),
                                    is_dir,
                                ),
                            }];
                            if !is_dir {
                                items.push(ContextMenuItem {
                                    label: "下载到本地目录".into(),
                                    danger: false,
                                    separator_before: false,
                                    action: ContextAction::SftpDownload(
                                        tab_id,
                                        rpath_ctx.clone(),
                                        name_ctx.clone(),
                                    ),
                                });
                            }
                            if let Some(ref hid) = host_id_ctx {
                                items.push(ContextMenuItem {
                                    label: "在此处打开终端".into(),
                                    danger: false,
                                    separator_before: false,
                                    action: ContextAction::OpenSshHost(hid.clone()),
                                });
                            }
                            items.push(ContextMenuItem {
                                label: "复制远程路径".into(),
                                danger: false,
                                separator_before: false,
                                action: ContextAction::CopyText(rpath_ctx.clone()),
                            });
                            items.push(ContextMenuItem {
                                label: "删除".into(),
                                danger: true,
                                separator_before: true,
                                action: ContextAction::SftpDelete(
                                    tab_id,
                                    rpath_ctx.clone(),
                                    is_dir,
                                ),
                            });
                            this.show_context_menu(ev.position, items, cx);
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
                                        format_size(entry.size)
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

        let mut panel = div()
            .flex_1()
            .min_h_0()
            .w_full()
            .flex()
            .flex_col()
            .p(px(14.0))
            .gap(px(8.0))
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
                                    pill_button(
                                        "sftp-open-term",
                                        t(locale, "Terminal"),
                                        theme,
                                        false,
                                    )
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
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap(px(10.0))
                    .child(div().w(px(220.0)).child(sftp_state.filter_input.clone()))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(6.0))
                            .child(div().w(px(160.0)).child(sftp_state.mkdir_input.clone()))
                            .child(
                                pill_button("sftp-mkdir-btn", "新建目录", theme, false)
                                    .on_mouse_down(
                                        MouseButton::Left,
                                        cx.listener(move |this, _ev, _window, cx| {
                                            this.sftp_mkdir_remote(tab_id, cx);
                                        }),
                                    ),
                            ),
                    )
                    .child(
                        div()
                            .flex_1()
                            .text_xs()
                            .text_color(rgb(theme.text_muted))
                            .child(sftp_state.status.clone()),
                    ),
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
                                    .flex()
                                    .items_center()
                                    .gap(px(6.0))
                                    .child(
                                        div()
                                            .text_xs()
                                            .font_weight(FontWeight::SEMIBOLD)
                                            .text_color(rgb(theme.text_secondary))
                                            .child(format!("{}:", t(locale, "Remote Files"))),
                                    )
                                    .child(breadcrumbs),
                            )
                            .child(remote_rows),
                    ),
            );

        if let Some((ref path, ref content)) = sftp_state.preview_file {
            panel = panel.child(
                div()
                    .h(px(190.0))
                    .w_full()
                    .p(px(10.0))
                    .rounded(px(8.0))
                    .bg(rgb(theme.bg_surface))
                    .border_1()
                    .border_color(rgb(theme.accent))
                    .flex()
                    .flex_col()
                    .gap(px(6.0))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .justify_between()
                            .child(
                                div()
                                    .text_xs()
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(rgb(theme.accent))
                                    .child(format!("文件预览: {path}")),
                            )
                            .child(
                                div()
                                    .id("sftp-close-preview")
                                    .p(px(3.0))
                                    .cursor_pointer()
                                    .on_mouse_down(
                                        MouseButton::Left,
                                        cx.listener(move |this, _ev, _window, cx| {
                                            if let Some(s) = this.sftp_state_mut(tab_id) {
                                                s.preview_file = None;
                                            }
                                            cx.notify();
                                        }),
                                    )
                                    .child(icon(ICON_CLOSE, 13.0, theme.text_muted)),
                            ),
                    )
                    .child(
                        div()
                            .id(("sftp-preview-scroll", tab_id))
                            .flex_1()
                            .min_h_0()
                            .overflow_y_scroll()
                            .text_size(px(11.0))
                            .text_color(rgb(theme.text_primary))
                            .child(content.clone()),
                    ),
            );
        }

        panel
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

        let mut cards = div()
            .id("monitor-cards-scroll")
            .flex_1()
            .min_h_0()
            .flex()
            .flex_col()
            .gap(px(10.0))
            .overflow_y_scroll();

        if self.monitor_state.snapshots.is_empty() {
            cards = cards.child(
                div()
                    .p(px(28.0))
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
                    .p(px(14.0))
                    .rounded(px(8.0))
                    .border_1()
                    .border_color(rgb(theme.border))
                    .bg(rgb(theme.bg_surface))
                    .flex()
                    .flex_col()
                    .gap(px(10.0))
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
                                            .map(|m| {
                                                format!(
                                                    "Load: {}  |  Up: {}",
                                                    m.load_avg, m.uptime
                                                )
                                            })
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
                            .gap(px(18.0))
                            .text_xs()
                            .child(
                                div()
                                    .flex_1()
                                    .flex()
                                    .flex_col()
                                    .gap(px(4.0))
                                    .child(format!("CPU: {:.1}%", m.cpu_percent))
                                    .child(progress_bar(m.cpu_percent, theme)),
                            )
                            .child(
                                div()
                                    .flex_1()
                                    .flex()
                                    .flex_col()
                                    .gap(px(4.0))
                                    .child(format!(
                                        "内存: {} / {} MB ({:.0}%)",
                                        m.mem_used_mb, m.mem_total_mb, mem_pct
                                    ))
                                    .child(progress_bar(mem_pct, theme)),
                            )
                            .child(
                                div()
                                    .flex_1()
                                    .flex()
                                    .flex_col()
                                    .gap(px(4.0))
                                    .child(format!("磁盘 (/): {:.0}%", m.disk_percent))
                                    .child(progress_bar(m.disk_percent, theme)),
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
                            )
                            .child(
                                div()
                                    .px(px(6.0))
                                    .py(px(2.0))
                                    .rounded(px(99.0))
                                    .bg(rgb(theme.bg_surface))
                                    .border_1()
                                    .border_color(rgb(theme.border))
                                    .text_size(px(10.0))
                                    .text_color(rgb(if self.monitor_state.paused {
                                        theme.warning
                                    } else {
                                        theme.success
                                    }))
                                    .child(if self.monitor_state.paused {
                                        "● 已暂停"
                                    } else {
                                        "● 实时监控"
                                    }),
                            ),
                    )
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(6.0))
                            .child(
                                pill_button(
                                    "mon-int-2",
                                    "2秒",
                                    theme,
                                    self.monitor_state.interval_secs == 2,
                                )
                                .on_mouse_down(
                                    MouseButton::Left,
                                    cx.listener(|this, _ev, _window, cx| {
                                        this.monitor_state.interval_secs = 2;
                                        cx.notify();
                                    }),
                                ),
                            )
                            .child(
                                pill_button(
                                    "mon-int-5",
                                    "5秒",
                                    theme,
                                    self.monitor_state.interval_secs == 5,
                                )
                                .on_mouse_down(
                                    MouseButton::Left,
                                    cx.listener(|this, _ev, _window, cx| {
                                        this.monitor_state.interval_secs = 5;
                                        cx.notify();
                                    }),
                                ),
                            )
                            .child(
                                pill_button(
                                    "mon-int-10",
                                    "10秒",
                                    theme,
                                    self.monitor_state.interval_secs == 10,
                                )
                                .on_mouse_down(
                                    MouseButton::Left,
                                    cx.listener(|this, _ev, _window, cx| {
                                        this.monitor_state.interval_secs = 10;
                                        cx.notify();
                                    }),
                                ),
                            )
                            .child(
                                pill_button(
                                    "mon-pause",
                                    if self.monitor_state.paused {
                                        "继续"
                                    } else {
                                        "暂停"
                                    },
                                    theme,
                                    self.monitor_state.paused,
                                )
                                .on_mouse_down(
                                    MouseButton::Left,
                                    cx.listener(|this, _ev, _window, cx| {
                                        this.monitor_state.paused = !this.monitor_state.paused;
                                        cx.notify();
                                    }),
                                ),
                            )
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
        let query = self.ops_state.filter_input.read(cx).value().to_ascii_lowercase();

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
            .id("ops-table-scroll")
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
            .overflow_y_scroll();

        match self.ops_state.sub_tab {
            OpsSubTab::Processes => {
                // Table header
                content = content.child(
                    div()
                        .px(px(8.0))
                        .py(px(5.0))
                        .border_b_1()
                        .border_color(rgb(theme.border))
                        .flex()
                        .items_center()
                        .gap(px(10.0))
                        .text_size(px(11.0))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(rgb(theme.text_muted))
                        .child(div().w(px(62.0)).child("PID"))
                        .child(div().w(px(72.0)).child("用户"))
                        .child(div().w(px(52.0)).child("CPU %"))
                        .child(div().w(px(52.0)).child("内存 %"))
                        .child(div().w(px(82.0)).child("运行时长"))
                        .child(div().flex_1().child("命令")),
                );

                for (idx, p) in self.ops_state.processes.iter().enumerate() {
                    if !query.is_empty()
                        && !p.pid.to_string().contains(&query)
                        && !p.user.to_ascii_lowercase().contains(&query)
                        && !p.command.to_ascii_lowercase().contains(&query)
                    {
                        continue;
                    }
                    let pid = p.pid;
                    let selected = self.ops_state.selected_pid == Some(pid);
                    content = content.child(
                        div()
                            .id(("proc-row", idx))
                            .px(px(8.0))
                            .py(px(5.0))
                            .rounded(px(4.0))
                            .bg(if selected {
                                rgb(theme.bg_active)
                            } else {
                                rgb(theme.bg_surface)
                            })
                            .flex()
                            .items_center()
                            .gap(px(10.0))
                            .text_xs()
                            .cursor_pointer()
                            .hover(move |s| s.bg(rgb(theme.bg_hover)))
                            .on_mouse_down(
                                MouseButton::Left,
                                cx.listener(move |this, _ev, _window, cx| {
                                    this.ops_state.selected_pid = Some(pid);
                                    this.ops_inspect_pid(pid, cx);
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
                                                label: "查看进程目录与详情".into(),
                                                danger: false,
                                                separator_before: false,
                                                action: ContextAction::OpsInspectPid(pid),
                                            },
                                            ContextMenuItem {
                                                label: format!("复制 PID ({pid})"),
                                                danger: false,
                                                separator_before: false,
                                                action: ContextAction::CopyText(pid.to_string()),
                                            },
                                            ContextMenuItem {
                                                label: "终止进程 (TERM)".into(),
                                                danger: true,
                                                separator_before: true,
                                                action: ContextAction::OpsKillPid(pid, false),
                                            },
                                            ContextMenuItem {
                                                label: "强制结束进程 (KILL)".into(),
                                                danger: true,
                                                separator_before: false,
                                                action: ContextAction::OpsKillPid(pid, true),
                                            },
                                        ],
                                        cx,
                                    );
                                }),
                            )
                            .child(div().w(px(62.0)).text_color(rgb(theme.accent)).child(p.pid.to_string()))
                            .child(div().w(px(72.0)).text_color(rgb(theme.text_secondary)).child(p.user.clone()))
                            .child(div().w(px(52.0)).child(format!("{}%", p.cpu)))
                            .child(div().w(px(52.0)).child(format!("{}%", p.mem)))
                            .child(div().w(px(82.0)).text_color(rgb(theme.text_muted)).child(p.elapsed.clone()))
                            .child(div().flex_1().text_color(rgb(theme.text_primary)).child(p.command.clone())),
                    );
                }
            }
            OpsSubTab::Ports => {
                content = content.child(
                    div()
                        .px(px(8.0))
                        .py(px(5.0))
                        .border_b_1()
                        .border_color(rgb(theme.border))
                        .flex()
                        .items_center()
                        .gap(px(10.0))
                        .text_size(px(11.0))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(rgb(theme.text_muted))
                        .child(div().w(px(48.0)).child("协议"))
                        .child(div().w(px(140.0)).child("监听地址"))
                        .child(div().w(px(64.0)).child("端口"))
                        .child(div().w(px(130.0)).child("占用程序"))
                        .child(div().w(px(84.0)).child("PID"))
                        .child(div().flex_1().child("状态")),
                );
                for (idx, port) in self.ops_state.ports.iter().enumerate() {
                    if !query.is_empty()
                        && !port.port.contains(&query)
                        && !port.program.to_ascii_lowercase().contains(&query)
                        && !port.pid.contains(&query)
                    {
                        continue;
                    }
                    let pid_num = port.pid.parse::<u32>().ok();
                    let port_str_ctx = port.port.clone();
                    content = content.child(
                        div()
                            .id(("port-row", idx))
                            .px(px(8.0))
                            .py(px(5.0))
                            .rounded(px(4.0))
                            .flex()
                            .items_center()
                            .gap(px(10.0))
                            .text_xs()
                            .cursor_pointer()
                            .hover(move |s| s.bg(rgb(theme.bg_hover)))
                            .on_mouse_down(
                                MouseButton::Left,
                                cx.listener(move |this, _ev, _window, cx| {
                                    if let Some(pid) = pid_num {
                                        this.ops_state.selected_pid = Some(pid);
                                        this.ops_inspect_pid(pid, cx);
                                    }
                                }),
                            )
                            .on_mouse_down(
                                MouseButton::Right,
                                cx.listener(move |this, ev: &MouseDownEvent, _window, cx| {
                                    cx.stop_propagation();
                                    let mut items = Vec::new();
                                    if let Some(pid) = pid_num {
                                        items.push(ContextMenuItem {
                                            label: "查看占用程序与目录".into(),
                                            danger: false,
                                            separator_before: false,
                                            action: ContextAction::OpsInspectPid(pid),
                                        });
                                        items.push(ContextMenuItem {
                                            label: "在进程列表中定位".into(),
                                            danger: false,
                                            separator_before: false,
                                            action: ContextAction::OpsJumpToPid(pid),
                                        });
                                    }
                                    items.push(ContextMenuItem {
                                        label: format!("复制端口 ({port_str_ctx})"),
                                        danger: false,
                                        separator_before: false,
                                        action: ContextAction::CopyText(port_str_ctx.clone()),
                                    });
                                    if let Some(pid) = pid_num {
                                        items.push(ContextMenuItem {
                                            label: "终止占用进程 (TERM)".into(),
                                            danger: true,
                                            separator_before: true,
                                            action: ContextAction::OpsKillPid(pid, false),
                                        });
                                        items.push(ContextMenuItem {
                                            label: "强制结束占用进程 (KILL)".into(),
                                            danger: true,
                                            separator_before: false,
                                            action: ContextAction::OpsKillPid(pid, true),
                                        });
                                    }
                                    this.show_context_menu(ev.position, items, cx);
                                }),
                            )
                            .child(div().w(px(48.0)).text_color(rgb(theme.accent)).child(port.proto.clone()))
                            .child(div().w(px(140.0)).child(port.local_addr.clone()))
                            .child(div().w(px(64.0)).font_weight(FontWeight::SEMIBOLD).child(port.port.clone()))
                            .child(div().w(px(130.0)).text_color(rgb(theme.text_primary)).child(port.program.clone()))
                            .child(div().w(px(84.0)).text_color(rgb(theme.text_muted)).child(port.pid.clone()))
                            .child(div().flex_1().text_color(rgb(theme.success)).child(port.state.clone())),
                    );
                }
            }
            OpsSubTab::Docker => {
                for (idx, c) in self.ops_state.containers.iter().enumerate() {
                    if !query.is_empty()
                        && !c.name.to_ascii_lowercase().contains(&query)
                        && !c.image.to_ascii_lowercase().contains(&query)
                    {
                        continue;
                    }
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
                                    .child(icon(
                                        ICON_BOX,
                                        13.0,
                                        if running { theme.success } else { theme.text_muted },
                                    ))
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
                            pill_button("add-tunnel-btn", "+ 新增隧道", theme, true).on_mouse_down(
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
                                    .child(icon(
                                        ICON_NETWORK,
                                        13.0,
                                        if active { theme.success } else { theme.text_muted },
                                    ))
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

        let mut panel = div()
            .flex_1()
            .min_h_0()
            .w_full()
            .flex()
            .flex_col()
            .p(px(14.0))
            .gap(px(8.0))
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
                    .gap(px(10.0))
                    .child(sub_tabs)
                    .child(div().w(px(260.0)).child(self.ops_state.filter_input.clone()))
                    .child(
                        div()
                            .text_xs()
                            .text_color(rgb(theme.text_muted))
                            .child(self.ops_state.status.clone()),
                    ),
            )
            .child(content);

        // Electron-style bottom selected PID detail + action bar
        if let Some(pid) = self.ops_state.selected_pid {
            panel = panel.child(
                div()
                    .px(px(12.0))
                    .py(px(8.0))
                    .rounded(px(6.0))
                    .bg(rgb(theme.bg_surface))
                    .border_1()
                    .border_color(rgb(theme.border))
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap(px(10.0))
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .text_xs()
                            .text_color(rgb(theme.accent))
                            .child(
                                self.ops_state
                                    .selected_pid_detail
                                    .clone()
                                    .unwrap_or_else(|| format!("已选 PID: {pid}")),
                            ),
                    )
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(6.0))
                            .child(
                                pill_button("ops-term-sel", "终止 (TERM)", theme, false)
                                    .on_mouse_down(
                                        MouseButton::Left,
                                        cx.listener(move |this, _ev, _window, cx| {
                                            this.ops_kill_pid(pid, false, cx);
                                        }),
                                    ),
                            )
                            .child(
                                div()
                                    .id("ops-kill-sel")
                                    .px(px(10.0))
                                    .py(px(4.0))
                                    .rounded(px(5.0))
                                    .border_1()
                                    .border_color(rgb(theme.danger))
                                    .text_xs()
                                    .text_color(rgb(theme.danger))
                                    .cursor_pointer()
                                    .on_mouse_down(
                                        MouseButton::Left,
                                        cx.listener(move |this, _ev, _window, cx| {
                                            this.ops_kill_pid(pid, true, cx);
                                        }),
                                    )
                                    .child("强制结束 (KILL)"),
                            ),
                    ),
            );
        }

        panel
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
            .collect();

        let mut rows = div()
            .id("logs-table-scroll")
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
            .overflow_y_scroll();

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

    pub(crate) fn render_plugins_panel(
        &self,
        theme: &AppTheme,
        locale: Locale,
        cx: &mut Context<Self>,
    ) -> Div {
        let builtin_list: Vec<_> = self.plugins.iter().filter(|p| p.builtin).collect();
        let external_list: Vec<_> = self.plugins.iter().filter(|p| !p.builtin).collect();

        let render_row = |prefix: &'static str,
                          idx: usize,
                          plugin: &hypershell_plugins::PluginDescriptor,
                          enabled: bool,
                          cx: &mut Context<Self>| {
            let pid = plugin.id.clone();
            let pid_uninst = plugin.id.clone();
            let run_plugin = plugin.clone();
            let pack_plugin = plugin.clone();
            let has_cmd = plugin.command.is_some();
            let is_user_external = !plugin.builtin && plugin.root_dir.is_some();
            div()
                .id((prefix, idx))
                .px(px(14.0))
                .py(px(10.0))
                .rounded(px(8.0))
                .bg(rgb(theme.bg_surface))
                .border_1()
                .border_color(rgb(theme.border))
                .flex()
                .items_center()
                .justify_between()
                .gap(px(12.0))
                .child(
                    div()
                        .min_w_0()
                        .flex_1()
                        .flex()
                        .flex_col()
                        .gap(px(3.0))
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap(px(8.0))
                                .child(
                                    div()
                                        .text_xs()
                                        .font_weight(FontWeight::SEMIBOLD)
                                        .text_color(rgb(theme.text_primary))
                                        .child(plugin.name.clone()),
                                )
                                .child(
                                    div()
                                        .px(px(6.0))
                                        .py(px(1.0))
                                        .rounded(px(4.0))
                                        .bg(rgb(theme.bg_canvas))
                                        .border_1()
                                        .border_color(rgb(theme.border))
                                        .text_size(px(10.0))
                                        .text_color(rgb(theme.text_muted))
                                        .child(plugin.id.clone()),
                                )
                                .child(
                                    div()
                                        .text_size(px(10.0))
                                        .text_color(rgb(theme.accent))
                                        .child(format!("v{}", plugin.version)),
                                ),
                        )
                        .child(
                            div()
                                .text_size(px(11.0))
                                .text_color(rgb(theme.text_muted))
                                .child(plugin.description.clone()),
                        ),
                )
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(8.0))
                        .when(has_cmd && enabled, |d| {
                            d.child(
                                pill_button((prefix, idx + 1000), "运行", theme, false)
                                    .on_mouse_down(
                                        MouseButton::Left,
                                        cx.listener(move |this, _ev, _window, cx| {
                                            this.run_plugin_async(run_plugin.clone(), cx);
                                        }),
                                    ),
                            )
                        })
                        .when(is_user_external, |d| {
                            d.child(
                                pill_button((prefix, idx + 3000), "打包", theme, false)
                                    .on_mouse_down(
                                        MouseButton::Left,
                                        cx.listener(move |this, _ev, _window, cx| {
                                            this.pack_plugin_async(pack_plugin.clone(), cx);
                                        }),
                                    ),
                            )
                            .child(
                                pill_button((prefix, idx + 4000), "卸载", theme, false)
                                    .text_color(rgb(theme.danger))
                                    .on_mouse_down(
                                        MouseButton::Left,
                                        cx.listener(move |this, _ev, _window, cx| {
                                            this.uninstall_plugin_by_id(pid_uninst.clone(), cx);
                                        }),
                                    ),
                            )
                        })
                        .child(
                            div()
                                .id((prefix, idx + 2000))
                                .w(px(36.0))
                                .h(px(20.0))
                                .p(px(2.0))
                                .rounded_full()
                                .flex()
                                .items_center()
                                .cursor_pointer()
                                .bg(rgb(if enabled { theme.accent } else { theme.border }))
                                .on_mouse_down(
                                    MouseButton::Left,
                                    cx.listener(move |this, _ev, _window, cx| {
                                        this.toggle_plugin(&pid, cx);
                                    }),
                                )
                                .child(
                                    div()
                                        .w(px(16.0))
                                        .h(px(16.0))
                                        .rounded_full()
                                        .bg(rgb(0xffffff))
                                        .ml(px(if enabled { 16.0 } else { 0.0 })),
                                ),
                        ),
                )
        };

        let mut scroll_body = div()
            .id("plugins-panel-scroll")
            .flex_1()
            .min_h_0()
            .flex()
            .flex_col()
            .gap(px(14.0))
            .overflow_y_scroll();

        // Section 1: 内置插件 (Collapsible, default expanded)
        let mut builtin_sec = div().flex().flex_col().gap(px(6.0)).child(
            div()
                .id("toggle-builtin-plugins")
                .px(px(4.0))
                .py(px(4.0))
                .flex()
                .items_center()
                .gap(px(6.0))
                .cursor_pointer()
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(|this, _ev, _window, cx| {
                        this.plugins_builtin_expanded = !this.plugins_builtin_expanded;
                        cx.notify();
                    }),
                )
                .child(icon(
                    if self.plugins_builtin_expanded {
                        ICON_CHEVRON_DOWN
                    } else {
                        ICON_CHEVRON_RIGHT
                    },
                    13.0,
                    theme.text_muted,
                ))
                .child(
                    div()
                        .text_xs()
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(rgb(theme.text_secondary))
                        .child(format!("内置插件（{}）", builtin_list.len())),
                ),
        );
        if self.plugins_builtin_expanded {
            for (idx, p) in builtin_list.iter().enumerate() {
                let en = self.is_plugin_enabled(&p.id);
                builtin_sec = builtin_sec.child(render_row("bi-plg", idx, p, en, cx));
            }
        }
        scroll_body = scroll_body.child(builtin_sec);

        // Section 2: 外置插件 (Collapsible, default expanded)
        let mut external_sec = div().flex().flex_col().gap(px(6.0)).child(
            div()
                .id("toggle-external-plugins")
                .px(px(4.0))
                .py(px(4.0))
                .flex()
                .items_center()
                .gap(px(6.0))
                .cursor_pointer()
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(|this, _ev, _window, cx| {
                        this.plugins_external_expanded = !this.plugins_external_expanded;
                        cx.notify();
                    }),
                )
                .child(icon(
                    if self.plugins_external_expanded {
                        ICON_CHEVRON_DOWN
                    } else {
                        ICON_CHEVRON_RIGHT
                    },
                    13.0,
                    theme.text_muted,
                ))
                .child(
                    div()
                        .text_xs()
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(rgb(theme.text_secondary))
                        .child(format!("外置插件（{}）", external_list.len())),
                ),
        );
        if self.plugins_external_expanded {
            for (idx, p) in external_list.iter().enumerate() {
                let en = self.is_plugin_enabled(&p.id);
                external_sec = external_sec.child(render_row("ex-plg", idx, p, en, cx));
            }
        }
        scroll_body = scroll_body.child(external_sec);

        div()
            .flex_1()
            .min_h_0()
            .w_full()
            .flex()
            .flex_col()
            .p(px(16.0))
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
                            .child(icon(ICON_BOX, 16.0, theme.accent))
                            .child(
                                div()
                                    .text_sm()
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(rgb(theme.text_primary))
                                    .child("插件管理"),
                            ),
                    )
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(8.0))
                            .child(
                                pill_button("plg-install-pkg", "安装插件 (.hsplugin)", theme, true)
                                    .on_mouse_down(
                                        MouseButton::Left,
                                        cx.listener(|this, _ev, _window, cx| {
                                            this.install_plugin_from_dialog(cx);
                                        }),
                                    ),
                            )
                            .child(
                                pill_button("plg-create-tpl", "+ 新建外置插件模板", theme, false)
                                    .on_mouse_down(
                                        MouseButton::Left,
                                        cx.listener(|this, _ev, _window, cx| {
                                            this.create_plugin_template(cx);
                                        }),
                                    ),
                            )
                            .child(
                                pill_button("plg-reload-all", t(locale, "Refresh"), theme, false)
                                    .on_mouse_down(
                                        MouseButton::Left,
                                        cx.listener(|this, _ev, _window, cx| {
                                            this.reload_plugins(cx);
                                        }),
                                    ),
                            ),
                    ),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap(px(8.0))
                    .child(
                        div()
                            .text_xs()
                            .text_color(rgb(theme.text_muted))
                            .child(format!(
                                "外置插件目录（org.* 命名规范）：{}",
                                external_plugins_dir().display()
                            )),
                    )
                    .child(
                        pill_button("plg-open-dir", "打开目录", theme, false).on_mouse_down(
                            MouseButton::Left,
                            cx.listener(|this, _ev, _window, cx| {
                                this.open_plugins_folder(cx);
                            }),
                        ),
                    ),
            )
            .when(self.plugin_status.is_some(), |d| {
                let status = self.plugin_status.clone().unwrap_or_default();
                d.child(
                    div()
                        .px(px(12.0))
                        .py(px(7.0))
                        .rounded(px(6.0))
                        .bg(rgb(theme.bg_active))
                        .border_1()
                        .border_color(rgb(theme.accent))
                        .text_xs()
                        .text_color(rgb(theme.text_primary))
                        .child(status),
                )
            })
            .child(scroll_body)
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
