use crate::icons::{
    ICON_BOX, ICON_CLOSE, ICON_COPY, ICON_LOGS, ICON_PALETTE, ICON_SERVER, ICON_SETTINGS,
    ICON_TERMINAL, icon,
};
use crate::workspace::{ActiveModal, HyperShellWorkspace, SessionKind, SettingsSection, parse_hex_color};
use gpui::{
    Context, Div, FontWeight, InteractiveElement, MouseButton, ParentElement,
    StatefulInteractiveElement, Styled, div, px, rgb, rgba,
};
use hypershell_core::{AppTheme, Locale, ThemeVariant, all_themes, db_path, t};
use hypershell_plugins::external_plugins_dir;

const HOST_COLORS: &[&str] = &[
    "#059669", "#0284c7", "#0891b2", "#7c3aed", "#db2777", "#f97316", "#ef4444",
];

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
                .bg(rgba(0x00000077))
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
        let nav_item = |id: &'static str, label: &'static str, target: SettingsSection, icon_path: &'static str| {
            let active = section == target;
            div()
                .id(id)
                .px(px(10.0))
                .py(px(7.0))
                .rounded(px(6.0))
                .flex()
                .items_center()
                .gap(px(8.0))
                .cursor_pointer()
                .bg(if active {
                    rgb(theme.bg_active)
                } else {
                    rgb(theme.bg_surface)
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

        let right_pane = match section {
            SettingsSection::General => div()
                .flex()
                .flex_col()
                .gap(px(14.0))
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
                                .child(div().text_xs().font_weight(FontWeight::MEDIUM).child("语言 / Language"))
                                .child(div().text_size(px(11.0)).text_color(rgb(theme.text_muted)).child("选择 HyperShell 的界面语言")),
                        )
                        .child(
                            div()
                                .id("set-lang-toggle")
                                .px(px(12.0))
                                .py(px(5.0))
                                .rounded(px(6.0))
                                .bg(rgb(theme.bg_canvas))
                                .border_1()
                                .border_color(rgb(theme.border))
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
                                }),
                        ),
                )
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
                                .child(div().text_xs().font_weight(FontWeight::MEDIUM).child("外观明暗切换"))
                                .child(div().text_size(px(11.0)).text_color(rgb(theme.text_muted)).child("快速在深色与浅色主题之间切换")),
                        )
                        .child(
                            div()
                                .id("set-darklight-btn")
                                .px(px(12.0))
                                .py(px(5.0))
                                .rounded(px(6.0))
                                .bg(rgb(theme.bg_canvas))
                                .border_1()
                                .border_color(rgb(theme.border))
                                .text_xs()
                                .cursor_pointer()
                                .on_mouse_down(
                                    MouseButton::Left,
                                    cx.listener(|this, _ev, _window, cx| {
                                        this.toggle_dark_light(cx);
                                    }),
                                )
                                .child(match theme.variant {
                                    ThemeVariant::Light => "浅色 (Light)",
                                    ThemeVariant::Dark => "深色 (Dark)",
                                }),
                        ),
                ),
            SettingsSection::Appearance => {
                let mut dark_grid = div().flex().flex_wrap().gap(px(8.0));
                let mut light_grid = div().flex().flex_wrap().gap(px(8.0));
                for (idx, item) in all_themes().iter().enumerate() {
                    let tid = item.id;
                    let selected = self.settings.theme == item.id;
                    let card = div()
                        .id(("theme-card", idx))
                        .w(px(176.0))
                        .px(px(10.0))
                        .py(px(8.0))
                        .rounded(px(6.0))
                        .border_1()
                        .border_color(rgb(if selected { theme.accent } else { theme.border }))
                        .bg(rgb(if selected { theme.bg_active } else { theme.bg_canvas }))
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
                                .w(px(12.0))
                                .h(px(12.0))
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
                div()
                    .flex()
                    .flex_col()
                    .gap(px(12.0))
                    .child(div().text_xs().text_color(rgb(theme.text_muted)).child("深色 / Dark"))
                    .child(dark_grid)
                    .child(div().text_xs().text_color(rgb(theme.text_muted)).child("浅色 / Light"))
                    .child(light_grid)
            }
            SettingsSection::Terminal => {
                let fs = self.settings.font_size;
                div()
                    .flex()
                    .flex_col()
                    .gap(px(12.0))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .justify_between()
                            .child(div().text_xs().child("字体大小 / Font Size"))
                            .child(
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
                            ),
                    )
                    .child(
                        div()
                            .text_xs()
                            .text_color(rgb(theme.text_muted))
                            .child("自动优先使用 Nerd Font（CaskaydiaMono Nerd Font Mono）+ Microsoft YaHei UI 中文字体回退。"),
                    )
            }
            SettingsSection::Plugins => {
                let mut list = div()
                    .id("plugins-scroll")
                    .flex_1()
                    .min_h_0()
                    .flex()
                    .flex_col()
                    .gap(px(6.0))
                    .overflow_y_scroll();

                for (idx, plugin) in self.plugins.iter().enumerate() {
                    let pid = plugin.id.clone();
                    let enabled = self.is_plugin_enabled(&plugin.id);
                    let run_plugin = plugin.clone();
                    let has_cmd = plugin.command.is_some();
                    list = list.child(
                        div()
                            .id(("plugin-row", idx))
                            .px(px(10.0))
                            .py(px(8.0))
                            .rounded(px(6.0))
                            .bg(rgb(theme.bg_canvas))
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
                                    .gap(px(6.0))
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
                                        div()
                                            .id(("plugin-toggle", idx))
                                            .px(px(9.0))
                                            .py(px(3.0))
                                            .rounded(px(4.0))
                                            .bg(rgb(if enabled { theme.accent } else { theme.bg_hover }))
                                            .text_size(px(11.0))
                                            .text_color(rgb(if enabled { 0xffffff } else { theme.text_muted }))
                                            .cursor_pointer()
                                            .on_mouse_down(
                                                MouseButton::Left,
                                                cx.listener(move |this, _ev, _window, cx| {
                                                    this.toggle_plugin(&pid, cx);
                                                }),
                                            )
                                            .child(if enabled { "已启用" } else { "已禁用" }),
                                    ),
                            ),
                    );
                }

                div()
                    .h_full()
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
            SettingsSection::Mcp => {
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
                                    .child(
                                        div()
                                            .w(px(8.0))
                                            .h(px(8.0))
                                            .rounded_full()
                                            .bg(rgb(if running { theme.success } else { theme.text_muted })),
                                    )
                                    .child(div().text_xs().font_weight(FontWeight::SEMIBOLD).child(
                                        if running {
                                            format!("{} · {url}", t(locale, "Running"))
                                        } else {
                                            t(locale, "Stopped").into()
                                        },
                                    )),
                            )
                            .child(
                                div()
                                    .id("mcp-toggle-btn")
                                    .px(px(10.0))
                                    .py(px(4.0))
                                    .rounded(px(5.0))
                                    .bg(rgb(if running { theme.danger } else { theme.accent }))
                                    .text_xs()
                                    .text_color(rgb(0xffffff))
                                    .cursor_pointer()
                                    .on_mouse_down(
                                        MouseButton::Left,
                                        cx.listener(|this, _ev, _window, cx| {
                                            this.toggle_mcp_server(cx);
                                        }),
                                    )
                                    .child(if running { t(locale, "Stop") } else { t(locale, "Start") }),
                            ),
                    )
                    .child(
                        div()
                            .p(px(10.0))
                            .rounded(px(6.0))
                            .bg(rgb(theme.bg_canvas))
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
                    .child(
                        div()
                            .text_size(px(11.0))
                            .text_color(rgb(theme.text_muted))
                            .child("无界面后台模式：hypershell-gpui.exe --mcp-only"),
                    )
            }
            SettingsSection::About => div()
                .flex()
                .flex_col()
                .gap(px(8.0))
                .text_xs()
                .child(
                    div()
                        .text_sm()
                        .font_weight(FontWeight::SEMIBOLD)
                        .child("HyperShell Native Rust + GPUI v0.4.0"),
                )
                .child(div().text_color(rgb(theme.text_secondary)).child(
                    "Open-source stack: gpui 0.2.2 · alacritty_terminal · portable-pty · russh · russh-sftp · rusqlite · axum · clap",
                ))
                .child(
                    div()
                        .text_color(rgb(theme.text_muted))
                        .child(format!("SQLite DB: {}", db_path().display())),
                ),
        };

        div()
            .w(px(620.0))
            .h(px(440.0))
            .rounded(px(10.0))
            .bg(rgb(theme.bg_surface))
            .border_1()
            .border_color(rgb(theme.border))
            .flex()
            .flex_col()
            .overflow_hidden()
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .child(
                div()
                    .h(px(42.0))
                    .px(px(16.0))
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
                            .child(t(locale, "Settings")),
                    )
                    .child(
                        div()
                            .id("close-settings")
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
            .child(
                div()
                    .flex_1()
                    .min_h_0()
                    .flex()
                    .flex_row()
                    .child(
                        div()
                            .w(px(156.0))
                            .p(px(10.0))
                            .border_r_1()
                            .border_color(rgb(theme.border))
                            .flex()
                            .flex_col()
                            .gap(px(4.0))
                            .child(nav_item("set-gen", "General", SettingsSection::General, ICON_SETTINGS))
                            .child(nav_item("set-term", "Terminal", SettingsSection::Terminal, ICON_TERMINAL))
                            .child(nav_item("set-app", "Appearance", SettingsSection::Appearance, ICON_PALETTE))
                            .child(nav_item("set-plugins", "Plugins", SettingsSection::Plugins, ICON_BOX))
                            .child(nav_item("set-mcp", "MCP", SettingsSection::Mcp, ICON_SERVER))
                            .child(nav_item("set-about", "About", SettingsSection::About, ICON_LOGS)),
                    )
                    .child(div().flex_1().min_h_0().overflow_hidden().p(px(16.0)).child(right_pane)),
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
}
