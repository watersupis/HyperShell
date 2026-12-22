use crate::context_menu::{ContextAction, ContextMenuItem};
use crate::icons::{
    ICON_ACTIVITY, ICON_BOX, ICON_CHEVRON_DOWN, ICON_CHEVRON_RIGHT, ICON_CPU, ICON_LOGS,
    ICON_NETWORK, ICON_SERVER, ICON_TRASH, icon,
};
use crate::scrollbar::{render_loading_overlay, render_v_scrollbar};
use crate::workspace::{
    HyperShellWorkspace, LogFilter, OpsSubTab, PortSortField, ProcSortField,
};
use gpui::{
    Context, Div, FontWeight, InteractiveElement, MouseButton, MouseDownEvent, ParentElement,
    StatefulInteractiveElement, Styled, div, px, relative, rgb,
};
use hypershell_core::{AppTheme, Locale, t};
use hypershell_plugins::external_plugins_dir;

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
            .w_full()
            .p(px(3.0))
            .rounded(px(7.0))
            .bg(rgb(theme.bg_surface))
            .border_1()
            .border_color(rgb(theme.border))
            .flex()
            .items_center()
            .gap(px(4.0))
            .child(
                div()
                    .id("ops-tab-proc")
                    .flex_1()
                    .py(px(5.0))
                    .rounded(px(5.0))
                    .flex()
                    .items_center()
                    .justify_center()
                    .text_xs()
                    .font_weight(FontWeight::MEDIUM)
                    .cursor_pointer()
                    .bg(rgb(if self.ops_state.sub_tab == OpsSubTab::Processes {
                        theme.accent
                    } else {
                        theme.bg_surface
                    }))
                    .text_color(rgb(if self.ops_state.sub_tab == OpsSubTab::Processes {
                        0xffffff
                    } else {
                        theme.text_secondary
                    }))
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(|this, _ev, _window, cx| {
                            this.ops_state.sub_tab = OpsSubTab::Processes;
                            this.ops_refresh(cx);
                        }),
                    )
                    .child("进程"),
            )
            .child(
                div()
                    .id("ops-tab-ports")
                    .flex_1()
                    .py(px(5.0))
                    .rounded(px(5.0))
                    .flex()
                    .items_center()
                    .justify_center()
                    .text_xs()
                    .font_weight(FontWeight::MEDIUM)
                    .cursor_pointer()
                    .bg(rgb(if self.ops_state.sub_tab == OpsSubTab::Ports {
                        theme.accent
                    } else {
                        theme.bg_surface
                    }))
                    .text_color(rgb(if self.ops_state.sub_tab == OpsSubTab::Ports {
                        0xffffff
                    } else {
                        theme.text_secondary
                    }))
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(|this, _ev, _window, cx| {
                            this.ops_state.sub_tab = OpsSubTab::Ports;
                            this.ops_refresh(cx);
                        }),
                    )
                    .child("端口"),
            )
            .child(
                div()
                    .id("ops-tab-docker")
                    .px(px(14.0))
                    .py(px(5.0))
                    .rounded(px(5.0))
                    .flex()
                    .items_center()
                    .justify_center()
                    .text_xs()
                    .cursor_pointer()
                    .bg(rgb(if self.ops_state.sub_tab == OpsSubTab::Docker {
                        theme.bg_active
                    } else {
                        theme.bg_surface
                    }))
                    .text_color(rgb(if self.ops_state.sub_tab == OpsSubTab::Docker {
                        theme.accent
                    } else {
                        theme.text_muted
                    }))
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(|this, _ev, _window, cx| {
                            this.ops_state.sub_tab = OpsSubTab::Docker;
                            this.ops_refresh(cx);
                        }),
                    )
                    .child(t(locale, "Docker")),
            )
            .child(
                div()
                    .id("ops-tab-tunnels")
                    .px(px(14.0))
                    .py(px(5.0))
                    .rounded(px(5.0))
                    .flex()
                    .items_center()
                    .justify_center()
                    .text_xs()
                    .cursor_pointer()
                    .bg(rgb(if self.ops_state.sub_tab == OpsSubTab::Tunnels {
                        theme.bg_active
                    } else {
                        theme.bg_surface
                    }))
                    .text_color(rgb(if self.ops_state.sub_tab == OpsSubTab::Tunnels {
                        theme.accent
                    } else {
                        theme.text_muted
                    }))
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(|this, _ev, _window, cx| {
                            this.ops_state.sub_tab = OpsSubTab::Tunnels;
                            this.ops_refresh(cx);
                        }),
                    )
                    .child(t(locale, "Tunnels")),
            );

        let mut content = div()
            .id("ops-table-scroll")
            .track_scroll(&self.ops_state.list_scroll)
            .flex_1()
            .min_h_0()
            .p(px(10.0))
            .pr(px(14.0))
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
                let (sort_field, sort_asc) = self.ops_state.proc_sort;
                let ind = |f: ProcSortField| -> &'static str {
                    if sort_field != f {
                        ""
                    } else if sort_asc {
                        " ▲"
                    } else {
                        " ▼"
                    }
                };
                let hdr_cell = |id: &'static str, width: f32, label: String, f: ProcSortField, cx: &mut Context<Self>| {
                    div()
                        .id(id)
                        .w(relative(width))
                        .min_w_0()
                        .pr(px(6.0))
                        .whitespace_nowrap()
                        .overflow_hidden()
                        .text_ellipsis()
                        .cursor_pointer()
                        .hover(move |s| s.text_color(rgb(theme.text_primary)))
                        .on_mouse_down(
                            MouseButton::Left,
                            cx.listener(move |this, _ev, _window, cx| {
                                if this.ops_state.proc_sort.0 == f {
                                    this.ops_state.proc_sort.1 = !this.ops_state.proc_sort.1;
                                } else {
                                    this.ops_state.proc_sort = (f, false);
                                }
                                cx.notify();
                            }),
                        )
                        .child(label)
                };

                // Table header (fixed percentage widths: 0.10, 0.12, 0.10, 0.10, 0.14, 0.44)
                content = content.child(
                    div()
                        .w_full()
                        .px(px(8.0))
                        .py(px(6.0))
                        .border_b_1()
                        .border_color(rgb(theme.border))
                        .flex()
                        .items_center()
                        .text_size(px(11.0))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(rgb(theme.text_muted))
                        .child(hdr_cell("proc-hdr-pid", 0.10, format!("PID{}", ind(ProcSortField::Pid)), ProcSortField::Pid, cx))
                        .child(hdr_cell("proc-hdr-user", 0.12, format!("用户{}", ind(ProcSortField::User)), ProcSortField::User, cx))
                        .child(hdr_cell("proc-hdr-cpu", 0.10, format!("CPU %{}", ind(ProcSortField::Cpu)), ProcSortField::Cpu, cx))
                        .child(hdr_cell("proc-hdr-mem", 0.10, format!("内存 %{}", ind(ProcSortField::Mem)), ProcSortField::Mem, cx))
                        .child(hdr_cell("proc-hdr-elapsed", 0.14, format!("运行时长{}", ind(ProcSortField::Elapsed)), ProcSortField::Elapsed, cx))
                        .child(hdr_cell("proc-hdr-cmd", 0.44, format!("命令{}", ind(ProcSortField::Command)), ProcSortField::Command, cx)),
                );

                let mut rows: Vec<_> = self
                    .ops_state
                    .processes
                    .iter()
                    .filter(|p| {
                        query.is_empty()
                            || p.pid.to_string().contains(&query)
                            || p.user.to_ascii_lowercase().contains(&query)
                            || p.command.to_ascii_lowercase().contains(&query)
                    })
                    .cloned()
                    .collect();

                rows.sort_by(|a, b| {
                    let ord = match sort_field {
                        ProcSortField::Pid => a.pid.cmp(&b.pid),
                        ProcSortField::User => a.user.to_ascii_lowercase().cmp(&b.user.to_ascii_lowercase()),
                        ProcSortField::Cpu => {
                            let av = a.cpu.to_string().parse::<f64>().unwrap_or(0.0);
                            let bv = b.cpu.to_string().parse::<f64>().unwrap_or(0.0);
                            av.partial_cmp(&bv).unwrap_or(std::cmp::Ordering::Equal)
                        }
                        ProcSortField::Mem => {
                            let av = a.mem.to_string().parse::<f64>().unwrap_or(0.0);
                            let bv = b.mem.to_string().parse::<f64>().unwrap_or(0.0);
                            av.partial_cmp(&bv).unwrap_or(std::cmp::Ordering::Equal)
                        }
                        ProcSortField::Elapsed => a.elapsed.cmp(&b.elapsed),
                        ProcSortField::Command => a.command.to_ascii_lowercase().cmp(&b.command.to_ascii_lowercase()),
                    };
                    if sort_asc { ord } else { ord.reverse() }
                });

                let cell = |width: f32, color: u32, text: String, expanded: bool| {
                    let mut d = div()
                        .w(relative(width))
                        .min_w_0()
                        .pr(px(6.0))
                        .text_color(rgb(color));
                    if !expanded {
                        d = d.whitespace_nowrap().overflow_hidden().text_ellipsis();
                    }
                    d.child(text)
                };

                for (idx, p) in rows.iter().enumerate() {
                    let pid = p.pid;
                    let selected = self.ops_state.selected_pid == Some(pid);
                    content = content.child(
                        div()
                            .id(("proc-row", idx))
                            .w_full()
                            .px(px(8.0))
                            .py(px(5.0))
                            .rounded(px(5.0))
                            .border_1()
                            .border_color(rgb(if selected {
                                theme.accent
                            } else {
                                theme.bg_surface
                            }))
                            .bg(if selected {
                                rgb(theme.bg_active)
                            } else {
                                rgb(theme.bg_surface)
                            })
                            .flex()
                            .items_start()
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
                                                label: "查看目录 / 详情".into(),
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
                            .child(cell(0.10, theme.accent, p.pid.to_string(), selected))
                            .child(cell(0.12, theme.text_secondary, p.user.clone(), selected))
                            .child(cell(0.10, theme.text_primary, format!("{}%", p.cpu), selected))
                            .child(cell(0.10, theme.text_primary, format!("{}%", p.mem), selected))
                            .child(cell(0.14, theme.text_muted, p.elapsed.clone(), selected))
                            .child(cell(0.44, theme.text_primary, p.command.clone(), selected)),
                    );
                }
            }
            OpsSubTab::Ports => {
                let (sort_field, sort_asc) = self.ops_state.port_sort;
                let ind = |f: PortSortField| -> &'static str {
                    if sort_field != f {
                        ""
                    } else if sort_asc {
                        " ▲"
                    } else {
                        " ▼"
                    }
                };
                let hdr_cell = |id: &'static str, width: f32, label: String, f: PortSortField, cx: &mut Context<Self>| {
                    div()
                        .id(id)
                        .w(relative(width))
                        .min_w_0()
                        .pr(px(6.0))
                        .whitespace_nowrap()
                        .overflow_hidden()
                        .text_ellipsis()
                        .cursor_pointer()
                        .hover(move |s| s.text_color(rgb(theme.text_primary)))
                        .on_mouse_down(
                            MouseButton::Left,
                            cx.listener(move |this, _ev, _window, cx| {
                                if this.ops_state.port_sort.0 == f {
                                    this.ops_state.port_sort.1 = !this.ops_state.port_sort.1;
                                } else {
                                    this.ops_state.port_sort = (f, true);
                                }
                                cx.notify();
                            }),
                        )
                        .child(label)
                };

                // Table header (fixed percentage widths: 0.08, 0.24, 0.10, 0.18, 0.24, 0.16)
                content = content.child(
                    div()
                        .w_full()
                        .px(px(8.0))
                        .py(px(6.0))
                        .border_b_1()
                        .border_color(rgb(theme.border))
                        .flex()
                        .items_center()
                        .text_size(px(11.0))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(rgb(theme.text_muted))
                        .child(hdr_cell("port-hdr-proto", 0.08, format!("协议{}", ind(PortSortField::Proto)), PortSortField::Proto, cx))
                        .child(hdr_cell("port-hdr-addr", 0.24, format!("监听地址{}", ind(PortSortField::LocalAddr)), PortSortField::LocalAddr, cx))
                        .child(hdr_cell("port-hdr-port", 0.10, format!("端口{}", ind(PortSortField::Port)), PortSortField::Port, cx))
                        .child(hdr_cell("port-hdr-prog", 0.18, format!("占用程序{}", ind(PortSortField::Program)), PortSortField::Program, cx))
                        .child(hdr_cell("port-hdr-pid", 0.24, format!("PID{}", ind(PortSortField::Pid)), PortSortField::Pid, cx))
                        .child(hdr_cell("port-hdr-state", 0.16, format!("状态{}", ind(PortSortField::State)), PortSortField::State, cx)),
                );

                let mut rows: Vec<_> = self
                    .ops_state
                    .ports
                    .iter()
                    .filter(|port| {
                        query.is_empty()
                            || port.port.contains(&query)
                            || port.local_addr.to_ascii_lowercase().contains(&query)
                            || port.program.to_ascii_lowercase().contains(&query)
                            || port.pid.contains(&query)
                    })
                    .cloned()
                    .collect();

                rows.sort_by(|a, b| {
                    let ord = match sort_field {
                        PortSortField::Proto => a.proto.cmp(&b.proto),
                        PortSortField::LocalAddr => a.local_addr.cmp(&b.local_addr),
                        PortSortField::Port => a
                            .port
                            .parse::<u32>()
                            .unwrap_or(0)
                            .cmp(&b.port.parse::<u32>().unwrap_or(0)),
                        PortSortField::Program => a.program.to_ascii_lowercase().cmp(&b.program.to_ascii_lowercase()),
                        PortSortField::Pid => a.pid.cmp(&b.pid),
                        PortSortField::State => a.state.cmp(&b.state),
                    };
                    if sort_asc { ord } else { ord.reverse() }
                });

                let cell = |width: f32, color: u32, text: String, expanded: bool| {
                    let mut d = div()
                        .w(relative(width))
                        .min_w_0()
                        .pr(px(6.0))
                        .text_color(rgb(color));
                    if !expanded {
                        d = d.whitespace_nowrap().overflow_hidden().text_ellipsis();
                    }
                    d.child(text)
                };

                for (idx, port) in rows.iter().enumerate() {
                    let pid_num = port
                        .pid
                        .split(|c: char| !c.is_ascii_digit())
                        .find(|s| !s.is_empty())
                        .and_then(|s| s.parse::<u32>().ok());
                    let port_key = format!("{}:{}:{}:{}", port.proto, port.local_addr, port.port, idx);
                    let selected = self.ops_state.selected_port_key.as_deref() == Some(port_key.as_str());
                    let port_key_click = port_key.clone();
                    let proto_ctx = port.proto.clone();
                    let addr_ctx = port.local_addr.clone();
                    let port_str_ctx = port.port.clone();
                    let prog_ctx = port.program.clone();
                    let pid_str_ctx = port.pid.clone();
                    let state_ctx = port.state.clone();
                    content = content.child(
                        div()
                            .id(("port-row", idx))
                            .w_full()
                            .px(px(8.0))
                            .py(px(5.0))
                            .rounded(px(5.0))
                            .border_1()
                            .border_color(rgb(if selected {
                                theme.accent
                            } else {
                                theme.bg_surface
                            }))
                            .bg(if selected {
                                rgb(theme.bg_active)
                            } else {
                                rgb(theme.bg_surface)
                            })
                            .flex()
                            .items_start()
                            .text_xs()
                            .cursor_pointer()
                            .hover(move |s| s.bg(rgb(theme.bg_hover)))
                            .on_mouse_down(
                                MouseButton::Left,
                                cx.listener(move |this, _ev, _window, cx| {
                                    this.ops_state.selected_port_key = Some(port_key_click.clone());
                                    if let Some(pid) = pid_num {
                                        this.ops_state.selected_pid = Some(pid);
                                        this.ops_inspect_pid(pid, cx);
                                    } else {
                                        cx.notify();
                                    }
                                }),
                            )
                            .on_mouse_down(
                                MouseButton::Right,
                                cx.listener(move |this, ev: &MouseDownEvent, _window, cx| {
                                    cx.stop_propagation();
                                    let mut items = vec![ContextMenuItem {
                                        label: "查看占用程序与目录".into(),
                                        danger: false,
                                        separator_before: false,
                                        action: ContextAction::OpsInspectPort {
                                            pid: pid_num,
                                            proto: proto_ctx.clone(),
                                            local_addr: addr_ctx.clone(),
                                            port: port_str_ctx.clone(),
                                            program: prog_ctx.clone(),
                                            pid_str: pid_str_ctx.clone(),
                                            state: state_ctx.clone(),
                                        },
                                    }];
                                    if let Some(pid) = pid_num {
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
                                        separator_before: true,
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
                            .child(cell(0.08, theme.accent, port.proto.clone(), selected))
                            .child(cell(0.24, theme.text_secondary, port.local_addr.clone(), selected))
                            .child(cell(0.10, theme.text_primary, port.port.clone(), selected))
                            .child(cell(0.18, theme.text_primary, port.program.clone(), selected))
                            .child(cell(0.24, theme.text_muted, port.pid.clone(), selected))
                            .child(cell(0.16, theme.success, port.state.clone(), selected)),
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

        let auto_label = match self.ops_state.auto_refresh_secs {
            0 => "自动刷新: 关闭",
            2 => "自动刷新: 2 秒",
            5 => "自动刷新: 5 秒",
            _ => "自动刷新: 10 秒",
        };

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
                            .gap(px(8.0))
                            .child(icon(ICON_CPU, 16.0, theme.accent))
                            .child(
                                div()
                                    .text_sm()
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(rgb(theme.text_primary))
                                    .child("进程与端口管理"),
                            ),
                    )
                    .child(
                        div()
                            .text_size(px(11.0))
                            .text_color(rgb(theme.text_muted))
                            .child("右键条目可查看占用程序与所在目录"),
                    ),
            )
            .child(sub_tabs)
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(8.0))
                    .child(host_pills)
                    .child(
                        pill_button("ops-refresh", t(locale, "Refresh"), theme, true)
                            .on_mouse_down(
                                MouseButton::Left,
                                cx.listener(|this, _ev, _window, cx| {
                                    this.ops_refresh(cx);
                                }),
                            ),
                    )
                    .child(
                        pill_button(
                            "ops-auto-refresh",
                            auto_label,
                            theme,
                            self.ops_state.auto_refresh_secs > 0,
                        )
                        .on_mouse_down(
                            MouseButton::Left,
                            cx.listener(|this, _ev, _window, cx| {
                                this.ops_state.auto_refresh_secs =
                                    match this.ops_state.auto_refresh_secs {
                                        0 => 2,
                                        2 => 5,
                                        5 => 10,
                                        _ => 0,
                                    };
                                cx.notify();
                            }),
                        ),
                    )
                    .child(div().flex_1().child(self.ops_state.filter_input.clone()))
                    .child(
                        div()
                            .text_size(px(11.0))
                            .text_color(rgb(theme.text_muted))
                            .child(self.ops_state.status.clone()),
                    ),
            )
            .child(
                div()
                    .relative()
                    .flex_1()
                    .min_h_0()
                    .flex()
                    .flex_col()
                    .child(content)
                    .children(render_v_scrollbar(&self.ops_state.list_scroll, theme))
                    .children(self.ops_state.is_loading.then(|| {
                        render_loading_overlay("ops-table-spinner", "正在获取远程数据...", theme)
                    })),
            );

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
                            .whitespace_nowrap()
                            .overflow_hidden()
                            .text_ellipsis()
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
                                pill_button("ops-detail-sel", "查看目录 / 详情", theme, false)
                                    .on_mouse_down(
                                        MouseButton::Left,
                                        cx.listener(move |this, _ev, _window, cx| {
                                            this.ops_open_pid_detail_modal(pid, cx);
                                        }),
                                    ),
                            )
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
            let sftp_undo_info: Option<(u64, bool)> = if log.source == "sftp" {
                log.detail
                    .as_deref()
                    .and_then(|d| d.strip_prefix("sftp_op:"))
                    .and_then(|id_str| id_str.parse::<u64>().ok())
                    .and_then(|op_id| {
                        self.global_sftp_logs
                            .iter()
                            .find(|r| r.id == op_id && r.undo_action.is_some())
                            .map(|r| (op_id, r.undone))
                    })
            } else {
                None
            };

            let mut row = div()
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
                        .flex_shrink_0()
                        .text_color(rgb(theme.text_muted))
                        .child(log.timestamp.clone()),
                )
                .child(
                    div()
                        .w(px(46.0))
                        .flex_shrink_0()
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(rgb(level_color))
                        .child(log.level.clone()),
                )
                .child(
                    div()
                        .px(px(5.0))
                        .py(px(1.0))
                        .flex_shrink_0()
                        .rounded(px(3.0))
                        .bg(rgb(theme.bg_active))
                        .text_size(px(10.0))
                        .text_color(rgb(theme.accent))
                        .child(log.source.clone()),
                )
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .text_color(rgb(theme.text_primary))
                        .child(log.message.clone()),
                );

            if let Some(ref detail_txt) = log.detail {
                if !detail_txt.trim().is_empty() && !detail_txt.starts_with("sftp_op:") {
                    let detail_owned = detail_txt.clone();
                    let title_owned = format!("日志明细 · {} ({})", log.source, log.timestamp);
                    let msg_owned = log.message.clone();
                    let accent = theme.accent;
                    let border = theme.border;
                    let bg_canvas = theme.bg_canvas;
                    let bg_active = theme.bg_active;
                    row = row.child(
                        div()
                            .id(("log-detail-btn", log.id as usize))
                            .px(px(8.0))
                            .py(px(2.0))
                            .flex_shrink_0()
                            .rounded(px(4.0))
                            .bg(rgb(bg_canvas))
                            .border_1()
                            .border_color(rgb(border))
                            .text_size(px(10.5))
                            .text_color(rgb(accent))
                            .cursor_pointer()
                            .hover(move |s| s.bg(rgb(bg_active)))
                            .on_mouse_down(
                                MouseButton::Left,
                                cx.listener(move |this, _ev, _window, cx| {
                                    let mut modal_rows = vec![("摘要".to_string(), msg_owned.clone())];
                                    for line in detail_owned.lines() {
                                        if let Some((k, v)) = line.split_once(": ") {
                                            modal_rows.push((k.trim().to_string(), v.trim().to_string()));
                                        } else if !line.trim().is_empty() {
                                            modal_rows.push((String::new(), line.to_string()));
                                        }
                                    }
                                    this.modal = crate::workspace::ActiveModal::OpsDetail {
                                        title: title_owned.clone(),
                                        rows: modal_rows,
                                    };
                                    cx.notify();
                                }),
                            )
                            .child("明细"),
                    );
                }
            }

            if let Some((op_id, undone)) = sftp_undo_info {
                if undone {
                    row = row.child(
                        div()
                            .px(px(7.0))
                            .py(px(2.0))
                            .flex_shrink_0()
                            .rounded(px(4.0))
                            .bg(rgb(theme.bg_canvas))
                            .text_size(px(10.5))
                            .text_color(rgb(theme.text_muted))
                            .child("已撤销"),
                    );
                } else {
                    let accent = theme.accent;
                    let border = theme.border;
                    let bg_canvas = theme.bg_canvas;
                    let bg_active = theme.bg_active;
                    row = row.child(
                        div()
                            .id(("log-sftp-undo", op_id as usize))
                            .px(px(8.0))
                            .py(px(2.0))
                            .flex_shrink_0()
                            .rounded(px(4.0))
                            .bg(rgb(bg_canvas))
                            .border_1()
                            .border_color(rgb(border))
                            .text_size(px(10.5))
                            .text_color(rgb(accent))
                            .cursor_pointer()
                            .hover(move |s| s.bg(rgb(bg_active)))
                            .on_mouse_down(
                                MouseButton::Left,
                                cx.listener(move |this, _ev, _window, cx| {
                                    this.undo_global_sftp_log(op_id, cx);
                                }),
                            )
                            .child("撤销"),
                    );
                }
            }

            rows = rows.child(row);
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
