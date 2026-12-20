use crate::icons::{
    ICON_CHEVRON_DOWN, ICON_CHEVRON_RIGHT, ICON_CLOSE, ICON_CMD, ICON_COPY, ICON_DOWNLOAD,
    ICON_FOLDER, ICON_LOGS, ICON_PALETTE, ICON_PLUS, ICON_POWERSHELL, ICON_REFRESH, ICON_RESTORE,
    ICON_SERVER, ICON_SETTINGS, ICON_TERMINAL, ICON_UPLOAD, ICON_WSL, icon,
};
use crate::scrollbar::render_v_scrollbar;
use crate::workspace::{
    ActiveModal, HyperShellWorkspace, SessionKind, SettingsSection, parse_hex_color,
};
use gpui::{
    AppContext, Context, Div, FontWeight, InteractiveElement, MouseButton, ParentElement,
    PathPromptOptions, StatefulInteractiveElement, Styled, div, px, rgb, rgba,
};
use hypershell_core::{AppTheme, Locale, ThemeVariant, all_themes, config_dir, db_path, t};

const HOST_COLORS: &[&str] = &[
    "#ef4444", "#f97316", "#eab308", "#22c55e", "#0284c7", "#3b82f6", "#8b5cf6", "#ec4899",
];

fn checkbox_box(checked: bool, theme: &AppTheme) -> Div {
    div()
        .w(px(16.0))
        .h(px(16.0))
        .rounded(px(4.0))
        .bg(rgb(if checked { theme.accent } else { theme.bg_canvas }))
        .border_1()
        .border_color(rgb(if checked { theme.accent } else { theme.border }))
        .flex()
        .items_center()
        .justify_center()
        .text_size(px(11.0))
        .font_weight(FontWeight::BOLD)
        .text_color(rgb(0xffffff))
        .child(if checked { "✓" } else { "" })
}

fn scan_ssh_key_files() -> Vec<String> {
    let mut keys = Vec::new();
    if let Some(ssh_dir) = dirs::home_dir().map(|h| h.join(".ssh")) {
        if let Ok(rd) = std::fs::read_dir(&ssh_dir) {
            for entry in rd.flatten() {
                let p = entry.path();
                if p.is_file() {
                    let name = p
                        .file_name()
                        .map(|n| n.to_string_lossy().to_string())
                        .unwrap_or_default();
                    if !name.ends_with(".pub")
                        && name != "known_hosts"
                        && name != "known_hosts.old"
                        && name != "config"
                        && name != "authorized_keys"
                    {
                        keys.push(p.display().to_string());
                    }
                }
            }
        }
    }
    keys.sort();
    keys
}

fn mask_secret_token(tok: &str) -> String {
    let chars: Vec<char> = tok.chars().collect();
    if chars.len() <= 12 {
        return "•".repeat(chars.len().max(8));
    }
    let head: String = chars[..6].iter().collect();
    let tail: String = chars[chars.len() - 4..].iter().collect();
    format!("{head}••••••••••••••{tail}")
}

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

#[allow(dead_code)]
fn dropdown_btn(
    id: impl Into<gpui::ElementId>,
    label: impl Into<String>,
    theme: &AppTheme,
) -> gpui::Stateful<Div> {
    let bg_hover = theme.bg_hover;
    div()
        .id(id)
        .w(px(140.0))
        .h(px(28.0))
        .px(px(10.0))
        .rounded(px(6.0))
        .bg(rgb(theme.bg_surface))
        .border_1()
        .border_color(rgb(theme.border))
        .flex()
        .items_center()
        .justify_between()
        .gap(px(6.0))
        .text_xs()
        .text_color(rgb(theme.text_primary))
        .cursor_pointer()
        .hover(move |s| s.bg(rgb(bg_hover)))
        .child(
            div()
                .min_w_0()
                .flex_1()
                .whitespace_nowrap()
                .overflow_hidden()
                .text_ellipsis()
                .child(label.into()),
        )
        .child(icon(ICON_CHEVRON_DOWN, 12.0, theme.text_muted))
}

fn stepper_box<F1, F2>(
    id_dec: impl Into<gpui::ElementId>,
    id_inc: impl Into<gpui::ElementId>,
    value_text: impl Into<String>,
    theme: &AppTheme,
    on_dec: F1,
    on_inc: F2,
) -> Div
where
    F1: Fn(&gpui::MouseDownEvent, &mut gpui::Window, &mut gpui::App) + 'static,
    F2: Fn(&gpui::MouseDownEvent, &mut gpui::Window, &mut gpui::App) + 'static,
{
    let bg_hover = theme.bg_hover;
    div()
        .w(px(140.0))
        .h(px(28.0))
        .rounded(px(6.0))
        .bg(rgb(theme.bg_surface))
        .border_1()
        .border_color(rgb(theme.border))
        .flex()
        .items_center()
        .overflow_hidden()
        .child(
            div()
                .id(id_dec)
                .w(px(30.0))
                .h_full()
                .border_r_1()
                .border_color(rgb(theme.border))
                .flex()
                .items_center()
                .justify_center()
                .text_xs()
                .text_color(rgb(theme.text_primary))
                .cursor_pointer()
                .hover(move |s| s.bg(rgb(bg_hover)))
                .on_mouse_down(MouseButton::Left, on_dec)
                .child("-"),
        )
        .child(
            div()
                .flex_1()
                .min_w_0()
                .flex()
                .items_center()
                .justify_center()
                .whitespace_nowrap()
                .overflow_hidden()
                .text_ellipsis()
                .text_xs()
                .text_color(rgb(theme.text_primary))
                .child(value_text.into()),
        )
        .child(
            div()
                .id(id_inc)
                .w(px(30.0))
                .h_full()
                .border_l_1()
                .border_color(rgb(theme.border))
                .flex()
                .items_center()
                .justify_center()
                .text_xs()
                .text_color(rgb(theme.text_primary))
                .cursor_pointer()
                .hover(move |s| s.bg(rgb(bg_hover)))
                .on_mouse_down(MouseButton::Left, on_inc)
                .child("+"),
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
    fn render_select_dropdown<T, F>(
        &self,
        id: &'static str,
        current_value: T,
        options: Vec<(T, &'static str)>,
        theme: &AppTheme,
        cx: &mut Context<Self>,
        on_select: F,
    ) -> Div
    where
        T: Copy + PartialEq + 'static,
        F: Fn(&mut Self, T, &mut Context<Self>) + Clone + 'static,
    {
        let is_open = self.open_dropdown_id == Some(id);
        let current_label = options
            .iter()
            .find(|(v, _)| *v == current_value)
            .map(|(_, l)| *l)
            .unwrap_or("—");
        let theme_c = *theme;

        let trigger = div()
            .id(id)
            .w(px(140.0))
            .h(px(28.0))
            .px(px(10.0))
            .rounded(px(6.0))
            .bg(rgb(theme_c.bg_surface))
            .border_1()
            .border_color(rgb(if is_open { theme_c.accent } else { theme_c.border }))
            .flex()
            .items_center()
            .justify_between()
            .gap(px(6.0))
            .text_xs()
            .text_color(rgb(theme_c.text_primary))
            .cursor_pointer()
            .hover(move |s| s.bg(rgb(theme_c.bg_hover)))
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(move |this, _ev, _w, cx| {
                    cx.stop_propagation();
                    if this.open_dropdown_id == Some(id) {
                        this.open_dropdown_id = None;
                    } else {
                        this.open_dropdown_id = Some(id);
                    }
                    cx.notify();
                }),
            )
            .child(
                div()
                    .min_w_0()
                    .flex_1()
                    .whitespace_nowrap()
                    .overflow_hidden()
                    .text_ellipsis()
                    .child(current_label),
            )
            .child(icon(ICON_CHEVRON_DOWN, 12.0, theme_c.text_muted));

        let mut wrapper = div().relative().w(px(140.0)).child(trigger);

        if is_open {
            let mut menu = div()
                .absolute()
                .top(px(30.0))
                .left_0()
                .w(px(140.0))
                .rounded(px(4.0))
                .overflow_hidden()
                .bg(rgb(theme_c.bg_surface))
                .border_1()
                .border_color(rgb(theme_c.border))
                .shadow_md()
                .flex()
                .flex_col()
                .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation());

            for (idx, (val, lbl)) in options.into_iter().enumerate() {
                let selected = val == current_value;
                let cb = on_select.clone();
                menu = menu.child(
                    div()
                        .id((id, idx))
                        .w_full()
                        .px(px(10.0))
                        .py(px(6.0))
                        .bg(rgb(if selected {
                            theme_c.accent
                        } else {
                            theme_c.bg_surface
                        }))
                        .text_xs()
                        .text_color(rgb(if selected {
                            0xffffff
                        } else {
                            theme_c.text_primary
                        }))
                        .cursor_pointer()
                        .hover(move |s| {
                            if selected {
                                s
                            } else {
                                s.bg(rgb(theme_c.bg_hover))
                            }
                        })
                        .on_mouse_down(
                            MouseButton::Left,
                            cx.listener(move |this, _ev, _w, cx| {
                                cx.stop_propagation();
                                this.open_dropdown_id = None;
                                cb(this, val, cx);
                            }),
                        )
                        .child(lbl),
                );
            }

            wrapper = wrapper.child(gpui::deferred(menu).with_priority(10));
        }

        wrapper
    }

    pub(crate) fn render_active_modal(
        &self,
        theme: &AppTheme,
        locale: Locale,
        cx: &mut Context<Self>,
    ) -> Option<Div> {
        let dialog = match &self.modal {
            ActiveModal::None => return None,
            ActiveModal::HostForm(form) => self.render_host_form_modal(form, theme, locale, cx),
            ActiveModal::LocalProfileForm(form) => {
                self.render_local_profile_modal(form, theme, locale, cx)
            }
            ActiveModal::HostProperties(host_id) => {
                self.render_host_properties_modal(host_id, theme, cx)
            }
            ActiveModal::ConnectionHistory(host_id) => {
                self.render_connection_history_modal(host_id.as_deref(), theme, cx)
            }
            ActiveModal::SftpRename {
                is_remote,
                old_path,
                input,
                ..
            } => self.render_sftp_rename_modal(*is_remote, old_path, input, theme, cx),
            ActiveModal::SftpRemoteProps {
                entry,
                pending_mode,
                ..
            } => self.render_sftp_remote_props_modal(entry, *pending_mode, theme, cx),
            ActiveModal::SftpDeleteConfirm {
                tab_id,
                is_remote,
                items,
            } => self.render_sftp_delete_confirm_modal(*tab_id, *is_remote, items, theme, cx),
            ActiveModal::SftpConflict {
                direction,
                target_dir,
                conflicts,
                decide_each,
                ..
            } => self.render_sftp_conflict_modal(*direction, target_dir, conflicts, *decide_each, theme, cx),
            ActiveModal::Settings(section) => {
                self.render_settings_modal(*section, theme, locale, cx)
            }
            ActiveModal::QuickSearch { input, selected_idx } => {
                self.render_quick_search_modal(input, *selected_idx, theme, locale, cx)
            }
            ActiveModal::Workspaces(name_input) => {
                self.render_workspaces_modal(name_input, theme, cx)
            }
            ActiveModal::Recordings(preview) => {
                self.render_recordings_modal(preview, theme, cx)
            }
            ActiveModal::OpsDetail { title, rows } => {
                self.render_ops_detail_modal(title, rows, theme, cx)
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
        let host_name_val = form.name.read(cx).value().to_string();
        let title_str = if is_edit {
            if host_name_val.trim().is_empty() {
                "编辑主机".to_string()
            } else {
                format!("编辑主机: {host_name_val}")
            }
        } else {
            "新建主机".to_string()
        };

        let field = |label: &str, input: gpui::Entity<crate::text_input::TextInput>| {
            div()
                .flex()
                .flex_col()
                .gap(px(5.0))
                .child(
                    div()
                        .text_xs()
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(rgb(theme.text_primary))
                        .child(label.to_string()),
                )
                .child(input)
        };

        let section_label = |title: &str| {
            div()
                .pt(px(6.0))
                .pb(px(2.0))
                .text_size(px(11.0))
                .font_weight(FontWeight::MEDIUM)
                .text_color(rgb(theme.text_muted))
                .child(title.to_string())
        };

        // Available SSH keys for dropdown
        let mut scanned_keys = scan_ssh_key_files();
        let cur_key = form.identity_file.read(cx).value().trim().to_string();
        if !cur_key.is_empty() && !scanned_keys.contains(&cur_key) {
            scanned_keys.insert(0, cur_key.clone());
        }
        let mut key_items: Vec<(String, String)> =
            vec![(String::new(), "不使用已保存密钥".to_string())];
        for k in scanned_keys {
            key_items.push((k.clone(), k));
        }

        let auth_method = form.auth_method.clone();
        let auth_method_label = match auth_method.as_str() {
            "password" => "密码",
            "agent" => "SSH Agent",
            _ => "密钥文件",
        };
        let cur_key_label = if cur_key.is_empty() {
            "不使用已保存密钥".to_string()
        } else {
            cur_key.clone()
        };
        let id_input_for_browse = form.identity_file.clone();
        let key_dd_open = self.open_dropdown_id == Some("host-ssh-key-dd");
        let method_dd_open = self.open_dropdown_id == Some("host-auth-method-dd");

        // Tags chips
        let mut tags_area = div().flex().flex_wrap().gap(px(6.0));
        if self.settings.host_tags_catalog.is_empty() && form.tags.is_empty() {
            tags_area = tags_area.child(
                div()
                    .w_full()
                    .px(px(10.0))
                    .py(px(8.0))
                    .rounded(px(6.0))
                    .bg(rgb(theme.bg_canvas))
                    .border_1()
                    .border_color(rgb(theme.border))
                    .text_xs()
                    .text_color(rgb(theme.text_muted))
                    .child("尚未定义标签。使用“管理标签”创建可重复使用的标签。"),
            );
        } else {
            let mut all_tags = self.settings.host_tags_catalog.clone();
            for t_tag in &form.tags {
                if !all_tags.contains(t_tag) {
                    all_tags.push(t_tag.clone());
                }
            }
            for (idx, tag_name) in all_tags.into_iter().enumerate() {
                let active = form.tags.contains(&tag_name);
                let tn = tag_name.clone();
                tags_area = tags_area.child(
                    div()
                        .id(("host-tag-chip", idx))
                        .px(px(8.0))
                        .py(px(3.0))
                        .rounded(px(4.0))
                        .bg(rgb(if active { theme.bg_active } else { theme.bg_canvas }))
                        .border_1()
                        .border_color(rgb(if active { theme.accent } else { theme.border }))
                        .text_xs()
                        .text_color(rgb(if active { theme.accent } else { theme.text_secondary }))
                        .cursor_pointer()
                        .on_mouse_down(
                            MouseButton::Left,
                            cx.listener(move |this, _ev, _w, cx| {
                                if let ActiveModal::HostForm(ref mut f) = this.modal {
                                    if let Some(pos) = f.tags.iter().position(|x| x == &tn) {
                                        f.tags.remove(pos);
                                    } else {
                                        f.tags.push(tn.clone());
                                    }
                                    cx.notify();
                                }
                            }),
                        )
                        .child(tag_name),
                );
            }
        }

        // Env vars section
        let mut env_body = div().flex().flex_col().gap(px(6.0));
        if form.env_expanded {
            env_body = env_body.child(
                div()
                    .text_size(px(11.0))
                    .text_color(rgb(theme.text_muted))
                    .child("打开此主机的 SSH 终端会话时应用这些变量。"),
            );
            if form.env_vars.is_empty() {
                env_body = env_body.child(
                    div()
                        .text_size(px(11.0))
                        .text_color(rgb(theme.text_muted))
                        .child("尚未配置变量。"),
                );
            } else {
                for (idx, (k_ent, v_ent)) in form.env_vars.iter().enumerate() {
                    env_body = env_body.child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(6.0))
                            .child(div().flex_1().child(k_ent.clone()))
                            .child(div().flex_1().child(v_ent.clone()))
                            .child(
                                div()
                                    .id(("host-env-del", idx))
                                    .w(px(26.0))
                                    .h(px(26.0))
                                    .rounded(px(5.0))
                                    .border_1()
                                    .border_color(rgb(theme.border))
                                    .flex()
                                    .items_center()
                                    .justify_center()
                                    .cursor_pointer()
                                    .on_mouse_down(
                                        MouseButton::Left,
                                        cx.listener(move |this, _ev, _w, cx| {
                                            if let ActiveModal::HostForm(ref mut f) = this.modal {
                                                if idx < f.env_vars.len() {
                                                    f.env_vars.remove(idx);
                                                    cx.notify();
                                                }
                                            }
                                        }),
                                    )
                                    .child(icon(ICON_CLOSE, 11.0, theme.text_muted)),
                            ),
                    );
                }
            }
            env_body = env_body.child(
                div().flex().child(
                    div()
                        .id("host-env-add")
                        .px(px(10.0))
                        .py(px(4.0))
                        .rounded(px(5.0))
                        .bg(rgb(theme.bg_canvas))
                        .border_1()
                        .border_color(rgb(theme.border))
                        .text_xs()
                        .text_color(rgb(theme.text_primary))
                        .cursor_pointer()
                        .hover(move |s| s.bg(rgb(theme.bg_hover)))
                        .on_mouse_down(
                            MouseButton::Left,
                            cx.listener(|this, _ev, _w, cx| {
                                let k = cx.new(|cx| crate::text_input::TextInput::new("KEY", cx));
                                let v = cx.new(|cx| crate::text_input::TextInput::new("VALUE", cx));
                                if let ActiveModal::HostForm(ref mut f) = this.modal {
                                    f.env_vars.push((k, v));
                                    cx.notify();
                                }
                            }),
                        )
                        .child("添加变量"),
                ),
            );
        }

        let mut scroll_body = div()
            .id("host-form-scroll")
            .flex_1()
            .min_h_0()
            .overflow_y_scroll()
            .px(px(20.0))
            .py(px(12.0))
            .flex()
            .flex_col()
            .gap(px(10.0))
            // === 连接 ===
            .child(section_label("连接"))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(5.0))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .justify_between()
                            .child(
                                div()
                                    .text_xs()
                                    .font_weight(FontWeight::MEDIUM)
                                    .text_color(rgb(theme.text_primary))
                                    .child("配置"),
                            )
                            .child(
                                div()
                                    .id("host-manage-profile-btn")
                                    .px(px(8.0))
                                    .py(px(3.0))
                                    .rounded(px(5.0))
                                    .bg(rgb(theme.bg_canvas))
                                    .border_1()
                                    .border_color(rgb(theme.border))
                                    .text_size(px(11.0))
                                    .text_color(rgb(theme.text_secondary))
                                    .cursor_pointer()
                                    .on_mouse_down(
                                        MouseButton::Left,
                                        cx.listener(|this, _ev, _w, cx| {
                                            this.push_toast(
                                                crate::toast::ToastLevel::Info,
                                                "主机配置",
                                                "当前主机直接使用下方独立参数配置",
                                                cx,
                                            );
                                        }),
                                    )
                                    .child("管理配置"),
                            ),
                    )
                    .child(
                        div()
                            .h(px(32.0))
                            .px(px(10.0))
                            .rounded(px(6.0))
                            .bg(rgb(theme.bg_canvas))
                            .border_1()
                            .border_color(rgb(theme.border))
                            .flex()
                            .items_center()
                            .justify_between()
                            .text_xs()
                            .text_color(rgb(theme.text_primary))
                            .child("不使用配置")
                            .child(icon(ICON_CHEVRON_DOWN, 12.0, theme.text_muted)),
                    ),
            )
            .child(field("名称", form.name.clone()))
            .child(field("主机名", form.hostname.clone()))
            .child(
                div()
                    .flex()
                    .gap(px(12.0))
                    .child(div().flex_1().child(field("端口", form.port.clone())))
                    .child(div().flex_1().child(field("用户名", form.username.clone()))),
            )
            // === 身份验证 ===
            .child(div().h(px(1.0)).bg(rgb(theme.border)))
            .child(section_label("身份验证"))
            .child(
                div()
                    .relative()
                    .flex()
                    .flex_col()
                    .gap(px(5.0))
                    .child(
                        div()
                            .text_xs()
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(rgb(theme.text_primary))
                            .child("SSH 密钥"),
                    )
                    .child(
                        div()
                            .id("host-ssh-key-dd")
                            .w_full()
                            .h(px(32.0))
                            .px(px(10.0))
                            .rounded(px(6.0))
                            .bg(rgb(theme.bg_canvas))
                            .border_1()
                            .border_color(rgb(if key_dd_open {
                                theme.accent
                            } else {
                                theme.border
                            }))
                            .flex()
                            .items_center()
                            .justify_between()
                            .gap(px(6.0))
                            .text_xs()
                            .text_color(rgb(theme.text_primary))
                            .cursor_pointer()
                            .on_mouse_down(
                                MouseButton::Left,
                                cx.listener(|this, _ev, _w, cx| {
                                    cx.stop_propagation();
                                    this.open_dropdown_id =
                                        if this.open_dropdown_id == Some("host-ssh-key-dd") {
                                            None
                                        } else {
                                            Some("host-ssh-key-dd")
                                        };
                                    cx.notify();
                                }),
                            )
                            .child(
                                div()
                                    .min_w_0()
                                    .flex_1()
                                    .whitespace_nowrap()
                                    .overflow_hidden()
                                    .text_ellipsis()
                                    .child(cur_key_label),
                            )
                            .child(icon(ICON_CHEVRON_DOWN, 12.0, theme.text_muted)),
                    )
                    .children(if key_dd_open {
                        let mut menu = div()
                            .w_full()
                            .p(px(4.0))
                            .rounded(px(6.0))
                            .bg(rgb(theme.bg_surface))
                            .border_1()
                            .border_color(rgb(theme.border))
                            .shadow_md()
                            .flex()
                            .flex_col()
                            .gap(px(2.0));
                        for (idx, (val, lbl)) in key_items.into_iter().enumerate() {
                            let sel = val == cur_key;
                            let v_c = val.clone();
                            menu = menu.child(
                                div()
                                    .id(("host-ssh-key-opt", idx))
                                    .px(px(8.0))
                                    .py(px(5.0))
                                    .rounded(px(4.0))
                                    .bg(rgb(if sel {
                                        theme.bg_active
                                    } else {
                                        theme.bg_surface
                                    }))
                                    .text_xs()
                                    .text_color(rgb(if sel {
                                        theme.accent
                                    } else {
                                        theme.text_primary
                                    }))
                                    .cursor_pointer()
                                    .hover(move |s| s.bg(rgb(theme.bg_hover)))
                                    .on_mouse_down(
                                        MouseButton::Left,
                                        cx.listener(move |this, _ev, _w, cx| {
                                            cx.stop_propagation();
                                            this.open_dropdown_id = None;
                                            if let ActiveModal::HostForm(ref mut f) = this.modal {
                                                let ent = f.identity_file.clone();
                                                ent.update(cx, |i, cx| i.set_value(v_c.clone(), cx));
                                                if !v_c.is_empty() {
                                                    f.auth_method = "key".to_string();
                                                }
                                            }
                                            cx.notify();
                                        }),
                                    )
                                    .child(lbl),
                            );
                        }
                        Some(menu)
                    } else {
                        None
                    }),
            )
            .child(
                div()
                    .relative()
                    .flex()
                    .flex_col()
                    .gap(px(5.0))
                    .child(
                        div()
                            .text_xs()
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(rgb(theme.text_primary))
                            .child("Method"),
                    )
                    .child(
                        div()
                            .id("host-auth-method-dd")
                            .w_full()
                            .h(px(32.0))
                            .px(px(10.0))
                            .rounded(px(6.0))
                            .bg(rgb(theme.bg_canvas))
                            .border_1()
                            .border_color(rgb(if method_dd_open {
                                theme.accent
                            } else {
                                theme.border
                            }))
                            .flex()
                            .items_center()
                            .justify_between()
                            .text_xs()
                            .text_color(rgb(theme.text_primary))
                            .cursor_pointer()
                            .on_mouse_down(
                                MouseButton::Left,
                                cx.listener(|this, _ev, _w, cx| {
                                    cx.stop_propagation();
                                    this.open_dropdown_id =
                                        if this.open_dropdown_id == Some("host-auth-method-dd") {
                                            None
                                        } else {
                                            Some("host-auth-method-dd")
                                        };
                                    cx.notify();
                                }),
                            )
                            .child(auth_method_label)
                            .child(icon(ICON_CHEVRON_DOWN, 12.0, theme.text_muted)),
                    )
                    .children(if method_dd_open {
                        let mut menu = div()
                            .w_full()
                            .p(px(4.0))
                            .rounded(px(6.0))
                            .bg(rgb(theme.bg_surface))
                            .border_1()
                            .border_color(rgb(theme.border))
                            .shadow_md()
                            .flex()
                            .flex_col()
                            .gap(px(2.0));
                        for (idx, (code, lbl)) in [
                            ("key", "密钥文件"),
                            ("password", "密码"),
                            ("agent", "SSH Agent"),
                        ]
                        .into_iter()
                        .enumerate()
                        {
                            let sel = auth_method == code;
                            let c_owned = code.to_string();
                            menu = menu.child(
                                div()
                                    .id(("host-auth-method-opt", idx))
                                    .px(px(8.0))
                                    .py(px(5.0))
                                    .rounded(px(4.0))
                                    .bg(rgb(if sel {
                                        theme.bg_active
                                    } else {
                                        theme.bg_surface
                                    }))
                                    .text_xs()
                                    .text_color(rgb(if sel {
                                        theme.accent
                                    } else {
                                        theme.text_primary
                                    }))
                                    .cursor_pointer()
                                    .hover(move |s| s.bg(rgb(theme.bg_hover)))
                                    .on_mouse_down(
                                        MouseButton::Left,
                                        cx.listener(move |this, _ev, _w, cx| {
                                            cx.stop_propagation();
                                            this.open_dropdown_id = None;
                                            if let ActiveModal::HostForm(ref mut f) = this.modal {
                                                f.auth_method = c_owned.clone();
                                            }
                                            cx.notify();
                                        }),
                                    )
                                    .child(lbl),
                            );
                        }
                        Some(menu)
                    } else {
                        None
                    }),
            );

        if auth_method == "key" {
            scroll_body = scroll_body
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .gap(px(5.0))
                        .child(
                            div()
                                .text_xs()
                                .font_weight(FontWeight::MEDIUM)
                                .text_color(rgb(theme.text_primary))
                                .child("Key File"),
                        )
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap(px(6.0))
                                .child(div().flex_1().child(form.identity_file.clone()))
                                .child(
                                    div()
                                        .id("host-browse-key-btn")
                                        .w(px(32.0))
                                        .h(px(30.0))
                                        .rounded(px(6.0))
                                        .bg(rgb(theme.bg_canvas))
                                        .border_1()
                                        .border_color(rgb(theme.border))
                                        .flex()
                                        .items_center()
                                        .justify_center()
                                        .cursor_pointer()
                                        .hover(move |s| s.bg(rgb(theme.bg_hover)))
                                        .on_mouse_down(
                                            MouseButton::Left,
                                            cx.listener(move |_this, _ev, _w, cx| {
                                                let rx = cx.prompt_for_paths(PathPromptOptions {
                                                    files: true,
                                                    directories: false,
                                                    multiple: false,
                                                    prompt: Some("选择 SSH 私钥文件".into()),
                                                });
                                                let ent = id_input_for_browse.clone();
                                                cx.spawn(async move |_this, cx| {
                                                    if let Ok(Ok(Some(paths))) = rx.await {
                                                        if let Some(p) = paths.first() {
                                                            let pstr = p.display().to_string();
                                                            let _ = ent.update(cx, |i, cx| {
                                                                i.set_value(pstr, cx);
                                                            });
                                                        }
                                                    }
                                                })
                                                .detach();
                                            }),
                                        )
                                        .child(icon(ICON_UPLOAD, 13.0, theme.text_secondary)),
                                ),
                        ),
                )
                .child(field("私钥口令 (可选)", form.passphrase.clone()));
        } else if auth_method == "password" {
            scroll_body = scroll_body.child(field("密码", form.password.clone()));
        }

        // === 组织 ===
        scroll_body = scroll_body
            .child(div().h(px(1.0)).bg(rgb(theme.border)))
            .child(section_label("组织"))
            .child(field("用户组", form.group.clone()))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(5.0))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .justify_between()
                            .child(
                                div()
                                    .text_xs()
                                    .font_weight(FontWeight::MEDIUM)
                                    .text_color(rgb(theme.text_primary))
                                    .child("Tags"),
                            )
                            .child(
                                div()
                                    .id("host-manage-tags-btn")
                                    .px(px(8.0))
                                    .py(px(3.0))
                                    .rounded(px(5.0))
                                    .bg(rgb(theme.bg_canvas))
                                    .border_1()
                                    .border_color(rgb(theme.border))
                                    .text_size(px(11.0))
                                    .text_color(rgb(theme.text_secondary))
                                    .cursor_pointer()
                                    .hover(move |s| s.bg(rgb(theme.bg_hover)))
                                    .on_mouse_down(
                                        MouseButton::Left,
                                        cx.listener(|this, _ev, _w, cx| {
                                            if let ActiveModal::HostForm(ref mut f) = this.modal {
                                                f.managing_tags = !f.managing_tags;
                                                cx.notify();
                                            }
                                        }),
                                    )
                                    .child("管理标签"),
                            ),
                    )
                    .child(tags_area)
                    .children(if form.managing_tags {
                        Some(
                            div()
                                .flex()
                                .items_center()
                                .gap(px(6.0))
                                .child(div().flex_1().child(form.tag_input.clone()))
                                .child(
                                    div()
                                        .id("host-tag-add-confirm")
                                        .px(px(10.0))
                                        .py(px(5.0))
                                        .rounded(px(5.0))
                                        .bg(rgb(theme.accent))
                                        .text_xs()
                                        .text_color(rgb(0xffffff))
                                        .cursor_pointer()
                                        .on_mouse_down(
                                            MouseButton::Left,
                                            cx.listener(|this, _ev, _w, cx| {
                                                let new_tag = if let ActiveModal::HostForm(ref f) =
                                                    this.modal
                                                {
                                                    f.tag_input.read(cx).value().trim().to_string()
                                                } else {
                                                    String::new()
                                                };
                                                if !new_tag.is_empty() {
                                                    if !this
                                                        .settings
                                                        .host_tags_catalog
                                                        .contains(&new_tag)
                                                    {
                                                        this.settings
                                                            .host_tags_catalog
                                                            .push(new_tag.clone());
                                                        this.persist_settings();
                                                    }
                                                    if let ActiveModal::HostForm(ref mut f) =
                                                        this.modal
                                                    {
                                                        if !f.tags.contains(&new_tag) {
                                                            f.tags.push(new_tag);
                                                        }
                                                        let inp = f.tag_input.clone();
                                                        inp.update(cx, |i, cx| {
                                                            i.set_value(String::new(), cx)
                                                        });
                                                    }
                                                    cx.notify();
                                                }
                                            }),
                                        )
                                        .child("添加"),
                                ),
                        )
                    } else {
                        None
                    })
                    .child(
                        div()
                            .text_size(px(11.0))
                            .text_color(rgb(theme.text_muted))
                            .child(if form.tags.is_empty() {
                                "未选择标签。".to_string()
                            } else {
                                format!("已选择: {}", form.tags.join(", "))
                            }),
                    ),
            )
            // === 高级 ===
            .child(div().h(px(1.0)).bg(rgb(theme.border)))
            .child(section_label("高级"))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(6.0))
                    .child(
                        div()
                            .id("host-env-toggle")
                            .flex()
                            .items_center()
                            .gap(px(5.0))
                            .cursor_pointer()
                            .on_mouse_down(
                                MouseButton::Left,
                                cx.listener(|this, _ev, _w, cx| {
                                    if let ActiveModal::HostForm(ref mut f) = this.modal {
                                        f.env_expanded = !f.env_expanded;
                                        cx.notify();
                                    }
                                }),
                            )
                            .child(icon(
                                if form.env_expanded {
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
                                    .text_color(rgb(theme.text_primary))
                                    .child("环境变量"),
                            ),
                    )
                    .child(env_body),
            )
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(4.0))
                    .child(field("跳板机 (ProxyJump)", form.proxy_jump.clone()))
                    .child(
                        div()
                            .text_size(px(11.0))
                            .text_color(rgb(theme.text_muted))
                            .child("SSH 跳板链。多级跳板请用逗号分隔（例如 bastion1,bastion2）。"),
                    ),
            )
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(4.0))
                    .child(
                        div()
                            .text_xs()
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(rgb(theme.text_primary))
                            .child("保活间隔"),
                    )
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(8.0))
                            .child(div().flex_1().child(form.keepalive_secs.clone()))
                            .child(
                                div()
                                    .text_xs()
                                    .text_color(rgb(theme.text_secondary))
                                    .child("秒"),
                            ),
                    )
                    .child(
                        div()
                            .text_size(px(11.0))
                            .text_color(rgb(theme.text_muted))
                            .child("留空使用默认值 (30 秒)，设为 0 可禁用。"),
                    ),
            )
            .child(
                div()
                    .id("host-chk-reconnect")
                    .flex()
                    .items_center()
                    .gap(px(8.0))
                    .cursor_pointer()
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(|this, _ev, _w, cx| {
                            if let ActiveModal::HostForm(ref mut f) = this.modal {
                                f.auto_reconnect = !f.auto_reconnect;
                                cx.notify();
                            }
                        }),
                    )
                    .child(checkbox_box(form.auto_reconnect, theme))
                    .child(
                        div()
                            .text_xs()
                            .text_color(rgb(theme.text_primary))
                            .child("断开后自动重连"),
                    ),
            )
            .child(
                div()
                    .id("host-chk-tmux")
                    .flex()
                    .items_center()
                    .gap(px(8.0))
                    .cursor_pointer()
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(|this, _ev, _w, cx| {
                            if let ActiveModal::HostForm(ref mut f) = this.modal {
                                f.detect_tmux = !f.detect_tmux;
                                cx.notify();
                            }
                        }),
                    )
                    .child(checkbox_box(form.detect_tmux, theme))
                    .child(
                        div()
                            .text_xs()
                            .text_color(rgb(theme.text_primary))
                            .child("连接后检测 tmux 会话"),
                    ),
            )
            .child(
                div()
                    .id("host-chk-runcmd")
                    .flex()
                    .items_start()
                    .gap(px(8.0))
                    .cursor_pointer()
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(|this, _ev, _w, cx| {
                            if let ActiveModal::HostForm(ref mut f) = this.modal {
                                f.show_running_cmd = !f.show_running_cmd;
                                cx.notify();
                            }
                        }),
                    )
                    .child(div().pt(px(2.0)).child(checkbox_box(form.show_running_cmd, theme)))
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap(px(2.0))
                            .child(
                                div()
                                    .text_xs()
                                    .text_color(rgb(theme.text_primary))
                                    .child("在标签页标题显示运行中的命令"),
                            )
                            .child(
                                div()
                                    .text_size(px(11.0))
                                    .text_color(rgb(theme.text_muted))
                                    .child("会话打开时向 bash/zsh 发送一行钩子命令。"),
                            ),
                    ),
            );

        div()
            .w(px(540.0))
            .max_h(px(680.0))
            .rounded(px(12.0))
            .bg(rgb(theme.bg_surface))
            .border_1()
            .border_color(rgb(theme.border))
            .flex()
            .flex_col()
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .child(
                div()
                    .px(px(20.0))
                    .py(px(14.0))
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
                            .child(title_str),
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
            .child(scroll_body)
            .child(
                div()
                    .px(px(20.0))
                    .py(px(12.0))
                    .border_t_1()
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
                                    .id("save-host-btn")
                                    .px(px(14.0))
                                    .py(px(6.0))
                                    .rounded(px(6.0))
                                    .bg(rgb(theme.bg_active))
                                    .border_1()
                                    .border_color(rgb(theme.accent))
                                    .text_xs()
                                    .font_weight(FontWeight::MEDIUM)
                                    .text_color(rgb(theme.accent))
                                    .cursor_pointer()
                                    .hover(move |s| s.bg(rgb(theme.bg_hover)))
                                    .on_mouse_down(
                                        MouseButton::Left,
                                        cx.listener(|this, _ev, _window, cx| {
                                            this.save_host_form(cx);
                                        }),
                                    )
                                    .child(if is_edit { "更新主机" } else { "添加主机" }),
                            )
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
                            ),
                    )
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
                    }),
            )
    }

    fn render_local_profile_modal(
        &self,
        form: &crate::workspace::LocalProfileFormState,
        theme: &AppTheme,
        locale: Locale,
        cx: &mut Context<Self>,
    ) -> Div {
        let is_edit = form.editing_id.is_some();
        let exe_for_browse = form.executable.clone();
        let dir_for_browse = form.starting_dir.clone();

        let icon_choices: &[(&str, &str)] = &[
            ("pwsh", ICON_POWERSHELL),
            ("cmd", ICON_CMD),
            ("wsl", ICON_WSL),
            ("shell", ICON_SERVER),
            ("terminal", ICON_TERMINAL),
        ];
        let mut icon_row = div().flex().items_center().gap(px(8.0));
        for (idx, (key, svg)) in icon_choices.iter().enumerate() {
            let active = form.icon == *key;
            let k_owned = (*key).to_string();
            icon_row = icon_row.child(
                div()
                    .id(("lp-icon", idx))
                    .w(px(34.0))
                    .h(px(30.0))
                    .rounded(px(6.0))
                    .bg(rgb(if active { theme.bg_active } else { theme.bg_canvas }))
                    .border_1()
                    .border_color(rgb(if active { theme.accent } else { theme.border }))
                    .flex()
                    .items_center()
                    .justify_center()
                    .cursor_pointer()
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(move |this, _ev, _w, cx| {
                            if let ActiveModal::LocalProfileForm(ref mut f) = this.modal {
                                f.icon = k_owned.clone();
                                cx.notify();
                            }
                        }),
                    )
                    .child(icon(svg, 14.0, if active { theme.accent } else { theme.text_secondary })),
            );
        }

        let mut color_row = div().flex().items_center().gap(px(8.0));
        for (idx, hex) in HOST_COLORS.iter().enumerate() {
            let selected = form.color == *hex;
            let hex_owned = (*hex).to_string();
            let c = parse_hex_color(hex, theme.accent);
            color_row = color_row.child(
                div()
                    .id(("lp-color", idx))
                    .w(px(18.0))
                    .h(px(18.0))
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
                        cx.listener(move |this, _ev, _w, cx| {
                            if let ActiveModal::LocalProfileForm(ref mut f) = this.modal {
                                f.color = hex_owned.clone();
                                cx.notify();
                            }
                        }),
                    ),
            );
        }
        // None / clear color dot
        let none_sel = form.color.is_empty();
        color_row = color_row.child(
            div()
                .id("lp-color-none")
                .w(px(18.0))
                .h(px(18.0))
                .rounded_full()
                .bg(rgb(theme.bg_canvas))
                .border_1()
                .border_color(rgb(if none_sel { theme.accent } else { theme.border }))
                .flex()
                .items_center()
                .justify_center()
                .text_size(px(10.0))
                .text_color(rgb(theme.text_muted))
                .cursor_pointer()
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(|this, _ev, _w, cx| {
                        if let ActiveModal::LocalProfileForm(ref mut f) = this.modal {
                            f.color.clear();
                            cx.notify();
                        }
                    }),
                )
                .child("⊘"),
        );

        let mut env_body = div().flex().flex_col().gap(px(6.0));
        if form.env_expanded {
            env_body = env_body.child(
                div()
                    .text_size(px(11.0))
                    .text_color(rgb(theme.text_muted))
                    .child("打开此本地终端时应用这些环境变量。"),
            );
            if form.env_vars.is_empty() {
                env_body = env_body.child(
                    div()
                        .text_size(px(11.0))
                        .text_color(rgb(theme.text_muted))
                        .child("尚未配置变量。"),
                );
            } else {
                for (idx, (k_ent, v_ent)) in form.env_vars.iter().enumerate() {
                    env_body = env_body.child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(6.0))
                            .child(div().flex_1().child(k_ent.clone()))
                            .child(div().flex_1().child(v_ent.clone()))
                            .child(
                                div()
                                    .id(("lp-env-del", idx))
                                    .w(px(26.0))
                                    .h(px(26.0))
                                    .rounded(px(5.0))
                                    .border_1()
                                    .border_color(rgb(theme.border))
                                    .flex()
                                    .items_center()
                                    .justify_center()
                                    .cursor_pointer()
                                    .on_mouse_down(
                                        MouseButton::Left,
                                        cx.listener(move |this, _ev, _w, cx| {
                                            if let ActiveModal::LocalProfileForm(ref mut f) =
                                                this.modal
                                            {
                                                if idx < f.env_vars.len() {
                                                    f.env_vars.remove(idx);
                                                    cx.notify();
                                                }
                                            }
                                        }),
                                    )
                                    .child(icon(ICON_CLOSE, 11.0, theme.text_muted)),
                            ),
                    );
                }
            }
            env_body = env_body.child(
                div().flex().child(
                    div()
                        .id("lp-env-add")
                        .px(px(10.0))
                        .py(px(4.0))
                        .rounded(px(5.0))
                        .bg(rgb(theme.bg_canvas))
                        .border_1()
                        .border_color(rgb(theme.border))
                        .text_xs()
                        .text_color(rgb(theme.text_primary))
                        .cursor_pointer()
                        .hover(move |s| s.bg(rgb(theme.bg_hover)))
                        .on_mouse_down(
                            MouseButton::Left,
                            cx.listener(|this, _ev, _w, cx| {
                                let k = cx.new(|cx| crate::text_input::TextInput::new("KEY", cx));
                                let v = cx.new(|cx| crate::text_input::TextInput::new("VALUE", cx));
                                if let ActiveModal::LocalProfileForm(ref mut f) = this.modal {
                                    f.env_vars.push((k, v));
                                    cx.notify();
                                }
                            }),
                        )
                        .child("添加变量"),
                ),
            );
        }

        let edit_id_del = form.editing_id.clone();

        div()
            .w(px(520.0))
            .max_h(px(660.0))
            .rounded(px(12.0))
            .bg(rgb(theme.bg_surface))
            .border_1()
            .border_color(rgb(theme.border))
            .flex()
            .flex_col()
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .child(
                div()
                    .px(px(20.0))
                    .py(px(14.0))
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
                            .child(if is_edit { "编辑本地配置" } else { "新建本地配置" }),
                    )
                    .child(
                        div()
                            .id("close-lp-modal")
                            .p(px(4.0))
                            .cursor_pointer()
                            .on_mouse_down(
                                MouseButton::Left,
                                cx.listener(|this, _ev, _w, cx| {
                                    this.modal = ActiveModal::None;
                                    cx.notify();
                                }),
                            )
                            .child(icon(ICON_CLOSE, 14.0, theme.text_muted)),
                    ),
            )
            .child(
                div()
                    .id("lp-form-scroll")
                    .flex_1()
                    .min_h_0()
                    .overflow_y_scroll()
                    .px(px(20.0))
                    .py(px(14.0))
                    .flex()
                    .flex_col()
                    .gap(px(12.0))
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap(px(5.0))
                            .child(
                                div()
                                    .text_xs()
                                    .font_weight(FontWeight::MEDIUM)
                                    .text_color(rgb(theme.text_primary))
                                    .child("名称"),
                            )
                            .child(form.name.clone()),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap(px(5.0))
                            .child(
                                div()
                                    .text_xs()
                                    .font_weight(FontWeight::MEDIUM)
                                    .text_color(rgb(theme.text_primary))
                                    .child("可执行文件"),
                            )
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap(px(6.0))
                                    .child(div().flex_1().child(form.executable.clone()))
                                    .child(
                                        div()
                                            .id("lp-browse-exe")
                                            .w(px(32.0))
                                            .h(px(30.0))
                                            .rounded(px(6.0))
                                            .bg(rgb(theme.bg_canvas))
                                            .border_1()
                                            .border_color(rgb(theme.border))
                                            .flex()
                                            .items_center()
                                            .justify_center()
                                            .cursor_pointer()
                                            .hover(move |s| s.bg(rgb(theme.bg_hover)))
                                            .on_mouse_down(
                                                MouseButton::Left,
                                                cx.listener(move |_this, _ev, _w, cx| {
                                                    let rx = cx.prompt_for_paths(PathPromptOptions {
                                                        files: true,
                                                        directories: false,
                                                        multiple: false,
                                                        prompt: Some("选择 Shell 可执行文件".into()),
                                                    });
                                                    let ent = exe_for_browse.clone();
                                                    cx.spawn(async move |_this, cx| {
                                                        if let Ok(Ok(Some(paths))) = rx.await {
                                                            if let Some(p) = paths.first() {
                                                                let s = p.display().to_string();
                                                                let _ = ent.update(cx, |i, cx| {
                                                                    i.set_value(s, cx);
                                                                });
                                                            }
                                                        }
                                                    })
                                                    .detach();
                                                }),
                                            )
                                            .child(icon(ICON_UPLOAD, 13.0, theme.text_secondary)),
                                    ),
                            ),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap(px(4.0))
                            .child(
                                div()
                                    .text_xs()
                                    .font_weight(FontWeight::MEDIUM)
                                    .text_color(rgb(theme.text_primary))
                                    .child("参数"),
                            )
                            .child(form.args.clone())
                            .child(
                                div()
                                    .text_size(px(11.0))
                                    .text_color(rgb(theme.text_muted))
                                    .child("留空以加载 Shell 自身默认配置。"),
                            ),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap(px(5.0))
                            .child(
                                div()
                                    .text_xs()
                                    .font_weight(FontWeight::MEDIUM)
                                    .text_color(rgb(theme.text_primary))
                                    .child("起始目录"),
                            )
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap(px(6.0))
                                    .child(div().flex_1().child(form.starting_dir.clone()))
                                    .child(
                                        div()
                                            .id("lp-browse-dir")
                                            .w(px(32.0))
                                            .h(px(30.0))
                                            .rounded(px(6.0))
                                            .bg(rgb(theme.bg_canvas))
                                            .border_1()
                                            .border_color(rgb(theme.border))
                                            .flex()
                                            .items_center()
                                            .justify_center()
                                            .cursor_pointer()
                                            .hover(move |s| s.bg(rgb(theme.bg_hover)))
                                            .on_mouse_down(
                                                MouseButton::Left,
                                                cx.listener(move |_this, _ev, _w, cx| {
                                                    let rx = cx.prompt_for_paths(PathPromptOptions {
                                                        files: false,
                                                        directories: true,
                                                        multiple: false,
                                                        prompt: Some("选择起始目录".into()),
                                                    });
                                                    let ent = dir_for_browse.clone();
                                                    cx.spawn(async move |_this, cx| {
                                                        if let Ok(Ok(Some(paths))) = rx.await {
                                                            if let Some(p) = paths.first() {
                                                                let s = p.display().to_string();
                                                                let _ = ent.update(cx, |i, cx| {
                                                                    i.set_value(s, cx);
                                                                });
                                                            }
                                                        }
                                                    })
                                                    .detach();
                                                }),
                                            )
                                            .child(icon(ICON_UPLOAD, 13.0, theme.text_secondary)),
                                    ),
                            ),
                    )
                    .child(
                        div()
                            .id("lp-chk-claude")
                            .flex()
                            .items_start()
                            .gap(px(8.0))
                            .cursor_pointer()
                            .on_mouse_down(
                                MouseButton::Left,
                                cx.listener(|this, _ev, _w, cx| {
                                    if let ActiveModal::LocalProfileForm(ref mut f) = this.modal {
                                        f.claude_code_session = !f.claude_code_session;
                                        cx.notify();
                                    }
                                }),
                            )
                            .child(
                                div()
                                    .pt(px(2.0))
                                    .child(checkbox_box(form.claude_code_session, theme)),
                            )
                            .child(
                                div()
                                    .flex()
                                    .flex_col()
                                    .gap(px(2.0))
                                    .child(
                                        div()
                                            .text_xs()
                                            .text_color(rgb(theme.text_primary))
                                            .child("Claude Code 会话"),
                                    )
                                    .child(
                                        div()
                                            .text_size(px(11.0))
                                            .text_color(rgb(theme.text_muted))
                                            .child("重新打开上次对话，而不是冷启动。"),
                                    ),
                            ),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap(px(6.0))
                            .child(
                                div()
                                    .text_xs()
                                    .font_weight(FontWeight::MEDIUM)
                                    .text_color(rgb(theme.text_primary))
                                    .child("图标"),
                            )
                            .child(icon_row),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap(px(6.0))
                            .child(
                                div()
                                    .text_xs()
                                    .font_weight(FontWeight::MEDIUM)
                                    .text_color(rgb(theme.text_primary))
                                    .child("颜色"),
                            )
                            .child(color_row),
                    )
                    .child(div().h(px(1.0)).bg(rgb(theme.border)))
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap(px(6.0))
                            .child(
                                div()
                                    .id("lp-env-toggle")
                                    .flex()
                                    .items_center()
                                    .gap(px(5.0))
                                    .cursor_pointer()
                                    .on_mouse_down(
                                        MouseButton::Left,
                                        cx.listener(|this, _ev, _w, cx| {
                                            if let ActiveModal::LocalProfileForm(ref mut f) =
                                                this.modal
                                            {
                                                f.env_expanded = !f.env_expanded;
                                                cx.notify();
                                            }
                                        }),
                                    )
                                    .child(icon(
                                        if form.env_expanded {
                                            ICON_CHEVRON_DOWN
                                        } else {
                                            ICON_CHEVRON_RIGHT
                                        },
                                        12.0,
                                        theme.text_muted,
                                    ))
                                    .child(
                                        div()
                                            .text_size(px(11.0))
                                            .font_weight(FontWeight::MEDIUM)
                                            .text_color(rgb(theme.text_muted))
                                            .child("环境变量"),
                                    ),
                            )
                            .child(env_body),
                    ),
            )
            .child(
                div()
                    .px(px(20.0))
                    .py(px(12.0))
                    .border_t_1()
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
                                    .id("save-lp-btn")
                                    .px(px(14.0))
                                    .py(px(6.0))
                                    .rounded(px(6.0))
                                    .bg(rgb(theme.bg_active))
                                    .border_1()
                                    .border_color(rgb(theme.accent))
                                    .text_xs()
                                    .font_weight(FontWeight::MEDIUM)
                                    .text_color(rgb(theme.accent))
                                    .cursor_pointer()
                                    .hover(move |s| s.bg(rgb(theme.bg_hover)))
                                    .on_mouse_down(
                                        MouseButton::Left,
                                        cx.listener(|this, _ev, _w, cx| {
                                            this.save_local_profile_form(cx);
                                        }),
                                    )
                                    .child(if is_edit { "保存配置" } else { "添加配置" }),
                            )
                            .child(
                                div()
                                    .id("cancel-lp-btn")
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
                                        cx.listener(|this, _ev, _w, cx| {
                                            this.modal = ActiveModal::None;
                                            cx.notify();
                                        }),
                                    )
                                    .child(t(locale, "Cancel")),
                            ),
                    )
                    .child(if is_edit && form.is_custom {
                        let del_id = edit_id_del.unwrap_or_default();
                        div()
                            .id("delete-lp-btn")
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
                                cx.listener(move |this, _ev, _w, cx| {
                                    this.delete_local_profile(&del_id, cx);
                                }),
                            )
                            .child(t(locale, "Delete"))
                    } else {
                        div().id("delete-lp-placeholder")
                    }),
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
        selected_idx: usize,
        theme: &AppTheme,
        _locale: Locale,
        cx: &mut Context<Self>,
    ) -> Div {
        let query = input.read(cx).value().trim().to_ascii_lowercase();
        let mut results = div()
            .id("qs-results-scroll")
            .max_h(px(320.0))
            .overflow_y_scroll()
            .flex()
            .flex_col()
            .gap(px(2.0))
            .py(px(4.0));

        let mut flat_idx: usize = 0;

        for host in &self.ssh_hosts {
            if !query.is_empty()
                && !host.name.to_ascii_lowercase().contains(&query)
                && !host.hostname.to_ascii_lowercase().contains(&query)
                && !host.group_name.to_ascii_lowercase().contains(&query)
                && !host.username.to_ascii_lowercase().contains(&query)
            {
                continue;
            }
            let is_sel = flat_idx == selected_idx;
            let h = host.clone();
            let row_idx = flat_idx;
            flat_idx += 1;
            results = results.child(
                div()
                    .id(("qs-item", row_idx))
                    .mx(px(6.0))
                    .px(px(10.0))
                    .py(px(8.0))
                    .rounded(px(6.0))
                    .bg(rgb(if is_sel {
                        theme.bg_active
                    } else {
                        theme.bg_surface
                    }))
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap(px(10.0))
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
                            .gap(px(10.0))
                            .min_w_0()
                            .flex_1()
                            .child(
                                div()
                                    .w(px(3.0))
                                    .h(px(26.0))
                                    .rounded_full()
                                    .flex_shrink_0()
                                    .bg(rgb(if is_sel {
                                        theme.accent
                                    } else {
                                        theme.bg_surface
                                    })),
                            )
                            .child(
                                div()
                                    .min_w_0()
                                    .flex_1()
                                    .flex()
                                    .flex_col()
                                    .gap(px(2.0))
                                    .child(
                                        div()
                                            .text_xs()
                                            .font_weight(FontWeight::SEMIBOLD)
                                            .text_color(rgb(theme.text_primary))
                                            .child(host.name.clone()),
                                    )
                                    .child(
                                        div()
                                            .text_size(px(11.0))
                                            .text_color(rgb(theme.text_muted))
                                            .child(host.hostname.clone()),
                                    ),
                            ),
                    )
                    .child(
                        div()
                            .px(px(7.0))
                            .py(px(2.0))
                            .rounded(px(4.0))
                            .bg(rgb(theme.bg_canvas))
                            .border_1()
                            .border_color(rgb(theme.border))
                            .text_size(px(10.0))
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(rgb(theme.text_secondary))
                            .child("SSH"),
                    ),
            );
        }

        if !query.is_empty() || self.ssh_hosts.is_empty() {
            for shell in &self.local_shells {
                if !query.is_empty() && !shell.label.to_ascii_lowercase().contains(&query) {
                    continue;
                }
                let is_sel = flat_idx == selected_idx;
                let s = shell.clone();
                let row_idx = flat_idx;
                flat_idx += 1;
                results = results.child(
                    div()
                        .id(("qs-item", row_idx))
                        .mx(px(6.0))
                        .px(px(10.0))
                        .py(px(8.0))
                        .rounded(px(6.0))
                        .bg(rgb(if is_sel {
                            theme.bg_active
                        } else {
                            theme.bg_surface
                        }))
                        .flex()
                        .items_center()
                        .justify_between()
                        .gap(px(10.0))
                        .cursor_pointer()
                        .hover(move |st| st.bg(rgb(theme.bg_hover)))
                        .on_mouse_down(
                            MouseButton::Left,
                            cx.listener(move |this, _ev, window, cx| {
                                this.modal = ActiveModal::None;
                                this.open_local_tab(s.clone(), false, window, cx);
                            }),
                        )
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap(px(10.0))
                                .child(
                                    div()
                                        .w(px(3.0))
                                        .h(px(22.0))
                                        .rounded_full()
                                        .flex_shrink_0()
                                        .bg(rgb(if is_sel {
                                            theme.accent
                                        } else {
                                            theme.bg_surface
                                        })),
                                )
                                .child(icon(ICON_TERMINAL, 14.0, theme.text_secondary))
                                .child(
                                    div()
                                        .text_xs()
                                        .font_weight(FontWeight::MEDIUM)
                                        .text_color(rgb(theme.text_primary))
                                        .child(shell.label.clone()),
                                ),
                        )
                        .child(
                            div()
                                .px(px(7.0))
                                .py(px(2.0))
                                .rounded(px(4.0))
                                .bg(rgb(theme.bg_canvas))
                                .border_1()
                                .border_color(rgb(theme.border))
                                .text_size(px(10.0))
                                .text_color(rgb(theme.text_muted))
                                .child("LOCAL"),
                        ),
                );
            }
        }

        if flat_idx == 0 {
            results = results.child(
                div()
                    .py(px(24.0))
                    .flex()
                    .justify_center()
                    .text_xs()
                    .text_color(rgb(theme.text_muted))
                    .child("未找到匹配的主机或终端"),
            );
        }

        div()
            .w(px(480.0))
            .rounded(px(10.0))
            .overflow_hidden()
            .bg(rgb(theme.bg_surface))
            .border_1()
            .border_color(rgb(theme.border))
            .shadow_lg()
            .flex()
            .flex_col()
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .child(
                div()
                    .px(px(12.0))
                    .py(px(10.0))
                    .border_b_1()
                    .border_color(rgb(theme.border))
                    .flex()
                    .items_center()
                    .gap(px(8.0))
                    .child(icon(crate::icons::ICON_SEARCH, 15.0, theme.accent))
                    .child(div().flex_1().child(input.clone()))
                    .child(
                        div()
                            .id("qs-esc-btn")
                            .px(px(6.0))
                            .py(px(2.0))
                            .rounded(px(4.0))
                            .bg(rgb(theme.bg_canvas))
                            .border_1()
                            .border_color(rgb(theme.border))
                            .text_size(px(10.0))
                            .text_color(rgb(theme.text_muted))
                            .cursor_pointer()
                            .on_mouse_down(
                                MouseButton::Left,
                                cx.listener(|this, _ev, _w, cx| {
                                    this.modal = ActiveModal::None;
                                    cx.notify();
                                }),
                            )
                            .child("ESC"),
                    ),
            )
            .child(results)
            .child(
                div()
                    .px(px(14.0))
                    .py(px(8.0))
                    .border_t_1()
                    .border_color(rgb(theme.border))
                    .bg(rgb(theme.bg_canvas))
                    .flex()
                    .items_center()
                    .gap(px(14.0))
                    .text_size(px(11.0))
                    .text_color(rgb(theme.text_muted))
                    .child("↑↓ navigate")
                    .child("Enter connect")
                    .child("Esc close"),
            )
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
                self.render_select_dropdown(
                    "set-lang-toggle",
                    locale,
                    vec![(Locale::En, "English"), (Locale::ZhCn, "简体中文")],
                    theme,
                    cx,
                    |this, val, cx| {
                        this.settings.locale = val;
                        this.persist_settings();
                        cx.notify();
                    },
                ),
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
                stepper_box(
                    "ttl-dec",
                    "ttl-inc",
                    format!("{ttl} 分钟"),
                    theme,
                    cx.listener(|this, _ev, _window, cx| {
                        this.settings.credential_cache_ttl_minutes =
                            this.settings.credential_cache_ttl_minutes.saturating_sub(5).max(5);
                        this.persist_settings();
                        cx.notify();
                    }),
                    cx.listener(|this, _ev, _window, cx| {
                        this.settings.credential_cache_ttl_minutes =
                            (this.settings.credential_cache_ttl_minutes + 5).min(240);
                        this.persist_settings();
                        cx.notify();
                    }),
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
                self.render_select_dropdown(
                    "cycle-idle-btn",
                    idle,
                    vec![
                        (0u32, "不限制"),
                        (15, "15 分钟"),
                        (30, "30 分钟"),
                        (60, "60 分钟"),
                        (120, "120 分钟"),
                    ],
                    theme,
                    cx,
                    |this, val, cx| {
                        this.settings.idle_disconnect_minutes = val;
                        this.persist_settings();
                        cx.notify();
                    },
                ),
            ))
            .child(div().pt(px(6.0)).text_size(px(11.0)).text_color(rgb(theme.text_muted)).child("字体"))
            .child(setting_row(
                "字号",
                "调整终端字符渲染大小（10 - 24 px）",
                theme,
                stepper_box(
                    "font-dec",
                    "font-inc",
                    format!("{fs:.0} px"),
                    theme,
                    cx.listener(|this, _ev, _window, cx| {
                        this.settings.font_size = (this.settings.font_size - 1.0).max(10.0);
                        this.persist_settings();
                        cx.notify();
                    }),
                    cx.listener(|this, _ev, _window, cx| {
                        this.settings.font_size = (this.settings.font_size + 1.0).min(24.0);
                        this.persist_settings();
                        cx.notify();
                    }),
                ),
            ))
            .child(setting_row(
                "行高",
                "终端行间距倍数（1.00 - 1.80）",
                theme,
                stepper_box(
                    "lh-dec",
                    "lh-inc",
                    format!("{lh:.2}"),
                    theme,
                    cx.listener(|this, _ev, _window, cx| {
                        let next = ((this.settings.line_height - 0.05) * 20.0).round() / 20.0;
                        this.settings.line_height = next.clamp(1.00, 1.80);
                        this.persist_settings();
                        cx.notify();
                    }),
                    cx.listener(|this, _ev, _window, cx| {
                        let next = ((this.settings.line_height + 0.05) * 20.0).round() / 20.0;
                        this.settings.line_height = next.clamp(1.00, 1.80);
                        this.persist_settings();
                        cx.notify();
                    }),
                ),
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
                self.render_select_dropdown(
                    "cycle-sb-btn",
                    sb,
                    vec![
                        (5_000usize, "5000 行"),
                        (10_000, "10000 行"),
                        (20_000, "20000 行"),
                        (50_000, "50000 行"),
                    ],
                    theme,
                    cx,
                    |this, val, cx| {
                        this.settings.scrollback_lines = val;
                        this.persist_settings();
                        cx.notify();
                    },
                ),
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
                                .flex()
                                .items_center()
                                .gap(px(4.0))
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
                                .child(icon(ICON_COPY, 11.5, theme.text_secondary))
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
                    .flex()
                    .items_center()
                    .gap(px(5.0))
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
                    .child(icon(ICON_DOWNLOAD, 12.0, 0xffffff))
                    .child("立即导入"),
            ))
    }

    fn render_settings_sftp(&self, theme: &AppTheme, cx: &mut Context<Self>) -> Div {
        let ka = self.settings.sftp_keepalive_secs;
        let fc = self.settings.sftp_file_concurrency;
        let ct = self.settings.sftp_chunk_threads;
        let local_init_for_browse = self.sftp_default_local_dir_input.clone();
        div()
            .flex()
            .flex_col()
            .gap(px(10.0))
            .child(div().text_size(px(11.0)).text_color(rgb(theme.text_muted)).child("初始目录"))
            .child(
                div()
                    .p(px(10.0))
                    .rounded(px(8.0))
                    .bg(rgb(theme.bg_surface))
                    .border_1()
                    .border_color(rgb(theme.border))
                    .flex()
                    .flex_col()
                    .gap(px(8.0))
                    .child(
                        div()
                            .text_size(px(11.0))
                            .text_color(rgb(theme.text_muted))
                            .child("打开双栏 SFTP 时自动定位的默认本地与远程目录（留空则使用默认主目录 / 根目录）"),
                    )
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(8.0))
                            .child(
                                div()
                                    .w(px(86.0))
                                    .text_xs()
                                    .text_color(rgb(theme.text_secondary))
                                    .child("本地初始目录"),
                            )
                            .child(div().flex_1().child(self.sftp_default_local_dir_input.clone()))
                            .child(
                                div()
                                    .id("sftp-init-local-browse")
                                    .px(px(9.0))
                                    .py(px(5.0))
                                    .rounded(px(5.0))
                                    .bg(rgb(theme.bg_canvas))
                                    .border_1()
                                    .border_color(rgb(theme.border))
                                    .text_xs()
                                    .text_color(rgb(theme.text_primary))
                                    .cursor_pointer()
                                    .hover(move |s| s.bg(rgb(theme.bg_hover)))
                                    .on_mouse_down(
                                        MouseButton::Left,
                                        cx.listener(move |_this, _ev, _w, cx| {
                                            let rx = cx.prompt_for_paths(PathPromptOptions {
                                                files: false,
                                                directories: true,
                                                multiple: false,
                                                prompt: Some("选择 SFTP 本地初始目录".into()),
                                            });
                                            let ent = local_init_for_browse.clone();
                                            cx.spawn(async move |this, cx| {
                                                if let Ok(Ok(Some(paths))) = rx.await {
                                                    if let Some(p) = paths.first() {
                                                        let s = p.display().to_string();
                                                        let _ = ent.update(cx, |i, cx| {
                                                            i.set_value(s.clone(), cx);
                                                        });
                                                        let _ = this.update(cx, |this, cx| {
                                                            this.settings.sftp.default_local_dir = s;
                                                            this.persist_settings();
                                                            this.push_toast(
                                                                crate::toast::ToastLevel::Success,
                                                                "已保存初始目录",
                                                                "本地初始目录已更新",
                                                                cx,
                                                            );
                                                        });
                                                    }
                                                }
                                            })
                                            .detach();
                                        }),
                                    )
                                    .child("浏览"),
                            ),
                    )
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(8.0))
                            .child(
                                div()
                                    .w(px(86.0))
                                    .text_xs()
                                    .text_color(rgb(theme.text_secondary))
                                    .child("远程初始目录"),
                            )
                            .child(div().flex_1().child(self.sftp_default_remote_dir_input.clone()))
                            .child(
                                div()
                                    .id("sftp-init-dirs-save")
                                    .px(px(10.0))
                                    .py(px(5.0))
                                    .rounded(px(5.0))
                                    .bg(rgb(theme.accent))
                                    .text_xs()
                                    .text_color(rgb(0xffffff))
                                    .cursor_pointer()
                                    .on_mouse_down(
                                        MouseButton::Left,
                                        cx.listener(|this, _ev, _w, cx| {
                                            this.settings.sftp.default_local_dir = this
                                                .sftp_default_local_dir_input
                                                .read(cx)
                                                .value()
                                                .trim()
                                                .to_string();
                                            this.settings.sftp.default_remote_dir = this
                                                .sftp_default_remote_dir_input
                                                .read(cx)
                                                .value()
                                                .trim()
                                                .to_string();
                                            this.persist_settings();
                                            this.push_toast(
                                                crate::toast::ToastLevel::Success,
                                                "已保存 SFTP 初始目录",
                                                "新打开的 SFTP 双栏将自动定位到所设目录",
                                                cx,
                                            );
                                            cx.notify();
                                        }),
                                    )
                                    .child("保存"),
                            ),
                    ),
            )
            .child(div().pt(px(4.0)).text_size(px(11.0)).text_color(rgb(theme.text_muted)).child("文件浏览器"))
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
                self.render_select_dropdown(
                    "cycle-sftp-ka",
                    ka,
                    vec![(0u32, "关闭"), (15, "15 秒"), (30, "30 秒"), (60, "60 秒")],
                    theme,
                    cx,
                    |this, val, cx| {
                        this.settings.sftp_keepalive_secs = val;
                        this.persist_settings();
                        cx.notify();
                    },
                ),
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
                self.render_select_dropdown(
                    "cycle-sftp-fc",
                    fc,
                    vec![(1u8, "1 个"), (2, "2 个"), (3, "3 个"), (4, "4 个")],
                    theme,
                    cx,
                    |this, val, cx| {
                        this.settings.sftp_file_concurrency = val;
                        this.settings.sftp.max_concurrent_transfers = val as u32;
                        this.persist_settings();
                        cx.notify();
                    },
                ),
            ))
            .child(setting_row(
                "断点续传",
                "上传或下载中断后自动从已传输字节偏移量继续",
                theme,
                toggle_switch("sw-sftp-resume", self.settings.sftp.enable_resume, theme)
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(|this, _ev, _window, cx| {
                            this.settings.sftp.enable_resume = !this.settings.sftp.enable_resume;
                            this.persist_settings();
                            cx.notify();
                        }),
                    ),
            ))
            .child(setting_row(
                "分块传输大小",
                "流式分块读写缓冲区大小（越大吞吐越高）",
                theme,
                self.render_select_dropdown(
                    "cycle-sftp-chunk",
                    self.settings.sftp.chunk_size_kb,
                    vec![
                        (64u32, "64 KB"),
                        (128, "128 KB"),
                        (256, "256 KB"),
                        (512, "512 KB"),
                        (1024, "1024 KB"),
                    ],
                    theme,
                    cx,
                    |this, val, cx| {
                        this.settings.sftp.chunk_size_kb = val;
                        this.persist_settings();
                        cx.notify();
                    },
                ),
            ))
            .child(setting_row(
                "传输线程数",
                "单个大文件分片并行传输线程数",
                theme,
                self.render_select_dropdown(
                    "cycle-sftp-ct",
                    ct,
                    vec![(1u8, "1 线程"), (2, "2 线程"), (4, "4 线程")],
                    theme,
                    cx,
                    |this, val, cx| {
                        this.settings.sftp_chunk_threads = val;
                        this.persist_settings();
                        cx.notify();
                    },
                ),
            ))
            .child(
                div()
                    .pt(px(6.0))
                    .flex()
                    .flex_col()
                    .gap(px(6.0))
                    .child(
                        div()
                            .text_size(px(11.0))
                            .text_color(rgb(theme.text_muted))
                            .child("删除恢复备份目录"),
                    )
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(6.0))
                            .child(div().flex_1().child(self.sftp_backup_dir_input.clone()))
                            .child(
                                div()
                                    .id("save-sftp-backup-dir")
                                    .px(px(10.0))
                                    .py(px(5.0))
                                    .rounded(px(5.0))
                                    .bg(rgb(theme.accent))
                                    .text_xs()
                                    .text_color(rgb(0xffffff))
                                    .flex()
                                    .items_center()
                                    .gap(px(4.0))
                                    .cursor_pointer()
                                    .on_mouse_down(
                                        MouseButton::Left,
                                        cx.listener(|this, _ev, _w, cx| {
                                            let val = this.sftp_backup_dir_input.read(cx).value().trim().to_string();
                                            this.settings.sftp.backup_dir = val;
                                            this.persist_settings();
                                            this.push_toast(
                                                crate::toast::ToastLevel::Success,
                                                "已保存备份目录",
                                                this.settings.sftp.resolved_backup_dir().display().to_string(),
                                                cx,
                                            );
                                            cx.notify();
                                        }),
                                    )
                                    .child(icon(ICON_FOLDER, 12.0, 0xffffff))
                                    .child("保存"),
                            ),
                    ),
            )
            .child({
                let mut mappings_box = div()
                    .pt(px(8.0))
                    .flex()
                    .flex_col()
                    .gap(px(6.0))
                    .child(
                        div()
                            .text_size(px(11.0))
                            .text_color(rgb(theme.text_muted))
                            .child("文件类型映射（用于 SFTP 属性与单栏类型列）"),
                    )
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(6.0))
                            .child(div().w(px(110.0)).child(self.sftp_ext_input.clone()))
                            .child(div().flex_1().child(self.sftp_label_input.clone()))
                            .child(
                                div()
                                    .id("add-sftp-filetype")
                                    .px(px(10.0))
                                    .py(px(5.0))
                                    .rounded(px(5.0))
                                    .bg(rgb(theme.accent))
                                    .text_xs()
                                    .text_color(rgb(0xffffff))
                                    .flex()
                                    .items_center()
                                    .gap(px(4.0))
                                    .cursor_pointer()
                                    .on_mouse_down(
                                        MouseButton::Left,
                                        cx.listener(|this, _ev, _w, cx| {
                                            let raw_ext = this.sftp_ext_input.read(cx).value().trim().to_string();
                                            let raw_lbl = this.sftp_label_input.read(cx).value().trim().to_string();
                                            if raw_ext.is_empty() || raw_lbl.is_empty() {
                                                this.push_toast(
                                                    crate::toast::ToastLevel::Warning,
                                                    "请填写完整",
                                                    "扩展名和类型名称均不能为空",
                                                    cx,
                                                );
                                                return;
                                            }
                                            let ext = if raw_ext.starts_with('.') {
                                                raw_ext.to_ascii_lowercase()
                                            } else {
                                                format!(".{}", raw_ext.to_ascii_lowercase())
                                            };
                                            if let Some(existing) = this
                                                .settings
                                                .sftp
                                                .file_type_mappings
                                                .iter_mut()
                                                .find(|m| m.extension.eq_ignore_ascii_case(&ext))
                                            {
                                                existing.label_zh = raw_lbl.clone();
                                                existing.label_en = raw_lbl.clone();
                                                existing.label = raw_lbl.clone();
                                            } else {
                                                this.settings.sftp.file_type_mappings.insert(
                                                    0,
                                                    hypershell_core::FileTypeMapping {
                                                        extension: ext.clone(),
                                                        label_zh: raw_lbl.clone(),
                                                        label_en: raw_lbl.clone(),
                                                        label: raw_lbl.clone(),
                                                    },
                                                );
                                            }
                                            this.sftp_ext_input.update(cx, |i, cx| i.set_value("", cx));
                                            this.sftp_label_input.update(cx, |i, cx| i.set_value("", cx));
                                            this.persist_settings();
                                            this.push_toast(
                                                crate::toast::ToastLevel::Success,
                                                "已保存文件类型",
                                                format!("{ext} -> {raw_lbl}"),
                                                cx,
                                            );
                                            cx.notify();
                                        }),
                                    )
                                    .child(icon(ICON_PLUS, 12.0, 0xffffff))
                                    .child("新增/更新"),
                            ),
                    );

                let mut chips = div().flex().flex_wrap().gap(px(5.0));
                let cur_locale = self.settings.locale;
                for (idx, m) in self.settings.sftp.file_type_mappings.iter().enumerate() {
                    let ext_del = m.extension.clone();
                    let disp_label = m.display_label(cur_locale).to_string();
                    chips = chips.child(
                        div()
                            .px(px(7.0))
                            .py(px(3.0))
                            .rounded(px(4.0))
                            .bg(rgb(theme.bg_surface))
                            .border_1()
                            .border_color(rgb(theme.border))
                            .flex()
                            .items_center()
                            .gap(px(5.0))
                            .text_size(px(10.5))
                            .child(
                                div()
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(rgb(theme.accent))
                                    .child(m.extension.clone()),
                            )
                            .child(div().text_color(rgb(theme.text_secondary)).child(disp_label))
                            .child(
                                div()
                                    .id(("del-sftp-ft", idx))
                                    .text_color(rgb(theme.text_muted))
                                    .cursor_pointer()
                                    .hover(move |s| s.text_color(rgb(theme.danger)))
                                    .on_mouse_down(
                                        MouseButton::Left,
                                        cx.listener(move |this, _ev, _w, cx| {
                                            this.settings
                                                .sftp
                                                .file_type_mappings
                                                .retain(|x| x.extension != ext_del);
                                            this.persist_settings();
                                            cx.notify();
                                        }),
                                    )
                                    .child("×"),
                            ),
                    );
                }
                mappings_box = mappings_box.child(chips);
                mappings_box
            })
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

    fn render_settings_mcp(
        &self,
        theme: &AppTheme,
        locale: Locale,
        cx: &mut Context<Self>,
    ) -> Div {
        let running = self.mcp_handle.is_some();
        let bind_host = &self.settings.mcp.host;
        let port = self.settings.mcp.port;
        let allow_lan = bind_host == "0.0.0.0";
        let local_url = format!("http://127.0.0.1:{port}/mcp");
        let status_addr = format!("{bind_host}:{port} ({local_url})");
        let tok_raw = self.settings.mcp.token.clone();
        let tok_disp = if self.mcp_token_visible {
            tok_raw.clone()
        } else {
            mask_secret_token(&tok_raw)
        };
        let tok_for_copy = tok_raw.clone();
        let snippet = format!(
            "{{\n  \"mcpServers\": {{\n    \"hypershell-gpui\": {{\n      \"serverUrl\": \"{local_url}\",\n      \"headers\": {{ \"Authorization\": \"Bearer {tok_raw}\" }}\n    }}\n  }}\n}}"
        );
        let snippet_for_copy = snippet.clone();

        let mcp_chk_row = |id: &'static str, title: &str, desc: &str, checked: bool| {
            div()
                .id(id)
                .py(px(6.0))
                .flex()
                .items_center()
                .justify_between()
                .gap(px(12.0))
                .cursor_pointer()
                .child(
                    div()
                        .flex_1()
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
                .child(checkbox_box(checked, theme))
        };

        div()
            .flex()
            .flex_col()
            .gap(px(12.0))
            // 顶部状态卡片
            .child(
                div()
                    .px(px(14.0))
                    .py(px(12.0))
                    .rounded(px(8.0))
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
                            .gap(px(4.0))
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
                                            .bg(rgb(if running {
                                                theme.success
                                            } else {
                                                theme.text_muted
                                            })),
                                    )
                                    .child(
                                        div()
                                            .text_xs()
                                            .font_weight(FontWeight::SEMIBOLD)
                                            .text_color(rgb(theme.text_primary))
                                            .child(if running {
                                                "MCP 服务运行中"
                                            } else {
                                                "MCP 服务未运行"
                                            }),
                                    ),
                            )
                            .child(
                                div()
                                    .text_size(px(11.0))
                                    .text_color(rgb(theme.text_muted))
                                    .child(status_addr),
                            ),
                    )
                    .child(
                        div()
                            .id("mcp-status-refresh")
                            .px(px(10.0))
                            .py(px(5.0))
                            .rounded(px(6.0))
                            .bg(rgb(theme.bg_canvas))
                            .border_1()
                            .border_color(rgb(theme.border))
                            .text_xs()
                            .text_color(rgb(theme.text_primary))
                            .cursor_pointer()
                            .hover(move |s| s.bg(rgb(theme.bg_hover)))
                            .on_mouse_down(
                                MouseButton::Left,
                                cx.listener(|this, _ev, _w, cx| {
                                    this.restart_mcp_server(cx);
                                    this.push_toast(
                                        crate::toast::ToastLevel::Info,
                                        "MCP 状态已刷新",
                                        format!(
                                            "{}:{}",
                                            this.settings.mcp.host, this.settings.mcp.port
                                        ),
                                        cx,
                                    );
                                }),
                            )
                            .child("刷新"),
                    ),
            )
            // 服务分区
            .child(div().text_size(px(11.0)).text_color(rgb(theme.text_muted)).child("服务"))
            .child(
                mcp_chk_row(
                    "mcp-toggle-btn",
                    "启用本地 MCP 服务",
                    "启动 MCP 服务，让 Claude Code、Codex、Antigravity 无需知道 IP 或密码即可操作已保存的主机",
                    running,
                )
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(|this, _ev, _window, cx| {
                        this.toggle_mcp_server(cx);
                    }),
                ),
            )
            .child(
                mcp_chk_row(
                    "mcp-lan-toggle",
                    "允许 WSL / 局域网访问 (0.0.0.0)",
                    "改为监听 0.0.0.0（需携带访问令牌鉴权），便于 WSL2 或局域网内的 CLI 直接连接",
                    allow_lan,
                )
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(|this, _ev, _window, cx| {
                        this.settings.mcp.host = if this.settings.mcp.host == "0.0.0.0" {
                            "127.0.0.1".to_string()
                        } else {
                            "0.0.0.0".to_string()
                        };
                        this.restart_mcp_server(cx);
                    }),
                ),
            )
            // 端口行
            .child(
                div()
                    .py(px(4.0))
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap(px(12.0))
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
                                    .child("端口"),
                            )
                            .child(
                                div()
                                    .text_size(px(11.0))
                                    .text_color(rgb(theme.text_muted))
                                    .child("本地监听端口 (1024-65535)"),
                            ),
                    )
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(6.0))
                            .child(div().w(px(96.0)).child(self.mcp_port_input.clone()))
                            .child(
                                div()
                                    .id("mcp-port-apply")
                                    .px(px(10.0))
                                    .py(px(5.0))
                                    .rounded(px(6.0))
                                    .bg(rgb(theme.bg_canvas))
                                    .border_1()
                                    .border_color(rgb(theme.border))
                                    .text_xs()
                                    .text_color(rgb(theme.text_primary))
                                    .cursor_pointer()
                                    .hover(move |s| s.bg(rgb(theme.bg_hover)))
                                    .on_mouse_down(
                                        MouseButton::Left,
                                        cx.listener(|this, _ev, _w, cx| {
                                            let raw = this
                                                .mcp_port_input
                                                .read(cx)
                                                .value()
                                                .trim()
                                                .to_string();
                                            match raw.parse::<u16>() {
                                                Ok(p) if p >= 1024 => {
                                                    this.settings.mcp.port = p;
                                                    this.restart_mcp_server(cx);
                                                    this.push_toast(
                                                        crate::toast::ToastLevel::Success,
                                                        "MCP 端口已更新",
                                                        format!("当前监听端口: {p}"),
                                                        cx,
                                                    );
                                                }
                                                _ => {
                                                    this.push_toast(
                                                        crate::toast::ToastLevel::Warning,
                                                        "无效端口",
                                                        "请输入 1024 - 65535 之间的有效端口号",
                                                        cx,
                                                    );
                                                }
                                            }
                                        }),
                                    )
                                    .child("应用"),
                            ),
                    ),
            )
            // 访问令牌行
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(5.0))
                    .child(
                        div()
                            .text_xs()
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(rgb(theme.text_primary))
                            .child("访问令牌"),
                    )
                    .child(
                        div()
                            .text_size(px(11.0))
                            .text_color(rgb(theme.text_muted))
                            .child("每次 MCP 请求均需在 Authorization: Bearer 请求头中携带"),
                    )
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(6.0))
                            .child(
                                div()
                                    .flex_1()
                                    .h(px(30.0))
                                    .px(px(10.0))
                                    .rounded(px(6.0))
                                    .bg(rgb(theme.bg_canvas))
                                    .border_1()
                                    .border_color(rgb(theme.border))
                                    .flex()
                                    .items_center()
                                    .overflow_hidden()
                                    .text_xs()
                                    .text_color(rgb(theme.text_primary))
                                    .child(tok_disp),
                            )
                            .child(
                                div()
                                    .id("mcp-token-eye")
                                    .px(px(10.0))
                                    .py(px(5.0))
                                    .rounded(px(6.0))
                                    .bg(rgb(theme.bg_canvas))
                                    .border_1()
                                    .border_color(rgb(theme.border))
                                    .text_xs()
                                    .text_color(rgb(theme.text_primary))
                                    .cursor_pointer()
                                    .hover(move |s| s.bg(rgb(theme.bg_hover)))
                                    .on_mouse_down(
                                        MouseButton::Left,
                                        cx.listener(|this, _ev, _w, cx| {
                                            this.mcp_token_visible = !this.mcp_token_visible;
                                            cx.notify();
                                        }),
                                    )
                                    .child(if self.mcp_token_visible { "隐藏" } else { "显示" }),
                            )
                            .child(
                                div()
                                    .id("mcp-token-copy")
                                    .px(px(10.0))
                                    .py(px(5.0))
                                    .rounded(px(6.0))
                                    .bg(rgb(theme.bg_canvas))
                                    .border_1()
                                    .border_color(rgb(theme.border))
                                    .text_xs()
                                    .text_color(rgb(theme.text_primary))
                                    .cursor_pointer()
                                    .hover(move |s| s.bg(rgb(theme.bg_hover)))
                                    .on_mouse_down(
                                        MouseButton::Left,
                                        cx.listener(move |this, _ev, _w, cx| {
                                            if let Ok(mut cb) = arboard::Clipboard::new() {
                                                let _ = cb.set_text(tok_for_copy.clone());
                                                this.push_toast(
                                                    crate::toast::ToastLevel::Success,
                                                    "已复制访问令牌",
                                                    "已复制到剪贴板",
                                                    cx,
                                                );
                                            }
                                        }),
                                    )
                                    .child("复制"),
                            )
                            .child(
                                div()
                                    .id("mcp-token-reset")
                                    .px(px(10.0))
                                    .py(px(5.0))
                                    .rounded(px(6.0))
                                    .bg(rgb(theme.bg_canvas))
                                    .border_1()
                                    .border_color(rgb(theme.border))
                                    .text_xs()
                                    .text_color(rgb(theme.text_primary))
                                    .cursor_pointer()
                                    .hover(move |s| s.bg(rgb(theme.bg_hover)))
                                    .on_mouse_down(
                                        MouseButton::Left,
                                        cx.listener(|this, _ev, _w, cx| {
                                            this.reset_mcp_token(cx);
                                        }),
                                    )
                                    .child("重置令牌"),
                            ),
                    ),
            )
            // 权限分区
            .child(div().h(px(1.0)).bg(rgb(theme.border)))
            .child(div().text_size(px(11.0)).text_color(rgb(theme.text_muted)).child("权限"))
            .child(
                mcp_chk_row(
                    "mcp-remote-exec",
                    "允许执行远程命令",
                    "启用 exec_command 工具",
                    self.settings.mcp.allow_remote_exec,
                )
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(|this, _ev, _w, cx| {
                        this.settings.mcp.allow_remote_exec = !this.settings.mcp.allow_remote_exec;
                        this.persist_settings();
                        cx.notify();
                    }),
                ),
            )
            .child(
                mcp_chk_row(
                    "mcp-local",
                    "允许本地终端执行命令",
                    "启用 list_local_shells 与 exec_local_command 工具",
                    self.settings.mcp.allow_local_exec,
                )
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(|this, _ev, _w, cx| {
                        this.settings.mcp.allow_local_exec = !this.settings.mcp.allow_local_exec;
                        this.persist_settings();
                        cx.notify();
                    }),
                ),
            )
            .child(
                mcp_chk_row(
                    "mcp-read",
                    "允许远程浏览、读取与下载文件",
                    "启用 list_files、read_remote_file 与 download_file 工具",
                    self.settings.mcp.allow_file_read,
                )
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(|this, _ev, _w, cx| {
                        this.settings.mcp.allow_file_read = !this.settings.mcp.allow_file_read;
                        this.persist_settings();
                        cx.notify();
                    }),
                ),
            )
            .child(
                mcp_chk_row(
                    "mcp-write",
                    "允许远程写入与上传文件",
                    "启用 write_remote_file 与 upload_file 工具",
                    self.settings.mcp.allow_file_write,
                )
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(|this, _ev, _w, cx| {
                        this.settings.mcp.allow_file_write = !this.settings.mcp.allow_file_write;
                        this.persist_settings();
                        cx.notify();
                    }),
                ),
            )
            .child(
                div()
                    .pt(px(4.0))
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
                                        this.push_toast(
                                            crate::toast::ToastLevel::Success,
                                            "已复制 MCP 配置",
                                            "JSON 配置已复制到剪贴板",
                                            cx,
                                        );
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
                            .flex()
                            .items_center()
                            .gap(px(5.0))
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
                            .child(icon(ICON_LOGS, 12.0, theme.text_secondary))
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
                                .flex()
                                .items_center()
                                .gap(px(4.0))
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
                                .child(icon(ICON_RESTORE, 11.5, theme.text_secondary))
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
                    .flex()
                    .items_center()
                    .gap(px(5.0))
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
                    .child(icon(ICON_DOWNLOAD, 12.0, 0xffffff))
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
                    .flex()
                    .items_center()
                    .gap(px(5.0))
                    .cursor_pointer()
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(|this, _ev, _window, cx| {
                            this.status_message = "当前已是最新开发版本 v0.4.0".into();
                            cx.notify();
                        }),
                    )
                    .child(icon(ICON_REFRESH, 12.0, theme.text_secondary))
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

    fn render_host_properties_modal(
        &self,
        host_id: &str,
        theme: &AppTheme,
        cx: &mut Context<Self>,
    ) -> Div {
        let host = self.ssh_hosts.iter().find(|h| h.id == host_id).cloned();
        let history = self
            .storage
            .list_connection_history(Some(host_id), 50)
            .unwrap_or_default();
        let conn_count = history.len();
        let last_connected = history
            .first()
            .map(|e| e.connected_at.clone())
            .unwrap_or_else(|| "暂无连接记录".into());

        let prop_row = |label: &str, val: String, mono: bool| {
            let mut val_div = div()
                .flex_1()
                .min_w_0()
                .text_xs()
                .font_weight(FontWeight::MEDIUM)
                .text_color(rgb(theme.text_primary));
            if mono {
                val_div = val_div.font_family("Consolas");
            }
            div()
                .py(px(5.0))
                .border_b_1()
                .border_color(rgb(theme.border))
                .flex()
                .items_center()
                .gap(px(12.0))
                .child(
                    div()
                        .w(px(132.0))
                        .flex_shrink_0()
                        .text_xs()
                        .text_color(rgb(theme.text_muted))
                        .child(label.to_string()),
                )
                .child(val_div.child(val))
        };

        let mut card = div()
            .w(px(540.0))
            .max_h(px(680.0))
            .p(px(18.0))
            .rounded(px(10.0))
            .bg(rgb(theme.bg_surface))
            .border_1()
            .border_color(rgb(theme.border))
            .flex()
            .flex_col()
            .gap(px(8.0))
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .pb(px(4.0))
                    .child(
                        div()
                            .text_sm()
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(rgb(theme.text_primary))
                            .child("主机属性"),
                    )
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(6.0))
                            .child({
                                let hid_refresh = host_id.to_string();
                                let loading = self.host_props_loading.contains(host_id);
                                div()
                                    .id("refresh-host-props")
                                    .px(px(8.0))
                                    .py(px(3.0))
                                    .rounded(px(5.0))
                                    .border_1()
                                    .border_color(rgb(theme.border))
                                    .text_size(px(11.0))
                                    .text_color(rgb(theme.text_secondary))
                                    .cursor_pointer()
                                    .hover(move |s| s.bg(rgb(theme.bg_hover)))
                                    .on_mouse_down(
                                        MouseButton::Left,
                                        cx.listener(move |this, _ev, _window, cx| {
                                            this.refresh_host_properties(hid_refresh.clone(), cx);
                                        }),
                                    )
                                    .child(if loading { "采集中..." } else { "重新采集" })
                            })
                            .child(
                                div()
                                    .id("close-host-props")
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
                    ),
            );

        if let Some(h) = host {
            let auth_desc = match (
                h.identity_file.as_deref().map(str::trim).filter(|s| !s.is_empty()),
                h.password.as_deref().filter(|s| !s.is_empty()),
            ) {
                (Some(key), Some(_)) => format!("私钥 ({key}) + 密码已配置"),
                (Some(key), None) => format!("私钥 ({key})"),
                (None, Some(_)) => "密码已配置".into(),
                (None, None) => "未配置凭据".into(),
            };
            let color_hex = h.color.clone();
            let color_val = parse_hex_color(&h.color, theme.success);
            let h_edit = h.clone();
            let h_ssh = h.clone();
            let h_sftp_id = h.id.clone();

            let mut scroll_content = div()
                .id("host-props-scroll")
                .track_scroll(&self.host_props_scroll)
                .flex_1()
                .min_h_0()
                .pr(px(12.0))
                .flex()
                .flex_col()
                .overflow_y_scroll();

            scroll_content = scroll_content
                .child(prop_row("主机名", h.name.clone(), false))
                .child(prop_row("主机地址", h.hostname.clone(), true))
                .child(prop_row("端口", h.port.to_string(), true))
                .child(prop_row("用户名", h.username.clone(), true))
                .child(prop_row("分组", h.group_name.clone(), false))
                .child(prop_row("认证方式", auth_desc, false))
                .child(
                    div()
                        .py(px(5.0))
                        .border_b_1()
                        .border_color(rgb(theme.border))
                        .flex()
                        .items_center()
                        .gap(px(12.0))
                        .child(
                            div()
                                .w(px(132.0))
                                .flex_shrink_0()
                                .text_xs()
                                .text_color(rgb(theme.text_muted))
                                .child("颜色标记"),
                        )
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap(px(6.0))
                                .child(
                                    div()
                                        .w(px(12.0))
                                        .h(px(12.0))
                                        .rounded_full()
                                        .bg(rgb(color_val)),
                                )
                                .child(
                                    div()
                                        .text_xs()
                                        .font_family("Consolas")
                                        .text_color(rgb(theme.text_primary))
                                        .child(color_hex),
                                ),
                        ),
                )
                .child(prop_row("累计连接次数", format!("{conn_count} 次"), false))
                .child(prop_row("最近连接时间", last_connected, true));

            let sys_loading = self.host_props_loading.contains(host_id);
            let sys_err = self.host_props_error.get(host_id);
            let sys_props = self.host_props_cache.get(host_id);

            scroll_content = scroll_content.child(
                div()
                    .pt(px(8.0))
                    .pb(px(2.0))
                    .border_b_1()
                    .border_color(rgb(theme.border))
                    .text_xs()
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(rgb(theme.accent))
                    .child("系统信息"),
            );

            if let Some(p) = sys_props {
                scroll_content = scroll_content
                    .child(prop_row("操作系统", p.os_name.clone(), false))
                    .child(prop_row("主机名", p.hostname.clone(), true))
                    .child(prop_row("内核版本", p.kernel.clone(), true))
                    .child(prop_row("系统架构", p.arch.clone(), true))
                    .child(prop_row("处理器", p.cpu.clone(), false))
                    .child(prop_row("内存", p.memory.clone(), true))
                    .child(prop_row("运行时间", p.uptime.clone(), true))
                    .child(
                        div()
                            .pt(px(8.0))
                            .pb(px(2.0))
                            .border_b_1()
                            .border_color(rgb(theme.border))
                            .text_xs()
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(rgb(theme.accent))
                            .child("SSH 协商算法"),
                    )
                    .child(prop_row(
                        "密钥交换算法",
                        p.kex_algorithm.clone().unwrap_or_else(|| "—".into()),
                        true,
                    ))
                    .child(prop_row(
                        "主机密钥算法",
                        p.host_key_algorithm.clone().unwrap_or_else(|| "—".into()),
                        true,
                    ))
                    .child(prop_row(
                        "加密算法 (C→S)",
                        p.cipher_c2s.clone().unwrap_or_else(|| "—".into()),
                        true,
                    ))
                    .child(prop_row(
                        "消息认证码 (C→S)",
                        p.mac_c2s.clone().unwrap_or_else(|| "—".into()),
                        true,
                    ))
                    .child(prop_row(
                        "加密算法 (S→C)",
                        p.cipher_s2c.clone().unwrap_or_else(|| "—".into()),
                        true,
                    ))
                    .child(prop_row(
                        "消息认证码 (S→C)",
                        p.mac_s2c.clone().unwrap_or_else(|| "—".into()),
                        true,
                    ))
                    .child(
                        div()
                            .pt(px(6.0))
                            .text_size(px(11.0))
                            .font_family("Consolas")
                            .text_color(rgb(theme.text_muted))
                            .child(format!("采集时间: {}", p.collected_at)),
                    );
            } else if sys_loading {
                scroll_content = scroll_content.child(
                    div()
                        .py(px(6.0))
                        .text_xs()
                        .text_color(rgb(theme.text_muted))
                        .child("正在通过 SSH 采集系统信息..."),
                );
            } else if let Some(err) = sys_err {
                scroll_content = scroll_content.child(
                    div()
                        .py(px(6.0))
                        .text_xs()
                        .text_color(rgb(theme.danger))
                        .child(format!("采集失败: {err}")),
                );
            } else {
                scroll_content = scroll_content.child(
                    div()
                        .py(px(6.0))
                        .text_xs()
                        .text_color(rgb(theme.text_muted))
                        .child("暂无已缓存的系统信息。连接 SSH 后将自动采集保存，或点击右上角「重新采集」。"),
                );
            }

            card = card.child(
                div()
                    .relative()
                    .flex_1()
                    .min_h_0()
                    .flex()
                    .flex_col()
                    .child(scroll_content)
                    .children(render_v_scrollbar(&self.host_props_scroll, theme)),
            );

            card = card
                .child(
                    div()
                        .pt(px(10.0))
                        .flex()
                        .items_center()
                        .justify_end()
                        .gap(px(8.0))
                        .child(
                            div()
                                .id("props-edit-host")
                                .px(px(11.0))
                                .py(px(5.0))
                                .rounded(px(6.0))
                                .border_1()
                                .border_color(rgb(theme.border))
                                .text_xs()
                                .text_color(rgb(theme.text_primary))
                                .cursor_pointer()
                                .hover(move |s| s.bg(rgb(theme.bg_hover)))
                                .on_mouse_down(
                                    MouseButton::Left,
                                    cx.listener(move |this, _ev, window, cx| {
                                        this.open_host_form(Some(&h_edit), window, cx);
                                    }),
                                )
                                .child("编辑主机"),
                        )
                        .child(
                            div()
                                .id("props-open-sftp")
                                .px(px(11.0))
                                .py(px(5.0))
                                .rounded(px(6.0))
                                .border_1()
                                .border_color(rgb(theme.border))
                                .text_xs()
                                .text_color(rgb(theme.text_primary))
                                .cursor_pointer()
                                .hover(move |s| s.bg(rgb(theme.bg_hover)))
                                .on_mouse_down(
                                    MouseButton::Left,
                                    cx.listener(move |this, _ev, _window, cx| {
                                        this.modal = ActiveModal::None;
                                        this.open_sftp_tab(Some(h_sftp_id.clone()), cx);
                                    }),
                                )
                                .child("打开 SFTP"),
                        )
                        .child(
                            div()
                                .id("props-connect-ssh")
                                .px(px(12.0))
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
                                        this.modal = ActiveModal::None;
                                        this.open_ssh_tab(h_ssh.clone(), window, cx);
                                    }),
                                )
                                .child("连接 SSH"),
                        ),
                );
        } else {
            card = card.child(
                div()
                    .text_xs()
                    .text_color(rgb(theme.text_muted))
                    .child("未找到该主机配置"),
            );
        }

        card
    }

    fn render_ops_detail_modal(
        &self,
        title: &str,
        rows: &[(String, String)],
        theme: &AppTheme,
        cx: &mut Context<Self>,
    ) -> Div {
        let mut list = div()
            .id("ops-detail-scroll")
            .max_h(px(420.0))
            .flex()
            .flex_col()
            .overflow_y_scroll();

        for (idx, (label, val)) in rows.iter().enumerate() {
            let copy_val = val.clone();
            list = list.child(
                div()
                    .py(px(7.0))
                    .border_b_1()
                    .border_color(rgb(theme.border))
                    .flex()
                    .items_start()
                    .gap(px(12.0))
                    .child(
                        div()
                            .w(px(108.0))
                            .flex_shrink_0()
                            .text_xs()
                            .text_color(rgb(theme.text_muted))
                            .child(label.clone()),
                    )
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .text_xs()
                            .font_family("Consolas")
                            .text_color(rgb(theme.text_primary))
                            .child(val.clone()),
                    )
                    .child(
                        div()
                            .id(("ops-detail-copy", idx))
                            .w(px(22.0))
                            .h(px(22.0))
                            .flex_shrink_0()
                            .rounded(px(4.0))
                            .flex()
                            .items_center()
                            .justify_center()
                            .cursor_pointer()
                            .hover(move |s| s.bg(rgb(theme.bg_hover)))
                            .on_mouse_down(
                                MouseButton::Left,
                                cx.listener(move |this, _ev, _window, cx| {
                                    if let Ok(mut cb) = arboard::Clipboard::new() {
                                        let _ = cb.set_text(copy_val.clone());
                                        this.status_message = format!("已复制: {copy_val}").into();
                                        cx.notify();
                                    }
                                }),
                            )
                            .child(icon(ICON_COPY, 12.0, theme.text_muted)),
                    ),
            );
        }

        div()
            .w(px(560.0))
            .max_h(px(560.0))
            .p(px(18.0))
            .rounded(px(10.0))
            .bg(rgb(theme.bg_surface))
            .border_1()
            .border_color(rgb(theme.border))
            .shadow_lg()
            .flex()
            .flex_col()
            .gap(px(10.0))
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .pb(px(4.0))
                    .border_b_1()
                    .border_color(rgb(theme.border))
                    .child(
                        div()
                            .text_sm()
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(rgb(theme.text_primary))
                            .child(title.to_string()),
                    )
                    .child(
                        div()
                            .id("ops-detail-close")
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
                                    this.modal = ActiveModal::None;
                                    cx.notify();
                                }),
                            )
                            .child(icon(ICON_CLOSE, 13.0, theme.text_muted)),
                    ),
            )
            .child(list)
    }

    fn render_connection_history_modal(
        &self,
        host_id: Option<&str>,
        theme: &AppTheme,
        cx: &mut Context<Self>,
    ) -> Div {
        let host_obj = host_id.and_then(|id| self.ssh_hosts.iter().find(|h| h.id == id).cloned());
        let title_str = match &host_obj {
            Some(h) => format!("连接历史 · {}", h.name),
            None => "连接历史".into(),
        };
        let entries = self
            .storage
            .list_connection_history(host_id, 50)
            .unwrap_or_default();
        let host_id_clear = host_id.map(str::to_string);

        let mut list = div()
            .id("conn-history-scroll")
            .max_h(px(300.0))
            .overflow_y_scroll()
            .flex()
            .flex_col()
            .gap(px(4.0));

        if entries.is_empty() {
            list = list.child(
                div()
                    .py(px(16.0))
                    .text_xs()
                    .text_color(rgb(theme.text_muted))
                    .child("暂无连接历史记录"),
            );
        } else {
            for (idx, item) in entries.into_iter().enumerate() {
                list = list.child(
                    div()
                        .id(("hist-row", idx))
                        .px(px(10.0))
                        .py(px(6.0))
                        .rounded(px(6.0))
                        .bg(rgb(theme.bg_canvas))
                        .border_1()
                        .border_color(rgb(theme.border))
                        .flex()
                        .items_center()
                        .justify_between()
                        .gap(px(10.0))
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap(px(8.0))
                                .child(
                                    div()
                                        .px(px(6.0))
                                        .py(px(1.0))
                                        .rounded(px(4.0))
                                        .bg(rgb(theme.bg_active))
                                        .text_size(px(10.0))
                                        .text_color(rgb(theme.accent))
                                        .child(item.kind.to_uppercase()),
                                )
                                .child(
                                    div()
                                        .text_xs()
                                        .text_color(rgb(theme.text_primary))
                                        .child(item.target),
                                ),
                        )
                        .child(
                            div()
                                .text_size(px(11.0))
                                .text_color(rgb(theme.text_muted))
                                .child(item.connected_at),
                        ),
                );
            }
        }

        let mut footer = div()
            .pt(px(8.0))
            .flex()
            .items_center()
            .justify_between()
            .child(
                div()
                    .id("hist-clear-btn")
                    .px(px(10.0))
                    .py(px(5.0))
                    .rounded(px(6.0))
                    .border_1()
                    .border_color(rgb(theme.danger))
                    .text_xs()
                    .text_color(rgb(theme.danger))
                    .cursor_pointer()
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(move |this, _ev, _window, cx| {
                            let _ = this
                                .storage
                                .clear_connection_history(host_id_clear.as_deref());
                            this.status_message = "已清空连接历史".into();
                            cx.notify();
                        }),
                    )
                    .child("清空历史"),
            );

        let mut right_btns = div().flex().items_center().gap(px(8.0));
        if let Some(h) = host_obj {
            right_btns = right_btns.child(
                div()
                    .id("hist-reconnect-btn")
                    .px(px(12.0))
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
                            this.modal = ActiveModal::None;
                            this.open_ssh_tab(h.clone(), window, cx);
                        }),
                    )
                    .child("重新连接"),
            );
        }
        right_btns = right_btns.child(
            div()
                .id("hist-close-btn")
                .px(px(10.0))
                .py(px(5.0))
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
                .child("关闭"),
        );
        footer = footer.child(right_btns);

        div()
            .w(px(500.0))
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
                            .child(title_str),
                    )
                    .child(
                        div()
                            .id("close-conn-history")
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
            .child(list)
            .child(footer)
    }

    fn render_sftp_rename_modal(
        &self,
        is_remote: bool,
        old_path: &str,
        input: &gpui::Entity<crate::text_input::TextInput>,
        theme: &AppTheme,
        cx: &mut Context<Self>,
    ) -> Div {
        div()
            .w(px(400.0))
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
                            .child(if is_remote {
                                "重命名远程项目"
                            } else {
                                "重命名本地项目"
                            }),
                    )
                    .child(
                        div()
                            .id("close-sftp-rename")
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
                    .text_size(px(11.0))
                    .text_color(rgb(theme.text_muted))
                    .child(format!("原路径: {old_path}")),
            )
            .child(input.clone())
            .child(
                div()
                    .pt(px(6.0))
                    .flex()
                    .items_center()
                    .justify_end()
                    .gap(px(8.0))
                    .child(
                        div()
                            .id("cancel-sftp-rename")
                            .px(px(12.0))
                            .py(px(5.0))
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
                            .child("取消"),
                    )
                    .child(
                        div()
                            .id("confirm-sftp-rename")
                            .px(px(14.0))
                            .py(px(5.0))
                            .rounded(px(6.0))
                            .bg(rgb(theme.accent))
                            .text_xs()
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(rgb(0xffffff))
                            .cursor_pointer()
                            .on_mouse_down(
                                MouseButton::Left,
                                cx.listener(|this, _ev, _window, cx| {
                                    this.submit_sftp_rename(cx);
                                }),
                            )
                            .child("确认重命名"),
                    ),
            )
    }

    fn render_sftp_remote_props_modal(
        &self,
        entry: &hypershell_plugins::sftp::RemoteFileEntry,
        pending_mode: u32,
        theme: &AppTheme,
        cx: &mut Context<Self>,
    ) -> Div {
        let orig_mode = if entry.permissions == 0 {
            if entry.is_dir { 0o755 } else { 0o644 }
        } else {
            entry.permissions & 0o7777
        };
        let is_dirty = (pending_mode & 0o7777) != orig_mode;
        let orig_perm_str = format!(
            "{:04o} ({})",
            orig_mode,
            crate::sftp_ops::format_mode_rwx(orig_mode)
        );
        let pending_perm_str = format!(
            "{:04o} ({})",
            pending_mode & 0o7777,
            crate::sftp_ops::format_mode_rwx(pending_mode)
        );
        let file_type = hypershell_core::resolve_file_type_label(
            &entry.name,
            entry.is_dir,
            self.settings.locale,
            &self.settings.sftp.file_type_mappings,
        );
        let size_human = if entry.size >= 1024 * 1024 * 1024 {
            format!("{:.2} GB ({} 字节)", entry.size as f64 / (1024.0 * 1024.0 * 1024.0), entry.size)
        } else if entry.size >= 1024 * 1024 {
            format!("{:.1} MB ({} 字节)", entry.size as f64 / (1024.0 * 1024.0), entry.size)
        } else if entry.size >= 1024 {
            format!("{:.1} KB ({} 字节)", entry.size as f64 / 1024.0, entry.size)
        } else {
            format!("{} B ({} 字节)", entry.size, entry.size)
        };
        let mtime_str = if entry.modified == 0 {
            "—".to_string()
        } else {
            use chrono::TimeZone;
            chrono::Local
                .timestamp_opt(entry.modified as i64, 0)
                .single()
                .map(|dt| dt.format("%Y年%m月%d日 %H:%M").to_string())
                .unwrap_or_else(|| "—".into())
        };

        let info_row = |label: &'static str, val: String| {
            div()
                .px(px(18.0))
                .py(px(8.0))
                .border_b_1()
                .border_color(rgb(theme.border))
                .flex()
                .items_center()
                .text_xs()
                .child(div().w(px(120.0)).text_color(rgb(theme.text_muted)).child(label))
                .child(div().flex_1().text_color(rgb(theme.text_primary)).child(val))
        };

        let bit_btn = |id: &'static str, label: &'static str, mask: u32| {
            let active = (pending_mode & mask) != 0;
            div()
                .id(id)
                .w(px(32.0))
                .h(px(28.0))
                .rounded(px(6.0))
                .bg(rgb(if active { theme.bg_active } else { theme.bg_surface }))
                .border_1()
                .border_color(rgb(if active { theme.accent } else { theme.border }))
                .flex()
                .items_center()
                .justify_center()
                .text_xs()
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(rgb(if active { theme.accent } else { theme.text_muted }))
                .cursor_pointer()
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(move |this, _ev, _w, cx| {
                        if let ActiveModal::SftpRemoteProps { ref mut pending_mode, .. } = this.modal {
                            *pending_mode ^= mask;
                            cx.notify();
                        }
                    }),
                )
                .child(label)
        };

        let special_btn = |id: &'static str, label: &'static str, mask: u32| {
            let active = (pending_mode & mask) != 0;
            div()
                .id(id)
                .px(px(10.0))
                .py(px(5.0))
                .rounded(px(6.0))
                .bg(rgb(if active { theme.bg_active } else { theme.bg_surface }))
                .border_1()
                .border_color(rgb(if active { theme.accent } else { theme.border }))
                .text_xs()
                .text_color(rgb(if active { theme.accent } else { theme.text_secondary }))
                .cursor_pointer()
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(move |this, _ev, _w, cx| {
                        if let ActiveModal::SftpRemoteProps { ref mut pending_mode, .. } = this.modal {
                            *pending_mode ^= mask;
                            cx.notify();
                        }
                    }),
                )
                .child(label)
        };

        div()
            .w(px(480.0))
            .rounded(px(10.0))
            .overflow_hidden()
            .bg(rgb(theme.bg_surface))
            .border_1()
            .border_color(rgb(theme.border))
            .shadow_lg()
            .flex()
            .flex_col()
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .child(
                div()
                    .px(px(18.0))
                    .py(px(14.0))
                    .border_b_1()
                    .border_color(rgb(theme.border))
                    .flex()
                    .flex_col()
                    .gap(px(3.0))
                    .child(
                        div()
                            .text_sm()
                            .font_weight(FontWeight::BOLD)
                            .text_color(rgb(theme.text_primary))
                            .child("属性"),
                    )
                    .child(
                        div()
                            .text_xs()
                            .text_color(rgb(theme.text_muted))
                            .child(entry.path.clone()),
                    ),
            )
            .child(info_row("文件类型", file_type))
            .child(info_row("大小", size_human))
            .child(info_row("修改时间", mtime_str))
            .child(info_row("权限", orig_perm_str))
            .child(info_row("所有者 UID", entry.uid.to_string()))
            .child(info_row("组 GID", entry.gid.to_string()))
            .child(
                div()
                    .px(px(18.0))
                    .py(px(12.0))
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
                                    .text_xs()
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(rgb(theme.text_primary))
                                    .child("编辑权限"),
                            )
                            .child(
                                div()
                                    .text_xs()
                                    .text_color(rgb(theme.text_secondary))
                                    .child(pending_perm_str),
                            ),
                    )
                    .child(
                        div()
                            .p(px(12.0))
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
                                    .gap(px(10.0))
                                    .text_size(px(11.0))
                                    .text_color(rgb(theme.text_muted))
                                    .child(div().w(px(76.0)))
                                    .child(div().w(px(32.0)).flex().justify_center().child("R"))
                                    .child(div().w(px(32.0)).flex().justify_center().child("W"))
                                    .child(div().w(px(32.0)).flex().justify_center().child("X")),
                            )
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap(px(10.0))
                                    .child(div().w(px(76.0)).text_xs().text_color(rgb(theme.text_secondary)).child("所有者"))
                                    .child(bit_btn("perm-ur", "R", 0o400))
                                    .child(bit_btn("perm-uw", "W", 0o200))
                                    .child(bit_btn("perm-ux", "X", 0o100)),
                            )
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap(px(10.0))
                                    .child(div().w(px(76.0)).text_xs().text_color(rgb(theme.text_secondary)).child("用户组"))
                                    .child(bit_btn("perm-gr", "R", 0o040))
                                    .child(bit_btn("perm-gw", "W", 0o020))
                                    .child(bit_btn("perm-gx", "X", 0o010)),
                            )
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap(px(10.0))
                                    .child(div().w(px(76.0)).text_xs().text_color(rgb(theme.text_secondary)).child("其他用户"))
                                    .child(bit_btn("perm-or", "R", 0o004))
                                    .child(bit_btn("perm-ow", "W", 0o002))
                                    .child(bit_btn("perm-ox", "X", 0o001)),
                            ),
                    )
                    .child(
                        div()
                            .p(px(10.0))
                            .rounded(px(8.0))
                            .bg(rgb(theme.bg_canvas))
                            .border_1()
                            .border_color(rgb(theme.border))
                            .flex()
                            .flex_col()
                            .gap(px(6.0))
                            .child(
                                div()
                                    .text_size(px(11.0))
                                    .text_color(rgb(theme.text_muted))
                                    .child("特殊权限位"),
                            )
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap(px(8.0))
                                    .child(special_btn("perm-suid", "设置 UID", 0o4000))
                                    .child(special_btn("perm-sgid", "设置 GID", 0o2000))
                                    .child(special_btn("perm-sticky", "粘滞位", 0o1000)),
                            ),
                    ),
            )
            .child(
                div()
                    .px(px(18.0))
                    .py(px(10.0))
                    .border_t_1()
                    .border_color(rgb(theme.border))
                    .flex()
                    .items_center()
                    .justify_between()
                    .child(
                        div()
                            .text_xs()
                            .text_color(rgb(if is_dirty { theme.accent } else { theme.text_muted }))
                            .child(if is_dirty { "有未应用的权限修改" } else { "权限已是最新状态" }),
                    )
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(8.0))
                            .child(
                                div()
                                    .id("reset-sftp-chmod")
                                    .px(px(10.0))
                                    .py(px(5.0))
                                    .rounded(px(6.0))
                                    .text_xs()
                                    .text_color(rgb(theme.text_secondary))
                                    .cursor_pointer()
                                    .on_mouse_down(
                                        MouseButton::Left,
                                        cx.listener(move |this, _ev, _w, cx| {
                                            if let ActiveModal::SftpRemoteProps { ref mut pending_mode, .. } = this.modal {
                                                *pending_mode = orig_mode;
                                                cx.notify();
                                            }
                                        }),
                                    )
                                    .child("还原"),
                            )
                            .child(
                                div()
                                    .id("save-sftp-chmod")
                                    .px(px(14.0))
                                    .py(px(5.0))
                                    .rounded(px(6.0))
                                    .bg(rgb(theme.accent))
                                    .text_xs()
                                    .font_weight(FontWeight::MEDIUM)
                                    .text_color(rgb(0xffffff))
                                    .cursor_pointer()
                                    .on_mouse_down(
                                        MouseButton::Left,
                                        cx.listener(|this, _ev, _window, cx| {
                                            this.submit_sftp_chmod(None, cx);
                                        }),
                                    )
                                    .child("应用"),
                            ),
                    ),
            )
            .child(
                div()
                    .px(px(18.0))
                    .py(px(10.0))
                    .border_t_1()
                    .border_color(rgb(theme.border))
                    .flex()
                    .justify_end()
                    .child(
                        div()
                            .id("cancel-sftp-chmod")
                            .px(px(14.0))
                            .py(px(5.0))
                            .rounded(px(6.0))
                            .border_1()
                            .border_color(rgb(theme.border))
                            .text_xs()
                            .text_color(rgb(theme.text_primary))
                            .cursor_pointer()
                            .hover(move |s| s.bg(rgb(theme.bg_hover)))
                            .on_mouse_down(
                                MouseButton::Left,
                                cx.listener(|this, _ev, _window, cx| {
                                    this.modal = ActiveModal::None;
                                    cx.notify();
                                }),
                            )
                            .child("关闭"),
                    ),
            )
    }

    fn render_sftp_delete_confirm_modal(
        &self,
        tab_id: usize,
        is_remote: bool,
        items: &[(String, bool)],
        theme: &AppTheme,
        cx: &mut Context<Self>,
    ) -> Div {
        let count = items.len();
        let items_backup = items.to_vec();
        let items_direct = items.to_vec();
        div()
            .w(px(380.0))
            .p(px(20.0))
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
                    .text_sm()
                    .font_weight(FontWeight::BOLD)
                    .text_color(rgb(theme.text_primary))
                    .child("删除"),
            )
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(4.0))
                    .child(
                        div()
                            .text_xs()
                            .text_color(rgb(theme.text_primary))
                            .child(format!("确定删除 {count} 个项目吗？")),
                    )
                    .child(
                        div()
                            .text_size(px(11.0))
                            .text_color(rgb(theme.text_muted))
                            .child(if is_remote {
                                "请选择删除前是否先打包下载到本地备份目录以防止误删。"
                            } else {
                                "本地文件删除后无法恢复，请确认。"
                            }),
                    ),
            )
            .child(
                div()
                    .pt(px(6.0))
                    .flex()
                    .items_center()
                    .justify_end()
                    .gap(px(8.0))
                    .child(
                        div()
                            .id("sftp-del-cancel")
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
                                cx.listener(|this, _ev, _w, cx| {
                                    this.modal = ActiveModal::None;
                                    cx.notify();
                                }),
                            )
                            .child("取消"),
                    )
                    .children(is_remote.then(|| {
                        div()
                            .id("sftp-del-backup")
                            .px(px(12.0))
                            .py(px(6.0))
                            .rounded(px(6.0))
                            .bg(rgb(theme.bg_canvas))
                            .border_1()
                            .border_color(rgb(theme.warning))
                            .text_xs()
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(rgb(theme.warning))
                            .cursor_pointer()
                            .hover(move |s| s.bg(rgb(theme.bg_hover)))
                            .on_mouse_down(
                                MouseButton::Left,
                                cx.listener(move |this, _ev, _w, cx| {
                                    this.sftp_execute_delete(
                                        tab_id,
                                        true,
                                        items_backup.clone(),
                                        true,
                                        cx,
                                    );
                                }),
                            )
                            .child("备份后删除")
                    }))
                    .child(
                        div()
                            .id("sftp-del-direct")
                            .px(px(14.0))
                            .py(px(6.0))
                            .rounded(px(6.0))
                            .bg(rgb(theme.danger))
                            .text_xs()
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(rgb(0xffffff))
                            .cursor_pointer()
                            .on_mouse_down(
                                MouseButton::Left,
                                cx.listener(move |this, _ev, _w, cx| {
                                    this.sftp_execute_delete(
                                        tab_id,
                                        is_remote,
                                        items_direct.clone(),
                                        false,
                                        cx,
                                    );
                                }),
                            )
                            .child("物理删除"),
                    ),
            )
    }

    fn render_sftp_conflict_modal(
        &self,
        direction: crate::sftp_ops::SftpTransferDirection,
        target_dir: &str,
        conflicts: &[crate::sftp_ops::ConflictTransferItem],
        decide_each: bool,
        theme: &AppTheme,
        cx: &mut Context<Self>,
    ) -> Div {
        use crate::sftp_ops::{ConflictResolution, SftpTransferDirection};
        let count = conflicts.len();
        let verb = match direction {
            SftpTransferDirection::Upload => "正在上传到",
            SftpTransferDirection::Download => "正在下载到",
            SftpTransferDirection::LocalCopy | SftpTransferDirection::RemoteCopy => "正在复制到",
            SftpTransferDirection::LocalMove | SftpTransferDirection::RemoteMove => "正在移动到",
        };

        let header = div()
            .px(px(18.0))
            .py(px(12.0))
            .border_b_1()
            .border_color(rgb(theme.border))
            .flex()
            .items_center()
            .justify_between()
            .child(
                div()
                    .text_sm()
                    .font_weight(FontWeight::BOLD)
                    .text_color(rgb(theme.text_primary))
                    .child(format!("{count} 个文件冲突")),
            )
            .child(
                div()
                    .id("conflict-close-x")
                    .p(px(4.0))
                    .cursor_pointer()
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(|this, _ev, _w, cx| {
                            this.modal = ActiveModal::None;
                            cx.notify();
                        }),
                    )
                    .child(icon(ICON_CLOSE, 14.0, theme.text_muted)),
            );

        if !decide_each {
            let opt_btn = |id: &'static str, label: &'static str, action: Option<ConflictResolution>| {
                div()
                    .id(id)
                    .w_full()
                    .px(px(14.0))
                    .py(px(10.0))
                    .rounded(px(6.0))
                    .bg(rgb(theme.bg_canvas))
                    .border_1()
                    .border_color(rgb(theme.border))
                    .text_xs()
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(rgb(theme.text_primary))
                    .cursor_pointer()
                    .hover(move |s| s.bg(rgb(theme.bg_hover)).border_color(rgb(theme.accent)))
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(move |this, _ev, _w, cx| match action {
                            Some(res) => this.sftp_resolve_conflict_all(res, cx),
                            None => {
                                if let ActiveModal::SftpConflict { ref mut decide_each, .. } = this.modal {
                                    *decide_each = true;
                                    cx.notify();
                                }
                            }
                        }),
                    )
                    .child(label)
            };

            return div()
                .w(px(460.0))
                .rounded(px(10.0))
                .overflow_hidden()
                .bg(rgb(theme.bg_surface))
                .border_1()
                .border_color(rgb(theme.border))
                .shadow_lg()
                .flex()
                .flex_col()
                .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                .child(header)
                .child(
                    div()
                        .p(px(18.0))
                        .flex()
                        .flex_col()
                        .gap(px(10.0))
                        .child(
                            div()
                                .text_xs()
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(rgb(theme.text_primary))
                                .child("如何处理这些文件？"),
                        )
                        .child(
                            div()
                                .text_size(px(11.0))
                                .text_color(rgb(theme.text_muted))
                                .child(format!("{verb} {target_dir} · 目标位置有 {count} 个同名项目。")),
                        )
                        .child(opt_btn("conflict-all-replace", "替换目标中的文件", Some(ConflictResolution::Replace)))
                        .child(opt_btn("conflict-all-skip", "跳过这些文件", Some(ConflictResolution::Skip)))
                        .child(opt_btn("conflict-decide-each", "让我决定每个文件", None)),
                )
                .child(
                    div()
                        .px(px(18.0))
                        .py(px(10.0))
                        .border_t_1()
                        .border_color(rgb(theme.border))
                        .flex()
                        .justify_end()
                        .child(
                            div()
                                .id("conflict-cancel")
                                .px(px(12.0))
                                .py(px(5.0))
                                .rounded(px(6.0))
                                .border_1()
                                .border_color(rgb(theme.border))
                                .text_xs()
                                .text_color(rgb(theme.text_secondary))
                                .cursor_pointer()
                                .on_mouse_down(
                                    MouseButton::Left,
                                    cx.listener(|this, _ev, _w, cx| {
                                        this.modal = ActiveModal::None;
                                        cx.notify();
                                    }),
                                )
                                .child("取消"),
                        ),
                );
        }

        // Per-file decision view (图 13)
        let all_decided = conflicts.iter().all(|c| c.resolution.is_some());
        let mut list = div()
            .id("conflict-each-scroll")
            .max_h(px(360.0))
            .overflow_y_scroll()
            .flex()
            .flex_col();

        for (idx, c) in conflicts.iter().enumerate() {
            let cur = c.resolution;
            let choice_btn = |sub: &'static str, label: &'static str, target_res: ConflictResolution| {
                let active = cur == Some(target_res);
                div()
                    .id((sub, idx))
                    .flex_1()
                    .py(px(6.0))
                    .rounded(px(6.0))
                    .bg(rgb(if active { theme.bg_active } else { theme.bg_canvas }))
                    .border_1()
                    .border_color(rgb(if active { theme.accent } else { theme.border }))
                    .flex()
                    .items_center()
                    .justify_center()
                    .text_xs()
                    .font_weight(if active { FontWeight::SEMIBOLD } else { FontWeight::NORMAL })
                    .text_color(rgb(if active { theme.accent } else { theme.text_primary }))
                    .cursor_pointer()
                    .hover(move |s| s.bg(rgb(theme.bg_hover)))
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(move |this, _ev, _w, cx| {
                            if let ActiveModal::SftpConflict { ref mut conflicts, .. } = this.modal {
                                if let Some(entry) = conflicts.get_mut(idx) {
                                    entry.resolution = Some(target_res);
                                }
                                cx.notify();
                            }
                        }),
                    )
                    .child(label)
            };

            list = list.child(
                div()
                    .px(px(18.0))
                    .py(px(10.0))
                    .border_b_1()
                    .border_color(rgb(theme.border))
                    .flex()
                    .flex_col()
                    .gap(px(6.0))
                    .child(
                        div()
                            .text_xs()
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(rgb(theme.text_primary))
                            .child(c.item.name.clone()),
                    )
                    .child(
                        div()
                            .text_size(px(10.5))
                            .text_color(rgb(theme.text_muted))
                            .child(c.item.dst_path.clone()),
                    )
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(8.0))
                            .child(choice_btn("c-rep", "替换", ConflictResolution::Replace))
                            .child(choice_btn("c-skip", "跳过", ConflictResolution::Skip))
                            .child(choice_btn("c-ren", "重命名副本", ConflictResolution::RenameCopy)),
                    ),
            );
        }

        div()
            .w(px(520.0))
            .rounded(px(10.0))
            .overflow_hidden()
            .bg(rgb(theme.bg_surface))
            .border_1()
            .border_color(rgb(theme.border))
            .shadow_lg()
            .flex()
            .flex_col()
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .child(header)
            .child(
                div()
                    .px(px(18.0))
                    .py(px(8.0))
                    .border_b_1()
                    .border_color(rgb(theme.border))
                    .text_xs()
                    .text_color(rgb(theme.text_muted))
                    .child("请分别选择如何处理每个冲突文件。"),
            )
            .child(list)
            .child(
                div()
                    .px(px(18.0))
                    .py(px(10.0))
                    .border_t_1()
                    .border_color(rgb(theme.border))
                    .flex()
                    .items_center()
                    .justify_between()
                    .child(
                        div()
                            .id("conflict-back")
                            .px(px(12.0))
                            .py(px(5.0))
                            .rounded(px(6.0))
                            .border_1()
                            .border_color(rgb(theme.border))
                            .text_xs()
                            .text_color(rgb(theme.text_secondary))
                            .cursor_pointer()
                            .on_mouse_down(
                                MouseButton::Left,
                                cx.listener(|this, _ev, _w, cx| {
                                    if let ActiveModal::SftpConflict { ref mut decide_each, .. } = this.modal {
                                        *decide_each = false;
                                        cx.notify();
                                    }
                                }),
                            )
                            .child("后退"),
                    )
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(8.0))
                            .child(
                                div()
                                    .id("conflict-cancel-2")
                                    .px(px(12.0))
                                    .py(px(5.0))
                                    .rounded(px(6.0))
                                    .border_1()
                                    .border_color(rgb(theme.border))
                                    .text_xs()
                                    .text_color(rgb(theme.text_secondary))
                                    .cursor_pointer()
                                    .on_mouse_down(
                                        MouseButton::Left,
                                        cx.listener(|this, _ev, _w, cx| {
                                            this.modal = ActiveModal::None;
                                            cx.notify();
                                        }),
                                    )
                                    .child("取消"),
                            )
                            .child(
                                div()
                                    .id("conflict-continue")
                                    .px(px(14.0))
                                    .py(px(5.0))
                                    .rounded(px(6.0))
                                    .bg(rgb(if all_decided { theme.accent } else { theme.border }))
                                    .text_xs()
                                    .font_weight(FontWeight::MEDIUM)
                                    .text_color(rgb(if all_decided { 0xffffff } else { theme.text_muted }))
                                    .cursor_pointer()
                                    .on_mouse_down(
                                        MouseButton::Left,
                                        cx.listener(move |this, _ev, _w, cx| {
                                            if all_decided {
                                                this.sftp_apply_conflict_decisions(cx);
                                            }
                                        }),
                                    )
                                    .child("继续"),
                            ),
                    ),
            )
    }
}
