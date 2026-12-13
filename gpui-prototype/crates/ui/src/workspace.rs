use crate::icons::{
    ICON_ACTIVITY, ICON_CHEVRON_DOWN, ICON_CHEVRON_RIGHT, ICON_CLOSE, ICON_CMD, ICON_GLOBE,
    ICON_LOGS, ICON_MAXIMIZE, ICON_MINIMIZE, ICON_MOON, ICON_PALETTE, ICON_PLUS, ICON_POWERSHELL,
    ICON_REFRESH, ICON_SEARCH, ICON_SERVER, ICON_SETTINGS, ICON_SIDEBAR, ICON_SPLIT, ICON_SUN,
    ICON_TERMINAL, ICON_WSL, icon,
};
use gpui::{
    AppContext, Context, Entity, FontWeight, InteractiveElement, IntoElement, MouseButton,
    ParentElement, Render, SharedString, Styled, Window, WindowControlArea, div, px, rgb,
};
use hypershell_core::{
    AppSettings, Locale, SshHostEntry, ThemeVariant, all_themes, load_settings, load_ssh_hosts,
    save_settings, t, theme_by_id,
};
use hypershell_ssh::spawn_ssh_session;
use hypershell_terminal::{
    LocalShellProfile, NativeTerminalView, TerminalOptions, detect_local_shells, spawn_local_pty,
};
use portable_pty::{Child, PtySize};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SessionKind {
    Local,
    Ssh,
}

struct TerminalTab {
    id: usize,
    title: SharedString,
    kind: SessionKind,
    icon_path: &'static str,
    view: Entity<NativeTerminalView>,
    child: Option<Box<dyn Child + Send + Sync>>,
}

fn shell_icon(id: &str) -> &'static str {
    if id.starts_with("wsl") {
        return ICON_WSL;
    }
    match id {
        "pwsh" | "powershell" => ICON_POWERSHELL,
        "cmd" => ICON_CMD,
        _ => ICON_TERMINAL,
    }
}

pub struct HyperShellWorkspace {
    settings: AppSettings,
    sidebar_open: bool,
    local_expanded: bool,
    ssh_expanded: bool,
    local_shells: Vec<LocalShellProfile>,
    ssh_hosts: Vec<SshHostEntry>,
    tabs: Vec<TerminalTab>,
    active_tab_id: Option<usize>,
    split_tab_id: Option<usize>,
    next_tab_id: usize,
    status_message: SharedString,
}

impl HyperShellWorkspace {
    pub fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let settings = load_settings();
        let local_shells = detect_local_shells();
        let ssh_hosts = load_ssh_hosts();
        let ready = t(settings.locale, "Ready");
        let mut workspace = Self {
            settings,
            sidebar_open: true,
            local_expanded: true,
            ssh_expanded: true,
            local_shells,
            ssh_hosts,
            tabs: Vec::new(),
            active_tab_id: None,
            split_tab_id: None,
            next_tab_id: 1,
            status_message: ready.into(),
        };

        if let Some(default_shell) = workspace.local_shells.first().cloned() {
            workspace.open_local_tab(default_shell, false, window, cx);
        }

        workspace
    }

    fn current_terminal_options(&self) -> TerminalOptions {
        let theme = theme_by_id(self.settings.theme);
        let mut opts = TerminalOptions::with_palette(theme.terminal);
        opts.font_size = self.settings.font_size;
        opts.font_family = self.settings.font_family.clone();
        opts
    }

    fn open_local_tab(
        &mut self,
        profile: LocalShellProfile,
        as_split: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let options = self.current_terminal_options();
        let cols = options.cols as u16;
        let rows = options.rows as u16;

        match spawn_local_pty(&profile, cols, rows) {
            Ok(streams) => {
                let pty_master = streams.master;
                let resize_cb = move |new_cols: usize, new_rows: usize| {
                    let _ = pty_master.lock().resize(PtySize {
                        cols: new_cols.max(2) as u16,
                        rows: new_rows.max(2) as u16,
                        pixel_width: 0,
                        pixel_height: 0,
                    });
                };

                let tab_id = self.next_tab_id;
                self.next_tab_id += 1;

                let view = cx.new(|cx| {
                    NativeTerminalView::new(streams.writer, streams.reader, options, cx)
                        .with_resize_callback(resize_cb)
                });
                view.read(cx).focus_handle().focus(window);

                self.tabs.push(TerminalTab {
                    id: tab_id,
                    title: profile.label.clone().into(),
                    kind: SessionKind::Local,
                    icon_path: shell_icon(&profile.id),
                    view,
                    child: Some(streams.child),
                });
                if as_split && self.active_tab_id.is_some() {
                    self.split_tab_id = Some(tab_id);
                } else {
                    self.active_tab_id = Some(tab_id);
                }
                self.status_message = profile.label.into();
                cx.notify();
            }
            Err(err) => {
                self.status_message = format!("{}: {}", profile.label, err).into();
                cx.notify();
            }
        }
    }

    fn open_ssh_tab(&mut self, host: SshHostEntry, window: &mut Window, cx: &mut Context<Self>) {
        let options = self.current_terminal_options();
        let cols = options.cols as u16;
        let rows = options.rows as u16;
        let streams = spawn_ssh_session(host.clone(), cols, rows);

        let tab_id = self.next_tab_id;
        self.next_tab_id += 1;

        let resizer = streams.resizer;
        let view = cx.new(|cx| {
            NativeTerminalView::new(streams.writer, streams.reader, options, cx)
                .with_resize_callback(move |c, r| resizer(c, r))
        });
        view.read(cx).focus_handle().focus(window);

        self.tabs.push(TerminalTab {
            id: tab_id,
            title: format!("{}@{}", host.username, host.name).into(),
            kind: SessionKind::Ssh,
            icon_path: ICON_SERVER,
            view,
            child: None,
        });
        self.active_tab_id = Some(tab_id);
        self.status_message = format!("{}@{}:{}", host.username, host.hostname, host.port).into();
        cx.notify();
    }

    fn select_tab(&mut self, tab_id: usize, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(tab) = self.tabs.iter().find(|t| t.id == tab_id) {
            if self.split_tab_id == Some(tab_id) {
                self.split_tab_id = self.active_tab_id;
            }
            self.active_tab_id = Some(tab_id);
            tab.view.read(cx).focus_handle().focus(window);
            cx.notify();
        }
    }

    fn close_tab(&mut self, tab_id: usize, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(idx) = self.tabs.iter().position(|t| t.id == tab_id) {
            let mut removed = self.tabs.remove(idx);
            if let Some(ref mut child) = removed.child {
                let _ = child.kill();
            }
            if self.split_tab_id == Some(tab_id) {
                self.split_tab_id = None;
            }
            if self.active_tab_id == Some(tab_id) {
                let next_active = self
                    .tabs
                    .get(idx)
                    .or_else(|| idx.checked_sub(1).and_then(|i| self.tabs.get(i)));
                self.active_tab_id = next_active.map(|t| t.id);
                if self.split_tab_id == self.active_tab_id {
                    self.split_tab_id = None;
                }
                if let Some(tab) = next_active {
                    tab.view.read(cx).focus_handle().focus(window);
                }
            }
            cx.notify();
        }
    }

    fn toggle_split(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(split_id) = self.split_tab_id {
            self.close_tab(split_id, window, cx);
            return;
        }
        if let Some(default_shell) = self.local_shells.first().cloned() {
            self.open_local_tab(default_shell, true, window, cx);
        }
    }

    fn rescan_local_shells(&mut self, cx: &mut Context<Self>) {
        self.local_shells = detect_local_shells();
        self.status_message = format!(
            "{} ({})",
            t(self.settings.locale, "Local"),
            self.local_shells.len()
        )
        .into();
        cx.notify();
    }

    fn apply_theme_to_terminals(&mut self, cx: &mut Context<Self>) {
        let palette = theme_by_id(self.settings.theme).terminal;
        for tab in &self.tabs {
            tab.view.update(cx, |view, cx| {
                view.set_palette(palette, cx);
            });
        }
    }

    fn toggle_dark_light(&mut self, cx: &mut Context<Self>) {
        let current = theme_by_id(self.settings.theme);
        self.settings.theme = match current.variant {
            ThemeVariant::Dark => self.settings.preferred_light_theme,
            ThemeVariant::Light => self.settings.preferred_dark_theme,
        };
        save_settings(&self.settings);
        self.apply_theme_to_terminals(cx);
        cx.notify();
    }

    fn cycle_theme(&mut self, cx: &mut Context<Self>) {
        let themes = all_themes();
        let idx = themes
            .iter()
            .position(|t| t.id == self.settings.theme)
            .unwrap_or(0);
        let next = &themes[(idx + 1) % themes.len()];
        self.settings.theme = next.id;
        match next.variant {
            ThemeVariant::Dark => self.settings.preferred_dark_theme = next.id,
            ThemeVariant::Light => self.settings.preferred_light_theme = next.id,
        }
        save_settings(&self.settings);
        self.apply_theme_to_terminals(cx);
        self.status_message =
            format!("{}: {}", t(self.settings.locale, "Theme"), next.label).into();
        cx.notify();
    }

    fn toggle_locale(&mut self, cx: &mut Context<Self>) {
        self.settings.locale = match self.settings.locale {
            Locale::ZhCn => Locale::En,
            Locale::En => Locale::ZhCn,
        };
        save_settings(&self.settings);
        cx.notify();
    }

    fn reload_ssh_hosts(&mut self, cx: &mut Context<Self>) {
        self.ssh_hosts = load_ssh_hosts();
        self.status_message = format!(
            "{} ({})",
            t(self.settings.locale, "Hosts"),
            self.ssh_hosts.len()
        )
        .into();
        cx.notify();
    }
}

impl Render for HyperShellWorkspace {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = theme_by_id(self.settings.theme);
        let locale = self.settings.locale;

        let active_tab = self
            .active_tab_id
            .and_then(|id| self.tabs.iter().find(|t| t.id == id));
        let split_tab = self
            .split_tab_id
            .and_then(|id| self.tabs.iter().find(|t| t.id == id));

        let active_kind_badge = match active_tab.map(|t| t.kind) {
            Some(SessionKind::Local) => "LOCAL",
            Some(SessionKind::Ssh) => "SSH",
            None => "IDLE",
        };
        let active_title_label = active_tab
            .map(|t| t.title.clone())
            .unwrap_or_else(|| self.status_message.clone());
        let resolved_font = active_tab
            .map(|t| t.view.read(cx).resolved_font_name())
            .unwrap_or_else(|| SharedString::from("—"));

        // ── 0. Custom Seamless Frameless Title Bar (34px, matches Electron HyperShell) ──
        let title_bar = div()
            .h(px(34.0))
            .w_full()
            .flex_shrink_0()
            .flex()
            .items_center()
            .justify_between()
            .bg(rgb(theme.bg_titlebar))
            .border_b_1()
            .border_color(rgb(theme.border))
            .child(
                // Left drag region spacer to keep title centered
                div()
                    .w(px(196.0))
                    .h_full()
                    .window_control_area(WindowControlArea::Drag),
            )
            .child(
                // Centered draggable title
                div()
                    .flex_1()
                    .h_full()
                    .flex()
                    .items_center()
                    .justify_center()
                    .window_control_area(WindowControlArea::Drag)
                    .text_xs()
                    .text_color(rgb(theme.text_secondary))
                    .child("HyperShell"),
            )
            .child(
                // Right-aligned utility icons + Windows window controls
                div()
                    .h_full()
                    .flex()
                    .items_center()
                    .child(
                        div()
                            .id("tb-dark-light")
                            .w(px(32.0))
                            .h_full()
                            .flex()
                            .items_center()
                            .justify_center()
                            .cursor_pointer()
                            .hover(move |s| s.bg(rgb(theme.bg_hover)))
                            .on_mouse_down(
                                MouseButton::Left,
                                cx.listener(|this, _ev, _window, cx| {
                                    this.toggle_dark_light(cx);
                                }),
                            )
                            .child(icon(
                                match theme.variant {
                                    ThemeVariant::Dark => ICON_SUN,
                                    ThemeVariant::Light => ICON_MOON,
                                },
                                14.0,
                                theme.text_secondary,
                            )),
                    )
                    .child(
                        div()
                            .id("tb-palette")
                            .w(px(32.0))
                            .h_full()
                            .flex()
                            .items_center()
                            .justify_center()
                            .cursor_pointer()
                            .hover(move |s| s.bg(rgb(theme.bg_hover)))
                            .on_mouse_down(
                                MouseButton::Left,
                                cx.listener(|this, _ev, _window, cx| {
                                    this.cycle_theme(cx);
                                }),
                            )
                            .child(icon(ICON_PALETTE, 14.0, theme.text_secondary)),
                    )
                    .child(
                        div()
                            .id("tb-locale")
                            .w(px(32.0))
                            .h_full()
                            .flex()
                            .items_center()
                            .justify_center()
                            .cursor_pointer()
                            .hover(move |s| s.bg(rgb(theme.bg_hover)))
                            .on_mouse_down(
                                MouseButton::Left,
                                cx.listener(|this, _ev, _window, cx| {
                                    this.toggle_locale(cx);
                                }),
                            )
                            .child(icon(ICON_GLOBE, 14.0, theme.text_secondary)),
                    )
                    // Minimize
                    .child(
                        div()
                            .id("win-min")
                            .w(px(38.0))
                            .h_full()
                            .flex()
                            .items_center()
                            .justify_center()
                            .cursor_pointer()
                            .window_control_area(WindowControlArea::Min)
                            .hover(move |s| s.bg(rgb(theme.bg_hover)))
                            .on_mouse_down(
                                MouseButton::Left,
                                cx.listener(|_this, _ev, window, _cx| {
                                    window.minimize_window();
                                }),
                            )
                            .child(icon(ICON_MINIMIZE, 13.0, theme.text_secondary)),
                    )
                    // Maximize / Restore
                    .child(
                        div()
                            .id("win-max")
                            .w(px(38.0))
                            .h_full()
                            .flex()
                            .items_center()
                            .justify_center()
                            .cursor_pointer()
                            .window_control_area(WindowControlArea::Max)
                            .hover(move |s| s.bg(rgb(theme.bg_hover)))
                            .on_mouse_down(
                                MouseButton::Left,
                                cx.listener(|_this, _ev, window, _cx| {
                                    window.zoom_window();
                                }),
                            )
                            .child(icon(ICON_MAXIMIZE, 12.0, theme.text_secondary)),
                    )
                    // Close
                    .child(
                        div()
                            .id("win-close")
                            .w(px(40.0))
                            .h_full()
                            .flex()
                            .items_center()
                            .justify_center()
                            .cursor_pointer()
                            .window_control_area(WindowControlArea::Close)
                            .hover(|s| s.bg(rgb(0xe81123)))
                            .on_mouse_down(
                                MouseButton::Left,
                                cx.listener(|_this, _ev, window, _cx| {
                                    window.remove_window();
                                }),
                            )
                            .child(icon(ICON_CLOSE, 13.0, theme.text_secondary)),
                    ),
            );

        // ── 1. Left Activity Bar (42px, matches Electron HyperShell) ──
        let default_shell_for_bar = self.local_shells.first().cloned();
        let activity_bar = div()
            .w(px(42.0))
            .flex_shrink_0()
            .h_full()
            .flex()
            .flex_col()
            .items_center()
            .justify_between()
            .py(px(8.0))
            .bg(rgb(theme.bg_sidebar))
            .border_r_1()
            .border_color(rgb(theme.border))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .items_center()
                    .gap(px(4.0))
                    .child(
                        div()
                            .id("act-sidebar")
                            .w(px(30.0))
                            .h(px(30.0))
                            .rounded(px(6.0))
                            .flex()
                            .items_center()
                            .justify_center()
                            .cursor_pointer()
                            .bg(if self.sidebar_open {
                                rgb(theme.bg_active)
                            } else {
                                rgb(theme.bg_sidebar)
                            })
                            .hover(move |s| s.bg(rgb(theme.bg_hover)))
                            .on_mouse_down(
                                MouseButton::Left,
                                cx.listener(|this, _ev, _window, cx| {
                                    this.sidebar_open = !this.sidebar_open;
                                    cx.notify();
                                }),
                            )
                            .child(icon(
                                ICON_SIDEBAR,
                                16.0,
                                if self.sidebar_open {
                                    theme.text_primary
                                } else {
                                    theme.text_secondary
                                },
                            )),
                    )
                    .child(
                        div()
                            .id("act-search")
                            .w(px(30.0))
                            .h(px(30.0))
                            .rounded(px(6.0))
                            .flex()
                            .items_center()
                            .justify_center()
                            .cursor_pointer()
                            .hover(move |s| s.bg(rgb(theme.bg_hover)))
                            .child(icon(ICON_SEARCH, 15.0, theme.text_secondary)),
                    )
                    .child(
                        div()
                            .id("act-split")
                            .w(px(30.0))
                            .h(px(30.0))
                            .rounded(px(6.0))
                            .flex()
                            .items_center()
                            .justify_center()
                            .cursor_pointer()
                            .bg(if self.split_tab_id.is_some() {
                                rgb(theme.bg_active)
                            } else {
                                rgb(theme.bg_sidebar)
                            })
                            .hover(move |s| s.bg(rgb(theme.bg_hover)))
                            .on_mouse_down(
                                MouseButton::Left,
                                cx.listener(|this, _ev, window, cx| {
                                    this.toggle_split(window, cx);
                                }),
                            )
                            .child(icon(
                                ICON_SPLIT,
                                15.0,
                                if self.split_tab_id.is_some() {
                                    theme.accent
                                } else {
                                    theme.text_secondary
                                },
                            )),
                    )
                    .child(
                        div()
                            .id("act-monitor")
                            .w(px(30.0))
                            .h(px(30.0))
                            .rounded(px(6.0))
                            .flex()
                            .items_center()
                            .justify_center()
                            .cursor_pointer()
                            .hover(move |s| s.bg(rgb(theme.bg_hover)))
                            .child(icon(ICON_ACTIVITY, 15.0, theme.text_secondary)),
                    ),
            )
            .child(
                div()
                    .flex()
                    .flex_col()
                    .items_center()
                    .gap(px(4.0))
                    .child(
                        div()
                            .id("act-new-term")
                            .w(px(30.0))
                            .h(px(30.0))
                            .rounded(px(6.0))
                            .flex()
                            .items_center()
                            .justify_center()
                            .cursor_pointer()
                            .hover(move |s| s.bg(rgb(theme.bg_hover)))
                            .on_mouse_down(
                                MouseButton::Left,
                                cx.listener(move |this, _ev, window, cx| {
                                    if let Some(shell) = default_shell_for_bar.clone() {
                                        this.open_local_tab(shell, false, window, cx);
                                    }
                                }),
                            )
                            .child(icon(ICON_PLUS, 15.0, theme.text_secondary)),
                    )
                    .child(
                        div()
                            .id("act-logs")
                            .w(px(30.0))
                            .h(px(30.0))
                            .rounded(px(6.0))
                            .flex()
                            .items_center()
                            .justify_center()
                            .cursor_pointer()
                            .hover(move |s| s.bg(rgb(theme.bg_hover)))
                            .child(icon(ICON_LOGS, 15.0, theme.text_secondary)),
                    )
                    .child(
                        div()
                            .id("act-settings")
                            .w(px(30.0))
                            .h(px(30.0))
                            .rounded(px(6.0))
                            .flex()
                            .items_center()
                            .justify_center()
                            .cursor_pointer()
                            .hover(move |s| s.bg(rgb(theme.bg_hover)))
                            .on_mouse_down(
                                MouseButton::Left,
                                cx.listener(|this, _ev, _window, cx| {
                                    this.cycle_theme(cx);
                                }),
                            )
                            .child(icon(ICON_SETTINGS, 15.0, theme.text_secondary)),
                    ),
            );

        // ── 2. Collapsible Primary Sidebar (240px, matches Electron HyperShell) ──
        let default_shell_for_new = self.local_shells.first().cloned();
        let sidebar_el = if self.sidebar_open {
            let mut sidebar = div()
                .w(px(240.0))
                .flex_shrink_0()
                .h_full()
                .flex()
                .flex_col()
                .bg(rgb(theme.bg_sidebar))
                .border_r_1()
                .border_color(rgb(theme.border));

            // Centered Brand Header (`HyperShell>_`)
            sidebar = sidebar.child(
                div()
                    .h(px(38.0))
                    .px(px(12.0))
                    .flex()
                    .items_center()
                    .justify_center()
                    .border_b_1()
                    .border_color(rgb(theme.border))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .text_sm()
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(div().text_color(rgb(theme.text_primary)).child("HyperShell"))
                            .child(div().text_color(rgb(theme.accent)).child(">_")),
                    ),
            );

            // Scrollable sidebar body
            let mut body = div().flex_1().flex().flex_col().p(px(10.0)).gap(px(12.0));

            // Section 1: 本地 (Local)
            let mut local_section = div().flex().flex_col().gap(px(4.0)).child(
                div()
                    .id("toggle-local-section")
                    .px(px(4.0))
                    .py(px(2.0))
                    .rounded(px(4.0))
                    .flex()
                    .items_center()
                    .gap(px(5.0))
                    .cursor_pointer()
                    .hover(move |s| s.bg(rgb(theme.bg_hover)))
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(|this, _ev, _window, cx| {
                            this.local_expanded = !this.local_expanded;
                            cx.notify();
                        }),
                    )
                    .child(icon(
                        if self.local_expanded {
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
                            .text_color(rgb(theme.text_secondary))
                            .child(t(locale, "Local")),
                    ),
            );

            if self.local_expanded {
                // Compact action pill row (`新建` | `重新扫描`)
                local_section = local_section.child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(6.0))
                        .px(px(4.0))
                        .pb(px(4.0))
                        .child(
                            div()
                                .id("btn-new-local")
                                .px(px(8.0))
                                .py(px(3.0))
                                .rounded(px(5.0))
                                .bg(rgb(theme.bg_surface))
                                .border_1()
                                .border_color(rgb(theme.border))
                                .text_xs()
                                .text_color(rgb(theme.text_secondary))
                                .cursor_pointer()
                                .hover(move |s| s.bg(rgb(theme.bg_hover)))
                                .on_mouse_down(
                                    MouseButton::Left,
                                    cx.listener(move |this, _ev, window, cx| {
                                        if let Some(shell) = default_shell_for_new.clone() {
                                            this.open_local_tab(shell, false, window, cx);
                                        }
                                    }),
                                )
                                .child(t(locale, "New")),
                        )
                        .child(
                            div()
                                .id("btn-rescan-local")
                                .px(px(8.0))
                                .py(px(3.0))
                                .rounded(px(5.0))
                                .bg(rgb(theme.bg_surface))
                                .border_1()
                                .border_color(rgb(theme.border))
                                .text_xs()
                                .text_color(rgb(theme.text_secondary))
                                .cursor_pointer()
                                .hover(move |s| s.bg(rgb(theme.bg_hover)))
                                .on_mouse_down(
                                    MouseButton::Left,
                                    cx.listener(|this, _ev, _window, cx| {
                                        this.rescan_local_shells(cx);
                                    }),
                                )
                                .child(t(locale, "Rescan")),
                        ),
                );

                for (idx, profile) in self.local_shells.iter().enumerate() {
                    let profile_clone = profile.clone();
                    local_section = local_section.child(
                        div()
                            .id(("local-shell", idx))
                            .px(px(8.0))
                            .py(px(6.0))
                            .rounded(px(6.0))
                            .flex()
                            .items_center()
                            .gap(px(9.0))
                            .cursor_pointer()
                            .hover(move |s| s.bg(rgb(theme.bg_hover)))
                            .on_mouse_down(
                                MouseButton::Left,
                                cx.listener(move |this, _ev, window, cx| {
                                    this.open_local_tab(profile_clone.clone(), false, window, cx);
                                }),
                            )
                            .child(icon(shell_icon(&profile.id), 14.0, theme.text_muted))
                            .child(
                                div()
                                    .text_xs()
                                    .text_color(rgb(theme.text_primary))
                                    .child(profile.label.clone()),
                            ),
                    );
                }
            }
            body = body.child(local_section);

            // Section 2: 主机 (Hosts)
            let mut ssh_section = div().flex().flex_col().gap(px(4.0)).child(
                div()
                    .px(px(4.0))
                    .py(px(2.0))
                    .flex()
                    .items_center()
                    .justify_between()
                    .child(
                        div()
                            .id("toggle-ssh-section")
                            .flex()
                            .items_center()
                            .gap(px(5.0))
                            .cursor_pointer()
                            .on_mouse_down(
                                MouseButton::Left,
                                cx.listener(|this, _ev, _window, cx| {
                                    this.ssh_expanded = !this.ssh_expanded;
                                    cx.notify();
                                }),
                            )
                            .child(icon(
                                if self.ssh_expanded {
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
                                    .text_color(rgb(theme.text_secondary))
                                    .child(t(locale, "Hosts")),
                            ),
                    )
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(2.0))
                            .child(
                                div()
                                    .id("reload-ssh-hosts")
                                    .w(px(22.0))
                                    .h(px(22.0))
                                    .rounded(px(4.0))
                                    .flex()
                                    .items_center()
                                    .justify_center()
                                    .cursor_pointer()
                                    .hover(move |s| s.bg(rgb(theme.bg_hover)))
                                    .on_mouse_down(
                                        MouseButton::Left,
                                        cx.listener(|this, _ev, _window, cx| {
                                            this.reload_ssh_hosts(cx);
                                        }),
                                    )
                                    .child(icon(ICON_REFRESH, 12.0, theme.text_muted)),
                            ),
                    ),
            );

            if self.ssh_expanded {
                // Group subheader: `UNGROUPED · N`
                ssh_section = ssh_section.child(
                    div()
                        .px(px(6.0))
                        .pt(px(2.0))
                        .pb(px(2.0))
                        .text_size(px(10.0))
                        .text_color(rgb(theme.text_muted))
                        .child(format!(
                            "{} · {}",
                            t(locale, "UNGROUPED"),
                            self.ssh_hosts.len()
                        )),
                );

                for (idx, host) in self.ssh_hosts.iter().enumerate() {
                    let host_clone = host.clone();
                    ssh_section = ssh_section.child(
                        div()
                            .id(("ssh-host", idx))
                            .px(px(8.0))
                            .py(px(6.0))
                            .rounded(px(6.0))
                            .flex()
                            .items_center()
                            .gap(px(8.0))
                            .cursor_pointer()
                            .hover(move |s| s.bg(rgb(theme.bg_hover)))
                            .on_mouse_down(
                                MouseButton::Left,
                                cx.listener(move |this, _ev, window, cx| {
                                    this.open_ssh_tab(host_clone.clone(), window, cx);
                                }),
                            )
                            .child(
                                div()
                                    .w(px(7.0))
                                    .h(px(7.0))
                                    .rounded_full()
                                    .flex_shrink_0()
                                    .bg(rgb(theme.success)),
                            )
                            .child(
                                div()
                                    .min_w_0()
                                    .flex_1()
                                    .text_xs()
                                    .font_weight(FontWeight::MEDIUM)
                                    .text_color(rgb(theme.text_primary))
                                    .child(host.name.clone()),
                            ),
                    );
                }
            }
            body = body.child(ssh_section);

            // Clean Electron-style version footer
            sidebar = sidebar.child(body).child(
                div()
                    .h(px(28.0))
                    .px(px(12.0))
                    .border_t_1()
                    .border_color(rgb(theme.border))
                    .flex()
                    .items_center()
                    .justify_end()
                    .text_size(px(11.0))
                    .text_color(rgb(theme.text_muted))
                    .child("HyperShell>_ v0.4.0"),
            );

            Some(sidebar)
        } else {
            None
        };

        // ── 3. Sleek Tab Bar (38px, matches Electron HyperShell) ──
        let mut tabs_strip = div()
            .flex_1()
            .min_w_0()
            .h_full()
            .flex()
            .items_end()
            .gap(px(2.0))
            .pl(px(4.0));

        for tab in &self.tabs {
            let tab_id = tab.id;
            let is_active = self.active_tab_id == Some(tab_id);
            let is_split = self.split_tab_id == Some(tab_id);
            let icon_color = if is_active {
                theme.accent
            } else {
                theme.text_muted
            };
            tabs_strip = tabs_strip.child(
                div()
                    .id(("tab", tab_id))
                    .h(px(34.0))
                    .px(px(12.0))
                    .rounded_t(px(6.0))
                    .flex()
                    .items_center()
                    .gap(px(7.0))
                    .cursor_pointer()
                    .bg(if is_active {
                        rgb(theme.bg_tab_active)
                    } else if is_split {
                        rgb(theme.bg_active)
                    } else {
                        rgb(theme.bg_sidebar)
                    })
                    .border_t_2()
                    .border_color(if is_active {
                        rgb(theme.accent)
                    } else {
                        rgb(theme.bg_sidebar)
                    })
                    .hover(move |s| {
                        if is_active {
                            s
                        } else {
                            s.bg(rgb(theme.bg_hover))
                        }
                    })
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(move |this, _ev, window, cx| {
                            this.select_tab(tab_id, window, cx);
                        }),
                    )
                    .child(icon(tab.icon_path, 13.0, icon_color))
                    .child(
                        div()
                            .text_xs()
                            .font_weight(if is_active {
                                FontWeight::MEDIUM
                            } else {
                                FontWeight::NORMAL
                            })
                            .text_color(if is_active {
                                rgb(theme.text_primary)
                            } else {
                                rgb(theme.text_secondary)
                            })
                            .child(tab.title.clone()),
                    )
                    .child(
                        div()
                            .id(("close-tab", tab_id))
                            .w(px(18.0))
                            .h(px(18.0))
                            .rounded(px(4.0))
                            .flex()
                            .items_center()
                            .justify_center()
                            .hover(move |s| s.bg(rgb(theme.bg_hover)))
                            .on_mouse_down(
                                MouseButton::Left,
                                cx.listener(move |this, _ev, window, cx| {
                                    cx.stop_propagation();
                                    this.close_tab(tab_id, window, cx);
                                }),
                            )
                            .child(icon(ICON_CLOSE, 11.0, theme.text_muted)),
                    ),
            );
        }

        if let Some(default_shell) = self.local_shells.first().cloned() {
            tabs_strip = tabs_strip.child(
                div()
                    .id("new-tab-btn")
                    .mb(px(5.0))
                    .ml(px(4.0))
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
                        cx.listener(move |this, _ev, window, cx| {
                            this.open_local_tab(default_shell.clone(), false, window, cx);
                        }),
                    )
                    .child(icon(ICON_PLUS, 13.0, theme.text_secondary)),
            );
        }

        let tab_bar = div()
            .h(px(38.0))
            .w_full()
            .flex_shrink_0()
            .flex()
            .items_center()
            .justify_between()
            .bg(rgb(theme.bg_sidebar))
            .border_b_1()
            .border_color(rgb(theme.border))
            .child(tabs_strip)
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(4.0))
                    .pr(px(10.0))
                    .child(
                        div()
                            .id("tabbar-split")
                            .w(px(26.0))
                            .h(px(26.0))
                            .rounded(px(5.0))
                            .flex()
                            .items_center()
                            .justify_center()
                            .cursor_pointer()
                            .hover(move |s| s.bg(rgb(theme.bg_hover)))
                            .on_mouse_down(
                                MouseButton::Left,
                                cx.listener(|this, _ev, window, cx| {
                                    this.toggle_split(window, cx);
                                }),
                            )
                            .child(icon(
                                ICON_SPLIT,
                                14.0,
                                if self.split_tab_id.is_some() {
                                    theme.accent
                                } else {
                                    theme.text_muted
                                },
                            )),
                    ),
            );

        // ── 4. Main Terminal Viewport (with optional 50/50 split pane) ──
        let terminal_area = match (active_tab, split_tab) {
            (Some(primary), Some(secondary)) => div()
                .flex_1()
                .min_h_0()
                .w_full()
                .flex()
                .flex_row()
                .child(div().flex_1().h_full().child(primary.view.clone()))
                .child(div().w(px(1.0)).h_full().bg(rgb(theme.border)))
                .child(div().flex_1().h_full().child(secondary.view.clone())),
            (Some(primary), None) => div()
                .flex_1()
                .min_h_0()
                .w_full()
                .child(primary.view.clone()),
            (None, _) => div()
                .flex_1()
                .min_h_0()
                .w_full()
                .flex()
                .flex_col()
                .items_center()
                .justify_center()
                .gap(px(10.0))
                .bg(rgb(theme.bg_canvas))
                .child(icon(ICON_TERMINAL, 36.0, theme.text_muted))
                .child(
                    div()
                        .text_sm()
                        .text_color(rgb(theme.text_secondary))
                        .child(t(
                            locale,
                            "Click a local shell or SSH host in the sidebar to open a terminal.",
                        )),
                ),
        };

        // ── 5. Bottom Status Bar (24px, matches Electron HyperShell) ──
        let status_bar = div()
            .h(px(24.0))
            .w_full()
            .flex_shrink_0()
            .px(px(10.0))
            .flex()
            .items_center()
            .justify_between()
            .bg(rgb(theme.bg_sidebar))
            .border_t_1()
            .border_color(rgb(theme.border))
            .text_size(px(11.0))
            .text_color(rgb(theme.text_muted))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(8.0))
                    .child(
                        div()
                            .w(px(6.0))
                            .h(px(6.0))
                            .rounded_full()
                            .bg(rgb(theme.success)),
                    )
                    .child(
                        div()
                            .text_color(rgb(theme.text_secondary))
                            .child(active_title_label),
                    )
                    .child(
                        div()
                            .px(px(5.0))
                            .py(px(0.5))
                            .rounded(px(3.0))
                            .bg(rgb(theme.bg_surface))
                            .border_1()
                            .border_color(rgb(theme.border))
                            .text_size(px(10.0))
                            .text_color(rgb(theme.text_secondary))
                            .child(active_kind_badge),
                    )
                    .child(div().text_color(rgb(theme.text_muted)).child(resolved_font)),
            )
            .child(div().child(format!(
                "{} {}",
                self.tabs.len(),
                t(locale, "sessions")
            )));

        // ── Root Layout: Custom Titlebar + Workbench Body + Status Bar ──
        let mut middle_row = div()
            .flex_1()
            .min_h_0()
            .w_full()
            .flex()
            .flex_row()
            .child(activity_bar);

        if let Some(sb) = sidebar_el {
            middle_row = middle_row.child(sb);
        }

        middle_row = middle_row.child(
            div()
                .flex_1()
                .min_w_0()
                .h_full()
                .flex()
                .flex_col()
                .child(tab_bar)
                .child(terminal_area),
        );

        div()
            .size_full()
            .flex()
            .flex_col()
            .bg(rgb(theme.bg_canvas))
            .text_color(rgb(theme.text_primary))
            .child(title_bar)
            .child(middle_row)
            .child(status_bar)
    }
}
