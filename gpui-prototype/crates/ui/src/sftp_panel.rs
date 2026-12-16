use crate::context_menu::{ContextAction, ContextMenuItem};
use crate::icons::{
    ICON_ARROW_LEFT, ICON_ARROW_RIGHT, ICON_ARROW_UP, ICON_CLOSE, ICON_FILE, ICON_FOLDER_SOLID,
    ICON_PLUS, ICON_REFRESH, ICON_SEARCH, ICON_TERMINAL, ICON_UPLOAD, icon,
};
use crate::tooltip::text_tooltip;
use crate::workspace::{
    HyperShellWorkspace, LocalFileEntry, SftpSortField, SftpState, list_local_dir,
};
use chrono::{Local, TimeZone};
use gpui::{
    AppContext, Context, Div, ExternalPaths, FontWeight, InteractiveElement, IntoElement,
    MouseButton, MouseDownEvent, ParentElement, Render, StatefulInteractiveElement, Styled, Window,
    div, px, rgb,
};
use hypershell_core::{AppTheme, Locale};
use hypershell_plugins::sftp::RemoteFileEntry;
use std::path::PathBuf;

#[derive(Clone)]
pub(crate) struct DragLocalFile {
    pub path: PathBuf,
    pub name: String,
    pub bg: u32,
    pub border: u32,
    pub fg: u32,
}

impl Render for DragLocalFile {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .px(px(10.0))
            .py(px(5.0))
            .rounded(px(6.0))
            .bg(rgb(self.bg))
            .border_1()
            .border_color(rgb(self.border))
            .shadow_md()
            .text_xs()
            .font_weight(FontWeight::MEDIUM)
            .text_color(rgb(self.fg))
            .child(format!("上传: {}", self.name))
    }
}

#[derive(Clone)]
pub(crate) struct DragRemoteFile {
    pub remote_path: String,
    pub name: String,
    pub bg: u32,
    pub border: u32,
    pub fg: u32,
}

impl Render for DragRemoteFile {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .px(px(10.0))
            .py(px(5.0))
            .rounded(px(6.0))
            .bg(rgb(self.bg))
            .border_1()
            .border_color(rgb(self.border))
            .shadow_md()
            .text_xs()
            .font_weight(FontWeight::MEDIUM)
            .text_color(rgb(self.fg))
            .child(format!("下载: {}", self.name))
    }
}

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

fn format_mtime(epoch_secs: u64) -> String {
    if epoch_secs == 0 {
        return "—".into();
    }
    match Local.timestamp_opt(epoch_secs as i64, 0).single() {
        Some(dt) => dt.format("%Y-%m-%d %H:%M").to_string(),
        None => "—".into(),
    }
}

fn format_perms(mode: u32) -> String {
    if mode == 0 {
        "—".into()
    } else {
        format!("{:04o}", mode & 0o7777)
    }
}

fn sort_indicator(active: SftpSortField, asc: bool, field: SftpSortField) -> &'static str {
    if active != field {
        ""
    } else if asc {
        " ▲"
    } else {
        " ▼"
    }
}

fn sftp_nav_local(state: &mut SftpState, target: PathBuf) {
    if state.local_dir == target {
        state.local_entries = list_local_dir(&state.local_dir);
        return;
    }
    state.local_history.truncate(state.local_history_idx + 1);
    state.local_history.push(target.clone());
    state.local_history_idx = state.local_history.len().saturating_sub(1);
    state.local_dir = target;
    state.local_entries = list_local_dir(&state.local_dir);
    state.selected_local = None;
}

fn sftp_nav_remote(state: &mut SftpState, target: String) {
    let norm = if target.is_empty() {
        "/".to_string()
    } else {
        target
    };
    if state.remote_dir != norm {
        state.remote_history.truncate(state.remote_history_idx + 1);
        state.remote_history.push(norm.clone());
        state.remote_history_idx = state.remote_history.len().saturating_sub(1);
        state.remote_dir = norm;
        state.selected_remote = None;
    }
}

impl HyperShellWorkspace {
    pub(crate) fn render_sftp_panel(
        &self,
        tab_id: usize,
        sftp_state: &SftpState,
        theme: &AppTheme,
        _locale: Locale,
        cx: &mut Context<Self>,
    ) -> Div {
        let active_host_id = sftp_state.host_id.clone();
        let filter_query = sftp_state.filter_input.read(cx).value().trim().to_ascii_lowercase();
        let folder_blue = 0x2b8ae2;

        // ── 1. Compact Top Toolbar (Electron 1:1) ──
        let mut host_pills = div().flex().items_center().gap(px(4.0));
        for (idx, host) in self.ssh_hosts.iter().enumerate() {
            let hid = host.id.clone();
            let hname = host.name.clone();
            let is_sel = active_host_id.as_deref() == Some(host.id.as_str());
            host_pills = host_pills.child(
                div()
                    .id(("sftp-host-pill", idx))
                    .px(px(8.0))
                    .py(px(2.0))
                    .rounded(px(5.0))
                    .bg(if is_sel {
                        rgb(theme.bg_active)
                    } else {
                        rgb(theme.bg_sidebar)
                    })
                    .border_1()
                    .border_color(if is_sel {
                        rgb(theme.accent)
                    } else {
                        rgb(theme.border)
                    })
                    .text_xs()
                    .text_color(if is_sel {
                        rgb(theme.accent)
                    } else {
                        rgb(theme.text_secondary)
                    })
                    .cursor_pointer()
                    .hover(move |s| s.bg(rgb(theme.bg_hover)))
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(move |this, _ev, _window, cx| {
                            if let Some(tab) = this.tabs.iter_mut().find(|t| t.id == tab_id) {
                                tab.title = format!("SFTP: {hname}").into();
                            }
                            if let Some(s) = this.sftp_state_mut(tab_id) {
                                s.host_id = Some(hid.clone());
                                s.remote_dir = "/".into();
                                s.remote_history = vec!["/".into()];
                                s.remote_history_idx = 0;
                            }
                            this.sftp_refresh_remote(tab_id, cx);
                        }),
                    )
                    .child(host.name.clone()),
            );
        }

        let host_for_term = active_host_id
            .as_deref()
            .and_then(|id| self.ssh_hosts.iter().find(|h| h.id == id))
            .cloned();

        let top_toolbar = div()
            .h(px(36.0))
            .w_full()
            .flex_shrink_0()
            .px(px(10.0))
            .bg(rgb(theme.bg_sidebar))
            .border_b_1()
            .border_color(rgb(theme.border))
            .flex()
            .items_center()
            .justify_between()
            .gap(px(8.0))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(6.0))
                    .child(
                        div()
                            .id(("sftp-tb-refresh", tab_id))
                            .w(px(26.0))
                            .h(px(26.0))
                            .rounded(px(5.0))
                            .flex()
                            .items_center()
                            .justify_center()
                            .cursor_pointer()
                            .tooltip(text_tooltip(
                                "刷新本地与远程目录",
                                theme.bg_surface,
                                theme.border,
                                theme.text_primary,
                            ))
                            .hover(move |s| s.bg(rgb(theme.bg_hover)))
                            .on_mouse_down(
                                MouseButton::Left,
                                cx.listener(move |this, _ev, _window, cx| {
                                    if let Some(s) = this.sftp_state_mut(tab_id) {
                                        s.local_entries = list_local_dir(&s.local_dir);
                                    }
                                    this.sftp_refresh_remote(tab_id, cx);
                                }),
                            )
                            .child(icon(ICON_REFRESH, 14.0, theme.text_secondary)),
                    )
                    .child(host_pills)
                    .child(
                        div()
                            .pl(px(8.0))
                            .text_size(px(11.0))
                            .text_color(rgb(theme.text_muted))
                            .child(sftp_state.status.clone()),
                    ),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(4.0))
                    .child(
                        div()
                            .id(("sftp-tb-upload", tab_id))
                            .w(px(26.0))
                            .h(px(26.0))
                            .rounded(px(5.0))
                            .flex()
                            .items_center()
                            .justify_center()
                            .cursor_pointer()
                            .tooltip(text_tooltip(
                                "选择本地文件上传到远程目录",
                                theme.bg_surface,
                                theme.border,
                                theme.text_primary,
                            ))
                            .hover(move |s| s.bg(rgb(theme.bg_hover)))
                            .on_mouse_down(
                                MouseButton::Left,
                                cx.listener(move |this, _ev, _window, cx| {
                                    let rx = cx.prompt_for_paths(gpui::PathPromptOptions {
                                        files: true,
                                        directories: false,
                                        multiple: true,
                                        prompt: Some("选择要上传到远程目录的文件".into()),
                                    });
                                    cx.spawn(async move |this, cx| {
                                        if let Ok(Ok(Some(paths))) = rx.await {
                                            let _ = this.update(cx, |this, cx| {
                                                for p in paths {
                                                    if p.is_file() {
                                                        this.sftp_upload_local_file(tab_id, p, cx);
                                                    }
                                                }
                                            });
                                        }
                                    })
                                    .detach();
                                }),
                            )
                            .child(icon(ICON_UPLOAD, 14.0, theme.text_secondary)),
                    )
                    .child(
                        div()
                            .id(("sftp-tb-search", tab_id))
                            .w(px(26.0))
                            .h(px(26.0))
                            .rounded(px(5.0))
                            .flex()
                            .items_center()
                            .justify_center()
                            .cursor_pointer()
                            .tooltip(text_tooltip(
                                "筛选文件名",
                                theme.bg_surface,
                                theme.border,
                                theme.text_primary,
                            ))
                            .bg(if sftp_state.search_open {
                                rgb(theme.bg_active)
                            } else {
                                rgb(theme.bg_sidebar)
                            })
                            .hover(move |s| s.bg(rgb(theme.bg_hover)))
                            .on_mouse_down(
                                MouseButton::Left,
                                cx.listener(move |this, _ev, _window, cx| {
                                    if let Some(s) = this.sftp_state_mut(tab_id) {
                                        s.search_open = !s.search_open;
                                    }
                                    cx.notify();
                                }),
                            )
                            .child(icon(
                                ICON_SEARCH,
                                14.0,
                                if sftp_state.search_open {
                                    theme.accent
                                } else {
                                    theme.text_secondary
                                },
                            )),
                    )
                    .child(
                        div()
                            .id(("sftp-tb-mkdir", tab_id))
                            .w(px(26.0))
                            .h(px(26.0))
                            .rounded(px(5.0))
                            .flex()
                            .items_center()
                            .justify_center()
                            .cursor_pointer()
                            .tooltip(text_tooltip(
                                "在远程目录新建文件夹",
                                theme.bg_surface,
                                theme.border,
                                theme.text_primary,
                            ))
                            .bg(if sftp_state.mkdir_open {
                                rgb(theme.bg_active)
                            } else {
                                rgb(theme.bg_sidebar)
                            })
                            .hover(move |s| s.bg(rgb(theme.bg_hover)))
                            .on_mouse_down(
                                MouseButton::Left,
                                cx.listener(move |this, _ev, _window, cx| {
                                    if let Some(s) = this.sftp_state_mut(tab_id) {
                                        s.mkdir_open = !s.mkdir_open;
                                    }
                                    cx.notify();
                                }),
                            )
                            .child(icon(
                                ICON_PLUS,
                                14.0,
                                if sftp_state.mkdir_open {
                                    theme.accent
                                } else {
                                    theme.text_secondary
                                },
                            )),
                    )
                    .child(
                        div()
                            .id(("sftp-tb-term", tab_id))
                            .w(px(26.0))
                            .h(px(26.0))
                            .rounded(px(5.0))
                            .flex()
                            .items_center()
                            .justify_center()
                            .cursor_pointer()
                            .tooltip(text_tooltip(
                                "打开该主机的 SSH 终端",
                                theme.bg_surface,
                                theme.border,
                                theme.text_primary,
                            ))
                            .hover(move |s| s.bg(rgb(theme.bg_hover)))
                            .on_mouse_down(
                                MouseButton::Left,
                                cx.listener(move |this, _ev, window, cx| {
                                    if let Some(h) = host_for_term.clone() {
                                        this.open_ssh_tab(h, window, cx);
                                    }
                                }),
                            )
                            .child(icon(ICON_TERMINAL, 14.0, theme.text_secondary)),
                    ),
            );

        // Optional inline search / mkdir bar
        let sub_bar = if sftp_state.search_open || sftp_state.mkdir_open {
            let mut bar = div()
                .px(px(10.0))
                .py(px(6.0))
                .bg(rgb(theme.bg_surface))
                .border_b_1()
                .border_color(rgb(theme.border))
                .flex()
                .items_center()
                .gap(px(10.0));
            if sftp_state.search_open {
                bar = bar.child(div().w(px(220.0)).child(sftp_state.filter_input.clone()));
            }
            if sftp_state.mkdir_open {
                bar = bar
                    .child(div().w(px(200.0)).child(sftp_state.mkdir_input.clone()))
                    .child(
                        div()
                            .id(("sftp-mkdir-go", tab_id))
                            .px(px(10.0))
                            .py(px(4.0))
                            .rounded(px(5.0))
                            .bg(rgb(theme.accent))
                            .text_xs()
                            .text_color(rgb(0xffffff))
                            .cursor_pointer()
                            .on_mouse_down(
                                MouseButton::Left,
                                cx.listener(move |this, _ev, _window, cx| {
                                    this.sftp_create_remote_dir(tab_id, cx);
                                    if let Some(s) = this.sftp_state_mut(tab_id) {
                                        s.mkdir_open = false;
                                    }
                                    cx.notify();
                                }),
                            )
                            .child("创建远程目录"),
                    );
            }
            Some(bar)
        } else {
            None
        };

        // ── 2. LEFT PANE (Local Files + Drive Selector + Breadcrumb + Table + Drop Download) ──
        let local_can_back = sftp_state.local_history_idx > 0;
        let local_can_fwd = sftp_state.local_history_idx + 1 < sftp_state.local_history.len();
        let local_parent = sftp_state.local_dir.parent().map(|p| p.to_path_buf());

        let current_drive = sftp_state
            .local_dir
            .to_string_lossy()
            .chars()
            .take(3)
            .collect::<String>();
        let drives_list = sftp_state.drives.clone();
        let cur_drive_for_cycle = current_drive.clone();

        // Clickable local path breadcrumbs
        let local_path_str = sftp_state.local_dir.to_string_lossy().to_string();
        let local_parts: Vec<&str> = local_path_str
            .split(['\\', '/'])
            .filter(|s| !s.is_empty())
            .collect();
        let mut local_crumbs = div()
            .flex_1()
            .min_w_0()
            .h(px(24.0))
            .px(px(8.0))
            .rounded(px(4.0))
            .bg(rgb(theme.bg_surface))
            .border_1()
            .border_color(rgb(theme.border))
            .flex()
            .items_center()
            .gap(px(4.0))
            .overflow_hidden()
            .text_xs();

        let mut acc_local = PathBuf::new();
        for (i, part) in local_parts.iter().enumerate() {
            if i == 0 && part.ends_with(':') {
                acc_local.push(format!("{part}\\"));
            } else if i == 0 {
                acc_local.push(format!("/{part}"));
            } else {
                acc_local.push(part);
            }
            let target = acc_local.clone();
            if i > 0 {
                local_crumbs = local_crumbs.child(div().text_color(rgb(theme.text_muted)).child("\\"));
            }
            local_crumbs = local_crumbs.child(
                div()
                    .id(("sftp-lcrumb", i))
                    .px(px(3.0))
                    .rounded(px(3.0))
                    .text_color(rgb(theme.text_primary))
                    .cursor_pointer()
                    .hover(move |s| s.bg(rgb(theme.bg_hover)))
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(move |this, _ev, _window, cx| {
                            if let Some(s) = this.sftp_state_mut(tab_id) {
                                sftp_nav_local(s, target.clone());
                            }
                            cx.notify();
                        }),
                    )
                    .child((*part).to_string()),
            );
        }

        let local_nav_bar = div()
            .h(px(34.0))
            .px(px(8.0))
            .bg(rgb(theme.bg_sidebar))
            .border_b_1()
            .border_color(rgb(theme.border))
            .flex()
            .items_center()
            .gap(px(4.0))
            .child(
                div()
                    .id(("sftp-l-back", tab_id))
                    .w(px(22.0))
                    .h(px(22.0))
                    .rounded(px(4.0))
                    .flex()
                    .items_center()
                    .justify_center()
                    .cursor_pointer()
                    .tooltip(text_tooltip(
                        "后退",
                        theme.bg_surface,
                        theme.border,
                        theme.text_primary,
                    ))
                    .hover(move |s| s.bg(rgb(theme.bg_hover)))
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(move |this, _ev, _window, cx| {
                            if let Some(s) = this.sftp_state_mut(tab_id) {
                                if s.local_history_idx > 0 {
                                    s.local_history_idx -= 1;
                                    s.local_dir = s.local_history[s.local_history_idx].clone();
                                    s.local_entries = list_local_dir(&s.local_dir);
                                }
                            }
                            cx.notify();
                        }),
                    )
                    .child(icon(
                        ICON_ARROW_LEFT,
                        13.0,
                        if local_can_back {
                            theme.text_secondary
                        } else {
                            theme.border
                        },
                    )),
            )
            .child(
                div()
                    .id(("sftp-l-fwd", tab_id))
                    .w(px(22.0))
                    .h(px(22.0))
                    .rounded(px(4.0))
                    .flex()
                    .items_center()
                    .justify_center()
                    .cursor_pointer()
                    .tooltip(text_tooltip(
                        "前进",
                        theme.bg_surface,
                        theme.border,
                        theme.text_primary,
                    ))
                    .hover(move |s| s.bg(rgb(theme.bg_hover)))
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(move |this, _ev, _window, cx| {
                            if let Some(s) = this.sftp_state_mut(tab_id) {
                                if s.local_history_idx + 1 < s.local_history.len() {
                                    s.local_history_idx += 1;
                                    s.local_dir = s.local_history[s.local_history_idx].clone();
                                    s.local_entries = list_local_dir(&s.local_dir);
                                }
                            }
                            cx.notify();
                        }),
                    )
                    .child(icon(
                        ICON_ARROW_RIGHT,
                        13.0,
                        if local_can_fwd {
                            theme.text_secondary
                        } else {
                            theme.border
                        },
                    )),
            )
            .child(
                div()
                    .id(("sftp-l-up", tab_id))
                    .w(px(22.0))
                    .h(px(22.0))
                    .rounded(px(4.0))
                    .flex()
                    .items_center()
                    .justify_center()
                    .cursor_pointer()
                    .tooltip(text_tooltip(
                        "上一级目录",
                        theme.bg_surface,
                        theme.border,
                        theme.text_primary,
                    ))
                    .hover(move |s| s.bg(rgb(theme.bg_hover)))
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(move |this, _ev, _window, cx| {
                            if let Some(parent) = local_parent.clone() {
                                if let Some(s) = this.sftp_state_mut(tab_id) {
                                    sftp_nav_local(s, parent);
                                }
                                cx.notify();
                            }
                        }),
                    )
                    .child(icon(ICON_ARROW_UP, 13.0, theme.text_secondary)),
            )
            .child(
                div()
                    .id(("sftp-l-ref", tab_id))
                    .w(px(22.0))
                    .h(px(22.0))
                    .rounded(px(4.0))
                    .flex()
                    .items_center()
                    .justify_center()
                    .cursor_pointer()
                    .tooltip(text_tooltip(
                        "刷新本地目录",
                        theme.bg_surface,
                        theme.border,
                        theme.text_primary,
                    ))
                    .hover(move |s| s.bg(rgb(theme.bg_hover)))
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(move |this, _ev, _window, cx| {
                            if let Some(s) = this.sftp_state_mut(tab_id) {
                                s.local_entries = list_local_dir(&s.local_dir);
                            }
                            cx.notify();
                        }),
                    )
                    .child(icon(ICON_REFRESH, 12.0, theme.text_secondary)),
            )
            .child(
                div()
                    .id(("sftp-l-drive", tab_id))
                    .h(px(24.0))
                    .px(px(8.0))
                    .rounded(px(4.0))
                    .bg(rgb(theme.bg_surface))
                    .border_1()
                    .border_color(rgb(theme.border))
                    .flex()
                    .items_center()
                    .gap(px(4.0))
                    .text_xs()
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(rgb(theme.text_primary))
                    .cursor_pointer()
                    .tooltip(text_tooltip(
                        "点击切换本地磁盘分区",
                        theme.bg_surface,
                        theme.border,
                        theme.text_primary,
                    ))
                    .hover(move |s| s.bg(rgb(theme.bg_hover)))
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(move |this, _ev, _window, cx| {
                            if drives_list.is_empty() {
                                return;
                            }
                            let idx = drives_list
                                .iter()
                                .position(|d| d.eq_ignore_ascii_case(&cur_drive_for_cycle))
                                .unwrap_or(0);
                            let next = &drives_list[(idx + 1) % drives_list.len()];
                            if let Some(s) = this.sftp_state_mut(tab_id) {
                                sftp_nav_local(s, PathBuf::from(next));
                            }
                            cx.notify();
                        }),
                    )
                    .child(format!("{current_drive} ▾")),
            )
            .child(local_crumbs);

        // Sort local entries
        let (l_sort_field, l_sort_asc) = sftp_state.local_sort;
        let mut local_filtered: Vec<&LocalFileEntry> = sftp_state
            .local_entries
            .iter()
            .filter(|e| {
                filter_query.is_empty() || e.name.to_ascii_lowercase().contains(&filter_query)
            })
            .collect();
        local_filtered.sort_by(|a, b| {
            let dir_ord = b.is_dir.cmp(&a.is_dir);
            if dir_ord != std::cmp::Ordering::Equal {
                return dir_ord;
            }
            let ord = match l_sort_field {
                SftpSortField::Name => a
                    .name
                    .to_ascii_lowercase()
                    .cmp(&b.name.to_ascii_lowercase()),
                SftpSortField::Size => a.size.cmp(&b.size),
                SftpSortField::Modified => a.modified.cmp(&b.modified),
            };
            if l_sort_asc { ord } else { ord.reverse() }
        });

        let local_dir_count = local_filtered.iter().filter(|e| e.is_dir).count();
        let local_file_count = local_filtered.len() - local_dir_count;
        let local_total_bytes: u64 = local_filtered.iter().filter(|e| !e.is_dir).map(|e| e.size).sum();

        let local_header = div()
            .h(px(26.0))
            .px(px(10.0))
            .bg(rgb(theme.bg_sidebar))
            .border_b_1()
            .border_color(rgb(theme.border))
            .flex()
            .items_center()
            .text_size(px(11.0))
            .text_color(rgb(theme.text_muted))
            .child(
                div()
                    .id(("sftp-lh-name", tab_id))
                    .flex_1()
                    .min_w_0()
                    .cursor_pointer()
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(move |this, _ev, _window, cx| {
                            if let Some(s) = this.sftp_state_mut(tab_id) {
                                s.local_sort = if s.local_sort.0 == SftpSortField::Name {
                                    (SftpSortField::Name, !s.local_sort.1)
                                } else {
                                    (SftpSortField::Name, true)
                                };
                            }
                            cx.notify();
                        }),
                    )
                    .child(format!(
                        "名称{}",
                        sort_indicator(l_sort_field, l_sort_asc, SftpSortField::Name)
                    )),
            )
            .child(
                div()
                    .id(("sftp-lh-size", tab_id))
                    .w(px(74.0))
                    .flex()
                    .justify_end()
                    .pr(px(8.0))
                    .cursor_pointer()
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(move |this, _ev, _window, cx| {
                            if let Some(s) = this.sftp_state_mut(tab_id) {
                                s.local_sort = if s.local_sort.0 == SftpSortField::Size {
                                    (SftpSortField::Size, !s.local_sort.1)
                                } else {
                                    (SftpSortField::Size, false)
                                };
                            }
                            cx.notify();
                        }),
                    )
                    .child(format!(
                        "大小{}",
                        sort_indicator(l_sort_field, l_sort_asc, SftpSortField::Size)
                    )),
            )
            .child(
                div()
                    .id(("sftp-lh-mtime", tab_id))
                    .w(px(122.0))
                    .cursor_pointer()
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(move |this, _ev, _window, cx| {
                            if let Some(s) = this.sftp_state_mut(tab_id) {
                                s.local_sort = if s.local_sort.0 == SftpSortField::Modified {
                                    (SftpSortField::Modified, !s.local_sort.1)
                                } else {
                                    (SftpSortField::Modified, false)
                                };
                            }
                            cx.notify();
                        }),
                    )
                    .child(format!(
                        "修改时间{}",
                        sort_indicator(l_sort_field, l_sort_asc, SftpSortField::Modified)
                    )),
            );

        let mut local_rows = div()
            .id(("sftp-local-scroll", tab_id))
            .flex_1()
            .min_h_0()
            .flex()
            .flex_col()
            .overflow_y_scroll();

        for (idx, entry) in local_filtered.iter().enumerate() {
            let path = entry.path.clone();
            let path_sel = entry.path.clone();
            let path_ctx = entry.path.clone();
            let is_dir = entry.is_dir;
            let is_selected = sftp_state.selected_local.as_ref() == Some(&entry.path);
            let drag_payload = DragLocalFile {
                path: entry.path.clone(),
                name: entry.name.clone(),
                bg: theme.bg_surface,
                border: theme.accent,
                fg: theme.text_primary,
            };

            let mut row = div()
                .id(("sftp-lrow", idx))
                .h(px(26.0))
                .px(px(10.0))
                .flex()
                .items_center()
                .cursor_pointer()
                .bg(if is_selected {
                    rgb(theme.bg_active)
                } else {
                    rgb(theme.bg_canvas)
                })
                .border_1()
                .border_color(if is_selected {
                    rgb(theme.accent)
                } else {
                    rgb(theme.bg_canvas)
                })
                .hover(move |s| {
                    if is_selected {
                        s
                    } else {
                        s.bg(rgb(theme.bg_hover))
                    }
                })
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(move |this, ev: &MouseDownEvent, _window, cx| {
                        if ev.click_count >= 2 {
                            if is_dir {
                                if let Some(s) = this.sftp_state_mut(tab_id) {
                                    sftp_nav_local(s, path.clone());
                                }
                                cx.notify();
                            } else {
                                this.sftp_upload_local_file(tab_id, path.clone(), cx);
                            }
                        } else if let Some(s) = this.sftp_state_mut(tab_id) {
                            s.selected_local = Some(path_sel.clone());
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
                );

            if !is_dir {
                row = row.on_drag(drag_payload, |d, _, _, cx| cx.new(|_| d.clone()));
            }

            row = row
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .flex()
                        .items_center()
                        .gap(px(7.0))
                        .overflow_hidden()
                        .child(icon(
                            if is_dir { ICON_FOLDER_SOLID } else { ICON_FILE },
                            14.0,
                            if is_dir { folder_blue } else { theme.text_muted },
                        ))
                        .child(
                            div()
                                .min_w_0()
                                .flex_1()
                                .text_xs()
                                .font_weight(if is_dir {
                                    FontWeight::MEDIUM
                                } else {
                                    FontWeight::NORMAL
                                })
                                .text_color(rgb(theme.text_primary))
                                .child(entry.name.clone()),
                        ),
                )
                .child(
                    div()
                        .w(px(74.0))
                        .flex()
                        .justify_end()
                        .pr(px(8.0))
                        .text_size(px(11.0))
                        .text_color(rgb(theme.text_muted))
                        .child(if is_dir {
                            "—".into()
                        } else {
                            format_size(entry.size)
                        }),
                )
                .child(
                    div()
                        .w(px(122.0))
                        .text_size(px(11.0))
                        .text_color(rgb(theme.text_muted))
                        .child(format_mtime(entry.modified)),
                );

            local_rows = local_rows.child(row);
        }

        let accent_drop = theme.accent;
        let left_pane = div()
            .id(("sftp-local-dropzone", tab_id))
            .flex_1()
            .min_w_0()
            .h_full()
            .flex()
            .flex_col()
            .bg(rgb(theme.bg_canvas))
            .border_r_1()
            .border_color(rgb(theme.border))
            .drag_over::<DragRemoteFile>(move |style, _, _, _| {
                style.border_2().border_color(rgb(accent_drop))
            })
            .on_drop(cx.listener(move |this, dragged: &DragRemoteFile, _window, cx| {
                this.sftp_download_remote_file(
                    tab_id,
                    dragged.remote_path.clone(),
                    dragged.name.clone(),
                    cx,
                );
            }))
            .child(local_nav_bar)
            .child(local_header)
            .child(local_rows)
            .child(
                div()
                    .h(px(24.0))
                    .px(px(10.0))
                    .bg(rgb(theme.bg_sidebar))
                    .border_t_1()
                    .border_color(rgb(theme.border))
                    .flex()
                    .items_center()
                    .justify_between()
                    .text_size(px(11.0))
                    .text_color(rgb(theme.text_muted))
                    .child(format!(
                        "{local_dir_count} 个文件夹, {local_file_count} 个文件 — {}",
                        format_size(local_total_bytes)
                    ))
                    .child("拖拽文件到右侧上传"),
            );

        // ── 3. RIGHT PANE (Remote Files + Breadcrumb + Permissions + Drop Upload / External Drop) ──
        let remote_can_back = sftp_state.remote_history_idx > 0;
        let remote_can_fwd = sftp_state.remote_history_idx + 1 < sftp_state.remote_history.len();
        let remote_parent = {
            let trimmed = sftp_state.remote_dir.trim_end_matches('/');
            match trimmed.rfind('/') {
                Some(0) | None => "/".to_string(),
                Some(pos) => trimmed[..pos].to_string(),
            }
        };

        let mut remote_crumbs = div()
            .flex_1()
            .min_w_0()
            .h(px(24.0))
            .px(px(8.0))
            .rounded(px(4.0))
            .bg(rgb(theme.bg_surface))
            .border_1()
            .border_color(rgb(theme.border))
            .flex()
            .items_center()
            .gap(px(4.0))
            .overflow_hidden()
            .text_xs()
            .child(
                div()
                    .id(("sftp-rcrumb-root", tab_id))
                    .px(px(4.0))
                    .rounded(px(3.0))
                    .text_color(rgb(theme.accent))
                    .cursor_pointer()
                    .hover(move |s| s.bg(rgb(theme.bg_hover)))
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(move |this, _ev, _window, cx| {
                            if let Some(s) = this.sftp_state_mut(tab_id) {
                                sftp_nav_remote(s, "/".into());
                            }
                            this.sftp_refresh_remote(tab_id, cx);
                        }),
                    )
                    .child("/"),
            );

        let mut acc_remote = String::new();
        for (i, part) in sftp_state
            .remote_dir
            .split('/')
            .filter(|s| !s.is_empty())
            .enumerate()
        {
            acc_remote.push('/');
            acc_remote.push_str(part);
            let target = acc_remote.clone();
            remote_crumbs = remote_crumbs
                .child(div().text_color(rgb(theme.text_muted)).child("/"))
                .child(
                    div()
                        .id(("sftp-rcrumb", i))
                        .px(px(3.0))
                        .rounded(px(3.0))
                        .text_color(rgb(theme.text_primary))
                        .cursor_pointer()
                        .hover(move |s| s.bg(rgb(theme.bg_hover)))
                        .on_mouse_down(
                            MouseButton::Left,
                            cx.listener(move |this, _ev, _window, cx| {
                                if let Some(s) = this.sftp_state_mut(tab_id) {
                                    sftp_nav_remote(s, target.clone());
                                }
                                this.sftp_refresh_remote(tab_id, cx);
                            }),
                        )
                        .child(part.to_string()),
                );
        }

        let remote_nav_bar = div()
            .h(px(34.0))
            .px(px(8.0))
            .bg(rgb(theme.bg_sidebar))
            .border_b_1()
            .border_color(rgb(theme.border))
            .flex()
            .items_center()
            .gap(px(4.0))
            .child(
                div()
                    .id(("sftp-r-back", tab_id))
                    .w(px(22.0))
                    .h(px(22.0))
                    .rounded(px(4.0))
                    .flex()
                    .items_center()
                    .justify_center()
                    .cursor_pointer()
                    .tooltip(text_tooltip(
                        "后退",
                        theme.bg_surface,
                        theme.border,
                        theme.text_primary,
                    ))
                    .hover(move |s| s.bg(rgb(theme.bg_hover)))
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(move |this, _ev, _window, cx| {
                            let mut changed = false;
                            if let Some(s) = this.sftp_state_mut(tab_id) {
                                if s.remote_history_idx > 0 {
                                    s.remote_history_idx -= 1;
                                    s.remote_dir = s.remote_history[s.remote_history_idx].clone();
                                    changed = true;
                                }
                            }
                            if changed {
                                this.sftp_refresh_remote(tab_id, cx);
                            }
                        }),
                    )
                    .child(icon(
                        ICON_ARROW_LEFT,
                        13.0,
                        if remote_can_back {
                            theme.text_secondary
                        } else {
                            theme.border
                        },
                    )),
            )
            .child(
                div()
                    .id(("sftp-r-fwd", tab_id))
                    .w(px(22.0))
                    .h(px(22.0))
                    .rounded(px(4.0))
                    .flex()
                    .items_center()
                    .justify_center()
                    .cursor_pointer()
                    .tooltip(text_tooltip(
                        "前进",
                        theme.bg_surface,
                        theme.border,
                        theme.text_primary,
                    ))
                    .hover(move |s| s.bg(rgb(theme.bg_hover)))
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(move |this, _ev, _window, cx| {
                            let mut changed = false;
                            if let Some(s) = this.sftp_state_mut(tab_id) {
                                if s.remote_history_idx + 1 < s.remote_history.len() {
                                    s.remote_history_idx += 1;
                                    s.remote_dir = s.remote_history[s.remote_history_idx].clone();
                                    changed = true;
                                }
                            }
                            if changed {
                                this.sftp_refresh_remote(tab_id, cx);
                            }
                        }),
                    )
                    .child(icon(
                        ICON_ARROW_RIGHT,
                        13.0,
                        if remote_can_fwd {
                            theme.text_secondary
                        } else {
                            theme.border
                        },
                    )),
            )
            .child(
                div()
                    .id(("sftp-r-up", tab_id))
                    .w(px(22.0))
                    .h(px(22.0))
                    .rounded(px(4.0))
                    .flex()
                    .items_center()
                    .justify_center()
                    .cursor_pointer()
                    .tooltip(text_tooltip(
                        "上一级远程目录",
                        theme.bg_surface,
                        theme.border,
                        theme.text_primary,
                    ))
                    .hover(move |s| s.bg(rgb(theme.bg_hover)))
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(move |this, _ev, _window, cx| {
                            if let Some(s) = this.sftp_state_mut(tab_id) {
                                sftp_nav_remote(s, remote_parent.clone());
                            }
                            this.sftp_refresh_remote(tab_id, cx);
                        }),
                    )
                    .child(icon(ICON_ARROW_UP, 13.0, theme.text_secondary)),
            )
            .child(
                div()
                    .id(("sftp-r-ref", tab_id))
                    .w(px(22.0))
                    .h(px(22.0))
                    .rounded(px(4.0))
                    .flex()
                    .items_center()
                    .justify_center()
                    .cursor_pointer()
                    .tooltip(text_tooltip(
                        "刷新远程目录",
                        theme.bg_surface,
                        theme.border,
                        theme.text_primary,
                    ))
                    .hover(move |s| s.bg(rgb(theme.bg_hover)))
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(move |this, _ev, _window, cx| {
                            this.sftp_refresh_remote(tab_id, cx);
                        }),
                    )
                    .child(icon(ICON_REFRESH, 12.0, theme.text_secondary)),
            )
            .child(remote_crumbs);

        // Sort remote entries
        let (r_sort_field, r_sort_asc) = sftp_state.remote_sort;
        let mut remote_filtered: Vec<&RemoteFileEntry> = sftp_state
            .remote_entries
            .iter()
            .filter(|e| {
                filter_query.is_empty() || e.name.to_ascii_lowercase().contains(&filter_query)
            })
            .collect();
        remote_filtered.sort_by(|a, b| {
            let dir_ord = b.is_dir.cmp(&a.is_dir);
            if dir_ord != std::cmp::Ordering::Equal {
                return dir_ord;
            }
            let ord = match r_sort_field {
                SftpSortField::Name => a
                    .name
                    .to_ascii_lowercase()
                    .cmp(&b.name.to_ascii_lowercase()),
                SftpSortField::Size => a.size.cmp(&b.size),
                SftpSortField::Modified => a.modified.cmp(&b.modified),
            };
            if r_sort_asc { ord } else { ord.reverse() }
        });

        let remote_dir_count = remote_filtered.iter().filter(|e| e.is_dir).count();
        let remote_file_count = remote_filtered.len() - remote_dir_count;
        let remote_total_bytes: u64 = remote_filtered.iter().filter(|e| !e.is_dir).map(|e| e.size).sum();

        let remote_header = div()
            .h(px(26.0))
            .px(px(10.0))
            .bg(rgb(theme.bg_sidebar))
            .border_b_1()
            .border_color(rgb(theme.border))
            .flex()
            .items_center()
            .text_size(px(11.0))
            .text_color(rgb(theme.text_muted))
            .child(
                div()
                    .id(("sftp-rh-name", tab_id))
                    .flex_1()
                    .min_w_0()
                    .cursor_pointer()
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(move |this, _ev, _window, cx| {
                            if let Some(s) = this.sftp_state_mut(tab_id) {
                                s.remote_sort = if s.remote_sort.0 == SftpSortField::Name {
                                    (SftpSortField::Name, !s.remote_sort.1)
                                } else {
                                    (SftpSortField::Name, true)
                                };
                            }
                            cx.notify();
                        }),
                    )
                    .child(format!(
                        "名称{}",
                        sort_indicator(r_sort_field, r_sort_asc, SftpSortField::Name)
                    )),
            )
            .child(
                div()
                    .id(("sftp-rh-size", tab_id))
                    .w(px(74.0))
                    .flex()
                    .justify_end()
                    .pr(px(8.0))
                    .cursor_pointer()
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(move |this, _ev, _window, cx| {
                            if let Some(s) = this.sftp_state_mut(tab_id) {
                                s.remote_sort = if s.remote_sort.0 == SftpSortField::Size {
                                    (SftpSortField::Size, !s.remote_sort.1)
                                } else {
                                    (SftpSortField::Size, false)
                                };
                            }
                            cx.notify();
                        }),
                    )
                    .child(format!(
                        "大小{}",
                        sort_indicator(r_sort_field, r_sort_asc, SftpSortField::Size)
                    )),
            )
            .child(
                div()
                    .id(("sftp-rh-mtime", tab_id))
                    .w(px(122.0))
                    .cursor_pointer()
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(move |this, _ev, _window, cx| {
                            if let Some(s) = this.sftp_state_mut(tab_id) {
                                s.remote_sort = if s.remote_sort.0 == SftpSortField::Modified {
                                    (SftpSortField::Modified, !s.remote_sort.1)
                                } else {
                                    (SftpSortField::Modified, false)
                                };
                            }
                            cx.notify();
                        }),
                    )
                    .child(format!(
                        "修改时间{}",
                        sort_indicator(r_sort_field, r_sort_asc, SftpSortField::Modified)
                    )),
            )
            .child(div().w(px(48.0)).flex().justify_end().child("权限"));

        let mut remote_rows = div()
            .id(("sftp-remote-scroll", tab_id))
            .flex_1()
            .min_h_0()
            .flex()
            .flex_col()
            .overflow_y_scroll();

        for (idx, entry) in remote_filtered.iter().enumerate() {
            let rpath = entry.path.clone();
            let rpath_sel = entry.path.clone();
            let rpath_ctx = entry.path.clone();
            let name_ctx = entry.name.clone();
            let is_dir = entry.is_dir;
            let is_selected = sftp_state.selected_remote.as_ref() == Some(&entry.path);
            let drag_payload = DragRemoteFile {
                remote_path: entry.path.clone(),
                name: entry.name.clone(),
                bg: theme.bg_surface,
                border: theme.accent,
                fg: theme.text_primary,
            };

            let mut row = div()
                .id(("sftp-rrow", idx))
                .h(px(26.0))
                .px(px(10.0))
                .flex()
                .items_center()
                .cursor_pointer()
                .bg(if is_selected {
                    rgb(theme.bg_active)
                } else {
                    rgb(theme.bg_canvas)
                })
                .border_1()
                .border_color(if is_selected {
                    rgb(theme.accent)
                } else {
                    rgb(theme.bg_canvas)
                })
                .hover(move |s| {
                    if is_selected {
                        s
                    } else {
                        s.bg(rgb(theme.bg_hover))
                    }
                })
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(move |this, ev: &MouseDownEvent, _window, cx| {
                        if ev.click_count >= 2 {
                            if is_dir {
                                if let Some(s) = this.sftp_state_mut(tab_id) {
                                    sftp_nav_remote(s, rpath.clone());
                                }
                                this.sftp_refresh_remote(tab_id, cx);
                            } else {
                                this.sftp_preview_remote_file(tab_id, rpath.clone(), cx);
                            }
                        } else if let Some(s) = this.sftp_state_mut(tab_id) {
                            s.selected_remote = Some(rpath_sel.clone());
                            cx.notify();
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
                        items.push(ContextMenuItem {
                            label: "复制远程路径".into(),
                            danger: false,
                            separator_before: true,
                            action: ContextAction::CopyText(rpath_ctx.clone()),
                        });
                        items.push(ContextMenuItem {
                            label: "删除".into(),
                            danger: true,
                            separator_before: true,
                            action: ContextAction::SftpDelete(tab_id, rpath_ctx.clone(), is_dir),
                        });
                        this.show_context_menu(ev.position, items, cx);
                    }),
                );

            if !is_dir {
                row = row.on_drag(drag_payload, |d, _, _, cx| cx.new(|_| d.clone()));
            }

            row = row
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .flex()
                        .items_center()
                        .gap(px(7.0))
                        .overflow_hidden()
                        .child(icon(
                            if is_dir { ICON_FOLDER_SOLID } else { ICON_FILE },
                            14.0,
                            if is_dir { folder_blue } else { theme.text_muted },
                        ))
                        .child(
                            div()
                                .min_w_0()
                                .flex_1()
                                .text_xs()
                                .font_weight(if is_dir {
                                    FontWeight::MEDIUM
                                } else {
                                    FontWeight::NORMAL
                                })
                                .text_color(rgb(theme.text_primary))
                                .child(entry.name.clone()),
                        ),
                )
                .child(
                    div()
                        .w(px(74.0))
                        .flex()
                        .justify_end()
                        .pr(px(8.0))
                        .text_size(px(11.0))
                        .text_color(rgb(theme.text_muted))
                        .child(if is_dir {
                            "—".into()
                        } else {
                            format_size(entry.size)
                        }),
                )
                .child(
                    div()
                        .w(px(122.0))
                        .text_size(px(11.0))
                        .text_color(rgb(theme.text_muted))
                        .child(format_mtime(entry.modified as u64)),
                )
                .child(
                    div()
                        .w(px(48.0))
                        .flex()
                        .justify_end()
                        .text_size(px(11.0))
                        .text_color(rgb(theme.text_muted))
                        .child(format_perms(entry.permissions)),
                );

            remote_rows = remote_rows.child(row);
        }

        let right_pane = div()
            .id(("sftp-remote-dropzone", tab_id))
            .flex_1()
            .min_w_0()
            .h_full()
            .flex()
            .flex_col()
            .bg(rgb(theme.bg_canvas))
            .drag_over::<DragLocalFile>(move |style, _, _, _| {
                style.border_2().border_color(rgb(accent_drop))
            })
            .on_drop(cx.listener(move |this, dragged: &DragLocalFile, _window, cx| {
                this.sftp_upload_local_file(tab_id, dragged.path.clone(), cx);
            }))
            .drag_over::<ExternalPaths>(move |style, _, _, _| {
                style.border_2().border_color(rgb(accent_drop))
            })
            .on_drop(cx.listener(move |this, paths: &ExternalPaths, _window, cx| {
                for p in paths.paths() {
                    if p.is_file() {
                        this.sftp_upload_local_file(tab_id, p.clone(), cx);
                    }
                }
            }))
            .child(remote_nav_bar)
            .child(remote_header)
            .child(remote_rows)
            .child(
                div()
                    .h(px(24.0))
                    .px(px(10.0))
                    .bg(rgb(theme.bg_sidebar))
                    .border_t_1()
                    .border_color(rgb(theme.border))
                    .flex()
                    .items_center()
                    .justify_between()
                    .text_size(px(11.0))
                    .text_color(rgb(theme.text_muted))
                    .child(format!(
                        "{remote_dir_count} 个文件夹, {remote_file_count} 个文件 — {}",
                        format_size(remote_total_bytes)
                    ))
                    .child("支持拖入外部文件上传 / 拖到左侧下载"),
            );

        let mut root = div()
            .flex_1()
            .min_h_0()
            .w_full()
            .flex()
            .flex_col()
            .bg(rgb(theme.bg_canvas))
            .child(top_toolbar);

        if let Some(sb) = sub_bar {
            root = root.child(sb);
        }

        root = root.child(
            div()
                .flex_1()
                .min_h_0()
                .w_full()
                .flex()
                .flex_row()
                .child(left_pane)
                .child(right_pane),
        );

        // Optional remote text preview drawer at bottom
        if let Some((ref fname, ref content)) = sftp_state.preview_file {
            root = root.child(
                div()
                    .h(px(180.0))
                    .flex_shrink_0()
                    .w_full()
                    .bg(rgb(theme.bg_surface))
                    .border_t_1()
                    .border_color(rgb(theme.border))
                    .flex()
                    .flex_col()
                    .child(
                        div()
                            .h(px(28.0))
                            .px(px(10.0))
                            .bg(rgb(theme.bg_sidebar))
                            .border_b_1()
                            .border_color(rgb(theme.border))
                            .flex()
                            .items_center()
                            .justify_between()
                            .child(
                                div()
                                    .text_xs()
                                    .font_weight(FontWeight::MEDIUM)
                                    .text_color(rgb(theme.accent))
                                    .child(format!("文件预览: {fname}")),
                            )
                            .child(
                                div()
                                    .id(("sftp-preview-close", tab_id))
                                    .w(px(20.0))
                                    .h(px(20.0))
                                    .rounded(px(4.0))
                                    .flex()
                                    .items_center()
                                    .justify_center()
                                    .cursor_pointer()
                                    .hover(move |s| s.bg(rgb(theme.bg_hover)))
                                    .on_mouse_down(
                                        MouseButton::Left,
                                        cx.listener(move |this, _ev, _window, cx| {
                                            if let Some(s) = this.sftp_state_mut(tab_id) {
                                                s.preview_file = None;
                                            }
                                            cx.notify();
                                        }),
                                    )
                                    .child(icon(ICON_CLOSE, 11.0, theme.text_muted)),
                            ),
                    )
                    .child(
                        div()
                            .id(("sftp-preview-body", tab_id))
                            .flex_1()
                            .min_h_0()
                            .p(px(10.0))
                            .overflow_y_scroll()
                            .text_size(px(11.0))
                            .text_color(rgb(theme.text_secondary))
                            .child(content.clone()),
                    ),
            );
        }

        root
    }
}
