use crate::context_menu::{ContextAction, ContextMenuItem};
use crate::icons::{
    ICON_ARROW_LEFT, ICON_ARROW_RIGHT, ICON_ARROW_UP, ICON_BOOKMARK, ICON_CHEVRON_DOWN,
    ICON_CLIPBOARD, ICON_CLOSE, ICON_COLUMNS, ICON_COPY, ICON_DISCONNECT, ICON_FILE,
    ICON_FOLDER_SOLID, ICON_LOGS, ICON_MINIMIZE, ICON_PAUSE, ICON_PLAY, ICON_REFRESH,
    ICON_SCISSORS, ICON_SEARCH, ICON_SYNC, ICON_TRANSFER, ICON_UNDO, icon,
};
use crate::scrollbar::{render_loading_overlay, render_v_scrollbar};
use crate::sftp_ops::{
    PendingTransferItem, SftpDrawerTab, SftpTransferDirection, SftpTransferRecord,
    TransferItemStatus, is_archive_filename,
};
use crate::tooltip::text_tooltip;
use crate::workspace::{
    HyperShellWorkspace, LocalFileEntry, SftpBookmark, SftpSortField, SftpState, list_local_dir,
    save_sftp_bookmarks, truncate_ellipsis,
};
use chrono::{Local, TimeZone};
use gpui::{
    AppContext, Context, Div, ExternalPaths, FontWeight, InteractiveElement, IntoElement,
    KeyDownEvent, MouseButton, MouseDownEvent, ParentElement, Render, StatefulInteractiveElement,
    Styled, Window, div, px, relative, rgb, rgba,
};
use hypershell_core::{AppTheme, Locale, resolve_file_type_label};
use hypershell_plugins::sftp::RemoteFileEntry;
use std::path::PathBuf;
use std::sync::{Arc, Mutex, atomic::Ordering};

fn format_bookmark_path(path: &str, max_chars: usize) -> String {
    if path.chars().count() <= max_chars {
        return path.to_string();
    }
    let sep = if path.contains('\\') && !path.contains('/') {
        '\\'
    } else {
        '/'
    };
    let trimmed = path.trim_end_matches(sep);
    let segments: Vec<&str> = trimmed.split(sep).filter(|s| !s.is_empty()).collect();
    let Some(&tail) = segments.last() else {
        return path.to_string();
    };
    let prefix_len = 2; // "…/" or "…\"
    if tail.chars().count() + prefix_len >= max_chars {
        return format!("…{sep}{tail}");
    }
    let mut kept: Vec<&str> = vec![tail];
    let mut used = tail.chars().count();
    for &seg in segments[..segments.len() - 1].iter().rev() {
        let add = seg.chars().count() + 1; // segment + sep
        if used + add + prefix_len <= max_chars {
            kept.push(seg);
            used += add;
        } else {
            break;
        }
    }
    kept.reverse();
    format!("…{sep}{}", kept.join(&sep.to_string()))
}

fn format_drag_action_hint(verb: &str, first_name: &str, count: usize, target_dir: &str) -> String {
    let short_name = truncate_ellipsis(first_name, 26);
    if count <= 1 {
        format!("{verb} {short_name} 到 {target_dir} 目录下")
    } else {
        format!("{verb} {short_name} 等 {count} 个项目到 {target_dir} 目录下")
    }
}

#[derive(Clone)]
pub(crate) struct DragLocalFiles {
    pub items: Vec<(PathBuf, String, u64)>,
    pub hover_hint: Arc<Mutex<Option<String>>>,
    pub bg: u32,
    pub border: u32,
    pub fg: u32,
}

impl Render for DragLocalFiles {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        let dynamic = self.hover_hint.lock().ok().and_then(|g| g.clone());
        let label = dynamic.unwrap_or_else(|| {
            let short = truncate_ellipsis(&self.items[0].1, 26);
            if self.items.len() == 1 {
                format!("拖拽 {short}")
            } else {
                format!("拖拽 {short} 等 {} 个项目", self.items.len())
            }
        });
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
            .child(label)
    }
}

#[derive(Clone)]
pub(crate) struct DragRemoteFiles {
    pub items: Vec<(String, String, u64)>,
    pub hover_hint: Arc<Mutex<Option<String>>>,
    pub bg: u32,
    pub border: u32,
    pub fg: u32,
}

impl Render for DragRemoteFiles {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        let dynamic = self.hover_hint.lock().ok().and_then(|g| g.clone());
        let label = dynamic.unwrap_or_else(|| {
            let short = truncate_ellipsis(&self.items[0].1, 26);
            if self.items.len() == 1 {
                format!("拖拽 {short}")
            } else {
                format!("拖拽 {short} 等 {} 个项目", self.items.len())
            }
        });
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
            .child(label)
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

fn matches_filter(name: &str, query: &str, case_sensitive: bool, use_regex: bool) -> bool {
    if query.is_empty() {
        return true;
    }
    if use_regex {
        let pattern = if case_sensitive {
            query.to_string()
        } else {
            format!("(?i){query}")
        };
        if let Ok(re) = regex_lite_match(&pattern, name) {
            return re;
        }
    }
    if case_sensitive {
        name.contains(query)
    } else {
        name.to_ascii_lowercase().contains(&query.to_ascii_lowercase())
    }
}

/// Simple wildcard/regex-like matcher supporting `.*`, `.`, `^`, `$`, `|` without adding extra crate deps.
fn regex_lite_match(pattern: &str, text: &str) -> Result<bool, ()> {
    let (ci, pat) = if let Some(rest) = pattern.strip_prefix("(?i)") {
        (true, rest)
    } else {
        (false, pattern)
    };
    let haystack = if ci { text.to_ascii_lowercase() } else { text.to_string() };
    for branch in pat.split('|') {
        let b = if ci { branch.to_ascii_lowercase() } else { branch.to_string() };
        let anchored_start = b.starts_with('^');
        let anchored_end = b.ends_with('$');
        let core = b.trim_start_matches('^').trim_end_matches('$');
        let parts: Vec<&str> = core.split(".*").collect();
        if parts.len() == 1 {
            let matched = match (anchored_start, anchored_end) {
                (true, true) => haystack == core,
                (true, false) => haystack.starts_with(core),
                (false, true) => haystack.ends_with(core),
                (false, false) => haystack.contains(core),
            };
            if matched {
                return Ok(true);
            }
        } else {
            let mut pos = 0usize;
            let mut ok = true;
            for (i, part) in parts.iter().enumerate() {
                if part.is_empty() {
                    continue;
                }
                if i == 0 && anchored_start {
                    if !haystack[pos..].starts_with(part) {
                        ok = false;
                        break;
                    }
                    pos += part.len();
                } else if let Some(found) = haystack[pos..].find(part) {
                    pos += found + part.len();
                } else {
                    ok = false;
                    break;
                }
            }
            if ok && (!anchored_end || haystack.ends_with(parts.last().copied().unwrap_or(""))) {
                return Ok(true);
            }
        }
    }
    Ok(false)
}

fn sftp_nav_local(state: &mut SftpState, target: PathBuf, cx: &mut Context<HyperShellWorkspace>) {
    if state.local_dir != target {
        state.local_history.truncate(state.local_history_idx + 1);
        state.local_history.push(target.clone());
        state.local_history_idx = state.local_history.len().saturating_sub(1);
        state.local_dir = target;
        state.selected_local = None;
        state.selected_local_set.clear();
        state.bookmark_outlined_local = None;
    }
    state.local_entries = list_local_dir(&state.local_dir);
    let disp = state.local_dir.display().to_string();
    let inp = state.local_path_input.clone();
    inp.update(cx, |i, cx| i.set_value(disp, cx));
}

fn sftp_nav_remote(state: &mut SftpState, target: String, cx: &mut Context<HyperShellWorkspace>) {
    let norm = if target.is_empty() {
        "/".to_string()
    } else {
        target
    };
    if state.remote_dir != norm {
        state.remote_history.truncate(state.remote_history_idx + 1);
        state.remote_history.push(norm.clone());
        state.remote_history_idx = state.remote_history.len().saturating_sub(1);
        state.remote_dir = norm.clone();
        state.selected_remote = None;
        state.selected_remote_set.clear();
        state.bookmark_outlined_remote = None;
    }
    let inp = state.remote_path_input.clone();
    inp.update(cx, |i, cx| i.set_value(norm, cx));
}

fn join_remote(dir: &str, name: &str) -> String {
    let base = dir.trim_end_matches('/');
    if base.is_empty() {
        format!("/{name}")
    } else {
        format!("{base}/{name}")
    }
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
        let theme_c = *theme;
        let active_host_id = sftp_state.host_id.clone();
        let filter_query = sftp_state.filter_input.read(cx).value().trim().to_string();
        let filter_cs = sftp_state.filter_case_sensitive;
        let filter_re = sftp_state.filter_regex;
        let folder_blue = 0x2b8ae2;
        let remote_only = sftp_state.remote_only;

        let log_badge_count = sftp_state.op_logs.len();
        let active_pending_count = sftp_state
            .active_transfer
            .as_ref()
            .map(|b| {
                b.items
                    .iter()
                    .filter(|i| matches!(i.status, TransferItemStatus::Pending | TransferItemStatus::Running))
                    .count()
            })
            .unwrap_or(0);
        let transfer_badge_count = active_pending_count + sftp_state.transfer_history.len();

        let tb_btn = |id: (&'static str, usize),
                      icon_path: &'static str,
                      tip: &'static str,
                      active: bool,
                      danger: bool| {
            let col = if danger {
                theme_c.danger
            } else if active {
                theme_c.accent
            } else {
                theme_c.text_secondary
            };
            div()
                .id(id)
                .w(px(26.0))
                .h(px(26.0))
                .rounded(px(5.0))
                .bg(rgb(if active {
                    theme_c.bg_active
                } else {
                    theme_c.bg_sidebar
                }))
                .flex()
                .items_center()
                .justify_center()
                .cursor_pointer()
                .tooltip(text_tooltip(
                    tip,
                    theme_c.bg_surface,
                    theme_c.border,
                    theme_c.text_primary,
                ))
                .hover(move |s| s.bg(rgb(theme_c.bg_hover)))
                .child(icon(icon_path, 14.0, col))
        };

        // ── 1. Top Toolbar (图 7 & 图 8) ──
        let mut right_tools = div()
            .flex()
            .items_center()
            .gap(px(4.0))
            .child(
                tb_btn(("sftp-tb-copy", tab_id), ICON_COPY, "复制 (Ctrl+C)", false, false)
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(move |this, _ev, _w, cx| {
                            this.sftp_copy_selected(tab_id, false, cx);
                        }),
                    ),
            )
            .child(
                tb_btn(("sftp-tb-cut", tab_id), ICON_SCISSORS, "剪切 (Ctrl+X)", false, false)
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(move |this, _ev, _w, cx| {
                            this.sftp_copy_selected(tab_id, true, cx);
                        }),
                    ),
            )
            .child(
                tb_btn(
                    ("sftp-tb-paste", tab_id),
                    ICON_CLIPBOARD,
                    "粘贴 (Ctrl+V)",
                    sftp_state.clipboard.is_some(),
                    false,
                )
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(move |this, _ev, _w, cx| {
                        this.sftp_paste(tab_id, cx);
                    }),
                ),
            );

        // Inline expandable filter bar (图 8)
        if sftp_state.search_open {
            right_tools = right_tools.child(
                div()
                    .h(px(26.0))
                    .px(px(4.0))
                    .rounded(px(6.0))
                    .bg(rgb(theme_c.bg_surface))
                    .border_1()
                    .border_color(rgb(theme_c.accent))
                    .flex()
                    .items_center()
                    .gap(px(3.0))
                    .child(div().w(px(150.0)).child(sftp_state.filter_input.clone()))
                    .child(
                        div()
                            .id(("sftp-flt-close", tab_id))
                            .w(px(22.0))
                            .h(px(20.0))
                            .rounded(px(4.0))
                            .bg(rgb(theme_c.bg_active))
                            .flex()
                            .items_center()
                            .justify_center()
                            .cursor_pointer()
                            .on_mouse_down(
                                MouseButton::Left,
                                cx.listener(move |this, _ev, _w, cx| {
                                    if let Some(s) = this.sftp_state_mut(tab_id) {
                                        s.search_open = false;
                                        s.filter_input.update(cx, |i, cx| i.set_value("", cx));
                                    }
                                    cx.notify();
                                }),
                            )
                            .child(icon(ICON_SEARCH, 12.0, theme_c.accent)),
                    )
                    .child(
                        div()
                            .id(("sftp-flt-aa", tab_id))
                            .px(px(5.0))
                            .h(px(20.0))
                            .rounded(px(4.0))
                            .bg(rgb(if filter_cs {
                                theme_c.bg_active
                            } else {
                                theme_c.bg_surface
                            }))
                            .flex()
                            .items_center()
                            .justify_center()
                            .text_size(px(11.0))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(rgb(if filter_cs {
                                theme_c.accent
                            } else {
                                theme_c.text_muted
                            }))
                            .cursor_pointer()
                            .tooltip(text_tooltip(
                                "区分大小写",
                                theme_c.bg_surface,
                                theme_c.border,
                                theme_c.text_primary,
                            ))
                            .on_mouse_down(
                                MouseButton::Left,
                                cx.listener(move |this, _ev, _w, cx| {
                                    if let Some(s) = this.sftp_state_mut(tab_id) {
                                        s.filter_case_sensitive = !s.filter_case_sensitive;
                                    }
                                    cx.notify();
                                }),
                            )
                            .child("Aa"),
                    )
                    .child(
                        div()
                            .id(("sftp-flt-re", tab_id))
                            .px(px(5.0))
                            .h(px(20.0))
                            .rounded(px(4.0))
                            .bg(rgb(if filter_re {
                                theme_c.bg_active
                            } else {
                                theme_c.bg_surface
                            }))
                            .flex()
                            .items_center()
                            .justify_center()
                            .text_size(px(11.0))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(rgb(if filter_re {
                                theme_c.accent
                            } else {
                                theme_c.text_muted
                            }))
                            .cursor_pointer()
                            .tooltip(text_tooltip(
                                "正则表达式筛选",
                                theme_c.bg_surface,
                                theme_c.border,
                                theme_c.text_primary,
                            ))
                            .on_mouse_down(
                                MouseButton::Left,
                                cx.listener(move |this, _ev, _w, cx| {
                                    if let Some(s) = this.sftp_state_mut(tab_id) {
                                        s.filter_regex = !s.filter_regex;
                                    }
                                    cx.notify();
                                }),
                            )
                            .child(".*"),
                    ),
            );
        } else {
            right_tools = right_tools.child(
                tb_btn(("sftp-tb-search", tab_id), ICON_SEARCH, "筛选 (Ctrl+F)", false, false)
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(move |this, _ev, window, cx| {
                            if let Some(s) = this.sftp_state_mut(tab_id) {
                                s.search_open = true;
                                s.filter_input.read(cx).focus_handle().focus(window);
                            }
                            cx.notify();
                        }),
                    ),
            );
        }

        let drawer_toggle_btn = |id: (&'static str, usize),
                                 icon_path: &'static str,
                                 tip: &'static str,
                                 target_tab: SftpDrawerTab,
                                 badge: usize| {
            let active = sftp_state.bottom_drawer == Some(target_tab)
                && sftp_state.open_drawer_tabs.contains(&target_tab);
            div()
                .relative()
                .child(tb_btn(id, icon_path, tip, active, false).on_mouse_down(
                    MouseButton::Left,
                    cx.listener(move |this, _ev, _w, cx| {
                        if let Some(s) = this.sftp_state_mut(tab_id) {
                            if !s.open_drawer_tabs.contains(&target_tab) {
                                s.open_drawer_tabs.push(target_tab);
                                s.bottom_drawer = Some(target_tab);
                            } else if s.bottom_drawer != Some(target_tab) {
                                s.bottom_drawer = Some(target_tab);
                            } else {
                                s.open_drawer_tabs.retain(|t| *t != target_tab);
                                s.bottom_drawer = s.open_drawer_tabs.last().copied();
                            }
                        }
                        cx.notify();
                    }),
                ))
                .children((badge > 0).then(|| {
                    div()
                        .absolute()
                        .top(px(-2.0))
                        .right(px(-2.0))
                        .px(px(3.5))
                        .rounded_full()
                        .bg(rgb(theme_c.text_muted))
                        .text_size(px(9.0))
                        .text_color(rgb(0xffffff))
                        .child(if badge > 99 { "99+".into() } else { badge.to_string() })
                }))
        };

        right_tools = right_tools
            .child(drawer_toggle_btn(
                ("sftp-tb-bm", tab_id),
                ICON_BOOKMARK,
                "书签管理",
                SftpDrawerTab::Bookmarks,
                0,
            ))
            .child(drawer_toggle_btn(
                ("sftp-tb-oplog", tab_id),
                ICON_LOGS,
                "操作日志管理",
                SftpDrawerTab::OpLog,
                log_badge_count,
            ))
            .child(drawer_toggle_btn(
                ("sftp-tb-sync", tab_id),
                ICON_SYNC,
                "同步管理",
                SftpDrawerTab::Sync,
                0,
            ))
            .child(drawer_toggle_btn(
                ("sftp-tb-transfers", tab_id),
                ICON_TRANSFER,
                "传输管理",
                SftpDrawerTab::Transfers,
                transfer_badge_count,
            ))
            .child(
                tb_btn(("sftp-tb-disconnect", tab_id), ICON_DISCONNECT, "断开 SFTP 连接", false, true)
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(move |this, _ev, window, cx| {
                            this.close_tab(tab_id, window, cx);
                        }),
                    ),
            );

        let top_toolbar = div()
            .h(px(36.0))
            .w_full()
            .flex_shrink_0()
            .px(px(10.0))
            .bg(rgb(theme_c.bg_sidebar))
            .border_b_1()
            .border_color(rgb(theme_c.border))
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
                        tb_btn(
                            ("sftp-tb-undo", tab_id),
                            ICON_UNDO,
                            "撤销上一操作",
                            !sftp_state.undo_stack.is_empty(),
                            false,
                        )
                        .on_mouse_down(
                            MouseButton::Left,
                            cx.listener(move |this, _ev, _w, cx| {
                                this.sftp_undo_last(tab_id, cx);
                            }),
                        ),
                    )
                    .child(
                        tb_btn(
                            ("sftp-tb-dual", tab_id),
                            ICON_COLUMNS,
                            if remote_only {
                                "切换到双栏模式（本地 + 远程）"
                            } else {
                                "切换到仅显示远程服务器"
                            },
                            !remote_only,
                            false,
                        )
                        .on_mouse_down(
                            MouseButton::Left,
                            cx.listener(move |this, _ev, _w, cx| {
                                if let Some(s) = this.sftp_state_mut(tab_id) {
                                    s.remote_only = !s.remote_only;
                                }
                                cx.notify();
                            }),
                        ),
                    ),
            )
            .child(right_tools);

        // ── 2. Build Local Pane (shown when !remote_only) ──
        let local_can_back = sftp_state.local_history_idx > 0;
        let local_can_fwd = sftp_state.local_history_idx + 1 < sftp_state.local_history.len();
        let (l_sort_field, l_sort_asc) = sftp_state.local_sort;

        let mut local_entries: Vec<&LocalFileEntry> = sftp_state
            .local_entries
            .iter()
            .filter(|e| {
                (sftp_state.show_hidden || !e.name.starts_with('.'))
                    && matches_filter(&e.name, &filter_query, filter_cs, filter_re)
            })
            .collect();
        local_entries.sort_by(|a, b| {
            b.is_dir.cmp(&a.is_dir).then_with(|| {
                let ord = match l_sort_field {
                    SftpSortField::Name => a.name.to_ascii_lowercase().cmp(&b.name.to_ascii_lowercase()),
                    SftpSortField::Size => a.size.cmp(&b.size),
                    SftpSortField::Modified => a.modified.cmp(&b.modified),
                };
                if l_sort_asc { ord } else { ord.reverse() }
            })
        });
        let local_dir_count = local_entries.iter().filter(|e| e.is_dir).count();
        let local_file_count = local_entries.len().saturating_sub(local_dir_count);
        let local_total_bytes: u64 = local_entries.iter().filter(|e| !e.is_dir).map(|e| e.size).sum();

        let format_drive_label = |d: &str| -> String {
            let lower = d.to_ascii_lowercase();
            if let Some(rest) = lower
                .strip_prefix("\\\\wsl.localhost\\")
                .or_else(|| lower.strip_prefix("\\\\wsl$\\"))
            {
                let prefix_len = d.len() - rest.len();
                let distro = d[prefix_len..].split('\\').next().unwrap_or("WSL");
                format!("WSL: {distro}")
            } else {
                d.to_string()
            }
        };
        let local_dir_str = sftp_state.local_dir.to_string_lossy().to_string();
        let cur_drive = {
            let lower = local_dir_str.to_ascii_lowercase();
            if let Some(rest) = lower
                .strip_prefix("\\\\wsl.localhost\\")
                .or_else(|| lower.strip_prefix("\\\\wsl$\\"))
            {
                let prefix_len = local_dir_str.len() - rest.len();
                let distro = local_dir_str[prefix_len..]
                    .split('\\')
                    .next()
                    .unwrap_or("");
                format!("{}{}\\", &local_dir_str[..prefix_len], distro)
            } else {
                local_dir_str.chars().take(3).collect::<String>()
            }
        };
        let cur_drive_label = if cur_drive.is_empty() {
            "C:\\".to_string()
        } else {
            format_drive_label(&cur_drive)
        };
        let drives_list = sftp_state.drives.clone();

        let local_nav_bar = div()
            .h(px(34.0))
            .px(px(8.0))
            .bg(rgb(theme_c.bg_sidebar))
            .border_b_1()
            .border_color(rgb(theme_c.border))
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
                        theme_c.bg_surface,
                        theme_c.border,
                        theme_c.text_primary,
                    ))
                    .hover(move |s| s.bg(rgb(theme_c.bg_hover)))
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(move |this, _ev, _w, cx| {
                            if let Some(s) = this.sftp_state_mut(tab_id) {
                                if s.local_history_idx > 0 {
                                    s.local_history_idx -= 1;
                                    let target = s.local_history[s.local_history_idx].clone();
                                    s.local_dir = target.clone();
                                    s.selected_local = None;
                                    s.selected_local_set.clear();
                                    s.local_entries = list_local_dir(&target);
                                    let disp = target.display().to_string();
                                    let inp = s.local_path_input.clone();
                                    inp.update(cx, |i, cx| i.set_value(disp, cx));
                                }
                            }
                            cx.notify();
                        }),
                    )
                    .child(icon(
                        ICON_ARROW_LEFT,
                        13.0,
                        if local_can_back { theme_c.text_secondary } else { theme_c.border },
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
                        theme_c.bg_surface,
                        theme_c.border,
                        theme_c.text_primary,
                    ))
                    .hover(move |s| s.bg(rgb(theme_c.bg_hover)))
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(move |this, _ev, _w, cx| {
                            if let Some(s) = this.sftp_state_mut(tab_id) {
                                if s.local_history_idx + 1 < s.local_history.len() {
                                    s.local_history_idx += 1;
                                    let target = s.local_history[s.local_history_idx].clone();
                                    s.local_dir = target.clone();
                                    s.selected_local = None;
                                    s.selected_local_set.clear();
                                    s.local_entries = list_local_dir(&target);
                                    let disp = target.display().to_string();
                                    let inp = s.local_path_input.clone();
                                    inp.update(cx, |i, cx| i.set_value(disp, cx));
                                }
                            }
                            cx.notify();
                        }),
                    )
                    .child(icon(
                        ICON_ARROW_RIGHT,
                        13.0,
                        if local_can_fwd { theme_c.text_secondary } else { theme_c.border },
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
                        theme_c.bg_surface,
                        theme_c.border,
                        theme_c.text_primary,
                    ))
                    .hover(move |s| s.bg(rgb(theme_c.bg_hover)))
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(move |this, _ev, _w, cx| {
                            let parent = this
                                .sftp_state(tab_id)
                                .and_then(|s| s.local_dir.parent().map(|p| p.to_path_buf()));
                            if let Some(p) = parent {
                                if let Some(s) = this.sftp_state_mut(tab_id) {
                                    sftp_nav_local(s, p, cx);
                                }
                                cx.notify();
                            }
                        }),
                    )
                    .child(icon(ICON_ARROW_UP, 13.0, theme_c.text_secondary)),
            )
            .child(
                div()
                    .id(("sftp-l-refresh", tab_id))
                    .w(px(22.0))
                    .h(px(22.0))
                    .rounded(px(4.0))
                    .flex()
                    .items_center()
                    .justify_center()
                    .cursor_pointer()
                    .tooltip(text_tooltip(
                        "刷新本地目录",
                        theme_c.bg_surface,
                        theme_c.border,
                        theme_c.text_primary,
                    ))
                    .hover(move |s| s.bg(rgb(theme_c.bg_hover)))
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(move |this, _ev, _w, cx| {
                            cx.stop_propagation();
                            let refreshed_dir = if let Some(s) = this.sftp_state_mut(tab_id) {
                                s.local_sort = (SftpSortField::Name, true);
                                s.selected_local = None;
                                s.selected_local_set.clear();
                                s.local_entries = list_local_dir(&s.local_dir);
                                s.drives = crate::workspace::detect_local_drives();
                                Some(s.local_dir.display().to_string())
                            } else {
                                None
                            };
                            if let Some(d) = refreshed_dir {
                                this.push_toast(
                                    crate::toast::ToastLevel::Info,
                                    "已刷新本地目录",
                                    d,
                                    cx,
                                );
                            }
                            cx.notify();
                        }),
                    )
                    .child(icon(ICON_REFRESH, 12.5, theme_c.text_secondary)),
            )
            .children((!drives_list.is_empty()).then(|| {
                let drives_c = drives_list.clone();
                let cur_d = if cur_drive.is_empty() {
                    "C:\\".to_string()
                } else {
                    cur_drive.clone()
                };
                let is_open = self.open_dropdown_id == Some("sftp-drive-dropdown");
                let mut wrap = div().relative().child(
                    div()
                        .id(("sftp-drive-cycle", tab_id))
                        .px(px(7.0))
                        .h(px(26.0))
                        .rounded(px(5.0))
                        .bg(rgb(theme_c.bg_surface))
                        .border_1()
                        .border_color(rgb(if is_open { theme_c.accent } else { theme_c.border }))
                        .flex()
                        .items_center()
                        .gap(px(4.0))
                        .text_size(px(11.0))
                        .text_color(rgb(theme_c.text_primary))
                        .cursor_pointer()
                        .hover(move |s| s.bg(rgb(theme_c.bg_hover)))
                        .on_mouse_down(
                            MouseButton::Left,
                            cx.listener(move |this, _ev, _w, cx| {
                                cx.stop_propagation();
                                if this.open_dropdown_id == Some("sftp-drive-dropdown") {
                                    this.open_dropdown_id = None;
                                } else {
                                    this.open_dropdown_id = Some("sftp-drive-dropdown");
                                }
                                cx.notify();
                            }),
                        )
                        .child(cur_drive_label.clone())
                        .child(icon(ICON_CHEVRON_DOWN, 11.0, theme_c.text_muted)),
                );
                if is_open {
                    let has_wsl = drives_c.iter().any(|d| d.starts_with("\\\\wsl"));
                    let mut menu = div()
                        .absolute()
                        .top(px(28.0))
                        .left_0()
                        .w(px(if has_wsl { 168.0 } else { 76.0 }))
                        .rounded(px(4.0))
                        .overflow_hidden()
                        .bg(rgb(theme_c.bg_surface))
                        .border_1()
                        .border_color(rgb(theme_c.border))
                        .shadow_md()
                        .occlude()
                        .flex()
                        .flex_col()
                        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation());
                    for (di, d) in drives_c.into_iter().enumerate() {
                        let sel = d.eq_ignore_ascii_case(&cur_d);
                        let d_label = format_drive_label(&d);
                        let d_pick = d.clone();
                        menu = menu.child(
                            div()
                                .id(("sftp-drive-opt", di))
                                .w_full()
                                .px(px(8.0))
                                .py(px(5.0))
                                .bg(rgb(if sel { theme_c.accent } else { theme_c.bg_surface }))
                                .text_xs()
                                .whitespace_nowrap()
                                .text_color(rgb(if sel { 0xffffff } else { theme_c.text_primary }))
                                .cursor_pointer()
                                .hover(move |s| if sel { s } else { s.bg(rgb(theme_c.bg_hover)) })
                                .on_mouse_down(
                                    MouseButton::Left,
                                    cx.listener(move |this, _ev, _w, cx| {
                                        cx.stop_propagation();
                                        this.open_dropdown_id = None;
                                        let p = PathBuf::from(&d_pick);
                                        if let Some(s) = this.sftp_state_mut(tab_id) {
                                            s.local_addr_editing = false;
                                            sftp_nav_local(s, p, cx);
                                        }
                                        cx.notify();
                                    }),
                                )
                                .child(d_label),
                        );
                    }
                    wrap = wrap.child(gpui::deferred(menu).with_priority(10));
                }
                wrap
            }))
            .child(if sftp_state.local_addr_editing {
                div()
                    .id(("sftp-l-addr-wrap", tab_id))
                    .flex_1()
                    .min_w_0()
                    .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                    .on_key_down(cx.listener(move |this, ev: &KeyDownEvent, _w, cx| {
                        if ev.keystroke.key == "enter" {
                            this.sftp_navigate_local_input(tab_id, cx);
                            if let Some(s) = this.sftp_state_mut(tab_id) {
                                s.local_addr_editing = false;
                            }
                            cx.notify();
                        } else if ev.keystroke.key == "escape" {
                            if let Some(s) = this.sftp_state_mut(tab_id) {
                                s.local_addr_editing = false;
                                let disp = s.local_dir.display().to_string();
                                let inp = s.local_path_input.clone();
                                inp.update(cx, |i, cx| i.set_value(disp, cx));
                            }
                            cx.notify();
                        }
                    }))
                    .child(sftp_state.local_path_input.clone())
            } else {
                let mut segs: Vec<(String, PathBuf)> = Vec::new();
                let mut acc = PathBuf::new();
                for comp in sftp_state.local_dir.components() {
                    match comp {
                        std::path::Component::Prefix(p) => {
                            let s = p.as_os_str().to_string_lossy().into_owned();
                            acc.push(comp.as_os_str());
                            let mut target = acc.clone();
                            target.push(std::path::MAIN_SEPARATOR_STR);
                            segs.push((s, target));
                        }
                        std::path::Component::RootDir => {
                            acc.push(comp.as_os_str());
                            if segs.is_empty() {
                                segs.push(("/".to_string(), acc.clone()));
                            }
                        }
                        std::path::Component::Normal(part) => {
                            acc.push(part);
                            segs.push((part.to_string_lossy().into_owned(), acc.clone()));
                        }
                        _ => {}
                    }
                }
                if segs.is_empty() {
                    let disp = sftp_state.local_dir.display().to_string();
                    segs.push((disp, sftp_state.local_dir.clone()));
                }

                let mut bc = div()
                    .id(("sftp-l-addr-bc", tab_id))
                    .flex_1()
                    .min_w_0()
                    .h(px(28.0))
                    .px(px(8.0))
                    .rounded(px(6.0))
                    .bg(rgb(theme_c.bg_surface))
                    .border_1()
                    .border_color(rgb(theme_c.border))
                    .flex()
                    .items_center()
                    .gap(px(2.0))
                    .overflow_hidden()
                    .cursor_text()
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(move |this, _ev, window, cx| {
                            cx.stop_propagation();
                            if let Some(s) = this.sftp_state_mut(tab_id) {
                                s.local_addr_editing = true;
                                s.remote_addr_editing = false;
                                let disp = s.local_dir.display().to_string();
                                let inp = s.local_path_input.clone();
                                inp.update(cx, |i, cx| {
                                    i.set_value(disp, cx);
                                    i.select_all(cx);
                                    i.focus_handle().focus(window);
                                });
                            }
                            cx.notify();
                        }),
                    );

                let sep = std::path::MAIN_SEPARATOR_STR;
                let seg_count = segs.len();
                for (idx, (label, target_path)) in segs.into_iter().enumerate() {
                    if idx > 0 {
                        bc = bc.child(
                            div()
                                .text_size(px(11.0))
                                .text_color(rgb(theme_c.text_muted))
                                .flex_shrink_0()
                                .child(sep),
                        );
                    }
                    let is_last = idx + 1 == seg_count;
                    bc = bc.child(
                        div()
                            .id(("sftp-l-bc-seg", tab_id * 1000 + idx))
                            .px(px(4.0))
                            .py(px(1.0))
                            .rounded(px(4.0))
                            .flex_shrink_0()
                            .whitespace_nowrap()
                            .text_xs()
                            .font_weight(if is_last { FontWeight::MEDIUM } else { FontWeight::NORMAL })
                            .text_color(rgb(if is_last {
                                theme_c.text_primary
                            } else {
                                theme_c.text_secondary
                            }))
                            .cursor_pointer()
                            .hover(move |s| s.bg(rgb(theme_c.bg_hover)))
                            .on_mouse_down(
                                MouseButton::Left,
                                cx.listener(move |this, _ev, _w, cx| {
                                    cx.stop_propagation();
                                    if let Some(s) = this.sftp_state_mut(tab_id) {
                                        sftp_nav_local(s, target_path.clone(), cx);
                                    }
                                    cx.notify();
                                }),
                            )
                            .child(label),
                    );
                }
                bc
            });

        let lw = sftp_state.local_col_widths;
        let local_header = div()
            .h(px(26.0))
            .px(px(10.0))
            .bg(rgb(theme_c.bg_sidebar))
            .border_b_1()
            .border_color(rgb(theme_c.border))
            .flex()
            .items_center()
            .text_size(px(11.0))
            .text_color(rgb(theme_c.text_muted))
            .child(
                div()
                    .id(("sftp-lh-name", tab_id))
                    .w(relative(lw[0]))
                    .min_w_0()
                    .whitespace_nowrap()
                    .overflow_hidden()
                    .text_ellipsis()
                    .cursor_pointer()
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(move |this, _ev, _w, cx| {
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
                    .child(format!("名称{}", sort_indicator(l_sort_field, l_sort_asc, SftpSortField::Name))),
            )
            .child(
                div()
                    .id(("sftp-lh-size", tab_id))
                    .w(relative(lw[1]))
                    .min_w_0()
                    .whitespace_nowrap()
                    .overflow_hidden()
                    .text_ellipsis()
                    .flex()
                    .justify_end()
                    .pr(px(8.0))
                    .cursor_pointer()
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(move |this, _ev, _w, cx| {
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
                    .child(format!("大小{}", sort_indicator(l_sort_field, l_sort_asc, SftpSortField::Size))),
            )
            .child(
                div()
                    .id(("sftp-lh-mtime", tab_id))
                    .w(relative(lw[2]))
                    .min_w_0()
                    .whitespace_nowrap()
                    .overflow_hidden()
                    .text_ellipsis()
                    .cursor_pointer()
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(move |this, _ev, _w, cx| {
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
                    .child(format!("修改时间{}", sort_indicator(l_sort_field, l_sort_asc, SftpSortField::Modified))),
            );

        let local_focused = !sftp_state.active_pane_is_remote;
        let mut local_rows = div()
            .id(("sftp-local-scroll", tab_id))
            .track_scroll(&sftp_state.local_scroll)
            .flex_1()
            .min_h_0()
            .overflow_y_scroll()
            .flex()
            .flex_col()
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(move |this, _ev, _w, cx| {
                    if let Some(s) = this.sftp_state_mut(tab_id) {
                        s.active_pane_is_remote = false;
                        s.selected_local = None;
                        s.selected_local_set.clear();
                        s.bookmark_outlined_local = None;
                    }
                    cx.notify();
                }),
            );

        let local_paths_order: Vec<PathBuf> = local_entries.iter().map(|e| e.path.clone()).collect();
        for (idx, entry) in local_entries.iter().enumerate() {
            let path = entry.path.clone();
            let path_sel = path.clone();
            let path_ctx = path.clone();
            let name_ctx = entry.name.clone();
            let is_dir = entry.is_dir;
            let fsize = entry.size;
            let is_selected = sftp_state.selected_local.as_ref() == Some(&path)
                || sftp_state.selected_local_set.contains(&path);
            let order_c = local_paths_order.clone();

            // Build drag payload (multi-selected files & folders if this row is in selection)
            let drag_items: Vec<(PathBuf, String, u64)> = if sftp_state.selected_local_set.contains(&path)
                && sftp_state.selected_local_set.len() > 1
            {
                sftp_state
                    .local_entries
                    .iter()
                    .filter(|e| sftp_state.selected_local_set.contains(&e.path))
                    .map(|e| (e.path.clone(), e.name.clone(), e.size))
                    .collect()
            } else {
                vec![(path.clone(), entry.name.clone(), fsize)]
            };
            let drag_payload = DragLocalFiles {
                items: drag_items,
                hover_hint: Arc::new(Mutex::new(None)),
                bg: theme_c.bg_surface,
                border: theme_c.accent,
                fg: theme_c.text_primary,
            };
            let is_bm_outlined = sftp_state.bookmark_outlined_local.as_ref() == Some(&path);
            let cur_local_dir_ctx = sftp_state.local_dir.clone();
            let has_clip_local = sftp_state.clipboard.is_some();
            let path_drop_l = path.clone();
            let path_click_l = path.clone();
            let path_str_cut = path.to_string_lossy().to_string();
            let is_cut_local = sftp_state.clipboard.as_ref().is_some_and(|c| {
                !c.is_remote && c.is_cut && c.items.iter().any(|(p, _)| p == &path_str_cut)
            });

            let mut row = div()
                .id(("sftp-lrow", idx))
                .h(px(26.0))
                .px(px(10.0))
                .flex()
                .items_center()
                .cursor_pointer()
                .bg(rgb(if is_selected && local_focused {
                    theme_c.bg_active
                } else {
                    theme_c.bg_canvas
                }))
                .border_1()
                .border_color(rgb(if is_selected || is_bm_outlined {
                    theme_c.accent
                } else {
                    theme_c.bg_canvas
                }))
                .hover(move |s| {
                    if is_selected && local_focused {
                        s
                    } else {
                        s.bg(rgb(theme_c.bg_hover))
                    }
                })
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(move |this, ev: &MouseDownEvent, _w, cx| {
                        cx.stop_propagation();
                        if let Some(s) = this.sftp_state_mut(tab_id) {
                            s.active_pane_is_remote = false;
                        }
                        if ev.click_count >= 2 {
                            if let Some(s) = this.sftp_state_mut(tab_id) {
                                s.inline_rename_local = None;
                                s.last_local_click = None;
                            }
                            if is_dir {
                                if let Some(s) = this.sftp_state_mut(tab_id) {
                                    sftp_nav_local(s, path.clone(), cx);
                                }
                                cx.notify();
                            } else {
                                this.sftp_open_local_file_editor(tab_id, path.clone(), cx);
                            }
                        } else {
                            let mut trigger_inline_rename: Option<(String, String)> = None;
                            if let Some(s) = this.sftp_state_mut(tab_id) {
                                s.bookmark_outlined_local = None;
                                s.inline_rename_remote = None;
                                if let Some((ref ren_p, _)) = s.inline_rename_local {
                                    if ren_p != &path_sel {
                                        s.inline_rename_local = None;
                                    }
                                }
                                if ev.modifiers.control || ev.modifiers.platform {
                                    if !s.selected_local_set.remove(&path_sel) {
                                        s.selected_local_set.insert(path_sel.clone());
                                    }
                                    s.selected_local = Some(path_sel.clone());
                                    s.last_local_click = None;
                                } else if ev.modifiers.shift {
                                    if let Some(anchor) = s.selected_local.clone() {
                                        if let (Some(a), Some(b)) = (
                                            order_c.iter().position(|p| p == &anchor),
                                            order_c.iter().position(|p| p == &path_sel),
                                        ) {
                                            let (lo, hi) = if a <= b { (a, b) } else { (b, a) };
                                            for p in &order_c[lo..=hi] {
                                                s.selected_local_set.insert(p.clone());
                                            }
                                        }
                                    }
                                    s.selected_local = Some(path_sel.clone());
                                    s.last_local_click = None;
                                } else if s.selected_local_set.contains(&path_sel)
                                    && s.selected_local_set.len() > 1
                                {
                                    s.selected_local = Some(path_sel.clone());
                                    s.last_local_click = None;
                                } else {
                                    let was_sole_selected = s.selected_local_set.len() == 1
                                        && s.selected_local_set.contains(&path_sel);
                                    let slow_second_click = was_sole_selected
                                        && s.last_local_click.as_ref().is_some_and(|(lp, t)| {
                                            lp == &path_sel
                                                && t.elapsed() >= std::time::Duration::from_millis(450)
                                        });
                                    s.selected_local_set.clear();
                                    s.selected_local_set.insert(path_sel.clone());
                                    s.selected_local = Some(path_sel.clone());
                                    if slow_second_click {
                                        let cur_name = path_sel
                                            .file_name()
                                            .map(|n| n.to_string_lossy().to_string())
                                            .unwrap_or_default();
                                        s.last_local_click = None;
                                        trigger_inline_rename =
                                            Some((path_sel.display().to_string(), cur_name));
                                    } else {
                                        s.last_local_click =
                                            Some((path_sel.clone(), std::time::Instant::now()));
                                    }
                                }
                            }
                            if let Some((old_p, cur_n)) = trigger_inline_rename {
                                this.open_sftp_rename_modal(tab_id, false, old_p, cur_n, _w, cx);
                            } else {
                                cx.notify();
                            }
                        }
                    }),
                )
                .on_click(cx.listener(move |this, _ev, window, cx| {
                    let mods = window.modifiers();
                    if mods.control || mods.platform || mods.shift {
                        return;
                    }
                    if let Some(s) = this.sftp_state_mut(tab_id) {
                        if s.selected_local_set.contains(&path_click_l)
                            && s.selected_local_set.len() > 1
                        {
                            s.selected_local_set.clear();
                            s.selected_local_set.insert(path_click_l.clone());
                            s.selected_local = Some(path_click_l.clone());
                            cx.notify();
                        }
                    }
                }))
                .on_mouse_down(
                    MouseButton::Right,
                    cx.listener(move |this, ev: &MouseDownEvent, _w, cx| {
                        cx.stop_propagation();
                        // Auto-select right-clicked row if not already part of multi-selection
                        if let Some(s) = this.sftp_state_mut(tab_id) {
                            s.active_pane_is_remote = false;
                            if !s.selected_local_set.contains(&path_ctx) {
                                s.selected_local_set.clear();
                                s.selected_local_set.insert(path_ctx.clone());
                            }
                            s.selected_local = Some(path_ctx.clone());
                        }
                        let (upload_batch, del_items) = if let Some(s) = this.sftp_state(tab_id) {
                            if s.selected_local_set.len() > 1 {
                                let ub: Vec<(PathBuf, String, u64)> = s
                                    .local_entries
                                    .iter()
                                    .filter(|e| s.selected_local_set.contains(&e.path))
                                    .map(|e| (e.path.clone(), e.name.clone(), e.size))
                                    .collect();
                                let di: Vec<(String, bool)> = s
                                    .local_entries
                                    .iter()
                                    .filter(|e| s.selected_local_set.contains(&e.path))
                                    .map(|e| (e.path.display().to_string(), e.is_dir))
                                    .collect();
                                (ub, di)
                            } else {
                                (
                                    vec![(path_ctx.clone(), name_ctx.clone(), fsize)],
                                    vec![(path_ctx.display().to_string(), is_dir)],
                                )
                            }
                        } else {
                            (
                                vec![(path_ctx.clone(), name_ctx.clone(), fsize)],
                                vec![(path_ctx.display().to_string(), is_dir)],
                            )
                        };
                        let rel_path = path_ctx
                            .strip_prefix(&cur_local_dir_ctx)
                            .map(|p| p.display().to_string())
                            .unwrap_or_else(|_| name_ctx.clone());

                        let mut items = vec![
                            ContextMenuItem {
                                label: "打开".into(),
                                danger: false,
                                separator_before: false,
                                action: ContextAction::SftpOpenLocalItem(tab_id, path_ctx.clone(), is_dir),
                            },
                            ContextMenuItem {
                                label: "上传到远程  (F6)".into(),
                                danger: false,
                                separator_before: false,
                                action: ContextAction::SftpUploadBatch(tab_id, upload_batch),
                            },
                            ContextMenuItem {
                                label: "复制  (Ctrl+C)".into(),
                                danger: false,
                                separator_before: true,
                                action: ContextAction::SftpCopySelected(tab_id, false),
                            },
                            ContextMenuItem {
                                label: "剪切  (Ctrl+X)".into(),
                                danger: false,
                                separator_before: false,
                                action: ContextAction::SftpCopySelected(tab_id, true),
                            },
                            ContextMenuItem {
                                label: "粘贴  (Ctrl+V)".into(),
                                danger: false,
                                separator_before: false,
                                action: if has_clip_local {
                                    ContextAction::SftpPasteHere(tab_id)
                                } else {
                                    ContextAction::Noop
                                },
                            },
                            ContextMenuItem {
                                label: "重命名  (F2)".into(),
                                danger: false,
                                separator_before: true,
                                action: ContextAction::SftpRenamePrompt {
                                    tab_id,
                                    is_remote: false,
                                    old_path: path_ctx.display().to_string(),
                                    current_name: name_ctx.clone(),
                                },
                            },
                            ContextMenuItem {
                                label: "删除  (F8 / DEL)".into(),
                                danger: true,
                                separator_before: false,
                                action: ContextAction::SftpDeleteConfirm(tab_id, false, del_items),
                            },
                            ContextMenuItem {
                                label: "复制相对路径".into(),
                                danger: false,
                                separator_before: true,
                                action: ContextAction::CopyText(rel_path),
                            },
                            ContextMenuItem {
                                label: "复制路径".into(),
                                danger: false,
                                separator_before: false,
                                action: ContextAction::CopyText(path_ctx.display().to_string()),
                            },
                            ContextMenuItem {
                                label: "在资源管理器中显示".into(),
                                danger: false,
                                separator_before: false,
                                action: ContextAction::SftpRevealLocal(path_ctx.clone()),
                            },
                        ];
                        items.push(ContextMenuItem {
                            label: if is_dir {
                                "收藏此文件夹".into()
                            } else {
                                "收藏此文件".into()
                            },
                            danger: false,
                            separator_before: false,
                            action: ContextAction::SftpBookmarkLocalDir(path_ctx.clone(), is_dir),
                        });
                        this.show_context_menu(ev.position, items, cx);
                    }),
                )
                .on_drag(drag_payload, |d, _, _, cx| cx.new(|_| d.clone()));

            if is_dir {
                let target_l_dir = path_drop_l.clone();
                let target_l_dir_mv = path_drop_l.clone();
                let hint_l_mv = path_drop_l.display().to_string();
                let hint_l_dn = path_drop_l.display().to_string();
                row = row
                    .drag_over::<DragLocalFiles>(move |s, dragged: &DragLocalFiles, window, _| {
                        let verb = if window.modifiers().control || window.modifiers().platform {
                            "复制"
                        } else {
                            "移动"
                        };
                        if let Ok(mut g) = dragged.hover_hint.lock() {
                            *g = Some(format_drag_action_hint(
                                verb,
                                &dragged.items[0].1,
                                dragged.items.len(),
                                &hint_l_mv,
                            ));
                        }
                        s.bg(rgb(theme_c.bg_active))
                            .border_1()
                            .border_color(rgb(theme_c.accent))
                    })
                    .on_drop(cx.listener(move |this, dragged: &DragLocalFiles, window, cx| {
                        let mv: Vec<(PathBuf, String)> = dragged
                            .items
                            .iter()
                            .map(|(p, n, _)| (p.clone(), n.clone()))
                            .collect();
                        if window.modifiers().control || window.modifiers().platform {
                            this.sftp_copy_local_items(tab_id, target_l_dir_mv.clone(), mv, cx);
                        } else {
                            this.sftp_move_local_items(tab_id, target_l_dir_mv.clone(), mv, cx);
                        }
                    }))
                    .drag_over::<DragRemoteFiles>(move |s, dragged: &DragRemoteFiles, _, _| {
                        if let Ok(mut g) = dragged.hover_hint.lock() {
                            *g = Some(format_drag_action_hint(
                                "下载",
                                &dragged.items[0].1,
                                dragged.items.len(),
                                &hint_l_dn,
                            ));
                        }
                        s.bg(rgb(theme_c.bg_active))
                            .border_1()
                            .border_color(rgb(theme_c.accent))
                    })
                    .on_drop(cx.listener(move |this, dragged: &DragRemoteFiles, _w, cx| {
                        let items: Vec<PendingTransferItem> = dragged
                            .items
                            .iter()
                            .map(|(rpath, name, sz)| PendingTransferItem {
                                name: name.clone(),
                                src_path: rpath.clone(),
                                dst_path: target_l_dir.join(name).display().to_string(),
                                total_bytes: *sz,
                            })
                            .collect();
                        this.sftp_queue_transfers(
                            tab_id,
                            SftpTransferDirection::Download,
                            target_l_dir.display().to_string(),
                            items,
                            cx,
                        );
                    }));
            }

            if is_cut_local {
                row = row.opacity(0.55);
            }

            row = row
                .child(
                    div()
                        .w(relative(lw[0]))
                        .min_w_0()
                        .flex()
                        .items_center()
                        .gap(px(7.0))
                        .overflow_hidden()
                        .child(icon(
                            if is_dir { ICON_FOLDER_SOLID } else { ICON_FILE },
                            14.0,
                            if is_cut_local {
                                theme_c.text_muted
                            } else if is_dir {
                                folder_blue
                            } else {
                                theme_c.text_muted
                            },
                        ))
                        .child(
                            if let Some((_, ren_inp)) = sftp_state
                                .inline_rename_local
                                .as_ref()
                                .filter(|(rp, _)| rp == &entry.path)
                            {
                                div()
                                    .min_w_0()
                                    .flex_1()
                                    .h(px(22.0))
                                    .on_mouse_down(MouseButton::Left, |_, _, cx| {
                                        cx.stop_propagation();
                                    })
                                    .on_key_down(cx.listener(
                                        move |this, ev: &KeyDownEvent, _w, cx| match ev
                                            .keystroke
                                            .key
                                            .as_str()
                                        {
                                            "enter" => {
                                                cx.stop_propagation();
                                                this.commit_sftp_inline_rename(tab_id, false, cx);
                                            }
                                            "escape" => {
                                                cx.stop_propagation();
                                                this.cancel_sftp_inline_rename(tab_id, cx);
                                            }
                                            _ => {}
                                        },
                                    ))
                                    .child(ren_inp.clone())
                            } else {
                                div()
                                    .min_w_0()
                                    .flex_1()
                                    .whitespace_nowrap()
                                    .overflow_hidden()
                                    .text_ellipsis()
                                    .text_xs()
                                    .text_color(rgb(if is_cut_local {
                                        theme_c.text_muted
                                    } else {
                                        theme_c.text_primary
                                    }))
                                    .child(entry.name.clone())
                            },
                        ),
                )
                .child(
                    div()
                        .w(relative(lw[1]))
                        .min_w_0()
                        .whitespace_nowrap()
                        .overflow_hidden()
                        .text_ellipsis()
                        .flex()
                        .justify_end()
                        .pr(px(8.0))
                        .text_size(px(11.0))
                        .text_color(rgb(theme_c.text_muted))
                        .child(if is_dir { "—".into() } else { format_size(fsize) }),
                )
                .child(
                    div()
                        .w(relative(lw[2]))
                        .min_w_0()
                        .whitespace_nowrap()
                        .overflow_hidden()
                        .text_ellipsis()
                        .text_size(px(11.0))
                        .text_color(rgb(theme_c.text_muted))
                        .child(format_mtime(entry.modified)),
                );
            local_rows = local_rows.child(row);
        }

        let local_sel_count = sftp_state.selected_local_set.len();
        let local_sel_bytes: u64 = sftp_state
            .local_entries
            .iter()
            .filter(|e| !e.is_dir && sftp_state.selected_local_set.contains(&e.path))
            .map(|e| e.size)
            .sum();

        let local_dir_drop = sftp_state.local_dir.clone();
        let local_dir_label = local_dir_drop.display().to_string();
        let left_pane = div()
            .id(("sftp-local-dropzone", tab_id))
            .flex_1()
            .min_w_0()
            .h_full()
            .border_r_1()
            .border_color(rgb(theme_c.border))
            .flex()
            .flex_col()
            .bg(rgb(theme_c.bg_canvas))
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(move |this, _ev, _w, cx| {
                    if let Some(s) = this.sftp_state_mut(tab_id) {
                        if s.active_pane_is_remote {
                            s.active_pane_is_remote = false;
                            cx.notify();
                        }
                    }
                }),
            )
            .drag_over::<DragRemoteFiles>({
                let hint_dn = local_dir_label.clone();
                move |s, dragged: &DragRemoteFiles, _, _| {
                    if let Ok(mut g) = dragged.hover_hint.lock() {
                        *g = Some(format_drag_action_hint(
                            "下载",
                            &dragged.items[0].1,
                            dragged.items.len(),
                            &hint_dn,
                        ));
                    }
                    s.border_2().border_color(rgb(theme_c.accent))
                }
            })
            .on_drop(cx.listener(move |this, dragged: &DragRemoteFiles, _w, cx| {
                let items: Vec<PendingTransferItem> = dragged
                    .items
                    .iter()
                    .map(|(rpath, name, sz)| PendingTransferItem {
                        name: name.clone(),
                        src_path: rpath.clone(),
                        dst_path: local_dir_drop.join(name).display().to_string(),
                        total_bytes: *sz,
                    })
                    .collect();
                this.sftp_queue_transfers(
                    tab_id,
                    SftpTransferDirection::Download,
                    local_dir_label.clone(),
                    items,
                    cx,
                );
            }))
            .child(
                div()
                    .h(px(2.0))
                    .w_full()
                    .flex_shrink_0()
                    .bg(if local_focused {
                        rgba((theme_c.accent << 8) | 0xff)
                    } else {
                        rgba(0x00000000)
                    }),
            )
            .child(local_nav_bar)
            .child(local_header)
            .child(
                div()
                    .relative()
                    .flex_1()
                    .min_h_0()
                    .flex()
                    .flex_col()
                    .child(local_rows)
                    .children(render_v_scrollbar(&sftp_state.local_scroll, theme)),
            )
            .child(
                div()
                    .h(px(24.0))
                    .px(px(10.0))
                    .bg(rgb(theme_c.bg_sidebar))
                    .border_t_1()
                    .border_color(rgb(theme_c.border))
                    .flex()
                    .items_center()
                    .justify_between()
                    .text_size(px(11.0))
                    .text_color(rgb(theme_c.text_muted))
                    .child(format!(
                        "{local_dir_count} 个文件夹, {local_file_count} 个文件 — {}",
                        format_size(local_total_bytes)
                    ))
                    .child(if local_sel_count > 0 {
                        format!("已选择: {local_sel_count} 个项目 — {}", format_size(local_sel_bytes))
                    } else {
                        String::new()
                    }),
            );

        // ── 3. Build Remote Pane ──
        let remote_can_back = sftp_state.remote_history_idx > 0;
        let remote_can_fwd = sftp_state.remote_history_idx + 1 < sftp_state.remote_history.len();
        let (r_sort_field, r_sort_asc) = sftp_state.remote_sort;

        let mut remote_entries: Vec<&RemoteFileEntry> = sftp_state
            .remote_entries
            .iter()
            .filter(|e| {
                (sftp_state.show_hidden || !e.name.starts_with('.'))
                    && matches_filter(&e.name, &filter_query, filter_cs, filter_re)
            })
            .collect();
        remote_entries.sort_by(|a, b| {
            b.is_dir.cmp(&a.is_dir).then_with(|| {
                let ord = match r_sort_field {
                    SftpSortField::Name => a.name.to_ascii_lowercase().cmp(&b.name.to_ascii_lowercase()),
                    SftpSortField::Size => a.size.cmp(&b.size),
                    SftpSortField::Modified => a.modified.cmp(&b.modified),
                };
                if r_sort_asc { ord } else { ord.reverse() }
            })
        });
        let remote_dir_count = remote_entries.iter().filter(|e| e.is_dir).count();
        let remote_file_count = remote_entries.len().saturating_sub(remote_dir_count);
        let remote_total_bytes: u64 = remote_entries.iter().filter(|e| !e.is_dir).map(|e| e.size).sum();

        let remote_nav_bar = div()
            .h(px(34.0))
            .px(px(8.0))
            .bg(rgb(theme_c.bg_sidebar))
            .border_b_1()
            .border_color(rgb(theme_c.border))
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
                        theme_c.bg_surface,
                        theme_c.border,
                        theme_c.text_primary,
                    ))
                    .hover(move |s| s.bg(rgb(theme_c.bg_hover)))
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(move |this, _ev, _w, cx| {
                            let mut changed = false;
                            if let Some(s) = this.sftp_state_mut(tab_id) {
                                if s.remote_history_idx > 0 {
                                    s.remote_history_idx -= 1;
                                    let target = s.remote_history[s.remote_history_idx].clone();
                                    s.remote_dir = target.clone();
                                    s.selected_remote = None;
                                    s.selected_remote_set.clear();
                                    let inp = s.remote_path_input.clone();
                                    inp.update(cx, |i, cx| i.set_value(target, cx));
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
                        if remote_can_back { theme_c.text_secondary } else { theme_c.border },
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
                        theme_c.bg_surface,
                        theme_c.border,
                        theme_c.text_primary,
                    ))
                    .hover(move |s| s.bg(rgb(theme_c.bg_hover)))
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(move |this, _ev, _w, cx| {
                            let mut changed = false;
                            if let Some(s) = this.sftp_state_mut(tab_id) {
                                if s.remote_history_idx + 1 < s.remote_history.len() {
                                    s.remote_history_idx += 1;
                                    let target = s.remote_history[s.remote_history_idx].clone();
                                    s.remote_dir = target.clone();
                                    s.selected_remote = None;
                                    s.selected_remote_set.clear();
                                    let inp = s.remote_path_input.clone();
                                    inp.update(cx, |i, cx| i.set_value(target, cx));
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
                        if remote_can_fwd { theme_c.text_secondary } else { theme_c.border },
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
                        "上一级目录",
                        theme_c.bg_surface,
                        theme_c.border,
                        theme_c.text_primary,
                    ))
                    .hover(move |s| s.bg(rgb(theme_c.bg_hover)))
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(move |this, _ev, _w, cx| {
                            this.sftp_go_up(tab_id, cx);
                            if let Some(s) = this.sftp_state(tab_id) {
                                let d = s.remote_dir.clone();
                                let inp = s.remote_path_input.clone();
                                inp.update(cx, |i, cx| i.set_value(d, cx));
                            }
                        }),
                    )
                    .child(icon(ICON_ARROW_UP, 13.0, theme_c.text_secondary)),
            )
            .child(
                div()
                    .id(("sftp-r-refresh", tab_id))
                    .w(px(22.0))
                    .h(px(22.0))
                    .rounded(px(4.0))
                    .flex()
                    .items_center()
                    .justify_center()
                    .cursor_pointer()
                    .tooltip(text_tooltip(
                        "刷新远程目录",
                        theme_c.bg_surface,
                        theme_c.border,
                        theme_c.text_primary,
                    ))
                    .hover(move |s| s.bg(rgb(theme_c.bg_hover)))
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(move |this, _ev, _w, cx| {
                            cx.stop_propagation();
                            if let Some(s) = this.sftp_state_mut(tab_id) {
                                s.remote_sort = (SftpSortField::Name, true);
                                s.selected_remote = None;
                                s.selected_remote_set.clear();
                            }
                            this.sftp_refresh_remote(tab_id, cx);
                        }),
                    )
                    .child(icon(ICON_REFRESH, 12.5, theme_c.text_secondary)),
            )
            .child(
                div()
                    .px(px(6.0))
                    .py(px(2.0))
                    .rounded(px(4.0))
                    .bg(rgb(theme_c.bg_surface))
                    .border_1()
                    .border_color(rgb(theme_c.border))
                    .text_size(px(10.5))
                    .text_color(rgb(theme_c.text_muted))
                    .child("远程"),
            )
            .child(if sftp_state.remote_addr_editing {
                div()
                    .id(("sftp-r-addr-wrap", tab_id))
                    .flex_1()
                    .min_w_0()
                    .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                    .on_key_down(cx.listener(move |this, ev: &KeyDownEvent, _w, cx| {
                        if ev.keystroke.key == "enter" {
                            this.sftp_navigate_remote_input(tab_id, cx);
                            if let Some(s) = this.sftp_state_mut(tab_id) {
                                s.remote_addr_editing = false;
                            }
                            cx.notify();
                        } else if ev.keystroke.key == "escape" {
                            if let Some(s) = this.sftp_state_mut(tab_id) {
                                s.remote_addr_editing = false;
                                let d = s.remote_dir.clone();
                                let inp = s.remote_path_input.clone();
                                inp.update(cx, |i, cx| i.set_value(d, cx));
                            }
                            cx.notify();
                        }
                    }))
                    .child(sftp_state.remote_path_input.clone())
            } else {
                let mut segs: Vec<(String, String)> = vec![("/".to_string(), "/".to_string())];
                let mut acc = String::new();
                for part in sftp_state.remote_dir.trim_matches('/').split('/') {
                    if part.is_empty() {
                        continue;
                    }
                    acc.push('/');
                    acc.push_str(part);
                    segs.push((part.to_string(), acc.clone()));
                }

                let mut bc = div()
                    .id(("sftp-r-addr-bc", tab_id))
                    .flex_1()
                    .min_w_0()
                    .h(px(28.0))
                    .px(px(8.0))
                    .rounded(px(6.0))
                    .bg(rgb(theme_c.bg_surface))
                    .border_1()
                    .border_color(rgb(theme_c.border))
                    .flex()
                    .items_center()
                    .gap(px(2.0))
                    .overflow_hidden()
                    .cursor_text()
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(move |this, _ev, window, cx| {
                            cx.stop_propagation();
                            if let Some(s) = this.sftp_state_mut(tab_id) {
                                s.remote_addr_editing = true;
                                s.local_addr_editing = false;
                                let d = s.remote_dir.clone();
                                let inp = s.remote_path_input.clone();
                                inp.update(cx, |i, cx| {
                                    i.set_value(d, cx);
                                    i.select_all(cx);
                                    i.focus_handle().focus(window);
                                });
                            }
                            cx.notify();
                        }),
                    );

                let seg_count = segs.len();
                for (idx, (label, target_path)) in segs.into_iter().enumerate() {
                    if idx > 1 {
                        bc = bc.child(
                            div()
                                .text_size(px(11.0))
                                .text_color(rgb(theme_c.text_muted))
                                .flex_shrink_0()
                                .child("/"),
                        );
                    }
                    let is_last = idx + 1 == seg_count;
                    bc = bc.child(
                        div()
                            .id(("sftp-r-bc-seg", tab_id * 1000 + idx))
                            .px(px(4.0))
                            .py(px(1.0))
                            .rounded(px(4.0))
                            .flex_shrink_0()
                            .whitespace_nowrap()
                            .text_xs()
                            .font_weight(if is_last { FontWeight::MEDIUM } else { FontWeight::NORMAL })
                            .text_color(rgb(if is_last {
                                theme_c.text_primary
                            } else {
                                theme_c.text_secondary
                            }))
                            .cursor_pointer()
                            .hover(move |s| s.bg(rgb(theme_c.bg_hover)))
                            .on_mouse_down(
                                MouseButton::Left,
                                cx.listener(move |this, _ev, _w, cx| {
                                    cx.stop_propagation();
                                    if let Some(s) = this.sftp_state_mut(tab_id) {
                                        sftp_nav_remote(s, target_path.clone(), cx);
                                    }
                                    this.sftp_refresh_remote(tab_id, cx);
                                }),
                            )
                            .child(label),
                    );
                }
                bc
            });

        // Percentage column widths (single-pane includes File Type column)
        let rw = sftp_state.remote_col_widths;
        let (w_name, w_type, w_size, w_mtime, w_perm) = if remote_only {
            (rw[0], rw[1], rw[2], rw[3], rw[4])
        } else {
            (rw[0] + rw[1], 0.0, rw[2], rw[3], rw[4])
        };

        let col_resize_handle = |col_idx: usize| {
            let cur_w = sftp_state.remote_col_widths;
            div()
                .id(("sftp-col-res", col_idx))
                .w(px(6.0))
                .h(px(16.0))
                .flex()
                .items_center()
                .justify_center()
                .cursor_col_resize()
                .tooltip(text_tooltip(
                    "按住拖动调整列宽",
                    theme_c.bg_surface,
                    theme_c.border,
                    theme_c.text_primary,
                ))
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(move |this, ev: &MouseDownEvent, _w, cx| {
                        cx.stop_propagation();
                        let x: f32 = ev.position.x.into();
                        this.active_resize = Some(crate::workspace::ActiveResize::SftpCol {
                            tab_id,
                            is_remote: true,
                            col_idx,
                            start_x: x,
                            start_widths: cur_w,
                            pane_w: 520.0,
                        });
                        cx.notify();
                    }),
                )
                .child(div().w(px(1.0)).h(px(12.0)).bg(rgb(theme_c.border)))
        };

        let mut remote_header = div()
            .h(px(26.0))
            .px(px(10.0))
            .bg(rgb(theme_c.bg_sidebar))
            .border_b_1()
            .border_color(rgb(theme_c.border))
            .flex()
            .items_center()
            .text_size(px(11.0))
            .text_color(rgb(theme_c.text_muted))
            .child(
                div()
                    .id(("sftp-rh-name", tab_id))
                    .w(relative(w_name))
                    .min_w_0()
                    .whitespace_nowrap()
                    .overflow_hidden()
                    .text_ellipsis()
                    .flex()
                    .items_center()
                    .justify_between()
                    .cursor_pointer()
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(move |this, _ev, _w, cx| {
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
                    .child(
                        div()
                            .min_w_0()
                            .flex_1()
                            .whitespace_nowrap()
                            .overflow_hidden()
                            .text_ellipsis()
                            .child(format!("名称{}", sort_indicator(r_sort_field, r_sort_asc, SftpSortField::Name))),
                    )
                    .child(col_resize_handle(0)),
            );

        if remote_only {
            remote_header = remote_header.child(
                div()
                    .w(relative(w_type))
                    .min_w_0()
                    .whitespace_nowrap()
                    .overflow_hidden()
                    .text_ellipsis()
                    .pl(px(4.0))
                    .flex()
                    .items_center()
                    .justify_between()
                    .child(
                        div()
                            .min_w_0()
                            .flex_1()
                            .whitespace_nowrap()
                            .overflow_hidden()
                            .text_ellipsis()
                            .child("文件类型"),
                    )
                    .child(col_resize_handle(1)),
            );
        }

        remote_header = remote_header
            .child(
                div()
                    .id(("sftp-rh-size", tab_id))
                    .w(relative(w_size))
                    .min_w_0()
                    .whitespace_nowrap()
                    .overflow_hidden()
                    .text_ellipsis()
                    .flex()
                    .items_center()
                    .justify_between()
                    .pl(px(4.0))
                    .cursor_pointer()
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(move |this, _ev, _w, cx| {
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
                    .child(
                        div()
                            .min_w_0()
                            .flex_1()
                            .whitespace_nowrap()
                            .overflow_hidden()
                            .text_ellipsis()
                            .child(format!("大小{}", sort_indicator(r_sort_field, r_sort_asc, SftpSortField::Size))),
                    )
                    .child(col_resize_handle(2)),
            )
            .child(
                div()
                    .id(("sftp-rh-mtime", tab_id))
                    .w(relative(w_mtime))
                    .min_w_0()
                    .whitespace_nowrap()
                    .overflow_hidden()
                    .text_ellipsis()
                    .flex()
                    .items_center()
                    .justify_between()
                    .pl(px(4.0))
                    .cursor_pointer()
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(move |this, _ev, _w, cx| {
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
                    .child(
                        div()
                            .min_w_0()
                            .flex_1()
                            .whitespace_nowrap()
                            .overflow_hidden()
                            .text_ellipsis()
                            .child(format!("修改时间{}", sort_indicator(r_sort_field, r_sort_asc, SftpSortField::Modified))),
                    )
                    .child(col_resize_handle(3)),
            )
            .child(
                div()
                    .w(relative(w_perm))
                    .min_w_0()
                    .whitespace_nowrap()
                    .overflow_hidden()
                    .text_ellipsis()
                    .flex()
                    .justify_end()
                    .child("权限"),
            );

        let remote_focused = sftp_state.active_pane_is_remote;
        let mut remote_rows = div()
            .id(("sftp-remote-scroll", tab_id))
            .track_scroll(&sftp_state.remote_scroll)
            .flex_1()
            .min_h_0()
            .overflow_y_scroll()
            .flex()
            .flex_col()
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(move |this, _ev, _w, cx| {
                    if let Some(s) = this.sftp_state_mut(tab_id) {
                        s.active_pane_is_remote = true;
                        s.selected_remote = None;
                        s.selected_remote_set.clear();
                        s.bookmark_outlined_remote = None;
                    }
                    cx.notify();
                }),
            );

        let remote_paths_order: Vec<String> = remote_entries.iter().map(|e| e.path.clone()).collect();
        let cur_remote_dir = sftp_state.remote_dir.clone();
        let has_clipboard = sftp_state.clipboard.is_some();

        for (idx, entry) in remote_entries.iter().enumerate() {
            let rpath = entry.path.clone();
            let rpath_sel = rpath.clone();
            let rpath_ctx = rpath.clone();
            let rpath_drop = rpath.clone();
            let name_ctx = entry.name.clone();
            let is_dir = entry.is_dir;
            let fsize = entry.size;
            let entry_props = (*entry).clone();
            let is_selected = sftp_state.selected_remote.as_deref() == Some(rpath.as_str())
                || sftp_state.selected_remote_set.contains(&rpath);
            let order_c = remote_paths_order.clone();
            let cur_dir_c = cur_remote_dir.clone();

            let drag_items: Vec<(String, String, u64)> = if sftp_state.selected_remote_set.contains(&rpath)
                && sftp_state.selected_remote_set.len() > 1
            {
                sftp_state
                    .remote_entries
                    .iter()
                    .filter(|e| sftp_state.selected_remote_set.contains(&e.path))
                    .map(|e| (e.path.clone(), e.name.clone(), e.size))
                    .collect()
            } else {
                vec![(rpath.clone(), entry.name.clone(), fsize)]
            };
            let drag_payload = DragRemoteFiles {
                items: drag_items,
                hover_hint: Arc::new(Mutex::new(None)),
                bg: theme_c.bg_surface,
                border: theme_c.accent,
                fg: theme_c.text_primary,
            };
            let is_bm_outlined_r = sftp_state.bookmark_outlined_remote.as_deref() == Some(rpath.as_str());
            let rpath_click = rpath.clone();
            let is_cut_remote = sftp_state.clipboard.as_ref().is_some_and(|c| {
                c.is_remote && c.is_cut && c.items.iter().any(|(p, _)| p == &rpath)
            });

            let mut row = div()
                .id(("sftp-rrow", idx))
                .h(px(26.0))
                .px(px(10.0))
                .flex()
                .items_center()
                .cursor_pointer()
                .bg(rgb(if is_selected && remote_focused {
                    theme_c.bg_active
                } else {
                    theme_c.bg_canvas
                }))
                .border_1()
                .border_color(rgb(if is_selected || is_bm_outlined_r {
                    theme_c.accent
                } else {
                    theme_c.bg_canvas
                }))
                .hover(move |s| {
                    if is_selected && remote_focused {
                        s
                    } else {
                        s.bg(rgb(theme_c.bg_hover))
                    }
                })
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(move |this, ev: &MouseDownEvent, _w, cx| {
                        cx.stop_propagation();
                        if let Some(s) = this.sftp_state_mut(tab_id) {
                            s.active_pane_is_remote = true;
                        }
                        if ev.click_count >= 2 {
                            if let Some(s) = this.sftp_state_mut(tab_id) {
                                s.inline_rename_remote = None;
                                s.last_remote_click = None;
                            }
                            if is_dir {
                                if let Some(s) = this.sftp_state_mut(tab_id) {
                                    sftp_nav_remote(s, rpath.clone(), cx);
                                }
                                this.sftp_refresh_remote(tab_id, cx);
                            } else {
                                this.sftp_preview_remote_file(tab_id, rpath.clone(), cx);
                            }
                        } else {
                            let mut trigger_inline_rename: Option<(String, String)> = None;
                            if let Some(s) = this.sftp_state_mut(tab_id) {
                                s.bookmark_outlined_remote = None;
                                s.inline_rename_local = None;
                                if let Some((ref ren_p, _)) = s.inline_rename_remote {
                                    if ren_p != &rpath_sel {
                                        s.inline_rename_remote = None;
                                    }
                                }
                                if ev.modifiers.control || ev.modifiers.platform {
                                    if !s.selected_remote_set.remove(&rpath_sel) {
                                        s.selected_remote_set.insert(rpath_sel.clone());
                                    }
                                    s.selected_remote = Some(rpath_sel.clone());
                                    s.last_remote_click = None;
                                } else if ev.modifiers.shift {
                                    if let Some(anchor) = s.selected_remote.clone() {
                                        if let (Some(a), Some(b)) = (
                                            order_c.iter().position(|p| p == &anchor),
                                            order_c.iter().position(|p| p == &rpath_sel),
                                        ) {
                                            let (lo, hi) = if a <= b { (a, b) } else { (b, a) };
                                            for p in &order_c[lo..=hi] {
                                                s.selected_remote_set.insert(p.clone());
                                            }
                                        }
                                    }
                                    s.selected_remote = Some(rpath_sel.clone());
                                    s.last_remote_click = None;
                                } else if s.selected_remote_set.contains(&rpath_sel)
                                    && s.selected_remote_set.len() > 1
                                {
                                    s.selected_remote = Some(rpath_sel.clone());
                                    s.last_remote_click = None;
                                } else {
                                    let was_sole_selected = s.selected_remote_set.len() == 1
                                        && s.selected_remote_set.contains(&rpath_sel);
                                    let slow_second_click = was_sole_selected
                                        && s.last_remote_click.as_ref().is_some_and(|(rp, t)| {
                                            rp == &rpath_sel
                                                && t.elapsed() >= std::time::Duration::from_millis(450)
                                        });
                                    s.selected_remote_set.clear();
                                    s.selected_remote_set.insert(rpath_sel.clone());
                                    s.selected_remote = Some(rpath_sel.clone());
                                    if slow_second_click {
                                        let cur_name = rpath_sel
                                            .rsplit('/')
                                            .next()
                                            .unwrap_or(&rpath_sel)
                                            .to_string();
                                        s.last_remote_click = None;
                                        trigger_inline_rename = Some((rpath_sel.clone(), cur_name));
                                    } else {
                                        s.last_remote_click =
                                            Some((rpath_sel.clone(), std::time::Instant::now()));
                                    }
                                }
                            }
                            if let Some((old_p, cur_n)) = trigger_inline_rename {
                                this.open_sftp_rename_modal(tab_id, true, old_p, cur_n, _w, cx);
                            } else {
                                cx.notify();
                            }
                        }
                    }),
                )
                .on_click(cx.listener(move |this, _ev, window, cx| {
                    let mods = window.modifiers();
                    if mods.control || mods.platform || mods.shift {
                        return;
                    }
                    if let Some(s) = this.sftp_state_mut(tab_id) {
                        if s.selected_remote_set.contains(&rpath_click)
                            && s.selected_remote_set.len() > 1
                        {
                            s.selected_remote_set.clear();
                            s.selected_remote_set.insert(rpath_click.clone());
                            s.selected_remote = Some(rpath_click.clone());
                            cx.notify();
                        }
                    }
                }))
                .on_mouse_down(
                    MouseButton::Right,
                    cx.listener(move |this, ev: &MouseDownEvent, _w, cx| {
                        cx.stop_propagation();
                        if let Some(s) = this.sftp_state_mut(tab_id) {
                            s.active_pane_is_remote = true;
                            if !s.selected_remote_set.contains(&rpath_ctx) {
                                s.selected_remote_set.clear();
                                s.selected_remote_set.insert(rpath_ctx.clone());
                            }
                            s.selected_remote = Some(rpath_ctx.clone());
                        }
                        let term_dir = if is_dir { rpath_ctx.clone() } else { cur_dir_c.clone() };
                        let rel_path = rpath_ctx
                            .strip_prefix(cur_dir_c.trim_end_matches('/'))
                            .unwrap_or(&name_ctx)
                            .trim_start_matches('/')
                            .to_string();

                        // Gather all selected items for batch delete/compress
                        let (del_items, compress_names) = if let Some(s) = this.sftp_state(tab_id) {
                            if s.selected_remote_set.contains(&rpath_ctx) && s.selected_remote_set.len() > 1 {
                                let di: Vec<(String, bool)> = s
                                    .remote_entries
                                    .iter()
                                    .filter(|e| s.selected_remote_set.contains(&e.path))
                                    .map(|e| (e.path.clone(), e.is_dir))
                                    .collect();
                                let cn: Vec<String> = s
                                    .remote_entries
                                    .iter()
                                    .filter(|e| s.selected_remote_set.contains(&e.path))
                                    .map(|e| e.name.clone())
                                    .collect();
                                (di, cn)
                            } else {
                                (vec![(rpath_ctx.clone(), is_dir)], vec![name_ctx.clone()])
                            }
                        } else {
                            (vec![(rpath_ctx.clone(), is_dir)], vec![name_ctx.clone()])
                        };

                        let mut items = vec![
                            ContextMenuItem {
                                label: "打开".into(),
                                danger: false,
                                separator_before: false,
                                action: ContextAction::SftpEnterOrPreview(tab_id, rpath_ctx.clone(), is_dir),
                            },
                            ContextMenuItem {
                                label: "在此处打开终端".into(),
                                danger: false,
                                separator_before: false,
                                action: ContextAction::SftpOpenTerminalAt(tab_id, term_dir),
                            },
                            ContextMenuItem {
                                label: "编辑".into(),
                                danger: false,
                                separator_before: false,
                                action: if is_dir {
                                    ContextAction::Noop
                                } else {
                                    ContextAction::SftpEditRemote(tab_id, rpath_ctx.clone())
                                },
                            },
                        ];
                        if !is_dir {
                            items.push(ContextMenuItem {
                                label: "下载  (F5)".into(),
                                danger: false,
                                separator_before: false,
                                action: ContextAction::SftpDownload(tab_id, rpath_ctx.clone(), name_ctx.clone()),
                            });
                        }
                        items.push(ContextMenuItem {
                            label: "复制  (Ctrl+C)".into(),
                            danger: false,
                            separator_before: true,
                            action: ContextAction::SftpCopySelected(tab_id, false),
                        });
                        items.push(ContextMenuItem {
                            label: "剪切  (Ctrl+X)".into(),
                            danger: false,
                            separator_before: false,
                            action: ContextAction::SftpCopySelected(tab_id, true),
                        });
                        items.push(ContextMenuItem {
                            label: "粘贴  (Ctrl+V)".into(),
                            danger: false,
                            separator_before: false,
                            action: if has_clipboard {
                                ContextAction::SftpPasteHere(tab_id)
                            } else {
                                ContextAction::Noop
                            },
                        });
                        items.push(ContextMenuItem {
                            label: "重命名  (F2)".into(),
                            danger: false,
                            separator_before: true,
                            action: ContextAction::SftpRenamePrompt {
                                tab_id,
                                is_remote: true,
                                old_path: rpath_ctx.clone(),
                                current_name: name_ctx.clone(),
                            },
                        });
                        items.push(ContextMenuItem {
                            label: "删除  (F8 / DEL)".into(),
                            danger: true,
                            separator_before: false,
                            action: ContextAction::SftpDeleteConfirm(tab_id, true, del_items),
                        });

                        // Archive extract / compress
                        if !is_dir && is_archive_filename(&name_ctx) {
                            items.push(ContextMenuItem {
                                label: "解压到当前目录".into(),
                                danger: false,
                                separator_before: true,
                                action: ContextAction::SftpExtractRemote(tab_id, rpath_ctx.clone(), false),
                            });
                            items.push(ContextMenuItem {
                                label: "解压到同名子目录".into(),
                                danger: false,
                                separator_before: false,
                                action: ContextAction::SftpExtractRemote(tab_id, rpath_ctx.clone(), true),
                            });
                        } else {
                            items.push(ContextMenuItem {
                                label: "压缩为 .tar.gz".into(),
                                danger: false,
                                separator_before: true,
                                action: ContextAction::SftpCompressRemote(tab_id, compress_names),
                            });
                        }

                        items.push(ContextMenuItem {
                            label: "复制相对路径".into(),
                            danger: false,
                            separator_before: true,
                            action: ContextAction::CopyText(rel_path),
                        });
                        items.push(ContextMenuItem {
                            label: "复制路径".into(),
                            danger: false,
                            separator_before: false,
                            action: ContextAction::CopyText(rpath_ctx.clone()),
                        });
                        items.push(ContextMenuItem {
                            label: if is_dir {
                                "收藏此文件夹".into()
                            } else {
                                "收藏此文件".into()
                            },
                            danger: false,
                            separator_before: false,
                            action: ContextAction::SftpBookmarkDir(tab_id, rpath_ctx.clone(), is_dir),
                        });
                        items.push(ContextMenuItem {
                            label: "属性".into(),
                            danger: false,
                            separator_before: false,
                            action: ContextAction::SftpRemotePropsPrompt(tab_id, entry_props.clone()),
                        });
                        this.show_context_menu(ev.position, items, cx);
                    }),
                );

            row = row.on_drag(drag_payload, |d, _, _, cx| cx.new(|_| d.clone()));

            // Allow dropping local or remote files directly onto a specific remote folder row (图 11)
            if is_dir {
                let target_folder = rpath_drop.clone();
                let target_folder_mv = rpath_drop.clone();
                let hint_r_up = rpath_drop.clone();
                let hint_r_mv = rpath_drop.clone();
                row = row
                    .drag_over::<DragLocalFiles>(move |s, dragged: &DragLocalFiles, _, _| {
                        if let Ok(mut g) = dragged.hover_hint.lock() {
                            *g = Some(format_drag_action_hint(
                                "上传",
                                &dragged.items[0].1,
                                dragged.items.len(),
                                &hint_r_up,
                            ));
                        }
                        s.bg(rgb(theme_c.bg_active))
                            .border_1()
                            .border_color(rgb(theme_c.accent))
                    })
                    .on_drop(cx.listener(move |this, dragged: &DragLocalFiles, _w, cx| {
                        this.sftp_queue_local_paths_upload(
                            tab_id,
                            target_folder.clone(),
                            dragged.items.clone(),
                            cx,
                        );
                    }))
                    .drag_over::<DragRemoteFiles>(move |s, dragged: &DragRemoteFiles, window, _| {
                        let verb = if window.modifiers().control || window.modifiers().platform {
                            "复制"
                        } else {
                            "移动"
                        };
                        if let Ok(mut g) = dragged.hover_hint.lock() {
                            *g = Some(format_drag_action_hint(
                                verb,
                                &dragged.items[0].1,
                                dragged.items.len(),
                                &hint_r_mv,
                            ));
                        }
                        s.bg(rgb(theme_c.bg_active))
                            .border_1()
                            .border_color(rgb(theme_c.accent))
                    })
                    .on_drop(cx.listener(move |this, dragged: &DragRemoteFiles, window, cx| {
                        let mv: Vec<(String, String)> = dragged
                            .items
                            .iter()
                            .map(|(p, n, _)| (p.clone(), n.clone()))
                            .collect();
                        if window.modifiers().control || window.modifiers().platform {
                            this.sftp_copy_remote_items(tab_id, target_folder_mv.clone(), mv, cx);
                        } else {
                            this.sftp_move_remote_items(tab_id, target_folder_mv.clone(), mv, cx);
                        }
                    }));
            }

            if is_cut_remote {
                row = row.opacity(0.55);
            }

            row = row.child(
                div()
                    .w(relative(w_name))
                    .min_w_0()
                    .flex()
                    .items_center()
                    .gap(px(7.0))
                    .overflow_hidden()
                    .child(icon(
                        if is_dir { ICON_FOLDER_SOLID } else { ICON_FILE },
                        14.0,
                        if is_cut_remote {
                            theme_c.text_muted
                        } else if is_dir {
                            folder_blue
                        } else {
                            theme_c.text_muted
                        },
                    ))
                    .child(
                        if let Some((_, ren_inp)) = sftp_state
                            .inline_rename_remote
                            .as_ref()
                            .filter(|(rp, _)| rp == &entry.path)
                        {
                            div()
                                .min_w_0()
                                .flex_1()
                                .h(px(22.0))
                                .on_mouse_down(MouseButton::Left, |_, _, cx| {
                                    cx.stop_propagation();
                                })
                                .on_key_down(cx.listener(
                                    move |this, ev: &KeyDownEvent, _w, cx| match ev
                                        .keystroke
                                        .key
                                        .as_str()
                                    {
                                        "enter" => {
                                            cx.stop_propagation();
                                            this.commit_sftp_inline_rename(tab_id, true, cx);
                                        }
                                        "escape" => {
                                            cx.stop_propagation();
                                            this.cancel_sftp_inline_rename(tab_id, cx);
                                        }
                                        _ => {}
                                    },
                                ))
                                .child(ren_inp.clone())
                        } else {
                            div()
                                .min_w_0()
                                .flex_1()
                                .whitespace_nowrap()
                                .overflow_hidden()
                                .text_ellipsis()
                                .text_xs()
                                .font_weight(if is_dir {
                                    FontWeight::MEDIUM
                                } else {
                                    FontWeight::NORMAL
                                })
                                .text_color(rgb(if is_cut_remote {
                                    theme_c.text_muted
                                } else {
                                    theme_c.text_primary
                                }))
                                .child(entry.name.clone())
                        },
                    ),
            );

            if remote_only {
                let ft = resolve_file_type_label(
                    &entry.name,
                    is_dir,
                    locale,
                    &self.settings.sftp.file_type_mappings,
                );
                row = row.child(
                    div()
                        .w(relative(w_type))
                        .min_w_0()
                        .pl(px(4.0))
                        .whitespace_nowrap()
                        .overflow_hidden()
                        .text_ellipsis()
                        .text_size(px(11.0))
                        .text_color(rgb(theme_c.text_muted))
                        .child(ft),
                );
            }

            row = row
                .child(
                    div()
                        .w(relative(w_size))
                        .min_w_0()
                        .whitespace_nowrap()
                        .overflow_hidden()
                        .text_ellipsis()
                        .flex()
                        .justify_end()
                        .pr(px(8.0))
                        .text_size(px(11.0))
                        .text_color(rgb(theme_c.text_muted))
                        .child(if is_dir { "—".into() } else { format_size(fsize) }),
                )
                .child(
                    div()
                        .w(relative(w_mtime))
                        .min_w_0()
                        .whitespace_nowrap()
                        .overflow_hidden()
                        .text_ellipsis()
                        .pl(px(4.0))
                        .text_size(px(11.0))
                        .text_color(rgb(theme_c.text_muted))
                        .child(format_mtime(entry.modified as u64)),
                )
                .child(
                    div()
                        .w(relative(w_perm))
                        .min_w_0()
                        .whitespace_nowrap()
                        .overflow_hidden()
                        .text_ellipsis()
                        .flex()
                        .justify_end()
                        .text_size(px(11.0))
                        .text_color(rgb(theme_c.text_muted))
                        .child(format_perms(entry.permissions)),
                );

            remote_rows = remote_rows.child(row);
        }

        let remote_sel_count = sftp_state.selected_remote_set.len();
        let remote_sel_bytes: u64 = sftp_state
            .remote_entries
            .iter()
            .filter(|e| !e.is_dir && sftp_state.selected_remote_set.contains(&e.path))
            .map(|e| e.size)
            .sum();

        let drop_remote_dir = sftp_state.remote_dir.clone();
        let drop_remote_dir_ext = sftp_state.remote_dir.clone();
        let drop_hint_dir = sftp_state.remote_dir.clone();

        let right_pane = div()
            .id(("sftp-remote-dropzone", tab_id))
            .flex_1()
            .min_w_0()
            .h_full()
            .flex()
            .flex_col()
            .bg(rgb(theme_c.bg_canvas))
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(move |this, _ev, _w, cx| {
                    if let Some(s) = this.sftp_state_mut(tab_id) {
                        if !s.active_pane_is_remote {
                            s.active_pane_is_remote = true;
                            cx.notify();
                        }
                    }
                }),
            )
            .drag_over::<DragLocalFiles>({
                let hint_up = drop_remote_dir.clone();
                move |s, dragged: &DragLocalFiles, _, _| {
                    if let Ok(mut g) = dragged.hover_hint.lock() {
                        *g = Some(format_drag_action_hint(
                            "上传",
                            &dragged.items[0].1,
                            dragged.items.len(),
                            &hint_up,
                        ));
                    }
                    s.border_2().border_color(rgb(theme_c.accent))
                }
            })
            .on_drop(cx.listener(move |this, dragged: &DragLocalFiles, _w, cx| {
                this.sftp_queue_local_paths_upload(
                    tab_id,
                    drop_remote_dir.clone(),
                    dragged.items.clone(),
                    cx,
                );
            }))
            .drag_over::<ExternalPaths>(move |s, _, _, _| {
                s.border_2().border_color(rgb(theme_c.accent))
            })
            .on_drop(cx.listener(move |this, paths: &ExternalPaths, _w, cx| {
                let items: Vec<PendingTransferItem> = paths
                    .paths()
                    .iter()
                    .filter(|p| p.is_file())
                    .map(|p| {
                        let name = p
                            .file_name()
                            .map(|n| n.to_string_lossy().into_owned())
                            .unwrap_or_else(|| "upload.bin".into());
                        let sz = std::fs::metadata(p).map(|m| m.len()).unwrap_or(0);
                        PendingTransferItem {
                            name: name.clone(),
                            src_path: p.display().to_string(),
                            dst_path: join_remote(&drop_remote_dir_ext, &name),
                            total_bytes: sz,
                        }
                    })
                    .collect();
                this.sftp_queue_transfers(
                    tab_id,
                    SftpTransferDirection::Upload,
                    drop_remote_dir_ext.clone(),
                    items,
                    cx,
                );
            }))
            .child(
                div()
                    .h(px(2.0))
                    .w_full()
                    .flex_shrink_0()
                    .bg(if remote_focused {
                        rgba((theme_c.accent << 8) | 0xff)
                    } else {
                        rgba(0x00000000)
                    }),
            )
            .child(remote_nav_bar)
            .child(remote_header)
            .child(
                div()
                    .relative()
                    .flex_1()
                    .min_h_0()
                    .flex()
                    .flex_col()
                    .child(remote_rows)
                    .children(render_v_scrollbar(&sftp_state.remote_scroll, theme))
                    .children(sftp_state.remote_loading.then(|| {
                        render_loading_overlay(
                            ("sftp-remote-spinner", tab_id),
                            format!("正在加载 {} ...", sftp_state.remote_dir),
                            theme,
                        )
                    }))
                    .children(sftp_state.drag_hover_target.as_ref().map(|t| {
                        div()
                            .absolute()
                            .bottom(px(14.0))
                            .left_0()
                            .right_0()
                            .flex()
                            .justify_center()
                            .child(
                                div()
                                    .px(px(12.0))
                                    .py(px(5.0))
                                    .rounded(px(99.0))
                                    .bg(rgb(theme_c.bg_surface))
                                    .border_1()
                                    .border_color(rgb(theme_c.accent))
                                    .shadow_md()
                                    .text_xs()
                                    .font_weight(FontWeight::MEDIUM)
                                    .text_color(rgb(theme_c.accent))
                                    .child(format!("上传到远程文件夹 {t}")),
                            )
                    })),
            )
            .child(
                div()
                    .h(px(24.0))
                    .px(px(10.0))
                    .bg(rgb(theme_c.bg_sidebar))
                    .border_t_1()
                    .border_color(rgb(theme_c.border))
                    .flex()
                    .items_center()
                    .justify_between()
                    .text_size(px(11.0))
                    .text_color(rgb(theme_c.text_muted))
                    .child(format!(
                        "{remote_dir_count} 个文件夹, {remote_file_count} 个文件 — {}",
                        format_size(remote_total_bytes)
                    ))
                    .child(if remote_sel_count > 0 {
                        format!(
                            "已选择: {remote_sel_count} 个项目 — {}",
                            format_size(remote_sel_bytes)
                        )
                    } else {
                        format!("拖拽文件至此上传到 {drop_hint_dir}")
                    }),
            );

        // ── 4. Assemble Main Body + Resizable Split Divider ──
        let cur_ratio = self.sftp_split_ratio;
        let mut panes_row = div().flex_1().min_h_0().w_full().flex().flex_row();
        if !remote_only {
            panes_row = panes_row
                .child(div().w(relative(cur_ratio)).min_w_0().h_full().flex().child(left_pane))
                .child(
                    div()
                        .id(("sftp-split-resizer", tab_id))
                        .w(px(4.0))
                        .h_full()
                        .flex_shrink_0()
                        .bg(rgb(theme_c.border))
                        .cursor_col_resize()
                        .hover(move |s| s.bg(rgb(theme_c.accent)))
                        .on_mouse_down(
                            MouseButton::Left,
                            cx.listener(move |this, ev: &MouseDownEvent, _w, cx| {
                                cx.stop_propagation();
                                let x: f32 = ev.position.x.into();
                                this.active_resize = Some(crate::workspace::ActiveResize::SftpSplit {
                                    start_x: x,
                                    start_ratio: cur_ratio,
                                    total_w: 960.0,
                                });
                                cx.notify();
                            }),
                        ),
                )
                .child(div().flex_1().min_w_0().h_full().flex().child(right_pane));
        } else {
            panes_row = panes_row.child(right_pane);
        }

        let mut root = div()
            .id(("sftp-root", tab_id))
            .relative()
            .track_focus(&sftp_state.focus_handle)
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(move |this, _ev, _w, cx| {
                    let mut changed = false;
                    if this.open_dropdown_id.is_some() {
                        this.open_dropdown_id = None;
                        changed = true;
                    }
                    if let Some(s) = this.sftp_state_mut(tab_id) {
                        if s.local_addr_editing {
                            s.local_addr_editing = false;
                            let disp = s.local_dir.display().to_string();
                            let inp = s.local_path_input.clone();
                            inp.update(cx, |i, cx| i.set_value(disp, cx));
                            changed = true;
                        }
                        if s.remote_addr_editing {
                            s.remote_addr_editing = false;
                            let d = s.remote_dir.clone();
                            let inp = s.remote_path_input.clone();
                            inp.update(cx, |i, cx| i.set_value(d, cx));
                            changed = true;
                        }
                    }
                    if changed {
                        cx.notify();
                    }
                }),
            )
            .on_key_down(cx.listener(move |this, ev: &KeyDownEvent, window, cx| {
                let key = ev.keystroke.key.to_ascii_lowercase();
                let ctrl = ev.keystroke.modifiers.control || ev.keystroke.modifiers.platform;
                if ctrl && key == "f" {
                    if let Some(s) = this.sftp_state_mut(tab_id) {
                        s.search_open = !s.search_open;
                        if s.search_open {
                            s.filter_input.read(cx).focus_handle().focus(window);
                        }
                    }
                    cx.notify();
                } else if ctrl && key == "h" {
                    if let Some(s) = this.sftp_state_mut(tab_id) {
                        s.show_hidden = !s.show_hidden;
                    }
                    cx.notify();
                } else if ctrl && key == "c" {
                    this.sftp_copy_selected(tab_id, false, cx);
                } else if ctrl && key == "x" {
                    this.sftp_copy_selected(tab_id, true, cx);
                } else if ctrl && key == "v" {
                    this.sftp_paste(tab_id, cx);
                } else if key == "f5" {
                    if let Some(s) = this.sftp_state_mut(tab_id) {
                        s.local_entries = list_local_dir(&s.local_dir);
                    }
                    this.sftp_refresh_remote(tab_id, cx);
                } else if key == "f2" {
                    if let Some(s) = this.sftp_state(tab_id) {
                        if let Some(rpath) = s.selected_remote.clone() {
                            let name = rpath.rsplit('/').next().unwrap_or(&rpath).to_string();
                            this.open_sftp_rename_modal(tab_id, true, rpath, name, window, cx);
                        } else if let Some(lpath) = s.selected_local.clone() {
                            let name = lpath
                                .file_name()
                                .map(|n| n.to_string_lossy().to_string())
                                .unwrap_or_default();
                            this.open_sftp_rename_modal(
                                tab_id,
                                false,
                                lpath.display().to_string(),
                                name,
                                window,
                                cx,
                            );
                        }
                    }
                } else if key == "delete" || key == "f8" {
                    if let Some(s) = this.sftp_state(tab_id) {
                        if !s.selected_remote_set.is_empty() {
                            let items: Vec<(String, bool)> = s
                                .remote_entries
                                .iter()
                                .filter(|e| s.selected_remote_set.contains(&e.path))
                                .map(|e| (e.path.clone(), e.is_dir))
                                .collect();
                            this.sftp_open_delete_confirm(tab_id, true, items, cx);
                        } else if !s.selected_local_set.is_empty() {
                            let items: Vec<(String, bool)> = s
                                .selected_local_set
                                .iter()
                                .map(|p| (p.display().to_string(), p.is_dir()))
                                .collect();
                            this.sftp_open_delete_confirm(tab_id, false, items, cx);
                        }
                    }
                }
            }))
            .flex_1()
            .min_h_0()
            .w_full()
            .flex()
            .flex_col()
            .bg(rgb(theme_c.bg_canvas))
            .child(top_toolbar)
            .child(panes_row);

        // Unified Dynamic Management Drawer (书签 | 操作日志 | 同步 | 传输)
        if !sftp_state.open_drawer_tabs.is_empty() {
            let active_drawer = sftp_state
                .bottom_drawer
                .filter(|t| sftp_state.open_drawer_tabs.contains(t))
                .unwrap_or(sftp_state.open_drawer_tabs[0]);

            let drawer_body: Div = match active_drawer {
                SftpDrawerTab::Bookmarks => {
                    let host_bms: Vec<SftpBookmark> = active_host_id
                        .as_deref()
                        .map(|hid| {
                            self.sftp_bookmarks
                                .iter()
                                .filter(|b| !b.is_local && b.host_id == hid)
                                .cloned()
                                .collect()
                        })
                        .unwrap_or_default();
                    let local_bms: Vec<SftpBookmark> = self
                        .sftp_bookmarks
                        .iter()
                        .filter(|b| b.is_local)
                        .cloned()
                        .collect();
                    let show_local = sftp_state.bookmark_filter_local;

                    let left_nav = div()
                        .w(px(124.0))
                        .flex_shrink_0()
                        .h_full()
                        .py(px(6.0))
                        .px(px(6.0))
                        .border_r_1()
                        .border_color(rgb(theme_c.border))
                        .flex()
                        .flex_col()
                        .gap(px(4.0))
                        .child(
                            div()
                                .id(("sftp-bm-nav-local", tab_id))
                                .px(px(8.0))
                                .py(px(5.0))
                                .rounded(px(5.0))
                                .bg(rgb(if show_local { theme_c.accent } else { theme_c.bg_surface }))
                                .text_xs()
                                .font_weight(if show_local { FontWeight::MEDIUM } else { FontWeight::NORMAL })
                                .text_color(rgb(if show_local { 0xffffff } else { theme_c.text_primary }))
                                .cursor_pointer()
                                .on_mouse_down(
                                    MouseButton::Left,
                                    cx.listener(move |this, _ev, _w, cx| {
                                        if let Some(s) = this.sftp_state_mut(tab_id) {
                                            s.bookmark_filter_local = true;
                                        }
                                        cx.notify();
                                    }),
                                )
                                .child(format!("本地 ({})", local_bms.len())),
                        )
                        .child(
                            div()
                                .id(("sftp-bm-nav-remote", tab_id))
                                .px(px(8.0))
                                .py(px(5.0))
                                .rounded(px(5.0))
                                .bg(rgb(if !show_local { theme_c.accent } else { theme_c.bg_surface }))
                                .text_xs()
                                .font_weight(if !show_local { FontWeight::MEDIUM } else { FontWeight::NORMAL })
                                .text_color(rgb(if !show_local { 0xffffff } else { theme_c.text_primary }))
                                .cursor_pointer()
                                .on_mouse_down(
                                    MouseButton::Left,
                                    cx.listener(move |this, _ev, _w, cx| {
                                        if let Some(s) = this.sftp_state_mut(tab_id) {
                                            s.bookmark_filter_local = false;
                                        }
                                        cx.notify();
                                    }),
                                )
                                .child(format!("远程 ({})", host_bms.len())),
                        );

                    let active_list = if show_local { local_bms } else { host_bms };
                    let mut list_box = div()
                        .id(("sftp-bm-scroll", tab_id))
                        .flex_1()
                        .min_h_0()
                        .overflow_y_scroll()
                        .p(px(8.0));

                    if active_list.is_empty() {
                        list_box = list_box.child(
                            div()
                                .py(px(12.0))
                                .text_size(px(11.0))
                                .text_color(rgb(theme_c.text_muted))
                                .child(if show_local { "暂无本地收藏书签" } else { "暂无远程收藏书签" }),
                        );
                    } else {
                        let mut pills = div()
                            .flex()
                            .flex_wrap()
                            .items_center()
                            .gap(px(6.0));
                        for (bi, bm) in active_list.into_iter().enumerate() {
                            let p = bm.path.clone();
                            let p_del = bm.path.clone();
                            let disp_path = format_bookmark_path(&bm.path, 36);
                            let is_local_bm = bm.is_local;
                            let is_dir_bm = bm.is_dir;
                            let hid_del = active_host_id.clone();
                            pills = pills.child(
                                div()
                                    .px(px(8.0))
                                    .py(px(4.0))
                                    .rounded(px(5.0))
                                    .bg(rgb(theme_c.bg_canvas))
                                    .border_1()
                                    .border_color(rgb(theme_c.border))
                                    .flex()
                                    .items_center()
                                    .gap(px(6.0))
                                    .text_xs()
                                    .child(
                                        div()
                                            .id(("sftp-bm-item-go", bi))
                                            .flex()
                                            .items_center()
                                            .gap(px(5.0))
                                            .cursor_pointer()
                                            .on_mouse_down(
                                                MouseButton::Left,
                                                cx.listener(move |this, _ev, _w, cx| {
                                                    if is_local_bm {
                                                        let pb = PathBuf::from(&p);
                                                        if let Some(s) = this.sftp_state_mut(tab_id) {
                                                            s.active_pane_is_remote = false;
                                                            if is_dir_bm && pb.is_dir() {
                                                                s.bookmark_outlined_local = None;
                                                                sftp_nav_local(s, pb, cx);
                                                            } else if let Some(parent) = pb.parent() {
                                                                sftp_nav_local(s, parent.to_path_buf(), cx);
                                                                s.selected_local = None;
                                                                s.selected_local_set.clear();
                                                                s.bookmark_outlined_local = Some(pb);
                                                            }
                                                        }
                                                        cx.notify();
                                                    } else {
                                                        if is_dir_bm {
                                                            if let Some(s) = this.sftp_state_mut(tab_id) {
                                                                s.active_pane_is_remote = true;
                                                                s.bookmark_outlined_remote = None;
                                                                sftp_nav_remote(s, p.clone(), cx);
                                                            }
                                                            this.sftp_refresh_remote(tab_id, cx);
                                                        } else {
                                                            let parent = match p.rfind('/') {
                                                                Some(0) | None => "/".to_string(),
                                                                Some(pos) => p[..pos].to_string(),
                                                            };
                                                            if let Some(s) = this.sftp_state_mut(tab_id) {
                                                                s.active_pane_is_remote = true;
                                                                sftp_nav_remote(s, parent, cx);
                                                                s.selected_remote = None;
                                                                s.selected_remote_set.clear();
                                                                s.bookmark_outlined_remote = Some(p.clone());
                                                            }
                                                            this.sftp_refresh_remote(tab_id, cx);
                                                        }
                                                    }
                                                }),
                                            )
                                            .child(icon(
                                                if is_dir_bm { ICON_FOLDER_SOLID } else { ICON_FILE },
                                                13.0,
                                                if is_dir_bm { folder_blue } else { theme_c.text_muted },
                                            ))
                                            .child(
                                                div()
                                                    .whitespace_nowrap()
                                                    .text_color(rgb(theme_c.text_primary))
                                                    .child(disp_path),
                                            ),
                                    )
                                    .child(
                                        div()
                                            .id(("sftp-bm-item-del", bi))
                                            .text_color(rgb(theme_c.text_muted))
                                            .cursor_pointer()
                                            .hover(move |s| s.text_color(rgb(theme_c.danger)))
                                            .on_mouse_down(
                                                MouseButton::Left,
                                                cx.listener(move |this, _ev, _w, cx| {
                                                    if is_local_bm {
                                                        this.sftp_bookmarks
                                                            .retain(|b| !(b.is_local && b.path == p_del));
                                                    } else if let Some(ref hid) = hid_del {
                                                        this.sftp_bookmarks.retain(|b| {
                                                            !(!b.is_local && b.host_id == *hid && b.path == p_del)
                                                        });
                                                    }
                                                    save_sftp_bookmarks(&this.sftp_bookmarks);
                                                    cx.notify();
                                                }),
                                            )
                                            .child("×"),
                                    ),
                            );
                        }
                        list_box = list_box.child(pills);
                    }

                    let right_col = div()
                        .flex_1()
                        .min_w_0()
                        .h_full()
                        .flex()
                        .flex_col()
                        .child(list_box)
                        .child(
                            div()
                                .px(px(10.0))
                                .py(px(4.0))
                                .border_t_1()
                                .border_color(rgb(theme_c.border))
                                .text_size(px(10.5))
                                .text_color(rgb(theme_c.text_muted))
                                .child("提示：选中相应的文件或文件夹后，右键点击「收藏」即可在此展示。"),
                        );

                    div()
                        .flex_1()
                        .min_h_0()
                        .w_full()
                        .flex()
                        .flex_row()
                        .child(left_nav)
                        .child(right_col)
                }
                SftpDrawerTab::OpLog => {
                    let mut rows = div()
                        .id(("sftp-oplog-scroll", tab_id))
                        .flex_1()
                        .min_h_0()
                        .overflow_y_scroll()
                        .flex()
                        .flex_col();
                    if sftp_state.op_logs.is_empty() {
                        rows = rows.child(
                            div()
                                .px(px(10.0))
                                .py(px(8.0))
                                .text_size(px(11.0))
                                .text_color(rgb(theme_c.text_muted))
                                .child("暂无操作日志"),
                        );
                    } else {
                        for entry in &sftp_state.op_logs {
                            rows = rows.child(
                                div()
                                    .px(px(10.0))
                                    .py(px(4.0))
                                    .border_b_1()
                                    .border_color(rgb(theme_c.border))
                                    .flex()
                                    .items_center()
                                    .gap(px(8.0))
                                    .text_size(px(11.0))
                                    .child(
                                        div()
                                            .w(px(68.0))
                                            .flex_shrink_0()
                                            .text_color(rgb(theme_c.text_muted))
                                            .child(entry.timestamp.clone()),
                                    )
                                    .child(
                                        div()
                                            .w(px(88.0))
                                            .flex_shrink_0()
                                            .font_weight(FontWeight::MEDIUM)
                                            .text_color(rgb(theme_c.text_primary))
                                            .whitespace_nowrap()
                                            .overflow_hidden()
                                            .text_ellipsis()
                                            .child(entry.action.clone()),
                                    )
                                    .child(
                                        div()
                                            .flex_1()
                                            .min_w_0()
                                            .text_color(rgb(theme_c.text_secondary))
                                            .whitespace_nowrap()
                                            .overflow_hidden()
                                            .text_ellipsis()
                                            .child(entry.command.clone()),
                                    )
                                    .child(
                                        div()
                                            .w(px(52.0))
                                            .flex_shrink_0()
                                            .font_weight(FontWeight::MEDIUM)
                                            .text_color(rgb(if entry.success {
                                                theme_c.success
                                            } else {
                                                theme_c.danger
                                            }))
                                            .child(if entry.success { "成功" } else { "失败" }),
                                    )
                                    .child(
                                        div()
                                            .w(px(56.0))
                                            .flex_shrink_0()
                                            .text_color(rgb(if entry.undoable {
                                                theme_c.accent
                                            } else {
                                                theme_c.text_muted
                                            }))
                                            .child(if entry.undoable { "可撤销" } else { "—" }),
                                    ),
                            );
                        }
                    }
                    div()
                        .flex_1()
                        .min_h_0()
                        .flex()
                        .flex_col()
                        .child(
                            div()
                                .px(px(10.0))
                                .py(px(5.0))
                                .border_b_1()
                                .border_color(rgb(theme_c.border))
                                .flex()
                                .items_center()
                                .justify_between()
                                .child(
                                    div()
                                        .text_size(px(11.0))
                                        .text_color(rgb(theme_c.text_muted))
                                        .child(format!("可撤销步骤: {}", sftp_state.undo_stack.len())),
                                )
                                .child(
                                    div()
                                        .id(("sftp-oplog-undo", tab_id))
                                        .px(px(8.0))
                                        .py(px(3.0))
                                        .rounded(px(4.0))
                                        .bg(rgb(theme_c.bg_canvas))
                                        .border_1()
                                        .border_color(rgb(theme_c.border))
                                        .flex()
                                        .items_center()
                                        .gap(px(4.0))
                                        .text_size(px(11.0))
                                        .text_color(rgb(theme_c.text_primary))
                                        .cursor_pointer()
                                        .hover(move |s| s.bg(rgb(theme_c.bg_hover)))
                                        .on_mouse_down(
                                            MouseButton::Left,
                                            cx.listener(move |this, _ev, _w, cx| {
                                                this.sftp_undo_last(tab_id, cx);
                                            }),
                                        )
                                        .child(icon(ICON_UNDO, 12.0, theme_c.accent))
                                        .child("撤销上一操作"),
                                ),
                        )
                        .child(
                            div()
                                .px(px(10.0))
                                .py(px(4.0))
                                .bg(rgb(theme_c.bg_sidebar))
                                .border_b_1()
                                .border_color(rgb(theme_c.border))
                                .flex()
                                .items_center()
                                .gap(px(8.0))
                                .text_size(px(10.5))
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(rgb(theme_c.text_muted))
                                .child(div().w(px(68.0)).flex_shrink_0().child("时间"))
                                .child(div().w(px(88.0)).flex_shrink_0().child("操作"))
                                .child(div().flex_1().min_w_0().child("命令"))
                                .child(div().w(px(52.0)).flex_shrink_0().child("结果"))
                                .child(div().w(px(56.0)).flex_shrink_0().child("可撤销")),
                        )
                        .child(rows)
                }
                SftpDrawerTab::Sync => {
                    let sync_dir_val = sftp_state.sync_direction;
                    let sync_dir_options: [(u8, &'static str); 3] = [
                        (0, "本地 → 远程"),
                        (1, "远程 → 本地"),
                        (2, "双向同步"),
                    ];
                    let sync_dir_label = sync_dir_options
                        .iter()
                        .find(|(k, _)| *k == sync_dir_val)
                        .map(|(_, l)| *l)
                        .unwrap_or("本地 → 远程");
                    let is_sync_dd_open = self.open_dropdown_id == Some("sftp-sync-dir-dropdown");
                    let mut sync_dd_wrap = div().relative().w(px(160.0)).child(
                        div()
                            .id(("sftp-sync-dir-btn", tab_id))
                            .h(px(28.0))
                            .px(px(8.0))
                            .rounded(px(5.0))
                            .bg(rgb(theme_c.bg_canvas))
                            .border_1()
                            .border_color(rgb(if is_sync_dd_open {
                                theme_c.accent
                            } else {
                                theme_c.border
                            }))
                            .flex()
                            .items_center()
                            .justify_between()
                            .text_xs()
                            .text_color(rgb(theme_c.text_primary))
                            .cursor_pointer()
                            .hover(move |s| s.bg(rgb(theme_c.bg_hover)))
                            .on_mouse_down(
                                MouseButton::Left,
                                cx.listener(move |this, _ev, _w, cx| {
                                    cx.stop_propagation();
                                    if this.open_dropdown_id == Some("sftp-sync-dir-dropdown") {
                                        this.open_dropdown_id = None;
                                    } else {
                                        this.open_dropdown_id = Some("sftp-sync-dir-dropdown");
                                    }
                                    cx.notify();
                                }),
                            )
                            .child(sync_dir_label)
                            .child(icon(ICON_CHEVRON_DOWN, 11.0, theme_c.text_muted)),
                    );
                    if is_sync_dd_open {
                        let mut menu = div()
                            .absolute()
                            .bottom(px(30.0))
                            .left_0()
                            .w(px(160.0))
                            .rounded(px(5.0))
                            .overflow_hidden()
                            .bg(rgb(theme_c.bg_surface))
                            .border_1()
                            .border_color(rgb(theme_c.border))
                            .shadow_md()
                            .occlude()
                            .flex()
                            .flex_col()
                            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation());
                        for (val, lbl) in sync_dir_options {
                            let sel = val == sync_dir_val;
                            menu = menu.child(
                                div()
                                    .id(("sftp-sync-dir-opt", val as usize))
                                    .w_full()
                                    .px(px(10.0))
                                    .py(px(6.0))
                                    .bg(rgb(if sel { theme_c.accent } else { theme_c.bg_surface }))
                                    .text_xs()
                                    .text_color(rgb(if sel { 0xffffff } else { theme_c.text_primary }))
                                    .cursor_pointer()
                                    .hover(move |s| if sel { s } else { s.bg(rgb(theme_c.bg_hover)) })
                                    .on_mouse_down(
                                        MouseButton::Left,
                                        cx.listener(move |this, _ev, _w, cx| {
                                            cx.stop_propagation();
                                            this.open_dropdown_id = None;
                                            if let Some(s) = this.sftp_state_mut(tab_id) {
                                                s.sync_direction = val;
                                            }
                                            cx.notify();
                                        }),
                                    )
                                    .child(lbl),
                            );
                        }
                        sync_dd_wrap = sync_dd_wrap.child(gpui::deferred(menu).with_priority(10));
                    }

                    div()
                        .flex_1()
                        .min_h_0()
                        .p(px(12.0))
                        .flex()
                        .flex_col()
                        .gap(px(8.0))
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap(px(10.0))
                                .child(
                                    div()
                                        .w(px(64.0))
                                        .flex_shrink_0()
                                        .text_xs()
                                        .text_color(rgb(theme_c.text_muted))
                                        .child("本地"),
                                )
                                .child(
                                    div()
                                        .flex_1()
                                        .min_w_0()
                                        .px(px(8.0))
                                        .py(px(4.0))
                                        .rounded(px(4.0))
                                        .bg(rgb(theme_c.bg_canvas))
                                        .border_1()
                                        .border_color(rgb(theme_c.border))
                                        .text_xs()
                                        .text_color(rgb(theme_c.text_primary))
                                        .whitespace_nowrap()
                                        .overflow_hidden()
                                        .text_ellipsis()
                                        .child(sftp_state.local_dir.display().to_string()),
                                ),
                        )
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap(px(10.0))
                                .child(
                                    div()
                                        .w(px(64.0))
                                        .flex_shrink_0()
                                        .text_xs()
                                        .text_color(rgb(theme_c.text_muted))
                                        .child("远程"),
                                )
                                .child(
                                    div()
                                        .flex_1()
                                        .min_w_0()
                                        .px(px(8.0))
                                        .py(px(4.0))
                                        .rounded(px(4.0))
                                        .bg(rgb(theme_c.bg_canvas))
                                        .border_1()
                                        .border_color(rgb(theme_c.border))
                                        .text_xs()
                                        .text_color(rgb(theme_c.text_primary))
                                        .whitespace_nowrap()
                                        .overflow_hidden()
                                        .text_ellipsis()
                                        .child(sftp_state.remote_dir.clone()),
                                ),
                        )
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap(px(10.0))
                                .child(
                                    div()
                                        .w(px(64.0))
                                        .flex_shrink_0()
                                        .text_xs()
                                        .text_color(rgb(theme_c.text_muted))
                                        .child("同步方向"),
                                )
                                .child(sync_dd_wrap)
                                .child(
                                    div()
                                        .w(px(52.0))
                                        .flex_shrink_0()
                                        .text_xs()
                                        .text_color(rgb(theme_c.text_muted))
                                        .child("排除项"),
                                )
                                .child(
                                    div()
                                        .flex_1()
                                        .min_w_0()
                                        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                                        .child(sftp_state.sync_exclude_input.clone()),
                                )
                                .child(
                                    div()
                                        .id(("sftp-sync-start-btn", tab_id))
                                        .px(px(14.0))
                                        .h(px(28.0))
                                        .rounded(px(5.0))
                                        .bg(rgb(theme_c.accent))
                                        .flex()
                                        .items_center()
                                        .justify_center()
                                        .text_xs()
                                        .font_weight(FontWeight::MEDIUM)
                                        .text_color(rgb(0xffffff))
                                        .cursor_pointer()
                                        .on_mouse_down(
                                            MouseButton::Left,
                                            cx.listener(move |this, _ev, _w, cx| {
                                                this.sftp_start_sync(tab_id, cx);
                                            }),
                                        )
                                        .child("开始同步"),
                                ),
                        )
                }
                SftpDrawerTab::Transfers => {
                    let mut all_records: Vec<SftpTransferRecord> = Vec::new();
                    if let Some(ref batch) = sftp_state.active_transfer {
                        for it in &batch.items {
                            if matches!(it.status, TransferItemStatus::Pending | TransferItemStatus::Running) {
                                all_records.push(SftpTransferRecord {
                                    direction: batch.direction,
                                    name: it.name.clone(),
                                    done_bytes: it.done_bytes,
                                    total_bytes: it.total_bytes,
                                    status: it.status.clone(),
                                });
                            }
                        }
                    }
                    all_records.extend(sftp_state.transfer_history.iter().cloned());

                    let cnt_all = all_records.len();
                    let cnt_running = all_records
                        .iter()
                        .filter(|r| matches!(r.status, TransferItemStatus::Pending | TransferItemStatus::Running))
                        .count();
                    let cnt_done = all_records
                        .iter()
                        .filter(|r| matches!(r.status, TransferItemStatus::Done))
                        .count();
                    let cnt_failed = all_records
                        .iter()
                        .filter(|r| matches!(r.status, TransferItemStatus::Failed(_)))
                        .count();

                    let cur_filter = sftp_state.transfer_filter;
                    let filtered: Vec<&SftpTransferRecord> = all_records
                        .iter()
                        .filter(|r| match cur_filter {
                            1 => matches!(r.status, TransferItemStatus::Pending | TransferItemStatus::Running),
                            2 => matches!(r.status, TransferItemStatus::Done),
                            3 => matches!(r.status, TransferItemStatus::Failed(_)),
                            _ => true,
                        })
                        .collect();

                    let nav_items: [(u8, &'static str, usize); 4] = [
                        (0, "全部", cnt_all),
                        (1, "正在进行", cnt_running),
                        (2, "已完成", cnt_done),
                        (3, "失败", cnt_failed),
                    ];
                    let mut left_nav = div()
                        .w(px(128.0))
                        .flex_shrink_0()
                        .h_full()
                        .bg(rgb(theme_c.bg_sidebar))
                        .border_r_1()
                        .border_color(rgb(theme_c.border))
                        .p(px(6.0))
                        .flex()
                        .flex_col()
                        .gap(px(3.0));
                    for (fid, label, cnt) in nav_items {
                        let on = cur_filter == fid;
                        left_nav = left_nav.child(
                            div()
                                .id(("sftp-tr-cat", fid as usize))
                                .px(px(8.0))
                                .py(px(5.0))
                                .rounded(px(4.0))
                                .bg(rgb(if on { theme_c.bg_active } else { theme_c.bg_sidebar }))
                                .flex()
                                .items_center()
                                .justify_between()
                                .text_xs()
                                .font_weight(if on { FontWeight::SEMIBOLD } else { FontWeight::NORMAL })
                                .text_color(rgb(if on { theme_c.accent } else { theme_c.text_secondary }))
                                .cursor_pointer()
                                .hover(move |s| if on { s } else { s.bg(rgb(theme_c.bg_hover)) })
                                .on_mouse_down(
                                    MouseButton::Left,
                                    cx.listener(move |this, _ev, _w, cx| {
                                        if let Some(s) = this.sftp_state_mut(tab_id) {
                                            s.transfer_filter = fid;
                                        }
                                        cx.notify();
                                    }),
                                )
                                .child(label)
                                .child(
                                    div()
                                        .text_size(px(10.0))
                                        .text_color(rgb(if on { theme_c.accent } else { theme_c.text_muted }))
                                        .child(cnt.to_string()),
                                ),
                        );
                    }

                    let mut right_list = div()
                        .id(("sftp-tr-list", tab_id))
                        .flex_1()
                        .min_h_0()
                        .overflow_y_scroll()
                        .p(px(8.0))
                        .flex()
                        .flex_col()
                        .gap(px(4.0));

                    if let Some(ref batch) = sftp_state.active_transfer {
                        if batch.minimized {
                            right_list = right_list.child(
                                div()
                                    .mb(px(4.0))
                                    .flex()
                                    .justify_end()
                                    .child(
                                        div()
                                            .id(("sftp-tr-restore", tab_id))
                                            .px(px(8.0))
                                            .py(px(3.0))
                                            .rounded(px(4.0))
                                            .bg(rgb(theme_c.accent))
                                            .text_size(px(11.0))
                                            .text_color(rgb(0xffffff))
                                            .cursor_pointer()
                                            .on_mouse_down(
                                                MouseButton::Left,
                                                cx.listener(move |this, _ev, _w, cx| {
                                                    if let Some(s) = this.sftp_state_mut(tab_id) {
                                                        if let Some(ref mut b) = s.active_transfer {
                                                            b.minimized = false;
                                                        }
                                                    }
                                                    cx.notify();
                                                }),
                                            )
                                            .child("显示传输进度浮窗"),
                                    ),
                            );
                        }
                    }

                    if filtered.is_empty() {
                        right_list = right_list.child(
                            div()
                                .py(px(12.0))
                                .text_xs()
                                .text_color(rgb(theme_c.text_muted))
                                .child("暂无符合条件的传输记录"),
                        );
                    } else {
                        for rec in filtered {
                            let dot_col = match &rec.status {
                                TransferItemStatus::Done => theme_c.success,
                                TransferItemStatus::Pending | TransferItemStatus::Running => theme_c.accent,
                                TransferItemStatus::Failed(_) => theme_c.danger,
                                TransferItemStatus::Skipped => theme_c.text_muted,
                            };
                            let dir_tag = rec.direction.short_tag();
                            let status_txt = match &rec.status {
                                TransferItemStatus::Pending => "等待中",
                                TransferItemStatus::Running => "传输中",
                                TransferItemStatus::Done => "已完成",
                                TransferItemStatus::Skipped => "已跳过",
                                TransferItemStatus::Failed(_) => "失败",
                            };
                            right_list = right_list.child(
                                div()
                                    .px(px(8.0))
                                    .py(px(5.0))
                                    .rounded(px(5.0))
                                    .bg(rgb(theme_c.bg_canvas))
                                    .border_1()
                                    .border_color(rgb(theme_c.border))
                                    .flex()
                                    .items_center()
                                    .gap(px(8.0))
                                    .text_xs()
                                    .child(div().w(px(7.0)).h(px(7.0)).rounded_full().flex_shrink_0().bg(rgb(dot_col)))
                                    .child(
                                        div()
                                            .px(px(4.0))
                                            .py(px(1.0))
                                            .rounded(px(3.0))
                                            .bg(rgb(theme_c.bg_sidebar))
                                            .border_1()
                                            .border_color(rgb(theme_c.border))
                                            .text_size(px(9.5))
                                            .font_weight(FontWeight::SEMIBOLD)
                                            .text_color(rgb(theme_c.accent))
                                            .flex_shrink_0()
                                            .child(dir_tag),
                                    )
                                    .child(
                                        div()
                                            .flex_1()
                                            .min_w_0()
                                            .whitespace_nowrap()
                                            .overflow_hidden()
                                            .text_ellipsis()
                                            .text_color(rgb(theme_c.text_primary))
                                            .child(rec.name.clone()),
                                    )
                                    .child(
                                        div()
                                            .flex_shrink_0()
                                            .text_size(px(10.5))
                                            .text_color(rgb(theme_c.text_muted))
                                            .child(format!(
                                                "{} / {}",
                                                format_size(rec.done_bytes),
                                                format_size(rec.total_bytes)
                                            )),
                                    )
                                    .child(
                                        div()
                                            .w(px(44.0))
                                            .flex_shrink_0()
                                            .text_size(px(10.5))
                                            .text_color(rgb(dot_col))
                                            .child(status_txt),
                                    ),
                            );
                        }
                    }

                    div()
                        .flex_1()
                        .min_h_0()
                        .flex()
                        .flex_row()
                        .child(left_nav)
                        .child(right_list)
                }
            };

            let mut tab_bar_items = div().h_full().flex().items_center().gap(px(4.0));
            for (ti, &dtab) in sftp_state.open_drawer_tabs.iter().enumerate() {
                let on = active_drawer == dtab;
                let label = match dtab {
                    SftpDrawerTab::Bookmarks => "书签管理".to_string(),
                    SftpDrawerTab::OpLog => format!("操作日志 ({log_badge_count})"),
                    SftpDrawerTab::Sync => "同步管理".to_string(),
                    SftpDrawerTab::Transfers => format!("传输管理 ({transfer_badge_count})"),
                };
                tab_bar_items = tab_bar_items.child(
                    div()
                        .id(("sftp-dr-tab", tab_id * 16 + ti))
                        .px(px(8.0))
                        .h_full()
                        .flex()
                        .items_center()
                        .gap(px(6.0))
                        .border_b_2()
                        .border_color(rgb(if on { theme_c.accent } else { theme_c.bg_sidebar }))
                        .text_size(px(11.0))
                        .font_weight(if on { FontWeight::SEMIBOLD } else { FontWeight::NORMAL })
                        .text_color(rgb(if on { theme_c.accent } else { theme_c.text_secondary }))
                        .cursor_pointer()
                        .on_mouse_down(
                            MouseButton::Left,
                            cx.listener(move |this, _ev, _w, cx| {
                                if let Some(s) = this.sftp_state_mut(tab_id) {
                                    s.bottom_drawer = Some(dtab);
                                }
                                cx.notify();
                            }),
                        )
                        .child(label)
                        .child(
                            div()
                                .id(("sftp-dr-tab-x", tab_id * 16 + ti))
                                .w(px(14.0))
                                .h(px(14.0))
                                .rounded(px(3.0))
                                .flex()
                                .items_center()
                                .justify_center()
                                .text_size(px(11.0))
                                .text_color(rgb(theme_c.text_muted))
                                .hover(move |s| s.bg(rgb(theme_c.bg_hover)).text_color(rgb(theme_c.text_primary)))
                                .on_mouse_down(
                                    MouseButton::Left,
                                    cx.listener(move |this, _ev, _w, cx| {
                                        cx.stop_propagation();
                                        if let Some(s) = this.sftp_state_mut(tab_id) {
                                            s.open_drawer_tabs.retain(|t| *t != dtab);
                                            if s.bottom_drawer == Some(dtab) {
                                                s.bottom_drawer = s.open_drawer_tabs.last().copied();
                                            }
                                            if s.open_drawer_tabs.is_empty() {
                                                s.bottom_drawer = None;
                                            }
                                        }
                                        cx.notify();
                                    }),
                                )
                                .child("×"),
                        ),
                );
            }

            let cur_dh = self.sftp_drawer_height;
            root = root
                .child(
                    div()
                        .id(("sftp-drawer-resizer", tab_id))
                        .h(px(4.0))
                        .w_full()
                        .flex_shrink_0()
                        .bg(rgb(theme_c.border))
                        .cursor_row_resize()
                        .hover(move |s| s.bg(rgb(theme_c.accent)))
                        .on_mouse_down(
                            MouseButton::Left,
                            cx.listener(move |this, ev: &MouseDownEvent, _w, cx| {
                                cx.stop_propagation();
                                let y: f32 = ev.position.y.into();
                                this.active_resize = Some(crate::workspace::ActiveResize::SftpDrawer {
                                    start_y: y,
                                    start_h: cur_dh,
                                });
                                cx.notify();
                            }),
                        ),
                )
                .child(
                    div()
                        .h(px(cur_dh))
                        .flex_shrink_0()
                        .w_full()
                        .bg(rgb(theme_c.bg_surface))
                        .flex()
                        .flex_col()
                        .child(
                            div()
                                .h(px(28.0))
                                .px(px(10.0))
                                .bg(rgb(theme_c.bg_sidebar))
                                .border_b_1()
                                .border_color(rgb(theme_c.border))
                                .flex()
                                .items_center()
                                .justify_between()
                                .child(tab_bar_items)
                                .child(
                                    div()
                                        .id(("sftp-drawer-close", tab_id))
                                        .w(px(20.0))
                                        .h(px(20.0))
                                        .rounded(px(4.0))
                                        .flex()
                                        .items_center()
                                        .justify_center()
                                        .cursor_pointer()
                                        .hover(move |s| s.bg(rgb(theme_c.bg_hover)))
                                        .on_mouse_down(
                                            MouseButton::Left,
                                            cx.listener(move |this, _ev, _w, cx| {
                                                if let Some(s) = this.sftp_state_mut(tab_id) {
                                                    s.open_drawer_tabs.clear();
                                                    s.bottom_drawer = None;
                                                }
                                                cx.notify();
                                            }),
                                        )
                                        .child(icon(ICON_CLOSE, 11.0, theme_c.text_muted)),
                                ),
                        )
                        .child(drawer_body),
                );
        }

        // Optional remote text preview/edit drawer
        if let Some((ref fname, ref content)) = sftp_state.preview_file {
            let is_editing = sftp_state.preview_editing;
            let is_local_preview = sftp_state.preview_is_local;
            let content_for_edit = content.clone();
            let edit_input = sftp_state.preview_edit_input.clone();
            root = root.child(
                div()
                    .h(px(210.0))
                    .flex_shrink_0()
                    .w_full()
                    .bg(rgb(theme_c.bg_surface))
                    .border_t_1()
                    .border_color(rgb(theme_c.border))
                    .flex()
                    .flex_col()
                    .child(
                        div()
                            .h(px(28.0))
                            .px(px(10.0))
                            .bg(rgb(theme_c.bg_sidebar))
                            .border_b_1()
                            .border_color(rgb(theme_c.border))
                            .flex()
                            .items_center()
                            .justify_between()
                            .child(
                                div()
                                    .text_xs()
                                    .font_weight(FontWeight::MEDIUM)
                                    .text_color(rgb(theme_c.accent))
                                    .child(format!(
                                        "{}: {fname}",
                                        if is_local_preview {
                                            "本地文件编辑"
                                        } else if is_editing {
                                            "远程文件编辑"
                                        } else {
                                            "文件预览"
                                        }
                                    )),
                            )
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap(px(6.0))
                                    .child(if is_editing {
                                        div()
                                            .id(("sftp-preview-save", tab_id))
                                            .px(px(8.0))
                                            .py(px(2.0))
                                            .rounded(px(4.0))
                                            .bg(rgb(theme_c.accent))
                                            .text_size(px(11.0))
                                            .text_color(rgb(0xffffff))
                                            .cursor_pointer()
                                            .on_mouse_down(
                                                MouseButton::Left,
                                                cx.listener(move |this, _ev, _w, cx| {
                                                    this.sftp_save_preview_file(tab_id, cx);
                                                }),
                                            )
                                            .child(if is_local_preview {
                                                "保存到本地"
                                            } else {
                                                "保存到远程"
                                            })
                                    } else {
                                        div()
                                            .id(("sftp-preview-edit", tab_id))
                                            .px(px(8.0))
                                            .py(px(2.0))
                                            .rounded(px(4.0))
                                            .border_1()
                                            .border_color(rgb(theme_c.border))
                                            .text_size(px(11.0))
                                            .text_color(rgb(theme_c.text_secondary))
                                            .cursor_pointer()
                                            .on_mouse_down(
                                                MouseButton::Left,
                                                cx.listener(move |this, _ev, _w, cx| {
                                                    let c = content_for_edit.clone();
                                                    edit_input.update(cx, |inp, cx| inp.set_value(c, cx));
                                                    if let Some(s) = this.sftp_state_mut(tab_id) {
                                                        s.preview_editing = true;
                                                    }
                                                    cx.notify();
                                                }),
                                            )
                                            .child("编辑模式")
                                    })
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
                                            .on_mouse_down(
                                                MouseButton::Left,
                                                cx.listener(move |this, _ev, _w, cx| {
                                                    if let Some(s) = this.sftp_state_mut(tab_id) {
                                                        s.preview_file = None;
                                                        s.preview_editing = false;
                                                    }
                                                    cx.notify();
                                                }),
                                            )
                                            .child(icon(ICON_CLOSE, 11.0, theme_c.text_muted)),
                                    ),
                            ),
                    )
                    .child(if is_editing {
                        div()
                            .id(("sftp-preview-ed", tab_id))
                            .flex_1()
                            .min_h_0()
                            .p(px(8.0))
                            .child(sftp_state.preview_edit_input.clone())
                    } else {
                        div()
                            .id(("sftp-preview-body", tab_id))
                            .flex_1()
                            .min_h_0()
                            .p(px(10.0))
                            .overflow_y_scroll()
                            .text_size(px(11.0))
                            .text_color(rgb(theme_c.text_secondary))
                            .child(content.clone())
                    }),
            );
        }

        // ── 5. Floating Transfer Progress Panel (图 14) ──
        if let Some(ref batch) = sftp_state.active_transfer {
            if !batch.minimized {
                let total_items = batch.items.len().max(1);
                let done_items = batch
                    .items
                    .iter()
                    .filter(|i| matches!(i.status, TransferItemStatus::Done | TransferItemStatus::Skipped))
                    .count();
                let total_bytes: u64 = batch.items.iter().map(|i| i.total_bytes).sum();
                let done_bytes: u64 = batch.items.iter().map(|i| i.done_bytes.min(i.total_bytes)).sum();
                let overall_pct: f32 = if total_bytes > 0 {
                    (done_bytes as f32 / total_bytes as f32).clamp(0.0, 1.0)
                } else {
                    (done_items as f32 / total_items as f32).clamp(0.0, 1.0)
                };
                let is_paused = batch.paused.load(Ordering::Relaxed);
                let verb = match batch.direction {
                    SftpTransferDirection::Upload => "上传到",
                    SftpTransferDirection::Download => "下载到",
                    SftpTransferDirection::LocalCopy | SftpTransferDirection::RemoteCopy => "复制到",
                    SftpTransferDirection::LocalMove | SftpTransferDirection::RemoteMove => "移动到",
                };

                let mut detail_list = div()
                    .id(("sftp-tr-details", tab_id))
                    .max_h(px(220.0))
                    .overflow_y_scroll()
                    .flex()
                    .flex_col()
                    .gap(px(8.0));
                for item in &batch.items {
                    let ipct = if item.total_bytes > 0 {
                        (item.done_bytes as f32 / item.total_bytes as f32).clamp(0.0, 1.0)
                    } else if matches!(item.status, TransferItemStatus::Done) {
                        1.0
                    } else {
                        0.0
                    };
                    let (badge_txt, badge_col) = match &item.status {
                        TransferItemStatus::Pending => ("等待中", theme_c.text_muted),
                        TransferItemStatus::Running => ("处理中", theme_c.accent),
                        TransferItemStatus::Done => ("已完成", theme_c.success),
                        TransferItemStatus::Skipped => ("已跳过", theme_c.text_muted),
                        TransferItemStatus::Failed(_) => ("失败", theme_c.danger),
                    };
                    detail_list = detail_list.child(
                        div()
                            .p(px(10.0))
                            .rounded(px(6.0))
                            .bg(rgb(theme_c.bg_canvas))
                            .border_1()
                            .border_color(rgb(theme_c.border))
                            .flex()
                            .flex_col()
                            .gap(px(4.0))
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .justify_between()
                                    .gap(px(8.0))
                                    .child(
                                        div()
                                            .min_w_0()
                                            .flex_1()
                                            .whitespace_nowrap()
                                            .overflow_hidden()
                                            .text_ellipsis()
                                            .text_xs()
                                            .font_weight(FontWeight::MEDIUM)
                                            .text_color(rgb(theme_c.text_primary))
                                            .child(item.name.clone()),
                                    )
                                    .child(
                                        div()
                                            .px(px(6.0))
                                            .py(px(1.5))
                                            .rounded(px(4.0))
                                            .bg(rgb(theme_c.bg_surface))
                                            .text_size(px(10.0))
                                            .text_color(rgb(badge_col))
                                            .child(badge_txt),
                                    ),
                            )
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .justify_between()
                                    .text_size(px(10.5))
                                    .text_color(rgb(theme_c.text_muted))
                                    .child(format!(
                                        "{} / {}",
                                        format_size(item.done_bytes),
                                        format_size(item.total_bytes)
                                    ))
                                    .child(format!("{}%", (ipct * 100.0).round() as u32)),
                            )
                            .child(
                                div()
                                    .w_full()
                                    .h(px(4.0))
                                    .rounded_full()
                                    .bg(rgb(theme_c.border))
                                    .overflow_hidden()
                                    .child(div().h_full().w(relative(ipct)).bg(rgb(badge_col))),
                            ),
                    );
                }

                root = root.child(
                    div()
                        .absolute()
                        .inset_0()
                        .flex()
                        .items_center()
                        .justify_center()
                        .child(
                            div()
                                .w(px(420.0))
                                .p(px(14.0))
                                .rounded(px(10.0))
                                .bg(rgb(theme_c.bg_surface))
                                .border_1()
                                .border_color(rgb(theme_c.border))
                                .shadow_lg()
                                .flex()
                                .flex_col()
                                .gap(px(10.0))
                                .child(
                                    div()
                                        .flex()
                                        .items_start()
                                        .justify_between()
                                        .child(
                                            div()
                                                .flex()
                                                .flex_col()
                                                .gap(px(2.0))
                                                .child(
                                                    div()
                                                        .text_sm()
                                                        .font_weight(FontWeight::BOLD)
                                                        .text_color(rgb(theme_c.text_primary))
                                                        .child(format!(
                                                            "已完成 {}%",
                                                            (overall_pct * 100.0).round() as u32
                                                        )),
                                                )
                                                .child(
                                                    div()
                                                        .text_size(px(10.5))
                                                        .text_color(rgb(theme_c.text_muted))
                                                        .child(format!(
                                                            "正在将 {} 个项目从 {} {verb} {} · 已完成 {done_items}/{total_items}",
                                                            total_items,
                                                            truncate_ellipsis(&batch.src_summary, 22),
                                                            truncate_ellipsis(&batch.dst_summary, 18),
                                                        )),
                                                ),
                                        )
                                        .child(
                                            div()
                                                .flex()
                                                .items_center()
                                                .gap(px(4.0))
                                                .child(
                                                    div()
                                                        .id(("sftp-tr-pause", tab_id))
                                                        .w(px(24.0))
                                                        .h(px(24.0))
                                                        .rounded(px(5.0))
                                                        .border_1()
                                                        .border_color(rgb(theme_c.border))
                                                        .flex()
                                                        .items_center()
                                                        .justify_center()
                                                        .cursor_pointer()
                                                        .on_mouse_down(
                                                            MouseButton::Left,
                                                            cx.listener(move |this, _ev, _w, cx| {
                                                                if let Some(s) = this.sftp_state_mut(tab_id) {
                                                                    if let Some(ref b) = s.active_transfer {
                                                                        let cur = b.paused.load(Ordering::Relaxed);
                                                                        b.paused.store(!cur, Ordering::Relaxed);
                                                                    }
                                                                }
                                                                cx.notify();
                                                            }),
                                                        )
                                                        .child(icon(
                                                            if is_paused { ICON_PLAY } else { ICON_PAUSE },
                                                            12.0,
                                                            theme_c.text_secondary,
                                                        )),
                                                )
                                                .child(
                                                    div()
                                                        .id(("sftp-tr-cancel", tab_id))
                                                        .w(px(24.0))
                                                        .h(px(24.0))
                                                        .rounded(px(5.0))
                                                        .border_1()
                                                        .border_color(rgb(theme_c.border))
                                                        .flex()
                                                        .items_center()
                                                        .justify_center()
                                                        .cursor_pointer()
                                                        .on_mouse_down(
                                                            MouseButton::Left,
                                                            cx.listener(move |this, _ev, _w, cx| {
                                                                if let Some(s) = this.sftp_state_mut(tab_id) {
                                                                    if let Some(ref b) = s.active_transfer {
                                                                        b.cancelled.store(true, Ordering::Relaxed);
                                                                    }
                                                                    s.active_transfer = None;
                                                                }
                                                                cx.notify();
                                                            }),
                                                        )
                                                        .child(icon(ICON_CLOSE, 12.0, theme_c.text_secondary)),
                                                )
                                                .child(
                                                    div()
                                                        .id(("sftp-tr-min", tab_id))
                                                        .w(px(24.0))
                                                        .h(px(24.0))
                                                        .rounded(px(5.0))
                                                        .border_1()
                                                        .border_color(rgb(theme_c.border))
                                                        .flex()
                                                        .items_center()
                                                        .justify_center()
                                                        .cursor_pointer()
                                                        .on_mouse_down(
                                                            MouseButton::Left,
                                                            cx.listener(move |this, _ev, _w, cx| {
                                                                if let Some(s) = this.sftp_state_mut(tab_id) {
                                                                    if let Some(ref mut b) = s.active_transfer {
                                                                        b.minimized = true;
                                                                    }
                                                                }
                                                                cx.notify();
                                                            }),
                                                        )
                                                        .child(icon(ICON_MINIMIZE, 12.0, theme_c.text_secondary)),
                                                ),
                                        ),
                                )
                                .child(
                                    div()
                                        .w_full()
                                        .h(px(6.0))
                                        .rounded_full()
                                        .bg(rgb(theme_c.border))
                                        .overflow_hidden()
                                        .child(
                                            div()
                                                .h_full()
                                                .w(relative(overall_pct))
                                                .bg(rgb(theme_c.accent)),
                                        ),
                                )
                                .child(
                                    div()
                                        .id(("sftp-tr-toggle-det", tab_id))
                                        .text_xs()
                                        .text_color(rgb(theme_c.text_secondary))
                                        .cursor_pointer()
                                        .on_mouse_down(
                                            MouseButton::Left,
                                            cx.listener(move |this, _ev, _w, cx| {
                                                if let Some(s) = this.sftp_state_mut(tab_id) {
                                                    if let Some(ref mut b) = s.active_transfer {
                                                        b.details_expanded = !b.details_expanded;
                                                    }
                                                }
                                                cx.notify();
                                            }),
                                        )
                                        .child(if batch.details_expanded {
                                            "▾ 详细信息"
                                        } else {
                                            "▸ 详细信息"
                                        }),
                                )
                                .children(batch.details_expanded.then_some(detail_list)),
                        ),
                );
            }
        }

        div()
            .flex_1()
            .min_h_0()
            .w_full()
            .flex()
            .flex_col()
            .child(root)
    }
}
