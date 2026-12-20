use crate::icons::{
    ICON_CHEVRON_DOWN, ICON_CHEVRON_RIGHT, ICON_CLOSE, ICON_PAUSE, ICON_PLAY, ICON_REFRESH,
    ICON_TRASH, icon,
};
use crate::text_input::TextInput;
use crate::tooltip::text_tooltip;
use crate::workspace::{HyperShellWorkspace, SessionKind, TabBody};
use gpui::{
    Context, Div, Entity, FontWeight, InteractiveElement, MouseButton, ParentElement,
    StatefulInteractiveElement, Styled, div, px, rgb,
};
use hypershell_core::{AppTheme, Locale};
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::PathBuf;

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum RightSidebarMode {
    None,
    QuickCommands,
    HostMonitor(String), // host_id
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum QuickCommandsTab {
    Snippets,
    Library,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum RightMonitorTab {
    Overview,
    Disk,
    Network,
}

fn default_workspace_layout() -> String {
    "2col".to_string()
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub(crate) struct SavedWorkspacePreset {
    pub id: String,
    pub name: String,
    pub host_ids: Vec<String>,
    pub local_shell_ids: Vec<String>,
    #[serde(default = "default_workspace_layout")]
    pub layout: String,
}

#[derive(Debug, Clone)]
pub(crate) struct RecordingItem {
    pub name: String,
    pub kind: &'static str, // "文本记录" | "会话录制"
    pub path: PathBuf,
    pub size_bytes: u64,
}

pub(crate) struct PublicCommandCategory {
    pub name: &'static str,
    pub items: &'static [(&'static str, &'static str)],
}

pub(crate) const PUBLIC_COMMAND_LIBRARY: &[PublicCommandCategory] = &[
    PublicCommandCategory {
        name: "docker",
        items: &[
            ("查看运行中容器", "docker ps"),
            ("查看所有容器", "docker ps -a"),
            ("查看容器实时日志", "docker logs -f --tail 100 "),
            ("查看容器资源占用", "docker stats --no-stream"),
            ("列出本地镜像", "docker images"),
            ("清理悬空镜像与缓存", "docker system prune -f"),
            ("Compose 启动服务", "docker compose up -d"),
            ("Compose 查看日志", "docker compose logs -f --tail 100"),
        ],
    },
    PublicCommandCategory {
        name: "git",
        items: &[
            ("查看仓库状态", "git status -sb"),
            ("查看精简提交图", "git log --oneline --graph -n 20"),
            ("查看未暂存变更", "git diff"),
            ("拉取最新并变基", "git pull --rebase"),
            ("查看所有分支", "git branch -a"),
            ("暂存当前修改", "git stash push -u"),
        ],
    },
    PublicCommandCategory {
        name: "systemctl",
        items: &[
            ("查看运行中服务", "systemctl list-units --type=service --state=running"),
            ("查看失败服务", "systemctl --failed"),
            ("查看服务状态", "systemctl status "),
            ("重启服务", "systemctl restart "),
            ("查看服务实时日志", "journalctl -u  -f -n 100"),
        ],
    },
    PublicCommandCategory {
        name: "kubectl",
        items: &[
            ("查看全部 Pod", "kubectl get pods -A"),
            ("查看节点状态", "kubectl get nodes -o wide"),
            ("查看服务列表", "kubectl get svc -A"),
            ("查看 Pod 日志", "kubectl logs -f --tail=100 "),
            ("查看事件", "kubectl get events --sort-by=.metadata.creationTimestamp"),
        ],
    },
    PublicCommandCategory {
        name: "curl",
        items: &[
            ("检查 HTTP 响应头", "curl -I "),
            ("查看公网 IP", "curl -s ifconfig.me && echo"),
            ("测试接口耗时", "curl -w '\\nDNS:%{time_namelookup}s TTFB:%{time_starttransfer}s Total:%{time_total}s\\n' -o /dev/null -s "),
        ],
    },
    PublicCommandCategory {
        name: "find",
        items: &[
            ("查找大文件 (>100MB)", "find / -type f -size +100M 2>/dev/null"),
            ("按文件名查找", "find . -iname '*keyword*'"),
            ("查找 24h 内修改文件", "find . -type f -mtime -1"),
        ],
    },
    PublicCommandCategory {
        name: "grep",
        items: &[
            ("递归搜索关键字", "grep -rn 'keyword' ."),
            ("忽略大小写搜索", "grep -rni 'keyword' ."),
            ("过滤监听端口", "ss -tulnp | grep "),
        ],
    },
    PublicCommandCategory {
        name: "ssh",
        items: &[
            ("查看当前 SSH 连接", "who -a"),
            ("查看最近登录记录", "last -n 15"),
            ("检查 SSH 配置语法", "sshd -t"),
        ],
    },
    PublicCommandCategory {
        name: "tar",
        items: &[
            ("打包压缩目录", "tar -czvf archive.tar.gz "),
            ("解压 tar.gz", "tar -xzvf "),
            ("查看压缩包内容", "tar -tzvf "),
        ],
    },
    PublicCommandCategory {
        name: "system",
        items: &[
            ("磁盘空间概览", "df -h"),
            ("当前目录各文件夹大小", "du -sh * | sort -hr | head -n 20"),
            ("内存使用情况", "free -h"),
            ("查看监听端口与进程", "ss -tulnp"),
            ("查看 CPU 占用前 15 进程", "ps aux --sort=-%cpu | head -n 15"),
        ],
    },
];

pub(crate) const BUILTIN_QUICK_SNIPPETS: &[(&str, &str)] = &[
    ("系统资源总览", "uptime && free -h && df -h /"),
    ("监听端口列表", "ss -tulnp"),
    ("Docker 容器状态", "docker ps -a"),
    ("大目录排查", "du -sh * 2>/dev/null | sort -hr | head -n 15"),
    ("查看公网出口 IP", "curl -s ifconfig.me && echo"),
    ("Nginx 测试并重载", "nginx -t && systemctl reload nginx"),
];

pub(crate) fn hypershell_data_dir() -> PathBuf {
    dirs::home_dir()
        .unwrap_or_else(|| PathBuf::from("."))
        .join(".hypershell-gpui")
}

pub(crate) fn load_workspace_presets() -> Vec<SavedWorkspacePreset> {
    let path = hypershell_data_dir().join("workspaces.json");
    fs::read_to_string(path)
        .ok()
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or_default()
}

pub(crate) fn save_workspace_presets(presets: &[SavedWorkspacePreset]) {
    let dir = hypershell_data_dir();
    let _ = fs::create_dir_all(&dir);
    if let Ok(json) = serde_json::to_string_pretty(presets) {
        let _ = fs::write(dir.join("workspaces.json"), json);
    }
}

pub(crate) fn list_saved_recordings() -> Vec<RecordingItem> {
    let base = hypershell_data_dir();
    let mut out = Vec::new();
    for (sub, kind) in [("transcripts", "文本记录"), ("recordings", "会话录制")] {
        let dir = base.join(sub);
        if let Ok(rd) = fs::read_dir(dir) {
            for ent in rd.flatten() {
                let path = ent.path();
                if path.is_file() {
                    let size_bytes = ent.metadata().map(|m| m.len()).unwrap_or(0);
                    let name = ent.file_name().to_string_lossy().into_owned();
                    out.push(RecordingItem {
                        name,
                        kind,
                        path,
                        size_bytes,
                    });
                }
            }
        }
    }
    out.sort_by(|a, b| b.name.cmp(&a.name));
    out
}

impl HyperShellWorkspace {
    pub(crate) fn send_command_to_active_or_broadcast(
        &mut self,
        cmd: &str,
        execute_enter: bool,
        cx: &mut Context<Self>,
    ) {
        let payload = if execute_enter && !cmd.ends_with('\n') && !cmd.ends_with('\r') {
            format!("{cmd}\r")
        } else {
            cmd.to_string()
        };

        if self.broadcast_enabled {
            let mut sent = 0usize;
            for tab in &self.tabs {
                if self.broadcast_target_tabs.contains(&tab.id) {
                    if let TabBody::Terminal { view, .. } = &tab.body {
                        view.read(cx).send_text(&payload);
                        sent += 1;
                    }
                }
            }
            self.status_message = if sent == 0 {
                "广播已开启，但没有选中任何终端：请在上方点选要广播的会话".into()
            } else {
                format!("已广播命令至 {sent} 个终端").into()
            };
            cx.notify();
            return;
        }

        if let Some(active_id) = self.active_tab_id {
            if let Some(tab) = self.tabs.iter().find(|t| t.id == active_id) {
                if let TabBody::Terminal { view, .. } = &tab.body {
                    view.read(cx).send_text(&payload);
                    self.status_message = format!("已发送命令: {}", cmd.trim()).into();
                    cx.notify();
                    return;
                }
            }
        }

        if let Ok(mut cb) = arboard::Clipboard::new() {
            let _ = cb.set_text(cmd.to_string());
            self.status_message = "无活动终端，已复制命令到剪贴板".into();
        }
        cx.notify();
    }

    pub(crate) fn render_broadcast_bar(
        &self,
        theme: &AppTheme,
        cx: &mut Context<Self>,
    ) -> Option<Div> {
        if !self.broadcast_enabled {
            return None;
        }

        let term_tabs: Vec<(usize, String)> = self
            .tabs
            .iter()
            .filter(|t| matches!(t.kind, SessionKind::Local | SessionKind::Ssh))
            .map(|t| (t.id, t.title.to_string()))
            .collect();
        let total = term_tabs.len();
        let selected_count = term_tabs
            .iter()
            .filter(|(id, _)| self.broadcast_target_tabs.contains(id))
            .count();

        let mut chips = div()
            .flex()
            .items_center()
            .gap(px(6.0))
            .flex_wrap()
            .flex_1()
            .min_w_0();

        if term_tabs.is_empty() {
            chips = chips.child(
                div()
                    .text_xs()
                    .text_color(rgb(theme.text_muted))
                    .child("暂无可广播的终端会话"),
            );
        } else {
            for (tid, title) in term_tabs {
                let is_sel = self.broadcast_target_tabs.contains(&tid);
                chips = chips.child(
                    div()
                        .id(("bcast-chip", tid))
                        .px(px(10.0))
                        .py(px(3.0))
                        .rounded(px(5.0))
                        .bg(if is_sel {
                            rgb(theme.bg_active)
                        } else {
                            rgb(theme.bg_surface)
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
                        .on_mouse_down(
                            MouseButton::Left,
                            cx.listener(move |this, _ev, _window, cx| {
                                if let Some(pos) =
                                    this.broadcast_target_tabs.iter().position(|&x| x == tid)
                                {
                                    this.broadcast_target_tabs.remove(pos);
                                } else {
                                    this.broadcast_target_tabs.push(tid);
                                }
                                cx.notify();
                            }),
                        )
                        .child(title),
                );
            }
        }

        Some(
            div()
                .w_full()
                .flex_shrink_0()
                .px(px(12.0))
                .py(px(6.0))
                .bg(rgb(theme.bg_sidebar))
                .border_b_1()
                .border_color(rgb(theme.border))
                .flex()
                .items_center()
                .gap(px(10.0))
                .child(
                    div()
                        .text_xs()
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(rgb(theme.text_secondary))
                        .child("广播输入"),
                )
                .child(chips)
                .child(
                    div()
                        .w(px(210.0))
                        .child(self.broadcast_input.clone()),
                )
                .child(
                    div()
                        .id("bcast-send-btn")
                        .px(px(10.0))
                        .py(px(4.0))
                        .rounded(px(5.0))
                        .bg(rgb(theme.accent))
                        .text_xs()
                        .text_color(rgb(0xffffff))
                        .cursor_pointer()
                        .on_mouse_down(
                            MouseButton::Left,
                            cx.listener(|this, _ev, _window, cx| {
                                let cmd = this.broadcast_input.read(cx).value().trim().to_string();
                                if !cmd.is_empty() {
                                    this.send_command_to_active_or_broadcast(&cmd, true, cx);
                                    this.broadcast_input
                                        .update(cx, |inp, cx| inp.set_value("", cx));
                                }
                            }),
                        )
                        .child("发送"),
                )
                .child(
                    div()
                        .text_size(px(11.0))
                        .text_color(rgb(theme.text_muted))
                        .child(format!("{selected_count}/{total}")),
                ),
        )
    }

    pub(crate) fn render_right_sidebar(
        &self,
        theme: &AppTheme,
        _locale: Locale,
        cx: &mut Context<Self>,
    ) -> Option<Div> {
        match &self.right_sidebar {
            RightSidebarMode::None => None,
            RightSidebarMode::QuickCommands => Some(self.render_quick_commands_sidebar(theme, cx)),
            RightSidebarMode::HostMonitor(host_id) => {
                Some(self.render_right_monitor_sidebar(host_id.clone(), theme, cx))
            }
        }
    }

    fn render_quick_commands_sidebar(&self, theme: &AppTheme, cx: &mut Context<Self>) -> Div {
        let filter = self
            .quick_cmd_filter
            .read(cx)
            .value()
            .trim()
            .to_lowercase();
        let active_tab = self.quick_cmd_tab;

        let mut list = div()
            .id("quick-cmd-scroll")
            .flex_1()
            .min_h_0()
            .flex()
            .flex_col()
            .gap(px(4.0))
            .overflow_y_scroll();

        if active_tab == QuickCommandsTab::Snippets {
            for (idx, (title, cmd)) in BUILTIN_QUICK_SNIPPETS.iter().enumerate() {
                if !filter.is_empty()
                    && !title.to_lowercase().contains(&filter)
                    && !cmd.to_lowercase().contains(&filter)
                {
                    continue;
                }
                let cmd_owned = (*cmd).to_string();
                list = list.child(
                    div()
                        .id(("qsnip", idx))
                        .px(px(10.0))
                        .py(px(7.0))
                        .rounded(px(6.0))
                        .bg(rgb(theme.bg_canvas))
                        .border_1()
                        .border_color(rgb(theme.border))
                        .cursor_pointer()
                        .hover(move |s| s.border_color(rgb(theme.accent)))
                        .on_mouse_down(
                            MouseButton::Left,
                            cx.listener(move |this, _ev, _window, cx| {
                                this.send_command_to_active_or_broadcast(&cmd_owned, true, cx);
                            }),
                        )
                        .flex()
                        .flex_col()
                        .gap(px(2.0))
                        .child(
                            div()
                                .text_xs()
                                .font_weight(FontWeight::MEDIUM)
                                .text_color(rgb(theme.text_primary))
                                .child(*title),
                        )
                        .child(
                            div()
                                .text_size(px(11.0))
                                .text_color(rgb(theme.text_muted))
                                .child(*cmd),
                        ),
                );
            }
        } else {
            for (cat_idx, cat) in PUBLIC_COMMAND_LIBRARY.iter().enumerate() {
                let matching: Vec<(&str, &str)> = cat
                    .items
                    .iter()
                    .copied()
                    .filter(|(label, cmd)| {
                        filter.is_empty()
                            || cat.name.contains(&filter)
                            || label.to_lowercase().contains(&filter)
                            || cmd.to_lowercase().contains(&filter)
                    })
                    .collect();
                if matching.is_empty() {
                    continue;
                }
                let is_open =
                    !filter.is_empty() || self.quick_cmd_expanded_cats.contains(cat.name);
                let cat_name = cat.name.to_string();
                let mut group = div().flex().flex_col().gap(px(2.0)).child(
                    div()
                        .id(("qcat", cat_idx))
                        .px(px(8.0))
                        .py(px(6.0))
                        .rounded(px(5.0))
                        .flex()
                        .items_center()
                        .justify_between()
                        .cursor_pointer()
                        .hover(move |s| s.bg(rgb(theme.bg_hover)))
                        .on_mouse_down(
                            MouseButton::Left,
                            cx.listener(move |this, _ev, _window, cx| {
                                if this.quick_cmd_expanded_cats.contains(&cat_name) {
                                    this.quick_cmd_expanded_cats.remove(&cat_name);
                                } else {
                                    this.quick_cmd_expanded_cats.insert(cat_name.clone());
                                }
                                cx.notify();
                            }),
                        )
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap(px(6.0))
                                .child(icon(
                                    if is_open {
                                        ICON_CHEVRON_DOWN
                                    } else {
                                        ICON_CHEVRON_RIGHT
                                    },
                                    11.0,
                                    theme.text_muted,
                                ))
                                .child(
                                    div()
                                        .text_xs()
                                        .font_weight(FontWeight::SEMIBOLD)
                                        .text_color(rgb(theme.text_primary))
                                        .child(cat.name),
                                ),
                        )
                        .child(
                            div()
                                .text_size(px(11.0))
                                .text_color(rgb(theme.text_muted))
                                .child(format!("{}", matching.len())),
                        ),
                );

                if is_open {
                    for (item_idx, (label, cmd)) in matching.iter().enumerate() {
                        let cmd_owned = (*cmd).to_string();
                        group = group.child(
                            div()
                                .id(("qcmd", cat_idx * 100 + item_idx))
                                .ml(px(14.0))
                                .px(px(8.0))
                                .py(px(5.0))
                                .rounded(px(5.0))
                                .cursor_pointer()
                                .hover(move |s| s.bg(rgb(theme.bg_hover)))
                                .on_mouse_down(
                                    MouseButton::Left,
                                    cx.listener(move |this, _ev, _window, cx| {
                                        let enter = !cmd_owned.ends_with(' ');
                                        this.send_command_to_active_or_broadcast(
                                            &cmd_owned, enter, cx,
                                        );
                                    }),
                                )
                                .flex()
                                .flex_col()
                                .gap(px(1.0))
                                .child(
                                    div()
                                        .text_xs()
                                        .text_color(rgb(theme.text_primary))
                                        .child(*label),
                                )
                                .child(
                                    div()
                                        .text_size(px(10.5))
                                        .text_color(rgb(theme.text_muted))
                                        .child(*cmd),
                                ),
                        );
                    }
                }
                list = list.child(group);
            }
        }

        div()
            .w(px(self.right_sidebar_width))
            .flex_shrink_0()
            .h_full()
            .flex()
            .flex_col()
            .bg(rgb(theme.bg_sidebar))
            .child(
                div()
                    .h(px(38.0))
                    .px(px(14.0))
                    .border_b_1()
                    .border_color(rgb(theme.border))
                    .flex()
                    .items_center()
                    .justify_between()
                    .child(
                        div()
                            .text_sm()
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(rgb(theme.text_primary))
                            .child("快捷指令中心"),
                    )
                    .child(
                        div()
                            .id("close-right-qcmd")
                            .w(px(24.0))
                            .h(px(24.0))
                            .rounded(px(5.0))
                            .flex()
                            .items_center()
                            .justify_center()
                            .cursor_pointer()
                            .tooltip(text_tooltip(
                                "关闭右侧边栏",
                                theme.bg_surface,
                                theme.border,
                                theme.text_primary,
                            ))
                            .hover(move |s| s.bg(rgb(theme.bg_hover)))
                            .on_mouse_down(
                                MouseButton::Left,
                                cx.listener(|this, _ev, _window, cx| {
                                    this.right_sidebar = RightSidebarMode::None;
                                    cx.notify();
                                }),
                            )
                            .child(icon(ICON_CLOSE, 13.0, theme.text_secondary)),
                    ),
            )
            .child(
                div()
                    .px(px(14.0))
                    .border_b_1()
                    .border_color(rgb(theme.border))
                    .flex()
                    .items_center()
                    .gap(px(16.0))
                    .child(
                        div()
                            .id("qcmd-tab-snippets")
                            .py(px(8.0))
                            .border_b_2()
                            .border_color(if active_tab == QuickCommandsTab::Snippets {
                                rgb(theme.accent)
                            } else {
                                rgb(theme.bg_sidebar)
                            })
                            .text_xs()
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(if active_tab == QuickCommandsTab::Snippets {
                                rgb(theme.text_primary)
                            } else {
                                rgb(theme.text_muted)
                            })
                            .cursor_pointer()
                            .on_mouse_down(
                                MouseButton::Left,
                                cx.listener(|this, _ev, _window, cx| {
                                    this.quick_cmd_tab = QuickCommandsTab::Snippets;
                                    cx.notify();
                                }),
                            )
                            .child("快捷指令"),
                    )
                    .child(
                        div()
                            .id("qcmd-tab-library")
                            .py(px(8.0))
                            .border_b_2()
                            .border_color(if active_tab == QuickCommandsTab::Library {
                                rgb(theme.accent)
                            } else {
                                rgb(theme.bg_sidebar)
                            })
                            .text_xs()
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(if active_tab == QuickCommandsTab::Library {
                                rgb(theme.text_primary)
                            } else {
                                rgb(theme.text_muted)
                            })
                            .cursor_pointer()
                            .on_mouse_down(
                                MouseButton::Left,
                                cx.listener(|this, _ev, _window, cx| {
                                    this.quick_cmd_tab = QuickCommandsTab::Library;
                                    cx.notify();
                                }),
                            )
                            .child("公共指令库"),
                    ),
            )
            .child(
                div()
                    .flex_1()
                    .min_h_0()
                    .p(px(12.0))
                    .flex()
                    .flex_col()
                    .gap(px(10.0))
                    .child(self.quick_cmd_filter.clone())
                    .child(list),
            )
    }

    fn render_right_monitor_sidebar(
        &self,
        host_id: String,
        theme: &AppTheme,
        cx: &mut Context<Self>,
    ) -> Div {
        let host_name = self
            .ssh_hosts
            .iter()
            .find(|h| h.id == host_id)
            .map(|h| h.name.clone())
            .unwrap_or_else(|| "当前主机".into());
        let snap = self
            .monitor_state
            .snapshots
            .iter()
            .find(|s| s.host_name == host_name);

        let cpu = snap
            .and_then(|s| s.metrics.as_ref())
            .map(|m| m.cpu_percent)
            .unwrap_or(0.0);
        let mem_used = snap
            .and_then(|s| s.metrics.as_ref())
            .map(|m| m.mem_used_mb)
            .unwrap_or(0);
        let mem_total = snap
            .and_then(|s| s.metrics.as_ref())
            .map(|m| m.mem_total_mb)
            .unwrap_or(0);
        let mem_pct = if mem_total > 0 {
            (mem_used as f32 / mem_total as f32) * 100.0
        } else {
            0.0
        };
        let disk_pct = snap
            .and_then(|s| s.metrics.as_ref())
            .map(|m| m.disk_percent)
            .unwrap_or(0.0);
        let load = snap
            .and_then(|s| s.metrics.as_ref())
            .map(|m| m.load_avg.clone())
            .unwrap_or_else(|| "—".into());
        let uptime = snap
            .and_then(|s| s.metrics.as_ref())
            .map(|m| m.uptime.clone())
            .unwrap_or_else(|| "—".into());
        let avail_gb = mem_total.saturating_sub(mem_used) as f32 / 1024.0;
        let sub_tab = self.right_monitor_tab;

        let make_bar = |pct: f32, color: u32| {
            let fill_w = (pct.clamp(0.0, 100.0) / 100.0 * 124.0).max(2.0);
            div()
                .h(px(4.0))
                .w(px(124.0))
                .rounded_full()
                .bg(rgb(theme.bg_hover))
                .child(div().h_full().w(px(fill_w)).rounded_full().bg(rgb(color)))
        };

        let mut body = div()
            .id("rmon-body-scroll")
            .flex_1()
            .min_h_0()
            .p(px(12.0))
            .flex()
            .flex_col()
            .gap(px(10.0))
            .overflow_y_scroll();

        // Segmented sub-tabs: 概览 | 磁盘 | 网络
        let mut seg = div()
            .p(px(3.0))
            .rounded(px(7.0))
            .bg(rgb(theme.bg_canvas))
            .border_1()
            .border_color(rgb(theme.border))
            .flex()
            .items_center()
            .gap(px(2.0));
        for (idx, (tab_val, label)) in [
            (RightMonitorTab::Overview, "概览"),
            (RightMonitorTab::Disk, "磁盘"),
            (RightMonitorTab::Network, "网络"),
        ]
        .iter()
        .enumerate()
        {
            let active = sub_tab == *tab_val;
            let tv = *tab_val;
            seg = seg.child(
                div()
                    .id(("rmon-sub", idx))
                    .flex_1()
                    .py(px(5.0))
                    .rounded(px(5.0))
                    .flex()
                    .items_center()
                    .justify_center()
                    .text_xs()
                    .font_weight(if active {
                        FontWeight::MEDIUM
                    } else {
                        FontWeight::NORMAL
                    })
                    .bg(if active {
                        rgb(theme.bg_surface)
                    } else {
                        rgb(theme.bg_canvas)
                    })
                    .text_color(if active {
                        rgb(theme.text_primary)
                    } else {
                        rgb(theme.text_muted)
                    })
                    .cursor_pointer()
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(move |this, _ev, _window, cx| {
                            this.right_monitor_tab = tv;
                            cx.notify();
                        }),
                    )
                    .child(*label),
            );
        }
        body = body.child(seg);

        // Host title + updated status
        body = body.child(
            div()
                .flex()
                .items_center()
                .justify_between()
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(6.0))
                        .child(
                            div()
                                .w(px(7.0))
                                .h(px(7.0))
                                .rounded_full()
                                .bg(rgb(theme.success)),
                        )
                        .child(
                            div()
                                .text_xs()
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(rgb(theme.text_primary))
                                .child(host_name.clone()),
                        ),
                )
                .child(
                    div()
                        .text_size(px(10.5))
                        .text_color(rgb(theme.text_muted))
                        .child(if self.monitor_state.is_refreshing {
                            "刷新中...".to_string()
                        } else {
                            self.monitor_state.status.clone()
                        }),
                ),
        );

        match sub_tab {
            RightMonitorTab::Overview => {
                // 2x2 Metric Cards
                let row1 = div()
                    .flex()
                    .gap(px(8.0))
                    .child(
                        div()
                            .flex_1()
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
                                    .justify_between()
                                    .child(
                                        div()
                                            .text_xs()
                                            .text_color(rgb(theme.success))
                                            .child("处理器"),
                                    )
                                    .child(
                                        div()
                                            .text_sm()
                                            .font_weight(FontWeight::BOLD)
                                            .text_color(rgb(theme.success))
                                            .child(format!("{cpu:.1}%")),
                                    ),
                            )
                            .child(
                                div()
                                    .text_size(px(10.5))
                                    .text_color(rgb(theme.text_muted))
                                    .child(format!("负载 {load}")),
                            )
                            .child(make_bar(cpu, theme.success)),
                    )
                    .child(
                        div()
                            .flex_1()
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
                                    .justify_between()
                                    .child(
                                        div()
                                            .text_xs()
                                            .text_color(rgb(theme.accent))
                                            .child("内存"),
                                    )
                                    .child(
                                        div()
                                            .text_sm()
                                            .font_weight(FontWeight::BOLD)
                                            .text_color(rgb(theme.accent))
                                            .child(format!("{mem_pct:.1}%")),
                                    ),
                            )
                            .child(
                                div()
                                    .text_size(px(10.5))
                                    .text_color(rgb(theme.text_muted))
                                    .child(format!(
                                        "{:.1} MB / {:.1} GB",
                                        mem_used as f32,
                                        mem_total as f32 / 1024.0
                                    )),
                            )
                            .child(make_bar(mem_pct, theme.accent)),
                    );

                let row2 = div()
                    .flex()
                    .gap(px(8.0))
                    .child(
                        div()
                            .flex_1()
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
                                    .justify_between()
                                    .child(
                                        div()
                                            .text_xs()
                                            .text_color(rgb(theme.warning))
                                            .child("磁盘"),
                                    )
                                    .child(
                                        div()
                                            .text_sm()
                                            .font_weight(FontWeight::BOLD)
                                            .text_color(rgb(theme.warning))
                                            .child(format!("{disk_pct:.1}%")),
                                    ),
                            )
                            .child(
                                div()
                                    .text_size(px(10.5))
                                    .text_color(rgb(theme.text_muted))
                                    .child("已用空间"),
                            )
                            .child(make_bar(disk_pct, theme.warning)),
                    )
                    .child(
                        div()
                            .flex_1()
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
                                    .justify_between()
                                    .child(
                                        div()
                                            .text_xs()
                                            .text_color(rgb(0xdb2777))
                                            .child("网络"),
                                    )
                                    .child(
                                        div()
                                            .text_xs()
                                            .font_weight(FontWeight::BOLD)
                                            .text_color(rgb(0xdb2777))
                                            .child("在线"),
                                    ),
                            )
                            .child(
                                div()
                                    .text_size(px(10.5))
                                    .text_color(rgb(theme.text_muted))
                                    .child("SSH 实时采集"),
                            )
                            .child(make_bar(35.0, 0xdb2777)),
                    );

                let kv_card = div()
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
                            .justify_between()
                            .text_xs()
                            .child(div().text_color(rgb(theme.text_muted)).child("可用内存"))
                            .child(
                                div()
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(rgb(theme.text_primary))
                                    .child(format!("{avail_gb:.1} GB")),
                            ),
                    )
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .justify_between()
                            .text_xs()
                            .child(div().text_color(rgb(theme.text_muted)).child("系统负载"))
                            .child(
                                div()
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(rgb(theme.text_primary))
                                    .child(load.clone()),
                            ),
                    )
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .justify_between()
                            .text_xs()
                            .child(div().text_color(rgb(theme.text_muted)).child("运行时长"))
                            .child(
                                div()
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(rgb(theme.text_primary))
                                    .child(uptime.clone()),
                            ),
                    );

                let disk_card = div()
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
                            .text_color(rgb(theme.text_primary))
                            .child("▼ 磁盘分区"),
                    )
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .justify_between()
                            .text_xs()
                            .child(div().text_color(rgb(theme.text_secondary)).child("/"))
                            .child(
                                div()
                                    .font_weight(FontWeight::MEDIUM)
                                    .text_color(rgb(theme.text_primary))
                                    .child(format!("{disk_pct:.0}%")),
                            ),
                    )
                    .child(
                        div()
                            .h(px(5.0))
                            .w_full()
                            .rounded_full()
                            .bg(rgb(theme.bg_hover))
                            .child(
                                div()
                                    .h_full()
                                    .w(px((disk_pct.clamp(0.0, 100.0) / 100.0 * 280.0).max(4.0)))
                                    .rounded_full()
                                    .bg(rgb(theme.success)),
                            ),
                    );

                body = body.child(row1).child(row2).child(kv_card).child(disk_card);
            }
            RightMonitorTab::Disk => {
                body = body.child(
                    div()
                        .p(px(12.0))
                        .rounded(px(8.0))
                        .bg(rgb(theme.bg_surface))
                        .border_1()
                        .border_color(rgb(theme.border))
                        .flex()
                        .flex_col()
                        .gap(px(8.0))
                        .child(
                            div()
                                .text_xs()
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(rgb(theme.text_primary))
                                .child("根分区 (/) 使用率"),
                        )
                        .child(
                            div()
                                .text_lg()
                                .font_weight(FontWeight::BOLD)
                                .text_color(rgb(theme.warning))
                                .child(format!("{disk_pct:.1}%")),
                        )
                        .child(make_bar(disk_pct, theme.warning)),
                );
            }
            RightMonitorTab::Network => {
                body = body.child(
                    div()
                        .p(px(12.0))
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
                                .text_color(rgb(theme.text_primary))
                                .child("网络与连接状态"),
                        )
                        .child(
                            div()
                                .text_xs()
                                .text_color(rgb(theme.text_secondary))
                                .child(format!("主机: {host_name}")),
                        )
                        .child(
                            div()
                                .text_xs()
                                .text_color(rgb(theme.text_muted))
                                .child(format!("系统负载: {load}")),
                        ),
                );
            }
        }

        div()
            .w(px(self.right_sidebar_width))
            .flex_shrink_0()
            .h_full()
            .flex()
            .flex_col()
            .bg(rgb(theme.bg_sidebar))
            .child(
                div()
                    .h(px(38.0))
                    .px(px(12.0))
                    .border_b_1()
                    .border_color(rgb(theme.border))
                    .flex()
                    .items_center()
                    .justify_between()
                    .child(
                        div()
                            .text_sm()
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(rgb(theme.text_primary))
                            .child("主机性能监控"),
                    )
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(4.0))
                            .child(
                                div()
                                    .id("rmon-interval")
                                    .px(px(8.0))
                                    .py(px(2.0))
                                    .rounded(px(5.0))
                                    .bg(rgb(theme.bg_surface))
                                    .border_1()
                                    .border_color(rgb(theme.border))
                                    .text_xs()
                                    .text_color(rgb(theme.text_secondary))
                                    .cursor_pointer()
                                    .tooltip(text_tooltip(
                                        "切换刷新间隔 (2秒 / 5秒 / 10秒)",
                                        theme.bg_surface,
                                        theme.border,
                                        theme.text_primary,
                                    ))
                                    .on_mouse_down(
                                        MouseButton::Left,
                                        cx.listener(|this, _ev, _window, cx| {
                                            this.monitor_state.interval_secs =
                                                match this.monitor_state.interval_secs {
                                                    2 => 5,
                                                    5 => 10,
                                                    _ => 2,
                                                };
                                            cx.notify();
                                        }),
                                    )
                                    .child(format!("{} 秒", self.monitor_state.interval_secs)),
                            )
                            .child(
                                div()
                                    .id("rmon-refresh")
                                    .w(px(24.0))
                                    .h(px(24.0))
                                    .rounded(px(5.0))
                                    .flex()
                                    .items_center()
                                    .justify_center()
                                    .cursor_pointer()
                                    .tooltip(text_tooltip(
                                        "立即刷新",
                                        theme.bg_surface,
                                        theme.border,
                                        theme.text_primary,
                                    ))
                                    .hover(move |s| s.bg(rgb(theme.bg_hover)))
                                    .on_mouse_down(
                                        MouseButton::Left,
                                        cx.listener(|this, _ev, _window, cx| {
                                            this.monitor_refresh_all(cx);
                                        }),
                                    )
                                    .child(icon(ICON_REFRESH, 12.0, theme.text_secondary)),
                            )
                            .child(
                                div()
                                    .id("rmon-pause")
                                    .w(px(24.0))
                                    .h(px(24.0))
                                    .rounded(px(5.0))
                                    .flex()
                                    .items_center()
                                    .justify_center()
                                    .cursor_pointer()
                                    .tooltip(text_tooltip(
                                        if self.monitor_state.paused {
                                            "恢复自动刷新"
                                        } else {
                                            "暂停自动刷新"
                                        },
                                        theme.bg_surface,
                                        theme.border,
                                        theme.text_primary,
                                    ))
                                    .hover(move |s| s.bg(rgb(theme.bg_hover)))
                                    .on_mouse_down(
                                        MouseButton::Left,
                                        cx.listener(|this, _ev, _window, cx| {
                                            this.monitor_state.paused = !this.monitor_state.paused;
                                            cx.notify();
                                        }),
                                    )
                                    .child(icon(
                                        if self.monitor_state.paused {
                                            ICON_PLAY
                                        } else {
                                            ICON_PAUSE
                                        },
                                        12.0,
                                        theme.text_secondary,
                                    )),
                            )
                            .child(
                                div()
                                    .id("rmon-close")
                                    .w(px(24.0))
                                    .h(px(24.0))
                                    .rounded(px(5.0))
                                    .flex()
                                    .items_center()
                                    .justify_center()
                                    .cursor_pointer()
                                    .tooltip(text_tooltip(
                                        "关闭性能监控侧边栏",
                                        theme.bg_surface,
                                        theme.border,
                                        theme.text_primary,
                                    ))
                                    .hover(move |s| s.bg(rgb(theme.bg_hover)))
                                    .on_mouse_down(
                                        MouseButton::Left,
                                        cx.listener(|this, _ev, _window, cx| {
                                            this.right_sidebar = RightSidebarMode::None;
                                            cx.notify();
                                        }),
                                    )
                                    .child(icon(ICON_CLOSE, 13.0, theme.text_secondary)),
                            ),
                    ),
            )
            .child(body)
    }

    pub(crate) fn render_workspaces_modal(
        &self,
        name_input: &Entity<TextInput>,
        theme: &AppTheme,
        cx: &mut Context<Self>,
    ) -> Div {
        let layout_options: &[(&str, &str)] = &[
            ("1col", "1 列"),
            ("2col", "2 列"),
            ("3col", "3 列"),
            ("main_right", "主栏 + 右侧"),
            ("main_bottom", "主栏 + 底部"),
            ("tabs", "标签切换"),
        ];

        let render_layout_diagram = |key: &str, block_color: u32| -> Div {
            let blk = || div().rounded(px(2.0)).bg(rgb(block_color));
            let box_div = div()
                .w(px(44.0))
                .h(px(26.0))
                .p(px(2.0))
                .flex()
                .gap(px(2.0));
            match key {
                "1col" => box_div.child(blk().flex_1().h_full()),
                "2col" => box_div
                    .child(blk().flex_1().h_full())
                    .child(blk().flex_1().h_full()),
                "3col" => box_div
                    .child(blk().flex_1().h_full())
                    .child(blk().flex_1().h_full())
                    .child(blk().flex_1().h_full()),
                "main_right" => box_div
                    .child(blk().w(px(24.0)).h_full())
                    .child(
                        div()
                            .flex_1()
                            .h_full()
                            .flex()
                            .flex_col()
                            .gap(px(2.0))
                            .child(blk().flex_1().w_full())
                            .child(blk().flex_1().w_full()),
                    ),
                "main_bottom" => box_div
                    .flex_col()
                    .child(blk().h(px(13.0)).w_full())
                    .child(
                        div()
                            .flex_1()
                            .w_full()
                            .flex()
                            .gap(px(2.0))
                            .child(blk().flex_1().h_full())
                            .child(blk().flex_1().h_full()),
                    ),
                _ => box_div
                    .flex_col()
                    .child(
                        div()
                            .h(px(5.0))
                            .w_full()
                            .flex()
                            .gap(px(2.0))
                            .child(blk().w(px(12.0)).h_full())
                            .child(blk().w(px(12.0)).h_full()),
                    )
                    .child(blk().flex_1().w_full()),
            }
        };

        let mut rows = div()
            .id("ws-modal-scroll")
            .max_h(px(420.0))
            .flex()
            .flex_col()
            .gap(px(8.0))
            .overflow_y_scroll();

        if self.saved_workspaces.is_empty() {
            rows = rows.child(
                div()
                    .py(px(24.0))
                    .text_xs()
                    .text_color(rgb(theme.text_muted))
                    .child("暂无已保存的工作区。点击右上角「+ 新建工作区」保存当前终端组合与布局。"),
            );
        } else {
            for (idx, preset) in self.saved_workspaces.iter().enumerate() {
                let p_open = preset.clone();
                let pid_toggle = preset.id.clone();
                let pid_del = preset.id.clone();
                let is_expanded = self.expanded_workspace_ids.contains(&preset.id);

                // Collect terminal labels + subtitles
                let mut term_items: Vec<(String, String, u32)> = Vec::new();
                for sid in &preset.local_shell_ids {
                    if let Some(sh) = self.local_shells.iter().find(|s| &s.id == sid) {
                        term_items.push((sh.label.clone(), sh.program.clone(), theme.accent));
                    } else {
                        term_items.push((sid.clone(), "本地终端".into(), theme.accent));
                    }
                }
                for hid in &preset.host_ids {
                    if let Some(h) = self.ssh_hosts.iter().find(|x| &x.id == hid) {
                        let c = crate::workspace::parse_hex_color(&h.color, theme.success);
                        term_items.push((
                            h.name.clone(),
                            format!("{}@{}:{}", h.username, h.hostname, h.port),
                            c,
                        ));
                    }
                }

                let summary_str = if term_items.is_empty() {
                    "空工作区".to_string()
                } else {
                    term_items
                        .iter()
                        .map(|(n, _, _)| n.as_str())
                        .collect::<Vec<_>>()
                        .join(" · ")
                };
                let term_count = term_items.len();

                let mut card = div()
                    .rounded(px(8.0))
                    .bg(rgb(theme.bg_canvas))
                    .border_1()
                    .border_color(rgb(theme.border))
                    .flex()
                    .flex_col()
                    .child(
                        div()
                            .id(("ws-card-hdr", idx))
                            .px(px(12.0))
                            .py(px(10.0))
                            .flex()
                            .items_center()
                            .justify_between()
                            .gap(px(10.0))
                            .cursor_pointer()
                            .hover(move |s| s.bg(rgb(theme.bg_hover)))
                            .on_mouse_down(
                                MouseButton::Left,
                                cx.listener(move |this, _ev, _window, cx| {
                                    if this.expanded_workspace_ids.contains(&pid_toggle) {
                                        this.expanded_workspace_ids.remove(&pid_toggle);
                                    } else {
                                        this.expanded_workspace_ids.insert(pid_toggle.clone());
                                    }
                                    cx.notify();
                                }),
                            )
                            .child(
                                div()
                                    .flex_1()
                                    .min_w_0()
                                    .flex()
                                    .items_center()
                                    .gap(px(8.0))
                                    .child(icon(
                                        if is_expanded {
                                            ICON_CHEVRON_DOWN
                                        } else {
                                            ICON_CHEVRON_RIGHT
                                        },
                                        13.0,
                                        theme.text_muted,
                                    ))
                                    .child(
                                        div()
                                            .flex_1()
                                            .min_w_0()
                                            .flex()
                                            .flex_col()
                                            .gap(px(2.0))
                                            .child(
                                                div()
                                                    .text_sm()
                                                    .font_weight(FontWeight::SEMIBOLD)
                                                    .text_color(rgb(theme.text_primary))
                                                    .child(preset.name.clone()),
                                            )
                                            .child(
                                                div()
                                                    .text_size(px(11.0))
                                                    .text_color(rgb(theme.text_muted))
                                                    .child(summary_str),
                                            ),
                                    ),
                            )
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap(px(8.0))
                                    .child(
                                        div()
                                            .px(px(7.0))
                                            .py(px(2.0))
                                            .rounded(px(4.0))
                                            .bg(rgb(theme.bg_surface))
                                            .border_1()
                                            .border_color(rgb(theme.border))
                                            .text_size(px(11.0))
                                            .text_color(rgb(theme.text_secondary))
                                            .child(format!("{term_count} 个终端")),
                                    )
                                    .child(
                                        div()
                                            .id(("ws-open", idx))
                                            .px(px(10.0))
                                            .py(px(4.0))
                                            .rounded(px(5.0))
                                            .bg(rgb(theme.accent))
                                            .text_xs()
                                            .font_weight(FontWeight::MEDIUM)
                                            .text_color(rgb(0xffffff))
                                            .cursor_pointer()
                                            .on_mouse_down(
                                                MouseButton::Left,
                                                cx.listener(move |this, _ev, window, cx| {
                                                    cx.stop_propagation();
                                                    this.launch_workspace_preset(&p_open, window, cx);
                                                }),
                                            )
                                            .child("▶ 进入工作区"),
                                    )
                                    .child(
                                        div()
                                            .id(("ws-del", idx))
                                            .w(px(24.0))
                                            .h(px(24.0))
                                            .rounded(px(5.0))
                                            .flex()
                                            .items_center()
                                            .justify_center()
                                            .cursor_pointer()
                                            .hover(move |s| s.bg(rgb(theme.bg_hover)))
                                            .on_mouse_down(
                                                MouseButton::Left,
                                                cx.listener(move |this, _ev, _window, cx| {
                                                    cx.stop_propagation();
                                                    this.saved_workspaces
                                                        .retain(|w| w.id != pid_del);
                                                    save_workspace_presets(&this.saved_workspaces);
                                                    cx.notify();
                                                }),
                                            )
                                            .child(icon(ICON_TRASH, 12.0, theme.danger)),
                                    ),
                            ),
                    );

                if is_expanded {
                    let mut layout_row = div().flex().items_center().gap(px(6.0));
                    for (l_idx, (l_key, l_label)) in layout_options.iter().enumerate() {
                        let selected = preset.layout == *l_key;
                        let pid_lay = preset.id.clone();
                        let l_key_owned = (*l_key).to_string();
                        layout_row = layout_row.child(
                            div()
                                .id(("ws-layout", idx * 16 + l_idx))
                                .flex_1()
                                .py(px(6.0))
                                .px(px(4.0))
                                .rounded(px(6.0))
                                .bg(rgb(if selected {
                                    theme.bg_active
                                } else {
                                    theme.bg_surface
                                }))
                                .border_1()
                                .border_color(rgb(if selected {
                                    theme.accent
                                } else {
                                    theme.border
                                }))
                                .flex()
                                .flex_col()
                                .items_center()
                                .gap(px(4.0))
                                .cursor_pointer()
                                .hover(move |s| s.bg(rgb(theme.bg_hover)))
                                .on_mouse_down(
                                    MouseButton::Left,
                                    cx.listener(move |this, _ev, _window, cx| {
                                        if let Some(w) = this
                                            .saved_workspaces
                                            .iter_mut()
                                            .find(|w| w.id == pid_lay)
                                        {
                                            w.layout = l_key_owned.clone();
                                            save_workspace_presets(&this.saved_workspaces);
                                        }
                                        cx.notify();
                                    }),
                                )
                                .child(render_layout_diagram(
                                    l_key,
                                    if selected {
                                        theme.accent
                                    } else {
                                        theme.text_muted
                                    },
                                ))
                                .child(
                                    div()
                                        .text_size(px(10.0))
                                        .text_color(rgb(if selected {
                                            theme.accent
                                        } else {
                                            theme.text_secondary
                                        }))
                                        .child(*l_label),
                                ),
                        );
                    }

                    let mut term_grid = div().flex().flex_col().gap(px(6.0));
                    for chunk in term_items.chunks(2) {
                        let mut grid_row = div().flex().items_center().gap(px(6.0));
                        for (t_name, t_sub, t_color) in chunk {
                            grid_row = grid_row.child(
                                div()
                                    .flex_1()
                                    .min_w_0()
                                    .px(px(10.0))
                                    .py(px(7.0))
                                    .rounded(px(6.0))
                                    .bg(rgb(theme.bg_surface))
                                    .border_1()
                                    .border_color(rgb(theme.border))
                                    .flex()
                                    .items_center()
                                    .gap(px(8.0))
                                    .child(
                                        div()
                                            .w(px(8.0))
                                            .h(px(8.0))
                                            .rounded_full()
                                            .flex_shrink_0()
                                            .bg(rgb(*t_color)),
                                    )
                                    .child(
                                        div()
                                            .min_w_0()
                                            .flex_1()
                                            .flex()
                                            .flex_col()
                                            .child(
                                                div()
                                                    .text_xs()
                                                    .font_weight(FontWeight::MEDIUM)
                                                    .text_color(rgb(theme.text_primary))
                                                    .child(t_name.clone()),
                                            )
                                            .child(
                                                div()
                                                    .text_size(px(10.0))
                                                    .text_color(rgb(theme.text_muted))
                                                    .child(t_sub.clone()),
                                            ),
                                    ),
                            );
                        }
                        if chunk.len() == 1 {
                            grid_row = grid_row.child(div().flex_1());
                        }
                        term_grid = term_grid.child(grid_row);
                    }

                    card = card.child(
                        div()
                            .px(px(12.0))
                            .pb(px(12.0))
                            .pt(px(8.0))
                            .border_t_1()
                            .border_color(rgb(theme.border))
                            .flex()
                            .flex_col()
                            .gap(px(10.0))
                            .child(layout_row)
                            .child(term_grid),
                    );
                }

                rows = rows.child(card);
            }
        }

        let name_inp = name_input.clone();
        let name_inp_focus = name_input.clone();
        let show_create_bar = self.ws_create_form_open || self.saved_workspaces.is_empty();
        let mut modal = div()
            .w(px(620.0))
            .p(px(20.0))
            .rounded(px(12.0))
            .bg(rgb(theme.bg_surface))
            .border_1()
            .border_color(rgb(theme.border))
            .shadow_lg()
            .flex()
            .flex_col()
            .gap(px(14.0))
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap(px(2.0))
                            .child(
                                div()
                                    .text_lg()
                                    .font_weight(FontWeight::BOLD)
                                    .text_color(rgb(theme.text_primary))
                                    .child("工作区"),
                            )
                            .child(
                                div()
                                    .text_xs()
                                    .text_color(rgb(theme.text_muted))
                                    .child("保存常用终端组合与布局，一次打开。"),
                            ),
                    )
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(8.0))
                            .child(
                                div()
                                    .id("ws-toggle-create")
                                    .px(px(10.0))
                                    .py(px(5.0))
                                    .rounded(px(6.0))
                                    .bg(rgb(theme.accent))
                                    .text_xs()
                                    .font_weight(FontWeight::MEDIUM)
                                    .text_color(rgb(0xffffff))
                                    .cursor_pointer()
                                    .on_mouse_down(
                                        MouseButton::Left,
                                        cx.listener(move |this, _ev, window, cx| {
                                            if this.saved_workspaces.is_empty() {
                                                this.ws_create_form_open = true;
                                            } else {
                                                this.ws_create_form_open = !this.ws_create_form_open;
                                            }
                                            if this.ws_create_form_open {
                                                name_inp_focus.read(cx).focus_handle().focus(window);
                                            }
                                            cx.notify();
                                        }),
                                    )
                                    .child("+ 新建工作区"),
                            )
                            .child(
                                div()
                                    .id("ws-modal-close")
                                    .w(px(26.0))
                                    .h(px(26.0))
                                    .rounded(px(6.0))
                                    .flex()
                                    .items_center()
                                    .justify_center()
                                    .cursor_pointer()
                                    .hover(move |s| s.bg(rgb(theme.bg_hover)))
                                    .on_mouse_down(
                                        MouseButton::Left,
                                        cx.listener(|this, _ev, _window, cx| {
                                            this.modal = crate::workspace::ActiveModal::None;
                                            cx.notify();
                                        }),
                                    )
                                    .child(icon(ICON_CLOSE, 14.0, theme.text_secondary)),
                            ),
                    ),
            );

        if show_create_bar {
            let mut pick_chips = div().flex().flex_wrap().gap(px(6.0));
            for (idx, sh) in self.local_shells.iter().enumerate() {
                let sid = sh.id.clone();
                let active = self.ws_selected_shells.contains(&sid);
                pick_chips = pick_chips.child(
                    div()
                        .id(("ws-pick-shell", idx))
                        .px(px(8.0))
                        .py(px(3.0))
                        .rounded(px(99.0))
                        .bg(rgb(if active { theme.accent } else { theme.bg_surface }))
                        .border_1()
                        .border_color(rgb(if active { theme.accent } else { theme.border }))
                        .text_size(px(11.0))
                        .text_color(rgb(if active { 0xffffff } else { theme.text_secondary }))
                        .cursor_pointer()
                        .on_mouse_down(
                            MouseButton::Left,
                            cx.listener(move |this, _ev, _w, cx| {
                                if !this.ws_selected_shells.remove(&sid) {
                                    this.ws_selected_shells.insert(sid.clone());
                                }
                                cx.notify();
                            }),
                        )
                        .child(sh.label.clone()),
                );
            }
            for (idx, h) in self.ssh_hosts.iter().enumerate() {
                let hid = h.id.clone();
                let active = self.ws_selected_hosts.contains(&hid);
                pick_chips = pick_chips.child(
                    div()
                        .id(("ws-pick-host", idx))
                        .px(px(8.0))
                        .py(px(3.0))
                        .rounded(px(99.0))
                        .bg(rgb(if active { theme.accent } else { theme.bg_surface }))
                        .border_1()
                        .border_color(rgb(if active { theme.accent } else { theme.border }))
                        .text_size(px(11.0))
                        .text_color(rgb(if active { 0xffffff } else { theme.text_secondary }))
                        .cursor_pointer()
                        .on_mouse_down(
                            MouseButton::Left,
                            cx.listener(move |this, _ev, _w, cx| {
                                if !this.ws_selected_hosts.remove(&hid) {
                                    this.ws_selected_hosts.insert(hid.clone());
                                }
                                cx.notify();
                            }),
                        )
                        .child(h.name.clone()),
                );
            }

            modal = modal.child(
                div()
                    .p(px(10.0))
                    .rounded(px(8.0))
                    .bg(rgb(theme.bg_canvas))
                    .border_1()
                    .border_color(rgb(theme.border))
                    .flex()
                    .flex_col()
                    .gap(px(8.0))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(8.0))
                            .child(div().flex_1().child(name_input.clone()))
                            .child(
                                div()
                                    .id("ws-save-btn")
                                    .px(px(12.0))
                                    .py(px(6.0))
                                    .rounded(px(6.0))
                                    .bg(rgb(theme.accent))
                                    .text_xs()
                                    .text_color(rgb(0xffffff))
                                    .cursor_pointer()
                                    .on_mouse_down(
                                        MouseButton::Left,
                                        cx.listener(move |this, _ev, _window, cx| {
                                            let raw = name_inp.read(cx).value().trim().to_string();
                                            let name = if raw.is_empty() {
                                                format!("工作区 {}", this.saved_workspaces.len() + 1)
                                            } else {
                                                raw
                                            };
                                            let mut host_ids: Vec<String> =
                                                this.ws_selected_hosts.iter().cloned().collect();
                                            let mut local_shell_ids: Vec<String> =
                                                this.ws_selected_shells.iter().cloned().collect();
                                            if host_ids.is_empty() && local_shell_ids.is_empty() {
                                                for tab in &this.tabs {
                                                    if let TabBody::Terminal { host_id, .. } = &tab.body {
                                                        if let Some(hid) = host_id {
                                                            host_ids.push(hid.clone());
                                                        } else if let Some(sh) = this
                                                            .local_shells
                                                            .iter()
                                                            .find(|s| s.label == tab.title.as_ref())
                                                        {
                                                            local_shell_ids.push(sh.id.clone());
                                                        }
                                                    }
                                                }
                                            }
                                            if host_ids.is_empty() && local_shell_ids.is_empty() {
                                                this.push_toast(
                                                    crate::toast::ToastLevel::Warning,
                                                    "请选择终端",
                                                    "当前无活动终端，请先在下方点选要加入工作区的终端或主机",
                                                    cx,
                                                );
                                                return;
                                            }
                                            let new_id = uuid::Uuid::new_v4().to_string();
                                            let total = host_ids.len() + local_shell_ids.len();
                                            let layout = if total >= 3 {
                                                "3col"
                                            } else if total == 2 {
                                                "2col"
                                            } else {
                                                "1col"
                                            }
                                            .to_string();
                                            this.saved_workspaces.push(SavedWorkspacePreset {
                                                id: new_id.clone(),
                                                name: name.clone(),
                                                host_ids,
                                                local_shell_ids,
                                                layout,
                                            });
                                            this.expanded_workspace_ids.insert(new_id);
                                            this.ws_selected_hosts.clear();
                                            this.ws_selected_shells.clear();
                                            this.ws_create_form_open = false;
                                            save_workspace_presets(&this.saved_workspaces);
                                            name_inp.update(cx, |i, cx| i.set_value("", cx));
                                            this.status_message = format!("已保存工作区: {name}").into();
                                            this.push_toast(
                                                crate::toast::ToastLevel::Success,
                                                "工作区已创建",
                                                format!("已保存工作区「{name}」"),
                                                cx,
                                            );
                                            cx.notify();
                                        }),
                                    )
                                    .child(if self.ws_selected_hosts.is_empty() && self.ws_selected_shells.is_empty() {
                                        "保存当前会话"
                                    } else {
                                        "创建工作区"
                                    }),
                            ),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap(px(4.0))
                            .child(
                                div()
                                    .text_size(px(10.5))
                                    .text_color(rgb(theme.text_muted))
                                    .child("或点击勾选要包含的本地终端 / SSH 主机："),
                            )
                            .child(pick_chips),
                    ),
            );
        }

        modal.child(rows)
    }

    pub(crate) fn render_recordings_modal(
        &self,
        preview: &Option<(String, String)>,
        theme: &AppTheme,
        cx: &mut Context<Self>,
    ) -> Div {
        let items = list_saved_recordings();
        let mut rows = div()
            .id("rec-modal-scroll")
            .max_h(px(260.0))
            .flex()
            .flex_col()
            .gap(px(6.0))
            .overflow_y_scroll();

        if items.is_empty() {
            rows = rows.child(
                div()
                    .py(px(20.0))
                    .text_xs()
                    .text_color(rgb(theme.text_muted))
                    .child("暂无录制或文本记录。在终端右上角点击「开始文本记录」或「录制」后将保存在此处。"),
            );
        } else {
            for (idx, item) in items.iter().enumerate() {
                let path_read = item.path.clone();
                let name_read = item.name.clone();
                let path_del = item.path.clone();
                rows = rows.child(
                    div()
                        .px(px(10.0))
                        .py(px(7.0))
                        .rounded(px(6.0))
                        .bg(rgb(theme.bg_canvas))
                        .border_1()
                        .border_color(rgb(theme.border))
                        .flex()
                        .items_center()
                        .justify_between()
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap(px(8.0))
                                .child(
                                    div()
                                        .px(px(6.0))
                                        .py(px(2.0))
                                        .rounded(px(4.0))
                                        .bg(rgb(theme.bg_active))
                                        .text_size(px(10.0))
                                        .text_color(rgb(theme.accent))
                                        .child(item.kind),
                                )
                                .child(
                                    div()
                                        .text_xs()
                                        .text_color(rgb(theme.text_primary))
                                        .child(item.name.clone()),
                                )
                                .child(
                                    div()
                                        .text_size(px(10.5))
                                        .text_color(rgb(theme.text_muted))
                                        .child(format!("{} B", item.size_bytes)),
                                ),
                        )
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap(px(6.0))
                                .child(
                                    div()
                                        .id(("rec-view", idx))
                                        .px(px(8.0))
                                        .py(px(3.0))
                                        .rounded(px(4.0))
                                        .bg(rgb(theme.bg_surface))
                                        .border_1()
                                        .border_color(rgb(theme.border))
                                        .text_xs()
                                        .text_color(rgb(theme.text_secondary))
                                        .cursor_pointer()
                                        .on_mouse_down(
                                            MouseButton::Left,
                                            cx.listener(move |this, _ev, _window, cx| {
                                                let text = fs::read_to_string(&path_read)
                                                    .unwrap_or_else(|e| format!("读取失败: {e}"));
                                                let snippet: String =
                                                    text.chars().take(4000).collect();
                                                this.modal = crate::workspace::ActiveModal::Recordings(
                                                    Some((name_read.clone(), snippet)),
                                                );
                                                cx.notify();
                                            }),
                                        )
                                        .child("查看"),
                                )
                                .child(
                                    div()
                                        .id(("rec-del", idx))
                                        .w(px(24.0))
                                        .h(px(24.0))
                                        .rounded(px(4.0))
                                        .flex()
                                        .items_center()
                                        .justify_center()
                                        .cursor_pointer()
                                        .hover(move |s| s.bg(rgb(theme.bg_hover)))
                                        .on_mouse_down(
                                            MouseButton::Left,
                                            cx.listener(move |this, _ev, _window, cx| {
                                                let _ = fs::remove_file(&path_del);
                                                this.modal =
                                                    crate::workspace::ActiveModal::Recordings(None);
                                                cx.notify();
                                            }),
                                        )
                                        .child(icon(ICON_TRASH, 12.0, theme.danger)),
                                ),
                        ),
                );
            }
        }

        let mut modal = div()
            .w(px(600.0))
            .p(px(18.0))
            .rounded(px(10.0))
            .bg(rgb(theme.bg_surface))
            .border_1()
            .border_color(rgb(theme.border))
            .shadow_lg()
            .flex()
            .flex_col()
            .gap(px(12.0))
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .child(
                        div()
                            .text_base()
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(rgb(theme.text_primary))
                            .child("浏览录制与文本记录"),
                    )
                    .child(
                        div()
                            .id("rec-modal-close")
                            .w(px(24.0))
                            .h(px(24.0))
                            .rounded(px(5.0))
                            .flex()
                            .items_center()
                            .justify_center()
                            .cursor_pointer()
                            .hover(move |s| s.bg(rgb(theme.bg_hover)))
                            .on_mouse_down(
                                MouseButton::Left,
                                cx.listener(|this, _ev, _window, cx| {
                                    this.modal = crate::workspace::ActiveModal::None;
                                    cx.notify();
                                }),
                            )
                            .child(icon(ICON_CLOSE, 13.0, theme.text_secondary)),
                    ),
            )
            .child(rows);

        if let Some((fname, content)) = preview {
            modal = modal.child(
                div()
                    .id("rec-preview-scroll")
                    .max_h(px(200.0))
                    .p(px(10.0))
                    .rounded(px(6.0))
                    .bg(rgb(theme.bg_canvas))
                    .border_1()
                    .border_color(rgb(theme.border))
                    .overflow_y_scroll()
                    .flex()
                    .flex_col()
                    .gap(px(4.0))
                    .child(
                        div()
                            .text_xs()
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(rgb(theme.accent))
                            .child(format!("预览: {fname}")),
                    )
                    .child(
                        div()
                            .text_size(px(11.0))
                            .text_color(rgb(theme.text_secondary))
                            .child(content.clone()),
                    ),
            );
        }

        modal
    }
}
