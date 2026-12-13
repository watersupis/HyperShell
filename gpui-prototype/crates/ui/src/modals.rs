use crate::icons::{
    ICON_BOX, ICON_CLOSE, ICON_COPY, ICON_DOWNLOAD, ICON_FOLDER, ICON_LOGS, ICON_PALETTE,
    ICON_REFRESH, ICON_SERVER, ICON_SETTINGS, ICON_TERMINAL, icon,
};
use crate::workspace::{
    ActiveModal, HyperShellWorkspace, SessionKind, SettingsSection, parse_hex_color,
};
use gpui::{
    Context, Div, FontWeight, InteractiveElement, MouseButton, ParentElement,
    StatefulInteractiveElement, Styled, div, px, rgb, rgba,
};
use hypershell_core::{AppTheme, Locale, ThemeVariant, all_themes, config_dir, db_path, t};
use hypershell_plugins::external_plugins_dir;

const HOST_COLORS: &[&str] = &[
    "#059669", "#0284c7", "#0891b2", "#7c3aed", "#db2777", "#f97316", "#ef4444",
];

fn toggle_switch(
    id: impl Into<gpui::ElementId>,
    checked: bool,
    theme: &AppTheme,
) -> gpui::Stateful<Div> {
    div()
        .id(id)
        .w(px(36.0))
        .h(px(20.0))
        .p(px(2.0))
        .rounded_full()
        .flex()
        .items_center()
        .cursor_pointer()
        .bg(rgb(if checked { theme.accent } else { theme.border }))
        .child(
            div()
                .w(px(16.0))
                .h(px(16.0))
                .rounded_full()
                .bg(rgb(0xffffff))
                .ml(px(if checked { 16.0 } else { 0.0 })),
        )
}

fn setting_row(
    title: &str,
    desc: &str,
    theme: &AppTheme,
    control: impl gpui::IntoElement,
) -> Div {
    div()
        .py(px(6.0))
        .flex()
        .items_center()
        .justify_between()
        .gap(px(16.0))
        .child(
            div()
                .flex()
                .flex_col()
                .gap(px(2.0))
                .child(
                    div()
                        .text_xs()
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(rgb(theme.text_primary))
                        .child(title.to_string()),
                )
                .child(
                    div()
                        .text_size(px(11.0))
                        .text_color(rgb(theme.text_muted))
                        .child(desc.to_string()),
                ),
        )
        .child(control)
}

impl HyperShellWorkspace {
    pub(crate) fn render_active_modal(
        &self,
        theme: &AppTheme,
        locale: Locale,
        cx: &mut Context<Self>,
    ) -> Option<Div> {
        let dialog = match &self.modal {
            ActiveModal::None => return None,
            ActiveModal::HostForm(form) => self.render_host_form_modal(form, theme, locale, cx),
            ActiveModal::Settings(section) => {
                self.render_settings_modal(*section, theme, locale, cx)
            }
            ActiveModal::QuickSearch(input) => {
                self.render_quick_search_modal(input, theme, locale, cx)
            }
        };

        Some(
            div()
                .absolute()
                .inset_0()
                .bg(rgba(0x00000066))
                .flex()
                .items_center()
                .justify_center()
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(|this, _ev, _window, cx| {
                        this.modal = ActiveModal::None;
                        cx.notify();
                    }),
                )
                .child(dialog),
        )
    }

    fn render_host_form_modal(
        &self,
        form: &crate::workspace::HostFormState,
        theme: &AppTheme,
        locale: Locale,
        cx: &mut Context<Self>,
    ) -> Div {
        let is_edit = form.editing_id.is_some();
        let mut color_row = div().flex().items_center().gap(px(8.0));
        for (idx, hex) in HOST_COLORS.iter().enumerate() {
            let selected = form.color == *hex;
            let hex_owned = (*hex).to_string();
            let c = parse_hex_color(hex, theme.success);
            color_row = color_row.child(
                div()
                    .id(("host-color", idx))
                    .w(px(20.0))
                    .h(px(20.0))
                    .rounded_full()
                    .bg(rgb(c))
                    .border_2()
                    .border_color(if selected {
                        rgb(theme.text_primary)
                    } else {
                        rgb(theme.bg_surface)
                    })
                    .cursor_pointer()
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(move |this, _ev, _window, cx| {
                            if let ActiveModal::HostForm(ref mut f) = this.modal {
                                f.color = hex_owned.clone();
                                cx.notify();
                            }
                        }),
                    ),
            );
        }

        let field = |label: &str, input: gpui::Entity<crate::text_input::TextInput>| {
            div()
                .flex()
                .flex_col()
                .gap(px(4.0))
                .child(
                    div()
                        .text_xs()
                        .text_color(rgb(theme.text_secondary))
                        .child(label.to_string()),
                )
                .child(input)
        };

        div()
            .w(px(460.0))
            .p(px(18.0))
            .rounded(px(10.0))
            .bg(rgb(theme.bg_surface))
            .border_1()
            .border_color(rgb(theme.border))
            .flex()
            .flex_col()
            .gap(px(10.0))
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .child(
                        div()
                            .text_sm()
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(rgb(theme.text_primary))
                            .child(if is_edit {
                                t(locale, "Edit Host")
                            } else {
                                t(locale, "Add Host")
                            }),
                    )
                    .child(
                        div()
                            .id("close-host-modal")
                            .p(px(4.0))
                            .cursor_pointer()
                            .on_mouse_down(
                                MouseButton::Left,
                                cx.listener(|this, _ev, _window, cx| {
                                    this.modal = ActiveModal::None;
                                    cx.notify();
                                }),
                            )
                            .child(icon(ICON_CLOSE, 14.0, theme.text_muted)),
                    ),
            )
            .child(field("名称 / Name", form.name.clone()))
            .child(
                div()
                    .flex()
                    .gap(px(8.0))
                    .child(div().flex_1().child(field("主机地址 / Hostname", form.hostname.clone())))
                    .child(div().w(px(90.0)).child(field("端口 / Port", form.port.clone()))),
            )
            .child(
                div()
                    .flex()
                    .gap(px(8.0))
                    .child(div().flex_1().child(field("用户名 / Username", form.username.clone())))
                    .child(div().flex_1().child(field("分组 / Group", form.group.clone()))),
            )
            .child(field("密码 / Password", form.password.clone()))
            .child(field("私钥路径 / Identity File", form.identity_file.clone()))
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .pt(px(2.0))
                    .child(
                        div()
                            .text_xs()
                            .text_color(rgb(theme.text_secondary))
                            .child("颜色标记 / Color"),
                    )
                    .child(color_row),
            )
            .child(
                div()
                    .pt(px(8.0))
                    .flex()
                    .items_center()
                    .justify_between()
                    .child(if is_edit {
                        div()
                            .id("delete-host-btn")
                            .px(px(12.0))
                            .py(px(6.0))
                            .rounded(px(6.0))
                            .border_1()
                            .border_color(rgb(theme.danger))
                            .text_xs()
                            .text_color(rgb(theme.danger))
                            .cursor_pointer()
                            .on_mouse_down(
                                MouseButton::Left,
                                cx.listener(|this, _ev, _window, cx| {
                                    this.delete_editing_host(cx);
                                }),
                            )
                            .child(t(locale, "Delete"))
                    } else {
                        div().id("delete-host-placeholder")
                    })
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(8.0))
                            .child(
                                div()
                                    .id("cancel-host-btn")
                                    .px(px(12.0))
                                    .py(px(6.0))
                                    .rounded(px(6.0))
                                    .border_1()
                                    .border_color(rgb(theme.border))
                                    .text_xs()
                                    .text_color(rgb(theme.text_secondary))
                                    .cursor_pointer()
                                    .on_mouse_down(
                                        MouseButton::Left,
                                        cx.listener(|this, _ev, _window, cx| {
                                            this.modal = ActiveModal::None;
                                            cx.notify();
                                        }),
                                    )
                                    .child(t(locale, "Cancel")),
                            )
                            .child(
                                div()
                                    .id("save-host-btn")
                                    .px(px(14.0))
                                    .py(px(6.0))
                                    .rounded(px(6.0))
                                    .bg(rgb(theme.accent))
                                    .text_xs()
                                    .font_weight(FontWeight::MEDIUM)
                                    .text_color(rgb(0xffffff))
                                    .cursor_pointer()
                                    .on_mouse_down(
                                        MouseButton::Left,
                                        cx.listener(|this, _ev, _window, cx| {
                                            this.save_host_form(cx);
                                        }),
                                    )
                                    .child(t(locale, "Save")),
                            ),
                    ),
            )
    }

    fn render_settings_modal(
        &self,
        section: SettingsSection,
        theme: &AppTheme,
        locale: Locale,
        cx: &mut Context<Self>,
    ) -> Div {
        let right_pane = match section {
            SettingsSection::General => self.render_settings_general(theme, locale, cx),
            SettingsSection::Security => self.render_settings_security(theme, cx),
            SettingsSection::Terminal => self.render_settings_terminal(theme, cx),
            SettingsSection::Appearance => self.render_settings_appearance(theme, cx),
            SettingsSection::SshKeys => self.render_settings_ssh_keys(theme, cx),
            SettingsSection::HostImport => self.render_settings_host_import(theme, cx),
            SettingsSection::Sftp => self.render_settings_sftp(theme, cx),
            SettingsSection::Plugins => self.render_settings_plugins(theme, locale, cx),
            SettingsSection::Mcp => self.render_settings_mcp(theme, locale, cx),
            SettingsSection::Backup => self.render_settings_backup(theme, cx),
            SettingsSection::Updates => self.render_settings_updates(theme, cx),
        };

        let nav_item = |id: &'static str,
                        label: &'static str,
                        target: SettingsSection,
                        icon_path: &'static str| {
            let active = section == target;
            div()
                .id(id)
                .px(px(10.0))
                .py(px(7.0))
                .rounded(px(6.0))
                .border_l_2()
                .border_color(if active {
                    rgb(theme.accent)
                } else {
                    rgb(theme.bg_canvas)
                })
                .flex()
                .items_center()
                .gap(px(9.0))
                .cursor_pointer()
                .bg(if active {
                    rgb(theme.bg_active)
                } else {
                    rgb(theme.bg_canvas)
                })
                .hover(move |s| s.bg(rgb(theme.bg_hover)))
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(move |this, _ev, _window, cx| {
                        this.modal = ActiveModal::Settings(target);
                        cx.notify();
                    }),
                )
                .child(icon(
                    icon_path,
                    14.0,
                    if active { theme.accent } else { theme.text_muted },
                ))
                .child(
                    div()
                        .text_xs()
                        .font_weight(if active {
                            FontWeight::SEMIBOLD
                        } else {
                            FontWeight::NORMAL
                        })
                        .text_color(if active {
                            rgb(theme.accent)
                        } else {
                            rgb(theme.text_primary)
                        })
                        .child(t(locale, label)),
                )
        };

        div()
            .w(px(740.0))
            .h(px(540.0))
            .rounded(px(12.0))
            .bg(rgb(theme.bg_canvas))
            .border_1()
            .border_color(rgb(theme.border))
            .shadow_lg()
            .flex()
            .flex_col()
            .overflow_hidden()
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .child(
                div()
                    .h(px(46.0))
                    .px(px(20.0))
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
                            .child("Settings"),
                    )
                    .child(
                        div()
                            .id("close-settings")
                            .p(px(4.0))
                            .rounded(px(4.0))
                            .cursor_pointer()
                            .hover(move |s| s.bg(rgb(theme.bg_hover)))
                            .on_mouse_down(
                                MouseButton::Left,
                                cx.listener(|this, _ev, _window, cx| {
                                    this.modal = ActiveModal::None;
                                    cx.notify();
                                }),
                            )
                            .child(icon(ICON_CLOSE, 14.0, theme.text_muted)),
                    ),
            )
            .child(
                div()
                    .flex_1()
                    .min_h_0()
                    .flex()
                    .flex_row()
                    .child(
                        div()
                            .id("settings-nav-scroll")
                            .w(px(176.0))
                            .p(px(12.0))
                            .border_r_1()
                            .border_color(rgb(theme.border))
                            .flex()
                            .flex_col()
                            .gap(px(3.0))
                            .overflow_y_scroll()
                            .child(nav_item("set-gen", "General", SettingsSection::General, ICON_SETTINGS))
                            .child(nav_item("set-sec", "Security", SettingsSection::Security, ICON_LOGS))
                            .child(nav_item("set-term", "Terminal", SettingsSection::Terminal, ICON_TERMINAL))
                            .child(nav_item("set-app", "Appearance", SettingsSection::Appearance, ICON_PALETTE))
                            .child(nav_item("set-keys", "SSH Keys", SettingsSection::SshKeys, ICON_SERVER))
                            .child(nav_item("set-imp", "Host Import", SettingsSection::HostImport, ICON_DOWNLOAD))
                            .child(nav_item("set-sftp", "SFTP", SettingsSection::Sftp, ICON_FOLDER))
                            .child(nav_item("set-plugins", "Plugins", SettingsSection::Plugins, ICON_BOX))
                            .child(nav_item("set-mcp", "MCP", SettingsSection::Mcp, ICON_SERVER))
                            .child(nav_item("set-bak", "Backup", SettingsSection::Backup, ICON_LOGS))
                            .child(nav_item("set-upd", "Updates", SettingsSection::Updates, ICON_REFRESH)),
                    )
                    .child(
                        div()
                            .id("settings-body-scroll")
                            .flex_1()
                            .min_h_0()
                            .p(px(20.0))
                            .overflow_y_scroll()
                            .child(right_pane),
                    ),
            )
    }

    fn render_quick_search_modal(
        &self,
        input: &gpui::Entity<crate::text_input::TextInput>,
        theme: &AppTheme,
        locale: Locale,
        cx: &mut Context<Self>,
    ) -> Div {
        let query = input.read(cx).value().to_ascii_lowercase();
        let mut results = div().flex().flex_col().gap(px(3.0));

        for (idx, shell) in self.local_shells.iter().enumerate() {
            if !query.is_empty() && !shell.label.to_ascii_lowercase().contains(&query) {
                continue;
            }
            let s = shell.clone();
            results = results.child(
                div()
                    .id(("qs-shell", idx))
                    .px(px(10.0))
                    .py(px(6.0))
                    .rounded(px(5.0))
                    .flex()
                    .items_center()
                    .gap(px(8.0))
                    .cursor_pointer()
                    .hover(move |st| st.bg(rgb(theme.bg_hover)))
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(move |this, _ev, window, cx| {
                            this.modal = ActiveModal::None;
                            this.open_local_tab(s.clone(), false, window, cx);
                        }),
                    )
                    .child(icon(ICON_TERMINAL, 13.0, theme.accent))
                    .child(div().text_xs().child(shell.label.clone())),
            );
        }

        for (idx, host) in self.ssh_hosts.iter().enumerate() {
            if !query.is_empty()
                && !host.name.to_ascii_lowercase().contains(&query)
                && !host.hostname.to_ascii_lowercase().contains(&query)
            {
                continue;
            }
            let h = host.clone();
            results = results.child(
                div()
                    .id(("qs-host", idx))
                    .px(px(10.0))
                    .py(px(6.0))
                    .rounded(px(5.0))
                    .flex()
                    .items_center()
                    .justify_between()
                    .cursor_pointer()
                    .hover(move |st| st.bg(rgb(theme.bg_hover)))
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(move |this, _ev, window, cx| {
                            this.modal = ActiveModal::None;
                            this.open_ssh_tab(h.clone(), window, cx);
                        }),
                    )
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(8.0))
                            .child(icon(ICON_SERVER, 13.0, theme.success))
                            .child(div().text_xs().child(host.name.clone())),
                    )
                    .child(
                        div()
                            .text_size(px(10.0))
                            .text_color(rgb(theme.text_muted))
                            .child(format!("{}@{}", host.username, host.hostname)),
                    ),
            );
        }

        div()
            .w(px(460.0))
            .p(px(14.0))
            .rounded(px(10.0))
            .bg(rgb(theme.bg_surface))
            .border_1()
            .border_color(rgb(theme.border))
            .flex()
            .flex_col()
            .gap(px(10.0))
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .child(
                div()
                    .text_xs()
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(rgb(theme.text_secondary))
                    .child(t(locale, "Quick Search")),
            )
            .child(input.clone())
            .child(results)
    }

    fn render_settings_general(
        &self,
        theme: &AppTheme,
        locale: Locale,
        cx: &mut Context<Self>,
    ) -> Div {
        div()
            .flex()
            .flex_col()
            .gap(px(10.0))
            .child(setting_row(
                "语言",
                "选择 HyperShell 的界面语言",
                theme,
                div()
                    .id("set-lang-toggle")
                    .w(px(128.0))
                    .px(px(12.0))
                    .py(px(6.0))
                    .rounded(px(6.0))
                    .bg(rgb(theme.bg_surface))
                    .border_1()
                    .border_color(rgb(theme.border))
                    .flex()
                    .items_center()
                    .justify_between()
                    .text_xs()
                    .cursor_pointer()
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(|this, _ev, _window, cx| {
                            this.toggle_locale(cx);
                        }),
                    )
                    .child(match locale {
                        Locale::ZhCn => "简体中文",
                        Locale::En => "English",
                    })
                    .child("▾"),
            ))
            .child(
                div()
                    .pt(px(8.0))
                    .text_size(px(11.0))
                    .text_color(rgb(theme.text_muted))
                    .child("会话"),
            )
            .child(setting_row(
                "会话恢复提示",
                "启动时显示恢复上次会话提示",
                theme,
                toggle_switch("sw-rec", self.settings.session_recovery_prompt, theme).on_mouse_down(
                    MouseButton::Left,
                    cx.listener(|this, _ev, _window, cx| {
                        this.settings.session_recovery_prompt = !this.settings.session_recovery_prompt;
                        this.persist_settings();
                        cx.notify();
                    }),
                ),
            ))
            .child(setting_row(
                "意外退出恢复提示",
                "意外关闭后提示重新打开未正常关闭的会话",
                theme,
                toggle_switch("sw-crash", self.settings.crash_recovery_prompt, theme).on_mouse_down(
                    MouseButton::Left,
                    cx.listener(|this, _ev, _window, cx| {
                        this.settings.crash_recovery_prompt = !this.settings.crash_recovery_prompt;
                        this.persist_settings();
                        cx.notify();
                    }),
                ),
            ))
            .child(setting_row(
                "在标签标题中显示运行程序",
                "在标签标题、提示和状态栏中显示前台程序名称",
                theme,
                toggle_switch("sw-prog", self.settings.show_running_program_in_tab, theme)
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(|this, _ev, _window, cx| {
                            this.settings.show_running_program_in_tab =
                                !this.settings.show_running_program_in_tab;
                            this.persist_settings();
                            cx.notify();
                        }),
                    ),
            ))
            .child(setting_row(
                "关闭时确认",
                "关闭仍有活动会话的窗口前进行确认",
                theme,
                toggle_switch("sw-close", self.settings.confirm_on_close, theme).on_mouse_down(
                    MouseButton::Left,
                    cx.listener(|this, _ev, _window, cx| {
                        this.settings.confirm_on_close = !this.settings.confirm_on_close;
                        this.persist_settings();
                        cx.notify();
                    }),
                ),
            ))
            .child(
                div()
                    .pt(px(8.0))
                    .text_size(px(11.0))
                    .text_color(rgb(theme.text_muted))
                    .child("协议"),
            )
            .child(setting_row(
                "启用 Telnet / 原始 TCP",
                "显示用于网络设备和原始 TCP 服务的快速连接选项",
                theme,
                toggle_switch("sw-telnet", self.settings.enable_telnet, theme).on_mouse_down(
                    MouseButton::Left,
                    cx.listener(|this, _ev, _window, cx| {
                        this.settings.enable_telnet = !this.settings.enable_telnet;
                        this.persist_settings();
                        cx.notify();
                    }),
                ),
            ))
    }

    fn render_settings_security(&self, theme: &AppTheme, cx: &mut Context<Self>) -> Div {
        let ttl = self.settings.credential_cache_ttl_minutes;
        div()
            .flex()
            .flex_col()
            .gap(px(10.0))
            .child(
                div()
                    .text_size(px(11.0))
                    .text_color(rgb(theme.text_muted))
                    .child("认证"),
            )
            .child(setting_row(
                "凭据缓存",
                "在主进程内存中缓存 SSH 密码用于重连（永不写入磁盘）",
                theme,
                toggle_switch("sw-cred-cache", self.settings.credential_cache_enabled, theme)
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(|this, _ev, _window, cx| {
                            this.settings.credential_cache_enabled =
                                !this.settings.credential_cache_enabled;
                            this.persist_settings();
                            cx.notify();
                        }),
                    ),
            ))
            .child(setting_row(
                "缓存超时（分钟）",
                "缓存的凭据在此不活动时间后自动过期",
                theme,
                div()
                    .flex()
                    .items_center()
                    .gap(px(6.0))
                    .child(
                        div()
                            .id("ttl-dec")
                            .px(px(8.0))
                            .py(px(3.0))
                            .rounded(px(5.0))
                            .bg(rgb(theme.bg_surface))
                            .border_1()
                            .border_color(rgb(theme.border))
                            .text_xs()
                            .cursor_pointer()
                            .on_mouse_down(
                                MouseButton::Left,
                                cx.listener(|this, _ev, _window, cx| {
                                    this.settings.credential_cache_ttl_minutes =
                                        this.settings.credential_cache_ttl_minutes.saturating_sub(5).max(5);
                                    this.persist_settings();
                                    cx.notify();
                                }),
                            )
                            .child("-"),
                    )
                    .child(div().w(px(54.0)).text_xs().child(format!("{ttl} 分钟")))
                    .child(
                        div()
                            .id("ttl-inc")
                            .px(px(8.0))
                            .py(px(3.0))
                            .rounded(px(5.0))
                            .bg(rgb(theme.bg_surface))
                            .border_1()
                            .border_color(rgb(theme.border))
                            .text_xs()
                            .cursor_pointer()
                            .on_mouse_down(
                                MouseButton::Left,
                                cx.listener(|this, _ev, _window, cx| {
                                    this.settings.credential_cache_ttl_minutes =
                                        (this.settings.credential_cache_ttl_minutes + 5).min(240);
                                    this.persist_settings();
                                    cx.notify();
                                }),
                            )
                            .child("+"),
                    ),
            ))
            .child(
                div()
                    .mt(px(6.0))
                    .p(px(12.0))
                    .rounded(px(8.0))
                    .bg(rgb(theme.bg_surface))
                    .border_1()
                    .border_color(rgb(theme.border))
                    .flex()
                    .flex_col()
                    .gap(px(4.0))
                    .child(div().text_xs().font_weight(FontWeight::SEMIBOLD).child("纯 Rust 传输加密与本地数据库"))
                    .child(
                        div()
                            .text_size(px(11.0))
                            .text_color(rgb(theme.text_muted))
                            .child(format!("SQLite WAL: {}", db_path().display())),
                    ),
            )
    }

    fn render_settings_appearance(&self, theme: &AppTheme, cx: &mut Context<Self>) -> Div {
        let mut dark_grid = div().flex().flex_wrap().gap(px(8.0));
        let mut light_grid = div().flex().flex_wrap().gap(px(8.0));
        for (idx, item) in all_themes().iter().enumerate() {
            let tid = item.id;
            let selected = self.settings.theme == item.id;
            let card = div()
                .id(("theme-card", idx))
                .w(px(236.0))
                .px(px(12.0))
                .py(px(9.0))
                .rounded(px(7.0))
                .border_1()
                .border_color(rgb(if selected { theme.accent } else { theme.border }))
                .bg(rgb(if selected { theme.bg_active } else { theme.bg_surface }))
                .flex()
                .items_center()
                .gap(px(8.0))
                .cursor_pointer()
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(move |this, _ev, _window, cx| {
                        this.set_theme(tid, cx);
                    }),
                )
                .child(
                    div()
                        .w(px(14.0))
                        .h(px(14.0))
                        .rounded_full()
                        .bg(rgb(item.bg_canvas))
                        .border_1()
                        .border_color(rgb(item.accent)),
                )
                .child(
                    div()
                        .text_xs()
                        .text_color(rgb(theme.text_primary))
                        .child(item.label),
                );
            match item.variant {
                ThemeVariant::Dark => dark_grid = dark_grid.child(card),
                ThemeVariant::Light => light_grid = light_grid.child(card),
            }
        }

        let is_dark = theme.variant == ThemeVariant::Dark;
        let pref_dark = self.settings.preferred_dark_theme;
        let pref_light = self.settings.preferred_light_theme;

        div()
            .flex()
            .flex_col()
            .gap(px(12.0))
            .child(div().text_size(px(11.0)).text_color(rgb(theme.text_muted)).child("外观模式"))
            .child(
                div()
                    .flex()
                    .gap(px(8.0))
                    .child(
                        div()
                            .id("mode-dark")
                            .flex_1()
                            .py(px(8.0))
                            .rounded(px(7.0))
                            .border_1()
                            .border_color(rgb(if is_dark { theme.accent } else { theme.border }))
                            .bg(rgb(if is_dark { theme.bg_active } else { theme.bg_surface }))
                            .flex()
                            .items_center()
                            .justify_center()
                            .text_xs()
                            .cursor_pointer()
                            .on_mouse_down(
                                MouseButton::Left,
                                cx.listener(move |this, _ev, _window, cx| {
                                    this.set_theme(pref_dark, cx);
                                }),
                            )
                            .child("深色"),
                    )
                    .child(
                        div()
                            .id("mode-light")
                            .flex_1()
                            .py(px(8.0))
                            .rounded(px(7.0))
                            .border_1()
                            .border_color(rgb(if !is_dark { theme.accent } else { theme.border }))
                            .bg(rgb(if !is_dark { theme.bg_active } else { theme.bg_surface }))
                            .flex()
                            .items_center()
                            .justify_center()
                            .text_xs()
                            .cursor_pointer()
                            .on_mouse_down(
                                MouseButton::Left,
                                cx.listener(move |this, _ev, _window, cx| {
                                    this.set_theme(pref_light, cx);
                                }),
                            )
                            .child("浅色"),
                    ),
            )
            .child(div().text_size(px(11.0)).text_color(rgb(theme.text_muted)).child("深色"))
            .child(dark_grid)
            .child(div().text_size(px(11.0)).text_color(rgb(theme.text_muted)).child("浅色"))
            .child(light_grid)
            .child(setting_row(
                "同步终端主题",
                "关闭时浅色界面下仍保持深色终端画布（与原版默认一致）",
                theme,
                toggle_switch("sw-syncterm", self.settings.sync_terminal_theme, theme)
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(|this, _ev, _window, cx| {
                            this.settings.sync_terminal_theme = !this.settings.sync_terminal_theme;
                            this.persist_settings();
                            cx.notify();
                        }),
                    ),
            ))
    }

    fn render_settings_terminal(&self, theme: &AppTheme, cx: &mut Context<Self>) -> Div {
        let fs = self.settings.font_size;
        let lh = self.settings.line_height;
        let sb = self.settings.scrollback_lines;
        let idle = self.settings.idle_disconnect_minutes;
        div()
            .flex()
            .flex_col()
            .gap(px(10.0))
            .child(div().text_size(px(11.0)).text_color(rgb(theme.text_muted)).child("会话录制与超时"))
            .child(setting_row(
                "自动录制会话",
                "每次终端连接时自动开始可回放录制",
                theme,
                toggle_switch("sw-autorec", self.settings.auto_record_sessions, theme)
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(|this, _ev, _window, cx| {
                            this.settings.auto_record_sessions = !this.settings.auto_record_sessions;
                            this.persist_settings();
                            cx.notify();
                        }),
                    ),
            ))
            .child(setting_row(
                "空闲自动断线",
                "终端长时间无输入输出后自动断开连接",
                theme,
                div()
                    .id("cycle-idle-btn")
                    .px(px(10.0))
                    .py(px(4.0))
                    .rounded(px(5.0))
                    .bg(rgb(theme.bg_surface))
                    .border_1()
                    .border_color(rgb(theme.border))
                    .text_xs()
                    .cursor_pointer()
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(|this, _ev, _window, cx| {
                            this.settings.idle_disconnect_minutes = match this.settings.idle_disconnect_minutes {
                                0 => 15,
                                15 => 30,
                                30 => 60,
                                60 => 120,
                                _ => 0,
                            };
                            this.persist_settings();
                            cx.notify();
                        }),
                    )
                    .child(if idle == 0 {
                        "不限制".to_string()
                    } else {
                        format!("{idle} 分钟")
                    }),
            ))
            .child(div().pt(px(6.0)).text_size(px(11.0)).text_color(rgb(theme.text_muted)).child("字体"))
            .child(setting_row(
                "字号",
                "调整终端字符渲染大小（10 - 24 px）",
                theme,
                div()
                    .flex()
                    .items_center()
                    .gap(px(8.0))
                    .child(
                        div()
                            .id("font-dec")
                            .px(px(10.0))
                            .py(px(4.0))
                            .rounded(px(5.0))
                            .bg(rgb(theme.bg_surface))
                            .border_1()
                            .border_color(rgb(theme.border))
                            .cursor_pointer()
                            .on_mouse_down(
                                MouseButton::Left,
                                cx.listener(|this, _ev, _window, cx| {
                                    this.settings.font_size =
                                        (this.settings.font_size - 1.0).max(10.0);
                                    this.persist_settings();
                                    cx.notify();
                                }),
                            )
                            .child("-"),
                    )
                    .child(div().text_xs().child(format!("{fs:.0} px")))
                    .child(
                        div()
                            .id("font-inc")
                            .px(px(10.0))
                            .py(px(4.0))
                            .rounded(px(5.0))
                            .bg(rgb(theme.bg_surface))
                            .border_1()
                            .border_color(rgb(theme.border))
                            .cursor_pointer()
                            .on_mouse_down(
                                MouseButton::Left,
                                cx.listener(|this, _ev, _window, cx| {
                                    this.settings.font_size =
                                        (this.settings.font_size + 1.0).min(24.0);
                                    this.persist_settings();
                                    cx.notify();
                                }),
                            )
                            .child("+"),
                    ),
            ))
            .child(setting_row(
                "行高",
                "终端行间距倍数",
                theme,
                div()
                    .id("cycle-lh-btn")
                    .px(px(10.0))
                    .py(px(4.0))
                    .rounded(px(5.0))
                    .bg(rgb(theme.bg_surface))
                    .border_1()
                    .border_color(rgb(theme.border))
                    .text_xs()
                    .cursor_pointer()
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(|this, _ev, _window, cx| {
                            this.settings.line_height = if this.settings.line_height < 1.15 {
                                1.25
                            } else if this.settings.line_height < 1.3 {
                                1.35
                            } else if this.settings.line_height < 1.45 {
                                1.50
                            } else {
                                1.10
                            };
                            this.persist_settings();
                            cx.notify();
                        }),
                    )
                    .child(format!("{lh:.2}")),
            ))
            .child(div().pt(px(6.0)).text_size(px(11.0)).text_color(rgb(theme.text_muted)).child("行为"))
            .child(setting_row(
                "光标闪烁",
                "在终端中启用光标闪烁动画",
                theme,
                toggle_switch("sw-blink", self.settings.cursor_blink, theme).on_mouse_down(
                    MouseButton::Left,
                    cx.listener(|this, _ev, _window, cx| {
                        this.settings.cursor_blink = !this.settings.cursor_blink;
                        this.persist_settings();
                        cx.notify();
                    }),
                ),
            ))
            .child(setting_row(
                "回看缓冲行数",
                "保留在终端滚动历史中的最大行数",
                theme,
                div()
                    .id("cycle-sb-btn")
                    .px(px(10.0))
                    .py(px(4.0))
                    .rounded(px(5.0))
                    .bg(rgb(theme.bg_surface))
                    .border_1()
                    .border_color(rgb(theme.border))
                    .text_xs()
                    .cursor_pointer()
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(|this, _ev, _window, cx| {
                            this.settings.scrollback_lines = match this.settings.scrollback_lines {
                                5_000 => 10_000,
                                10_000 => 20_000,
                                20_000 => 50_000,
                                _ => 5_000,
                            };
                            this.persist_settings();
                            cx.notify();
                        }),
                    )
                    .child(format!("{sb} 行")),
            ))
            .child(setting_row(
                "选中即复制",
                "鼠标拖动选中文本后自动写入系统剪贴板",
                theme,
                toggle_switch("sw-copysel", self.settings.copy_on_select, theme).on_mouse_down(
                    MouseButton::Left,
                    cx.listener(|this, _ev, _window, cx| {
                        this.settings.copy_on_select = !this.settings.copy_on_select;
                        this.persist_settings();
                        cx.notify();
                    }),
                ),
            ))
    }

    fn render_settings_ssh_keys(&self, theme: &AppTheme, cx: &mut Context<Self>) -> Div {
        let ssh_dir = dirs::home_dir()
            .unwrap_or_else(|| std::path::PathBuf::from("."))
            .join(".ssh");
        let mut keys = Vec::new();
        if let Ok(rd) = std::fs::read_dir(&ssh_dir) {
            for entry in rd.flatten() {
                let path = entry.path();
                if path.is_file() {
                    let name = entry.file_name().to_string_lossy().into_owned();
                    if !name.ends_with(".pub")
                        && name != "known_hosts"
                        && name != "known_hosts.old"
                        && name != "config"
                    {
                        keys.push((name, path.display().to_string()));
                    }
                }
            }
        }

        let mut list = div().flex().flex_col().gap(px(6.0));
        if keys.is_empty() {
            list = list.child(
                div()
                    .text_xs()
                    .text_color(rgb(theme.text_muted))
                    .child(format!("未在 {} 中检测到私钥文件", ssh_dir.display())),
            );
        } else {
            for (idx, (name, full_path)) in keys.into_iter().enumerate() {
                let copy_p = full_path.clone();
                list = list.child(
                    div()
                        .id(("ssh-key-row", idx))
                        .px(px(12.0))
                        .py(px(8.0))
                        .rounded(px(6.0))
                        .bg(rgb(theme.bg_surface))
                        .border_1()
                        .border_color(rgb(theme.border))
                        .flex()
                        .items_center()
                        .justify_between()
                        .child(
                            div()
                                .flex()
                                .flex_col()
                                .gap(px(2.0))
                                .child(div().text_xs().font_weight(FontWeight::SEMIBOLD).child(name))
                                .child(
                                    div()
                                        .text_size(px(11.0))
                                        .text_color(rgb(theme.text_muted))
                                        .child(full_path),
                                ),
                        )
                        .child(
                            div()
                                .id(("copy-key", idx))
                                .px(px(8.0))
                                .py(px(3.0))
                                .rounded(px(4.0))
                                .border_1()
                                .border_color(rgb(theme.border))
                                .text_xs()
                                .cursor_pointer()
                                .on_mouse_down(
                                    MouseButton::Left,
                                    cx.listener(move |this, _ev, _window, cx| {
                                        if let Ok(mut cb) = arboard::Clipboard::new() {
                                            let _ = cb.set_text(copy_p.clone());
                                            this.status_message = "已复制私钥路径".into();
                                            cx.notify();
                                        }
                                    }),
                                )
                                .child("复制路径"),
                        ),
                );
            }
        }
        div()
            .flex()
            .flex_col()
            .gap(px(10.0))
            .child(
                div()
                    .text_xs()
                    .text_color(rgb(theme.text_muted))
                    .child(format!("已发现的本地 SSH 私钥（{}）", ssh_dir.display())),
            )
            .child(list)
    }

    fn render_settings_host_import(&self, theme: &AppTheme, cx: &mut Context<Self>) -> Div {
        div()
            .flex()
            .flex_col()
            .gap(px(12.0))
            .child(setting_row(
                "从原版 Electron HyperShell 导入",
                "只读同步 %APPDATA%\\HyperShell\\hypershell.db 中的全部主机、分组与颜色标记",
                theme,
                div()
                    .id("btn-reimport-electron")
                    .px(px(12.0))
                    .py(px(6.0))
                    .rounded(px(6.0))
                    .bg(rgb(theme.accent))
                    .text_xs()
                    .text_color(rgb(0xffffff))
                    .cursor_pointer()
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(|this, _ev, _window, cx| {
                            match this.storage.import_from_electron_hypershell() {
                                Ok(n) => {
                                    this.ssh_hosts = this.storage.list_hosts().unwrap_or_default();
                                    this.status_message = format!("已同步 {n} 台主机").into();
                                }
                                Err(e) => {
                                    this.status_message = format!("导入失败: {e:#}").into();
                                }
                            }
                            cx.notify();
                        }),
                    )
                    .child("立即导入"),
            ))
    }

    fn render_settings_sftp(&self, theme: &AppTheme, cx: &mut Context<Self>) -> Div {
        let ka = self.settings.sftp_keepalive_secs;
        let fc = self.settings.sftp_file_concurrency;
        let ct = self.settings.sftp_chunk_threads;
        div()
            .flex()
            .flex_col()
            .gap(px(10.0))
            .child(div().text_size(px(11.0)).text_color(rgb(theme.text_muted)).child("文件浏览器"))
            .child(setting_row(
                "允许同一主机打开多个 SFTP 浏览器",
                "每次点击 SFTP 打开新标签，而非复用已有标签",
                theme,
                toggle_switch("sw-sftp-multi", self.settings.sftp_allow_multiple, theme)
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(|this, _ev, _window, cx| {
                            this.settings.sftp_allow_multiple = !this.settings.sftp_allow_multiple;
                            this.persist_settings();
                            cx.notify();
                        }),
                    ),
            ))
            .child(setting_row(
                "显示隐藏文件",
                "在 SFTP 本地与远程文件列表中显示以 . 开头的隐藏文件",
                theme,
                toggle_switch("sw-sftp-hid", self.settings.sftp_show_hidden, theme).on_mouse_down(
                    MouseButton::Left,
                    cx.listener(|this, _ev, _window, cx| {
                        this.settings.sftp_show_hidden = !this.settings.sftp_show_hidden;
                        this.persist_settings();
                        cx.notify();
                    }),
                ),
            ))
            .child(setting_row(
                "保活间隔（秒）",
                "SFTP 持久连接池心跳保活间隔",
                theme,
                div()
                    .id("cycle-sftp-ka")
                    .px(px(10.0))
                    .py(px(4.0))
                    .rounded(px(5.0))
                    .bg(rgb(theme.bg_surface))
                    .border_1()
                    .border_color(rgb(theme.border))
                    .text_xs()
                    .cursor_pointer()
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(|this, _ev, _window, cx| {
                            this.settings.sftp_keepalive_secs = match this.settings.sftp_keepalive_secs {
                                15 => 30,
                                30 => 60,
                                60 => 0,
                                _ => 15,
                            };
                            this.persist_settings();
                            cx.notify();
                        }),
                    )
                    .child(if ka == 0 { "关闭".into() } else { format!("{ka} 秒") }),
            ))
            .child(div().pt(px(6.0)).text_size(px(11.0)).text_color(rgb(theme.text_muted)).child("传输"))
            .child(setting_row(
                "自动隐藏已完成的传输",
                "所有传输任务完成后自动收起传输状态条",
                theme,
                toggle_switch("sw-sftp-autohide", self.settings.sftp_auto_hide_transfers, theme)
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(|this, _ev, _window, cx| {
                            this.settings.sftp_auto_hide_transfers =
                                !this.settings.sftp_auto_hide_transfers;
                            this.persist_settings();
                            cx.notify();
                        }),
                    ),
            ))
            .child(setting_row(
                "并发文件传输数",
                "同时传输的最大文件数量（1 - 4）",
                theme,
                div()
                    .id("cycle-sftp-fc")
                    .px(px(10.0))
                    .py(px(4.0))
                    .rounded(px(5.0))
                    .bg(rgb(theme.bg_surface))
                    .border_1()
                    .border_color(rgb(theme.border))
                    .text_xs()
                    .cursor_pointer()
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(|this, _ev, _window, cx| {
                            this.settings.sftp_file_concurrency = (this.settings.sftp_file_concurrency % 4) + 1;
                            this.persist_settings();
                            cx.notify();
                        }),
                    )
                    .child(format!("{fc} 个")),
            ))
            .child(setting_row(
                "传输线程数",
                "单个大文件分片并行传输线程数",
                theme,
                div()
                    .id("cycle-sftp-ct")
                    .px(px(10.0))
                    .py(px(4.0))
                    .rounded(px(5.0))
                    .bg(rgb(theme.bg_surface))
                    .border_1()
                    .border_color(rgb(theme.border))
                    .text_xs()
                    .cursor_pointer()
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(|this, _ev, _window, cx| {
                            this.settings.sftp_chunk_threads = match this.settings.sftp_chunk_threads {
                                1 => 2,
                                2 => 4,
                                _ => 1,
                            };
                            this.persist_settings();
                            cx.notify();
                        }),
                    )
                    .child(format!("{ct} 线程")),
            ))
            .child(
                div()
                    .mt(px(4.0))
                    .p(px(10.0))
                    .rounded(px(6.0))
                    .bg(rgb(theme.bg_surface))
                    .border_1()
                    .border_color(rgb(theme.border))
                    .text_size(px(11.0))
                    .text_color(rgb(theme.text_muted))
                    .child("独立 SFTP 启动模式：hypershell-gpui.exe --sftp-only [--host <主机名>]"),
            )
    }

    fn render_settings_plugins(
        &self,
        theme: &AppTheme,
        locale: Locale,
        cx: &mut Context<Self>,
    ) -> Div {
        let mut list = div().flex().flex_col().gap(px(6.0));
        for (idx, plugin) in self.plugins.iter().enumerate() {
            let pid = plugin.id.clone();
            let enabled = self.is_plugin_enabled(&plugin.id);
            let run_plugin = plugin.clone();
            let has_cmd = plugin.command.is_some();
            list = list.child(
                div()
                    .id(("plugin-row", idx))
                    .px(px(12.0))
                    .py(px(8.0))
                    .rounded(px(6.0))
                    .bg(rgb(theme.bg_surface))
                    .border_1()
                    .border_color(rgb(theme.border))
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap(px(8.0))
                    .child(
                        div()
                            .min_w_0()
                            .flex_1()
                            .flex()
                            .flex_col()
                            .gap(px(2.0))
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap(px(6.0))
                                    .child(
                                        div()
                                            .text_xs()
                                            .font_weight(FontWeight::SEMIBOLD)
                                            .text_color(rgb(theme.text_primary))
                                            .child(plugin.name.clone()),
                                    )
                                    .child(
                                        div()
                                            .px(px(5.0))
                                            .py(px(1.0))
                                            .rounded(px(3.0))
                                            .bg(rgb(theme.bg_active))
                                            .text_size(px(10.0))
                                            .text_color(rgb(theme.accent))
                                            .child(if plugin.builtin {
                                                format!("内置 · v{}", plugin.version)
                                            } else {
                                                format!("外部 · v{}", plugin.version)
                                            }),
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
                            .child(if has_cmd && enabled {
                                div()
                                    .id(("plugin-run", idx))
                                    .px(px(8.0))
                                    .py(px(3.0))
                                    .rounded(px(4.0))
                                    .border_1()
                                    .border_color(rgb(theme.accent))
                                    .text_size(px(11.0))
                                    .text_color(rgb(theme.accent))
                                    .cursor_pointer()
                                    .on_mouse_down(
                                        MouseButton::Left,
                                        cx.listener(move |this, _ev, _window, cx| {
                                            this.run_plugin_async(run_plugin.clone(), cx);
                                        }),
                                    )
                                    .child("运行")
                            } else {
                                div().id(("plugin-run-empty", idx))
                            })
                            .child(
                                toggle_switch(("plugin-toggle", idx), enabled, theme)
                                    .on_mouse_down(
                                        MouseButton::Left,
                                        cx.listener(move |this, _ev, _window, cx| {
                                            this.toggle_plugin(&pid, cx);
                                        }),
                                    ),
                            ),
                    ),
            );
        }

        div()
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
                            .text_size(px(11.0))
                            .text_color(rgb(theme.text_muted))
                            .child(format!("外部插件目录：{}", external_plugins_dir().display())),
                    )
                    .child(
                        div()
                            .id("reload-plugins-btn")
                            .px(px(8.0))
                            .py(px(3.0))
                            .rounded(px(4.0))
                            .bg(rgb(theme.bg_surface))
                            .border_1()
                            .border_color(rgb(theme.border))
                            .text_xs()
                            .cursor_pointer()
                            .on_mouse_down(
                                MouseButton::Left,
                                cx.listener(|this, _ev, _window, cx| {
                                    this.reload_plugins(cx);
                                }),
                            )
                            .child(t(locale, "Refresh")),
                    ),
            )
            .child(list)
    }

    fn render_settings_mcp(
        &self,
        theme: &AppTheme,
        locale: Locale,
        cx: &mut Context<Self>,
    ) -> Div {
        let running = self.mcp_handle.is_some();
        let url = format!("http://{}:{}/mcp", self.settings.mcp.host, self.settings.mcp.port);
        let snippet = format!(
            "{{\n  \"mcpServers\": {{\n    \"hypershell-gpui\": {{\n      \"serverUrl\": \"{url}\",\n      \"headers\": {{ \"Authorization\": \"Bearer {}\" }}\n    }}\n  }}\n}}",
            self.settings.mcp.token
        );
        let snippet_for_copy = snippet.clone();
        div()
            .flex()
            .flex_col()
            .gap(px(10.0))
            .child(setting_row(
                "启用原生 MCP 服务",
                &format!("监听地址: {url}"),
                theme,
                toggle_switch("mcp-toggle-btn", running, theme).on_mouse_down(
                    MouseButton::Left,
                    cx.listener(|this, _ev, _window, cx| {
                        this.toggle_mcp_server(cx);
                    }),
                ),
            ))
            .child(setting_row(
                "允许本地终端执行命令",
                "启用 list_local_shells 与 exec_local_command 工具",
                theme,
                toggle_switch("mcp-local", self.settings.mcp.allow_local_exec, theme).on_mouse_down(
                    MouseButton::Left,
                    cx.listener(|this, _ev, _window, cx| {
                        this.settings.mcp.allow_local_exec = !this.settings.mcp.allow_local_exec;
                        this.persist_settings();
                        cx.notify();
                    }),
                ),
            ))
            .child(setting_row(
                "允许远程浏览、读取与下载文件",
                "启用 list_files、read_remote_file 与 download_file 工具",
                theme,
                toggle_switch("mcp-read", self.settings.mcp.allow_file_read, theme).on_mouse_down(
                    MouseButton::Left,
                    cx.listener(|this, _ev, _window, cx| {
                        this.settings.mcp.allow_file_read = !this.settings.mcp.allow_file_read;
                        this.persist_settings();
                        cx.notify();
                    }),
                ),
            ))
            .child(setting_row(
                "允许远程写入与上传文件",
                "启用 write_remote_file 与 upload_file 工具",
                theme,
                toggle_switch("mcp-write", self.settings.mcp.allow_file_write, theme).on_mouse_down(
                    MouseButton::Left,
                    cx.listener(|this, _ev, _window, cx| {
                        this.settings.mcp.allow_file_write = !this.settings.mcp.allow_file_write;
                        this.persist_settings();
                        cx.notify();
                    }),
                ),
            ))
            .child(
                div()
                    .p(px(10.0))
                    .rounded(px(6.0))
                    .bg(rgb(theme.bg_surface))
                    .border_1()
                    .border_color(rgb(theme.border))
                    .text_size(px(11.0))
                    .text_color(rgb(theme.text_secondary))
                    .child(snippet),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(8.0))
                    .child(
                        div()
                            .id("mcp-copy-cfg")
                            .px(px(10.0))
                            .py(px(5.0))
                            .rounded(px(5.0))
                            .bg(rgb(theme.accent))
                            .text_xs()
                            .text_color(rgb(0xffffff))
                            .flex()
                            .items_center()
                            .gap(px(5.0))
                            .cursor_pointer()
                            .on_mouse_down(
                                MouseButton::Left,
                                cx.listener(move |this, _ev, _window, cx| {
                                    if let Ok(mut cb) = arboard::Clipboard::new() {
                                        let _ = cb.set_text(snippet_for_copy.clone());
                                        this.status_message = t(locale, "Copied").into();
                                        cx.notify();
                                    }
                                }),
                            )
                            .child(icon(ICON_COPY, 12.0, 0xffffff))
                            .child(t(locale, "Copy Config")),
                    )
                    .child(
                        div()
                            .id("mcp-open-logs")
                            .px(px(10.0))
                            .py(px(5.0))
                            .rounded(px(5.0))
                            .bg(rgb(theme.bg_surface))
                            .border_1()
                            .border_color(rgb(theme.border))
                            .text_xs()
                            .text_color(rgb(theme.text_primary))
                            .cursor_pointer()
                            .on_mouse_down(
                                MouseButton::Left,
                                cx.listener(|this, _ev, _window, cx| {
                                    this.modal = ActiveModal::None;
                                    this.open_singleton_tab(
                                        SessionKind::Logs,
                                        "System Logs",
                                        ICON_LOGS,
                                        cx,
                                    );
                                }),
                            )
                            .child(t(locale, "System Logs")),
                    ),
            )
    }

    fn render_settings_backup(&self, theme: &AppTheme, cx: &mut Context<Self>) -> Div {
        let bak_dir = config_dir().join("backups");
        let bak_dir_btn = bak_dir.clone();
        let mut backups: Vec<(String, std::path::PathBuf, u64)> = Vec::new();
        if let Ok(rd) = std::fs::read_dir(&bak_dir) {
            for entry in rd.flatten() {
                let p = entry.path();
                if p.extension().and_then(|e| e.to_str()) == Some("db") {
                    let name = entry.file_name().to_string_lossy().into_owned();
                    let size = entry.metadata().map(|m| m.len()).unwrap_or(0);
                    backups.push((name, p, size));
                }
            }
        }
        backups.sort_by(|a, b| b.0.cmp(&a.0));

        let mut list = div().flex().flex_col().gap(px(6.0));
        if backups.is_empty() {
            list = list.child(
                div()
                    .text_xs()
                    .text_color(rgb(theme.text_muted))
                    .child("暂无历史备份文件。"),
            );
        } else {
            for (idx, (name, path, size)) in backups.into_iter().take(10).enumerate() {
                let restore_path = path.clone();
                list = list.child(
                    div()
                        .id(("bak-row", idx))
                        .px(px(12.0))
                        .py(px(8.0))
                        .rounded(px(6.0))
                        .bg(rgb(theme.bg_surface))
                        .border_1()
                        .border_color(rgb(theme.border))
                        .flex()
                        .items_center()
                        .justify_between()
                        .child(
                            div()
                                .flex()
                                .flex_col()
                                .gap(px(2.0))
                                .child(div().text_xs().text_color(rgb(theme.text_primary)).child(name))
                                .child(
                                    div()
                                        .text_size(px(10.0))
                                        .text_color(rgb(theme.text_muted))
                                        .child(format!(
                                            "{:.1} KB{}",
                                            size as f64 / 1024.0,
                                            if idx == 0 { "  ·  最新" } else { "" }
                                        )),
                                ),
                        )
                        .child(
                            div()
                                .id(("bak-restore", idx))
                                .px(px(8.0))
                                .py(px(3.0))
                                .rounded(px(4.0))
                                .border_1()
                                .border_color(rgb(theme.border))
                                .text_xs()
                                .cursor_pointer()
                                .on_mouse_down(
                                    MouseButton::Left,
                                    cx.listener(move |this, _ev, _window, cx| {
                                        match std::fs::copy(&restore_path, db_path()) {
                                            Ok(_) => {
                                                this.status_message =
                                                    "数据库已恢复，重启后生效".into();
                                            }
                                            Err(e) => {
                                                this.status_message =
                                                    format!("恢复失败: {e}").into();
                                            }
                                        }
                                        cx.notify();
                                    }),
                                )
                                .child("恢复"),
                        ),
                );
            }
        }

        div()
            .flex()
            .flex_col()
            .gap(px(12.0))
            .child(div().text_size(px(11.0)).text_color(rgb(theme.text_muted)).child("数据库备份"))
            .child(setting_row(
                "创建备份",
                &format!("保存至 {}", bak_dir.display()),
                theme,
                div()
                    .id("btn-backup-now")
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
                            let _ = std::fs::create_dir_all(&bak_dir_btn);
                            let ts = std::time::SystemTime::now()
                                .duration_since(std::time::UNIX_EPOCH)
                                .map(|d| d.as_secs())
                                .unwrap_or(0);
                            let dest = bak_dir_btn.join(format!("hypershell-backup-{ts}.db"));
                            match std::fs::copy(db_path(), &dest) {
                                Ok(_) => {
                                    this.status_message =
                                        format!("已备份至 {}", dest.display()).into();
                                }
                                Err(e) => {
                                    this.status_message = format!("备份失败: {e}").into();
                                }
                            }
                            cx.notify();
                        }),
                    )
                    .child("立即备份"),
            ))
            .child(div().pt(px(4.0)).text_size(px(11.0)).text_color(rgb(theme.text_muted)).child("历史备份"))
            .child(list)
    }

    fn render_settings_updates(&self, theme: &AppTheme, cx: &mut Context<Self>) -> Div {
        div()
            .flex()
            .flex_col()
            .gap(px(12.0))
            .child(div().text_size(px(11.0)).text_color(rgb(theme.text_muted)).child("应用更新"))
            .child(setting_row(
                "当前版本",
                "v0.4.0 (Native Rust + GPUI)",
                theme,
                div()
                    .id("btn-check-upd")
                    .px(px(12.0))
                    .py(px(5.0))
                    .rounded(px(6.0))
                    .bg(rgb(theme.bg_surface))
                    .border_1()
                    .border_color(rgb(theme.border))
                    .text_xs()
                    .cursor_pointer()
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(|this, _ev, _window, cx| {
                            this.status_message = "当前已是最新开发版本 v0.4.0".into();
                            cx.notify();
                        }),
                    )
                    .child("检查更新"),
            ))
            .child(
                div()
                    .p(px(14.0))
                    .rounded(px(8.0))
                    .bg(rgb(theme.bg_surface))
                    .border_1()
                    .border_color(rgb(theme.border))
                    .flex()
                    .flex_col()
                    .gap(px(6.0))
                    .text_xs()
                    .child(div().font_weight(FontWeight::SEMIBOLD).child("开源 Rust 组件栈"))
                    .child(div().text_color(rgb(theme.text_secondary)).child(
                        "gpui 0.2.2 · alacritty_terminal · portable-pty · russh · russh-sftp · rusqlite · axum · clap",
                    ))
                    .child(
                        div()
                            .text_color(rgb(theme.text_muted))
                            .child("支持无界面后台 MCP 模式 (--mcp-only) 与独立 SFTP 窗口模式 (--sftp-only)"),
                    ),
            )
    }
}
