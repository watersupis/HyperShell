use crate::toast::ToastLevel;
use crate::workspace::{ActiveModal, HyperShellWorkspace, TabBody, list_local_dir};
use gpui::{Context, Window};
use hypershell_plugins::sftp::{
    sftp_backup_and_delete, sftp_compress_paths, sftp_download_file_with_progress,
    sftp_extract_archive, sftp_list_dir, sftp_read_file, sftp_remove, sftp_rename,
    sftp_upload_file, sftp_upload_file_with_progress, sftp_write_file,
};
use hypershell_ssh::exec_ssh_command;
use std::path::PathBuf;
use std::sync::{
    Arc,
    atomic::{AtomicBool, AtomicU64, Ordering},
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum SftpDrawerTab {
    Bookmarks,
    OpLog,
    Sync,
    Transfers,
}

#[derive(Debug, Clone)]
pub(crate) struct SftpOpLogEntry {
    pub timestamp: String,
    pub action: String,
    pub command: String,
    pub success: bool,
    pub undoable: bool,
}

#[derive(Debug, Clone)]
pub(crate) struct SftpTransferRecord {
    pub direction: SftpTransferDirection,
    pub name: String,
    pub done_bytes: u64,
    pub total_bytes: u64,
    pub status: TransferItemStatus,
}

#[derive(Debug, Clone)]
#[allow(dead_code)]
pub(crate) struct GlobalSftpOpRecord {
    pub id: u64,
    pub timestamp: String,
    pub action: String,
    pub command: String,
    pub success: bool,
    pub host_id: Option<String>,
    pub undo_action: Option<SftpUndoEntry>,
    pub undone: bool,
}

#[derive(Debug, Clone)]
#[allow(dead_code)]
pub(crate) enum SftpUndoEntry {
    RenameRemote { old_path: String, new_path: String },
    MkdirRemote { path: String },
    RenameLocal { old_path: PathBuf, new_path: PathBuf },
    MkdirLocal { path: PathBuf },
    RestoreRemoteBackup { backup_path: PathBuf },
    Batch(Vec<SftpUndoEntry>),
}

impl SftpUndoEntry {
    pub(crate) fn is_remote(&self) -> bool {
        match self {
            SftpUndoEntry::RenameRemote { .. }
            | SftpUndoEntry::MkdirRemote { .. }
            | SftpUndoEntry::RestoreRemoteBackup { .. } => true,
            SftpUndoEntry::RenameLocal { .. } | SftpUndoEntry::MkdirLocal { .. } => false,
            SftpUndoEntry::Batch(items) => items.iter().any(|it| it.is_remote()),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum SftpTransferDirection {
    Upload,
    Download,
    LocalCopy,
    LocalMove,
    RemoteCopy,
    RemoteMove,
}

impl SftpTransferDirection {
    pub(crate) fn is_remote_dst(self) -> bool {
        matches!(self, Self::Upload | Self::RemoteCopy | Self::RemoteMove)
    }

    pub(crate) fn action_label(self) -> &'static str {
        match self {
            Self::Upload => "上传",
            Self::Download => "下载",
            Self::LocalCopy => "本地复制",
            Self::LocalMove => "本地移动",
            Self::RemoteCopy => "远程复制",
            Self::RemoteMove => "远程移动",
        }
    }

    pub(crate) fn short_tag(self) -> &'static str {
        match self {
            Self::Upload => "UP",
            Self::Download => "DN",
            Self::LocalCopy | Self::RemoteCopy => "CP",
            Self::LocalMove | Self::RemoteMove => "MV",
        }
    }
}

fn shell_quote_single(s: &str) -> String {
    format!("'{}'", s.replace('\'', "'\\''"))
}

#[derive(Debug, Clone)]
pub(crate) struct PendingTransferItem {
    pub name: String,
    pub src_path: String,
    pub dst_path: String,
    pub total_bytes: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum ConflictResolution {
    Replace,
    Skip,
    RenameCopy,
}

#[derive(Debug, Clone)]
pub(crate) struct ConflictTransferItem {
    pub item: PendingTransferItem,
    pub resolution: Option<ConflictResolution>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
#[allow(dead_code)]
pub(crate) enum TransferItemStatus {
    Pending,
    Running,
    Done,
    Skipped,
    Failed(String),
}

#[derive(Debug, Clone)]
#[allow(dead_code)]
pub(crate) struct SftpTransferItem {
    pub name: String,
    pub dst_path: String,
    pub total_bytes: u64,
    pub done_bytes: u64,
    pub status: TransferItemStatus,
}

#[derive(Debug, Clone)]
pub(crate) struct SftpTransferBatch {
    pub id: u64,
    pub direction: SftpTransferDirection,
    pub src_summary: String,
    pub dst_summary: String,
    pub paused: Arc<AtomicBool>,
    pub cancelled: Arc<AtomicBool>,
    pub minimized: bool,
    pub details_expanded: bool,
    pub items: Vec<SftpTransferItem>,
}

pub(crate) fn is_archive_filename(name: &str) -> bool {
    let lower = name.to_ascii_lowercase();
    lower.ends_with(".zip")
        || lower.ends_with(".tar.gz")
        || lower.ends_with(".tgz")
        || lower.ends_with(".tar.bz2")
        || lower.ends_with(".tar.xz")
        || lower.ends_with(".tar")
        || lower.ends_with(".gz")
}

pub(crate) fn format_mode_rwx(mode: u32) -> String {
    let bit = |mask: u32, ch: char| if mode & mask != 0 { ch } else { '-' };
    let u_x = if mode & 0o4000 != 0 {
        if mode & 0o100 != 0 { 's' } else { 'S' }
    } else {
        bit(0o100, 'x')
    };
    let g_x = if mode & 0o2000 != 0 {
        if mode & 0o010 != 0 { 's' } else { 'S' }
    } else {
        bit(0o010, 'x')
    };
    let o_x = if mode & 0o1000 != 0 {
        if mode & 0o001 != 0 { 't' } else { 'T' }
    } else {
        bit(0o001, 'x')
    };
    format!(
        "{}{}{}{}{}{}{}{}{}",
        bit(0o400, 'r'),
        bit(0o200, 'w'),
        u_x,
        bit(0o040, 'r'),
        bit(0o020, 'w'),
        g_x,
        bit(0o004, 'r'),
        bit(0o002, 'w'),
        o_x,
    )
}

pub(crate) fn make_copy_path(path: &str, is_remote: bool) -> String {
    let sep = if is_remote { '/' } else { std::path::MAIN_SEPARATOR };
    let (dir, file) = match path.rfind(sep) {
        Some(idx) => (&path[..=idx], &path[idx + 1..]),
        None => ("", path),
    };
    let new_file = match file.rfind('.') {
        Some(dot) if dot > 0 => format!("{} (副本){}", &file[..dot], &file[dot..]),
        _ => format!("{file} (副本)"),
    };
    format!("{dir}{new_file}")
}

pub(crate) fn copy_local_recursive(src: &std::path::Path, dst: &std::path::Path) -> std::io::Result<()> {
    if src.is_dir() {
        std::fs::create_dir_all(dst)?;
        for entry in std::fs::read_dir(src)? {
            let entry = entry?;
            let child_src = entry.path();
            let child_dst = dst.join(entry.file_name());
            copy_local_recursive(&child_src, &child_dst)?;
        }
    } else {
        if let Some(parent) = dst.parent() {
            std::fs::create_dir_all(parent)?;
        }
        std::fs::copy(src, dst)?;
    }
    Ok(())
}

fn matches_exclude_rules(name: &str, rules: &[String]) -> bool {
    let lower_name = name.to_ascii_lowercase();
    for rule in rules {
        let r = rule.trim().to_ascii_lowercase();
        if r.is_empty() {
            continue;
        }
        if r.contains('*') {
            let parts: Vec<&str> = r.split('*').collect();
            let mut pos = 0usize;
            let mut ok = true;
            for (i, part) in parts.iter().enumerate() {
                if part.is_empty() {
                    continue;
                }
                if i == 0 && !r.starts_with('*') {
                    if !lower_name[pos..].starts_with(part) {
                        ok = false;
                        break;
                    }
                    pos += part.len();
                } else if let Some(idx) = lower_name[pos..].find(part) {
                    pos += idx + part.len();
                } else {
                    ok = false;
                    break;
                }
            }
            if ok && (r.ends_with('*') || lower_name.ends_with(parts.last().copied().unwrap_or(""))) {
                return true;
            }
        } else if lower_name == r || lower_name.contains(&r) {
            return true;
        }
    }
    false
}

impl HyperShellWorkspace {
    pub(crate) fn sftp_navigate_local_input(&mut self, tab_id: usize, cx: &mut Context<Self>) {
        let Some(raw) = self
            .sftp_state(tab_id)
            .map(|s| s.local_path_input.read(cx).value().trim().to_string())
        else {
            return;
        };
        if raw.is_empty() {
            return;
        }
        let target = PathBuf::from(&raw);
        if target.is_dir() {
            if let Some(s) = self.sftp_state_mut(tab_id) {
                if s.local_dir != target {
                    s.local_history.truncate(s.local_history_idx + 1);
                    s.local_history.push(target.clone());
                    s.local_history_idx = s.local_history.len().saturating_sub(1);
                    s.local_dir = target.clone();
                    s.selected_local = None;
                    s.selected_local_set.clear();
                }
                s.local_entries = list_local_dir(&target);
                let disp = target.display().to_string();
                let inp = s.local_path_input.clone();
                inp.update(cx, |i, cx| i.set_value(disp, cx));
            }
            cx.notify();
        } else {
            if let Some(s) = self.sftp_state_mut(tab_id) {
                let disp = s.local_dir.display().to_string();
                let inp = s.local_path_input.clone();
                inp.update(cx, |i, cx| i.set_value(disp, cx));
            }
            self.push_toast(
                ToastLevel::Error,
                "本地目录不存在",
                format!("已忽略无效路径: {raw}"),
                cx,
            );
        }
    }

    pub(crate) fn sftp_navigate_remote_input(&mut self, tab_id: usize, cx: &mut Context<Self>) {
        let Some(raw) = self
            .sftp_state(tab_id)
            .map(|s| s.remote_path_input.read(cx).value().trim().to_string())
        else {
            return;
        };
        if raw.is_empty() {
            return;
        }
        let norm = if raw.starts_with('/') {
            raw
        } else {
            format!("/{raw}")
        };
        if let Some(s) = self.sftp_state_mut(tab_id) {
            if s.remote_dir != norm {
                s.remote_history.truncate(s.remote_history_idx + 1);
                s.remote_history.push(norm.clone());
                s.remote_history_idx = s.remote_history.len().saturating_sub(1);
                s.remote_dir = norm.clone();
                s.selected_remote = None;
                s.selected_remote_set.clear();
            }
            let inp = s.remote_path_input.clone();
            inp.update(cx, |i, cx| i.set_value(norm, cx));
        }
        self.sftp_refresh_remote(tab_id, cx);
    }

    fn run_local_undo_entry(entry: &SftpUndoEntry) -> Result<String, String> {
        match entry {
            SftpUndoEntry::RenameLocal { old_path, new_path } => {
                let cmd = format!("{} -> {}", new_path.display(), old_path.display());
                std::fs::rename(new_path, old_path)
                    .map(|()| cmd)
                    .map_err(|e| format!("{e}"))
            }
            SftpUndoEntry::MkdirLocal { path } => {
                let cmd = format!("rmdir {}", path.display());
                std::fs::remove_dir_all(path)
                    .map(|()| cmd)
                    .map_err(|e| format!("{e}"))
            }
            SftpUndoEntry::Batch(items) => {
                let mut done = 0usize;
                for it in items.iter().rev() {
                    Self::run_local_undo_entry(it)?;
                    done += 1;
                }
                Ok(format!("已撤销 {done} 项本地操作"))
            }
            _ => Err("不支持的本地撤销动作".to_string()),
        }
    }

    fn run_remote_undo_entry(
        host: &hypershell_core::SshHostEntry,
        entry: &SftpUndoEntry,
    ) -> Result<String, String> {
        match entry {
            SftpUndoEntry::RenameRemote { old_path, new_path } => {
                let d = format!("{new_path} -> {old_path}");
                sftp_rename(host, new_path, old_path)
                    .map(|()| d)
                    .map_err(|e| format!("{e:#}"))
            }
            SftpUndoEntry::MkdirRemote { path } => {
                let d = format!("rmdir {path}");
                sftp_remove(host, path, true)
                    .map(|()| d)
                    .map_err(|e| format!("{e:#}"))
            }
            SftpUndoEntry::RestoreRemoteBackup { backup_path } => {
                if !backup_path.exists() {
                    return Err(format!("本地备份文件不存在: {}", backup_path.display()));
                }
                let ts = std::time::SystemTime::now()
                    .duration_since(std::time::UNIX_EPOCH)
                    .map(|d| d.as_secs())
                    .unwrap_or(0);
                let remote_tmp = format!("/tmp/hs_restore_{ts}.tar.gz");
                sftp_upload_file(host, backup_path, &remote_tmp)
                    .map_err(|e| format!("上传备份包失败: {e:#}"))?;
                let extract_res = sftp_extract_archive(host, &remote_tmp, "/")
                    .map_err(|e| format!("解压恢复备份失败: {e:#}"));
                let _ = sftp_remove(host, &remote_tmp, false);
                extract_res?;
                Ok(format!("已从备份恢复: {}", backup_path.display()))
            }
            SftpUndoEntry::Batch(items) => {
                let mut done = 0usize;
                for it in items.iter().rev() {
                    Self::run_remote_undo_entry(host, it)?;
                    done += 1;
                }
                Ok(format!("已撤销 {done} 项远程操作"))
            }
            _ => Err("不支持的远程撤销动作".to_string()),
        }
    }

    fn refresh_open_sftp_tabs_for_host(&mut self, host_id: Option<&str>, is_remote: bool, cx: &mut Context<Self>) {
        let matching_tabs: Vec<usize> = self
            .tabs
            .iter()
            .filter_map(|t| {
                if let TabBody::Sftp(ref s) = t.body {
                    if !is_remote || s.host_id.as_deref() == host_id {
                        return Some(t.id);
                    }
                }
                None
            })
            .collect();
        for tid in matching_tabs {
            if is_remote {
                self.sftp_refresh_remote(tid, cx);
            } else if let Some(s) = self.sftp_state_mut(tid) {
                s.local_entries = list_local_dir(&s.local_dir);
            }
        }
    }

    pub(crate) fn undo_global_sftp_log(&mut self, op_id: u64, cx: &mut Context<Self>) {
        let Some((host_id_opt, action)) = self
            .global_sftp_logs
            .iter()
            .find(|r| r.id == op_id && !r.undone)
            .and_then(|r| r.undo_action.clone().map(|a| (r.host_id.clone(), a)))
        else {
            self.push_toast(ToastLevel::Info, "无法撤销", "该记录已撤销或不支持撤销", cx);
            return;
        };

        if !action.is_remote() {
            match Self::run_local_undo_entry(&action) {
                Ok(desc) => {
                    if let Some(rec) = self.global_sftp_logs.iter_mut().find(|r| r.id == op_id) {
                        rec.undone = true;
                    }
                    self.refresh_open_sftp_tabs_for_host(None, false, cx);
                    self.sftp_record_global_only(host_id_opt, "撤销(本地)", desc.clone(), true, None);
                    self.push_toast(ToastLevel::Success, "已撤销本地操作", desc, cx);
                }
                Err(emsg) => {
                    self.sftp_record_global_only(
                        host_id_opt,
                        "撤销(本地)",
                        format!("撤销失败: {emsg}"),
                        false,
                        None,
                    );
                    self.push_toast(ToastLevel::Error, "撤销本地操作失败", emsg, cx);
                }
            }
            cx.notify();
            return;
        }

        let Some(host_id) = host_id_opt else {
            self.push_toast(ToastLevel::Error, "撤销失败", "缺少远程主机信息", cx);
            return;
        };
        let Some(host) = self.ssh_hosts.iter().find(|h| h.id == host_id).cloned() else {
            self.push_toast(ToastLevel::Error, "撤销失败", "未找到对应的 SSH 主机配置", cx);
            return;
        };
        let host_id_c = host_id.clone();
        cx.spawn(async move |this, cx| {
            let res = cx
                .background_executor()
                .spawn(async move { Self::run_remote_undo_entry(&host, &action) })
                .await;
            let _ = this.update(cx, |this, cx| match res {
                Ok(desc) => {
                    if let Some(rec) = this.global_sftp_logs.iter_mut().find(|r| r.id == op_id) {
                        rec.undone = true;
                    }
                    this.refresh_open_sftp_tabs_for_host(Some(&host_id_c), true, cx);
                    this.sftp_record_global_only(
                        Some(host_id_c.clone()),
                        "撤销(远程)",
                        desc.clone(),
                        true,
                        None,
                    );
                    this.push_toast(ToastLevel::Success, "已撤销远程操作", desc, cx);
                    cx.notify();
                }
                Err(emsg) => {
                    this.sftp_record_global_only(
                        Some(host_id_c.clone()),
                        "撤销(远程)",
                        format!("撤销失败: {emsg}"),
                        false,
                        None,
                    );
                    this.push_toast(ToastLevel::Error, "撤销远程操作失败", emsg, cx);
                    cx.notify();
                }
            });
        })
        .detach();
    }

    pub(crate) fn sftp_undo_last(&mut self, tab_id: usize, cx: &mut Context<Self>) {
        let Some((host_id_opt, action)) = self
            .sftp_state_mut(tab_id)
            .map(|s| (s.host_id.clone(), s.undo_stack.pop()))
        else {
            return;
        };
        let Some(action) = action else {
            self.push_toast(ToastLevel::Info, "无操作可撤销", "当前没有可撤销的 SFTP 操作", cx);
            return;
        };
        if !action.is_remote() {
            match Self::run_local_undo_entry(&action) {
                Ok(cmd) => {
                    if let Some(s) = self.sftp_state_mut(tab_id) {
                        s.local_entries = list_local_dir(&s.local_dir);
                        s.status = format!("已撤销本地操作: {cmd}");
                    }
                    self.sftp_record_op(tab_id, "撤销(本地)", cmd.clone(), true);
                    self.push_toast(ToastLevel::Success, "已撤销本地操作", cmd, cx);
                }
                Err(emsg) => {
                    self.sftp_record_op(tab_id, "撤销(本地)", format!("撤销失败 ({emsg})"), false);
                    self.push_toast(ToastLevel::Error, "撤销本地操作失败", emsg, cx);
                }
            }
            cx.notify();
            return;
        }
        let Some(host_id) = host_id_opt else {
            return;
        };
        let Some(host) = self.ssh_hosts.iter().find(|h| h.id == host_id).cloned() else {
            return;
        };
        cx.spawn(async move |this, cx| {
            let res = cx
                .background_executor()
                .spawn(async move { Self::run_remote_undo_entry(&host, &action) })
                .await;
            let _ = this.update(cx, |this, cx| match res {
                Ok(desc) => {
                    this.sftp_record_op(tab_id, "撤销(远程)", desc.clone(), true);
                    this.push_toast(ToastLevel::Success, "已撤销操作", desc, cx);
                    this.sftp_refresh_remote(tab_id, cx);
                }
                Err(emsg) => {
                    this.sftp_record_op(tab_id, "撤销(远程)", format!("撤销失败 ({emsg})"), false);
                    this.push_toast(ToastLevel::Error, "撤销失败", emsg, cx);
                }
            });
        })
        .detach();
    }

    pub(crate) fn sftp_open_terminal_at(
        &mut self,
        tab_id: usize,
        dir: String,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(Some(host_id)) = self.sftp_state(tab_id).map(|s| s.host_id.clone()) else {
            return;
        };
        let Some(host) = self.ssh_hosts.iter().find(|h| h.id == host_id).cloned() else {
            return;
        };
        self.open_ssh_tab(host, window, cx);
        let cmd = format!("cd '{}'\n", dir.replace('\'', "'\\''"));
        if let Some(active_id) = self.active_tab_id {
            if let Some(tab) = self.tabs.iter().find(|t| t.id == active_id) {
                if let TabBody::Terminal { view, .. } = &tab.body {
                    let v = view.clone();
                    cx.spawn(async move |_this, cx| {
                        cx.background_executor()
                            .timer(std::time::Duration::from_millis(900))
                            .await;
                        let _ = v.update(cx, |term, _cx| {
                            term.send_text(&cmd);
                        });
                    })
                    .detach();
                }
            }
        }
    }

    pub(crate) fn sftp_extract_remote(
        &mut self,
        tab_id: usize,
        archive_path: String,
        into_subdir: bool,
        cx: &mut Context<Self>,
    ) {
        let Some((Some(host_id), remote_dir)) = self
            .sftp_state(tab_id)
            .map(|s| (s.host_id.clone(), s.remote_dir.clone()))
        else {
            return;
        };
        let Some(host) = self.ssh_hosts.iter().find(|h| h.id == host_id).cloned() else {
            return;
        };
        let dest_dir = if into_subdir {
            let fname = archive_path.rsplit('/').next().unwrap_or("extracted");
            let stem = fname
                .trim_end_matches(".tar.gz")
                .trim_end_matches(".tar.bz2")
                .trim_end_matches(".tar.xz")
                .trim_end_matches(".tgz")
                .trim_end_matches(".zip")
                .trim_end_matches(".tar")
                .trim_end_matches(".gz");
            let base = remote_dir.trim_end_matches('/');
            if base.is_empty() {
                format!("/{stem}")
            } else {
                format!("{base}/{stem}")
            }
        } else {
            remote_dir
        };
        if let Some(s) = self.sftp_state_mut(tab_id) {
            s.remote_loading = true;
            s.status = format!("正在解压 {archive_path}...");
        }
        cx.notify();
        let dest_c = dest_dir.clone();
        let arch_c = archive_path.clone();
        cx.spawn(async move |this, cx| {
            let res = cx
                .background_executor()
                .spawn(async move { sftp_extract_archive(&host, &arch_c, &dest_c) })
                .await;
            let _ = this.update(cx, |this, cx| {
                if let Some(s) = this.sftp_state_mut(tab_id) {
                    s.remote_loading = false;
                }
                match res {
                    Ok(_) => {
                        this.sftp_push_log(tab_id, format!("[解压] {archive_path} -> {dest_dir}"));
                        this.push_toast(
                            ToastLevel::Success,
                            "解压完成",
                            format!("已解压到 {dest_dir}"),
                            cx,
                        );
                        this.sftp_refresh_remote(tab_id, cx);
                    }
                    Err(e) => {
                        let emsg = format!("{e:#}");
                        if let Some(s) = this.sftp_state_mut(tab_id) {
                            s.status = format!("解压失败: {emsg}");
                        }
                        this.push_toast(ToastLevel::Error, "解压失败", emsg, cx);
                        cx.notify();
                    }
                }
            });
        })
        .detach();
    }

    pub(crate) fn sftp_compress_remote(
        &mut self,
        tab_id: usize,
        names: Vec<String>,
        cx: &mut Context<Self>,
    ) {
        if names.is_empty() {
            return;
        }
        let Some((Some(host_id), remote_dir)) = self
            .sftp_state(tab_id)
            .map(|s| (s.host_id.clone(), s.remote_dir.clone()))
        else {
            return;
        };
        let Some(host) = self.ssh_hosts.iter().find(|h| h.id == host_id).cloned() else {
            return;
        };
        let archive_name = format!("{}.tar.gz", names[0]);
        if let Some(s) = self.sftp_state_mut(tab_id) {
            s.remote_loading = true;
            s.status = format!("正在压缩为 {archive_name}...");
        }
        cx.notify();
        let arch_c = archive_name.clone();
        cx.spawn(async move |this, cx| {
            let res = cx
                .background_executor()
                .spawn(async move { sftp_compress_paths(&host, &remote_dir, &names, &arch_c) })
                .await;
            let _ = this.update(cx, |this, cx| {
                if let Some(s) = this.sftp_state_mut(tab_id) {
                    s.remote_loading = false;
                }
                match res {
                    Ok(_) => {
                        this.sftp_push_log(tab_id, format!("[压缩] {archive_name}"));
                        this.push_toast(
                            ToastLevel::Success,
                            "压缩完成",
                            format!("已生成压缩包 {archive_name}"),
                            cx,
                        );
                        this.sftp_refresh_remote(tab_id, cx);
                    }
                    Err(e) => {
                        let emsg = format!("{e:#}");
                        this.push_toast(ToastLevel::Error, "压缩失败", emsg, cx);
                        cx.notify();
                    }
                }
            });
        })
        .detach();
    }

    pub(crate) fn sftp_open_delete_confirm(
        &mut self,
        tab_id: usize,
        is_remote: bool,
        items: Vec<(String, bool)>,
        cx: &mut Context<Self>,
    ) {
        if items.is_empty() {
            return;
        }
        self.modal = ActiveModal::SftpDeleteConfirm {
            tab_id,
            is_remote,
            items,
        };
        cx.notify();
    }

    pub(crate) fn sftp_execute_delete(
        &mut self,
        tab_id: usize,
        is_remote: bool,
        items: Vec<(String, bool)>,
        with_backup: bool,
        cx: &mut Context<Self>,
    ) {
        self.modal = ActiveModal::None;
        if !is_remote {
            let mut ok_cnt = 0usize;
            let mut first_err: Option<String> = None;
            for (path_str, is_dir) in &items {
                let p = PathBuf::from(path_str);
                let r = if *is_dir {
                    std::fs::remove_dir_all(&p)
                } else {
                    std::fs::remove_file(&p)
                };
                match r {
                    Ok(()) => {
                        ok_cnt += 1;
                        self.sftp_record_op(tab_id, "本地删除", path_str.clone(), true);
                    }
                    Err(e) => {
                        self.sftp_record_op(tab_id, "本地删除", format!("{path_str}: {e}"), false);
                        if first_err.is_none() {
                            first_err = Some(format!("{path_str}: {e}"));
                        }
                    }
                }
            }
            if let Some(s) = self.sftp_state_mut(tab_id) {
                s.local_entries = list_local_dir(&s.local_dir);
                s.selected_local = None;
                s.selected_local_set.clear();
            }
            if let Some(err) = first_err {
                self.push_toast(ToastLevel::Error, "本地删除部分失败", err, cx);
            } else {
                self.push_toast(
                    ToastLevel::Success,
                    "本地删除成功",
                    format!("已删除 {ok_cnt} 个项目"),
                    cx,
                );
            }
            cx.notify();
            return;
        }

        let Some(Some(host_id)) = self.sftp_state(tab_id).map(|s| s.host_id.clone()) else {
            return;
        };
        let Some(host) = self.ssh_hosts.iter().find(|h| h.id == host_id).cloned() else {
            return;
        };
        let backup_dir = self.settings.sftp.resolved_backup_dir();
        let count = items.len();
        if let Some(s) = self.sftp_state_mut(tab_id) {
            s.remote_loading = true;
            s.status = if with_backup {
                format!("正在备份并删除 {count} 个项目...")
            } else {
                format!("正在物理删除 {count} 个项目...")
            };
        }
        cx.notify();

        let items_summary = items
            .iter()
            .map(|(p, is_dir)| {
                let kind = if *is_dir { "[文件夹]" } else { "[文件]" };
                format!("{kind} {p}")
            })
            .collect::<Vec<_>>()
            .join(", ");
        let items_detail_lines = items
            .iter()
            .map(|(p, is_dir)| {
                let kind = if *is_dir { "文件夹" } else { "文件" };
                format!("- [{kind}] {p}")
            })
            .collect::<Vec<_>>()
            .join("\n");
        let items_for_bg = items.clone();
        cx.spawn(async move |this, cx| {
            let res: Result<Option<PathBuf>, String> = cx
                .background_executor()
                .spawn(async move {
                    if with_backup {
                        sftp_backup_and_delete(&host, &items_for_bg, &backup_dir)
                            .map(Some)
                            .map_err(|e| format!("{e:#}"))
                    } else {
                        for (path, is_dir) in &items_for_bg {
                            sftp_remove(&host, path, *is_dir).map_err(|e| format!("{path}: {e:#}"))?;
                        }
                        Ok(None)
                    }
                })
                .await;
            let _ = this.update(cx, |this, cx| {
                if let Some(s) = this.sftp_state_mut(tab_id) {
                    s.remote_loading = false;
                    s.selected_remote = None;
                    s.selected_remote_set.clear();
                }
                match res {
                    Ok(Some(backup_path)) => {
                        let msg = format!(
                            "已备份至 {} 并删除 {count} 个项目: {items_summary}",
                            backup_path.display()
                        );
                        let undo_entry = SftpUndoEntry::RestoreRemoteBackup {
                            backup_path: backup_path.clone(),
                        };
                        if let Some(s) = this.sftp_state_mut(tab_id) {
                            s.undo_stack.push(undo_entry.clone());
                        }
                        this.sftp_record_op_with_undo(
                            tab_id,
                            "备份删除",
                            msg.clone(),
                            true,
                            Some(undo_entry),
                        );
                        let _ = this.storage.append_log(
                            "INFO",
                            "sftp",
                            &format!("[备份删除明细] 共 {count} 项 (备份: {})", backup_path.display()),
                            Some(&format!(
                                "备份文件: {}\n删除明细 ({count} 项):\n{items_detail_lines}",
                                backup_path.display()
                            )),
                        );
                        this.refresh_logs(cx);
                        this.push_toast(
                            ToastLevel::Success,
                            "备份后删除完成",
                            format!("已删除 {count} 项: {items_summary}"),
                            cx,
                        );
                        this.sftp_refresh_remote(tab_id, cx);
                    }
                    Ok(None) => {
                        let msg = format!("已物理删除 {count} 个项目: {items_summary}");
                        this.sftp_record_op(tab_id, "物理删除", msg.clone(), true);
                        let _ = this.storage.append_log(
                            "WARN",
                            "sftp",
                            &format!("[物理删除明细] 共 {count} 项"),
                            Some(&format!("删除明细 ({count} 项):\n{items_detail_lines}")),
                        );
                        this.refresh_logs(cx);
                        this.push_toast(ToastLevel::Success, "删除成功", msg, cx);
                        this.sftp_refresh_remote(tab_id, cx);
                    }
                    Err(e) => {
                        this.sftp_record_op(
                            tab_id,
                            if with_backup { "备份删除" } else { "物理删除" },
                            format!("失败 ({items_summary}): {e}"),
                            false,
                        );
                        this.push_toast(
                            ToastLevel::Error,
                            if with_backup { "备份后删除失败" } else { "删除失败" },
                            e,
                            cx,
                        );
                        cx.notify();
                    }
                }
            });
        })
        .detach();
    }

    fn sftp_dispatch_conflict_or_run(
        &mut self,
        tab_id: usize,
        direction: SftpTransferDirection,
        target_dir: String,
        items: Vec<PendingTransferItem>,
        remote_existing_names: Option<std::collections::HashSet<String>>,
        cx: &mut Context<Self>,
    ) {
        let mut non_conflicts = Vec::new();
        let mut conflicts = Vec::new();
        for item in items {
            let exists = if direction.is_remote_dst() {
                remote_existing_names
                    .as_ref()
                    .map(|set| set.contains(&item.name))
                    .unwrap_or(false)
            } else {
                PathBuf::from(&item.dst_path).exists()
            };
            if exists {
                conflicts.push(ConflictTransferItem {
                    item,
                    resolution: None,
                });
            } else {
                non_conflicts.push(item);
            }
        }
        if conflicts.is_empty() {
            self.sftp_run_transfer_batch(tab_id, direction, target_dir, non_conflicts, cx);
        } else {
            self.modal = ActiveModal::SftpConflict {
                tab_id,
                direction,
                target_dir,
                non_conflicts,
                conflicts,
                decide_each: false,
            };
            cx.notify();
        }
    }

    pub(crate) fn sftp_queue_transfers(
        &mut self,
        tab_id: usize,
        direction: SftpTransferDirection,
        target_dir: String,
        items: Vec<PendingTransferItem>,
        cx: &mut Context<Self>,
    ) {
        if items.is_empty() {
            return;
        }
        let Some(state) = self.sftp_state(tab_id) else {
            return;
        };
        if !direction.is_remote_dst() {
            self.sftp_dispatch_conflict_or_run(tab_id, direction, target_dir, items, None, cx);
            return;
        }
        if target_dir == state.remote_dir {
            let names: std::collections::HashSet<String> = state
                .remote_entries
                .iter()
                .map(|e| e.name.clone())
                .collect();
            self.sftp_dispatch_conflict_or_run(tab_id, direction, target_dir, items, Some(names), cx);
            return;
        }
        // Target is a remote subdirectory different from current remote_dir: fetch its listing first
        let Some(host_id) = state.host_id.clone() else {
            self.sftp_dispatch_conflict_or_run(tab_id, direction, target_dir, items, None, cx);
            return;
        };
        let Some(host) = self.ssh_hosts.iter().find(|h| h.id == host_id).cloned() else {
            self.sftp_dispatch_conflict_or_run(tab_id, direction, target_dir, items, None, cx);
            return;
        };
        let td_bg = target_dir.clone();
        cx.spawn(async move |this, cx| {
            let names = cx
                .background_executor()
                .spawn(async move {
                    sftp_list_dir(&host, &td_bg)
                        .map(|entries| entries.into_iter().map(|e| e.name).collect())
                        .unwrap_or_default()
                })
                .await;
            let _ = this.update(cx, |this, cx| {
                this.sftp_dispatch_conflict_or_run(
                    tab_id,
                    direction,
                    target_dir,
                    items,
                    Some(names),
                    cx,
                );
            });
        })
        .detach();
    }

    pub(crate) fn sftp_resolve_conflict_all(
        &mut self,
        resolution: ConflictResolution,
        cx: &mut Context<Self>,
    ) {
        let modal = std::mem::replace(&mut self.modal, ActiveModal::None);
        let ActiveModal::SftpConflict {
            tab_id,
            direction,
            target_dir,
            mut non_conflicts,
            conflicts,
            ..
        } = modal
        else {
            return;
        };
        let is_remote_dst = direction.is_remote_dst();
        let mut used_dsts: std::collections::HashSet<String> = non_conflicts
            .iter()
            .map(|it| it.dst_path.clone())
            .collect();
        for c in conflicts {
            match resolution {
                ConflictResolution::Replace => {
                    used_dsts.insert(c.item.dst_path.clone());
                    non_conflicts.push(c.item);
                }
                ConflictResolution::Skip => {}
                ConflictResolution::RenameCopy => {
                    let mut it = c.item;
                    let mut cand = make_copy_path(&it.dst_path, is_remote_dst);
                    while used_dsts.contains(&cand)
                        || (!is_remote_dst && PathBuf::from(&cand).exists())
                    {
                        cand = make_copy_path(&cand, is_remote_dst);
                    }
                    it.dst_path = cand.clone();
                    used_dsts.insert(cand);
                    it.name = it
                        .dst_path
                        .rsplit(['/', '\\'])
                        .next()
                        .unwrap_or(&it.name)
                        .to_string();
                    non_conflicts.push(it);
                }
            }
        }
        if non_conflicts.is_empty() {
            self.push_toast(ToastLevel::Info, "已跳过所有冲突文件", "没有需要处理的文件", cx);
            cx.notify();
            return;
        }
        self.sftp_run_transfer_batch(tab_id, direction, target_dir, non_conflicts, cx);
    }

    pub(crate) fn sftp_apply_conflict_decisions(&mut self, cx: &mut Context<Self>) {
        let modal = std::mem::replace(&mut self.modal, ActiveModal::None);
        let ActiveModal::SftpConflict {
            tab_id,
            direction,
            target_dir,
            mut non_conflicts,
            conflicts,
            ..
        } = modal
        else {
            return;
        };
        let is_remote_dst = direction.is_remote_dst();
        let mut used_dsts: std::collections::HashSet<String> = non_conflicts
            .iter()
            .map(|it| it.dst_path.clone())
            .collect();
        for c in conflicts {
            match c.resolution.unwrap_or(ConflictResolution::Skip) {
                ConflictResolution::Replace => {
                    used_dsts.insert(c.item.dst_path.clone());
                    non_conflicts.push(c.item);
                }
                ConflictResolution::Skip => {}
                ConflictResolution::RenameCopy => {
                    let mut it = c.item;
                    let mut cand = make_copy_path(&it.dst_path, is_remote_dst);
                    while used_dsts.contains(&cand)
                        || (!is_remote_dst && PathBuf::from(&cand).exists())
                    {
                        cand = make_copy_path(&cand, is_remote_dst);
                    }
                    it.dst_path = cand.clone();
                    used_dsts.insert(cand);
                    it.name = it
                        .dst_path
                        .rsplit(['/', '\\'])
                        .next()
                        .unwrap_or(&it.name)
                        .to_string();
                    non_conflicts.push(it);
                }
            }
        }
        if non_conflicts.is_empty() {
            self.push_toast(ToastLevel::Info, "已跳过所有冲突文件", "没有需要处理的文件", cx);
            cx.notify();
            return;
        }
        self.sftp_run_transfer_batch(tab_id, direction, target_dir, non_conflicts, cx);
    }

    pub(crate) fn sftp_run_transfer_batch(
        &mut self,
        tab_id: usize,
        direction: SftpTransferDirection,
        target_dir: String,
        items: Vec<PendingTransferItem>,
        cx: &mut Context<Self>,
    ) {
        if items.is_empty() {
            return;
        }
        let Some((Some(host_id), local_dir_str)) = self
            .sftp_state(tab_id)
            .map(|s| (s.host_id.clone(), s.local_dir.display().to_string()))
        else {
            return;
        };
        let Some(host) = self.ssh_hosts.iter().find(|h| h.id == host_id).cloned() else {
            return;
        };

        let batch_id = self.next_toast_id.wrapping_add(10_000);
        self.next_toast_id = self.next_toast_id.wrapping_add(1);
        let paused = Arc::new(AtomicBool::new(false));
        let cancelled = Arc::new(AtomicBool::new(false));
        let transfer_items: Vec<SftpTransferItem> = items
            .iter()
            .map(|it| SftpTransferItem {
                name: it.name.clone(),
                dst_path: it.dst_path.clone(),
                total_bytes: it.total_bytes,
                done_bytes: 0,
                status: TransferItemStatus::Pending,
            })
            .collect();
        let (src_summary, dst_summary) = match direction {
            SftpTransferDirection::Upload
            | SftpTransferDirection::LocalCopy
            | SftpTransferDirection::LocalMove => (local_dir_str, target_dir.clone()),
            SftpTransferDirection::Download
            | SftpTransferDirection::RemoteCopy
            | SftpTransferDirection::RemoteMove => (
                self.sftp_state(tab_id)
                    .map(|s| s.remote_dir.clone())
                    .unwrap_or_else(|| "/".into()),
                target_dir.clone(),
            ),
        };
        if let Some(s) = self.sftp_state_mut(tab_id) {
            s.active_transfer = Some(SftpTransferBatch {
                id: batch_id,
                direction,
                src_summary,
                dst_summary,
                paused: paused.clone(),
                cancelled: cancelled.clone(),
                minimized: false,
                details_expanded: false,
                items: transfer_items,
            });
        }
        cx.notify();

        let resume = self.settings.sftp.enable_resume;
        let chunk_kb = self.settings.sftp.chunk_size_kb.clamp(32, 2048);
        let concurrency = self.settings.sftp.max_concurrent_transfers.clamp(1, 4) as usize;
        let progress_counters: Vec<Arc<AtomicU64>> = items
            .iter()
            .map(|_| Arc::new(AtomicU64::new(0)))
            .collect();
        let total_counters: Vec<Arc<AtomicU64>> = items
            .iter()
            .map(|it| Arc::new(AtomicU64::new(it.total_bytes)))
            .collect();

        // Spawn UI progress poller while batch is active
        let poll_progress = progress_counters.clone();
        let poll_totals = total_counters.clone();
        let poll_cancel = cancelled.clone();
        let done_flag = Arc::new(AtomicBool::new(false));
        let done_flag_poll = done_flag.clone();
        cx.spawn(async move |this, cx| {
            while !done_flag_poll.load(Ordering::Relaxed) && !poll_cancel.load(Ordering::Relaxed) {
                cx.background_executor()
                    .timer(std::time::Duration::from_millis(120))
                    .await;
                let keep = this.update(cx, |this, cx| {
                    if let Some(s) = this.sftp_state_mut(tab_id) {
                        if let Some(ref mut batch) = s.active_transfer {
                            if batch.id == batch_id {
                                for (i, it) in batch.items.iter_mut().enumerate() {
                                    if let Some(c) = poll_progress.get(i) {
                                        let v = c.load(Ordering::Relaxed);
                                        if v > it.done_bytes {
                                            it.done_bytes = v;
                                        }
                                    }
                                    if let Some(t) = poll_totals.get(i) {
                                        let tv = t.load(Ordering::Relaxed);
                                        if tv > 0 {
                                            it.total_bytes = tv;
                                        }
                                    }
                                }
                                cx.notify();
                                return true;
                            }
                        }
                    }
                    false
                });
                if !matches!(keep, Ok(true)) {
                    break;
                }
            }
        })
        .detach();

        // Execute items in batches of `concurrency`
        let total_count = items.len();
        cx.spawn(async move |this, cx| {
            let mut ok_count = 0usize;
            let mut fail_reasons: Vec<String> = Vec::new();
            let mut succeeded_dsts: Vec<String> = Vec::new();

            for chunk_start in (0..total_count).step_by(concurrency) {
                if cancelled.load(Ordering::Relaxed) {
                    break;
                }
                while paused.load(Ordering::Relaxed) && !cancelled.load(Ordering::Relaxed) {
                    cx.background_executor()
                        .timer(std::time::Duration::from_millis(150))
                        .await;
                }
                let chunk_end = (chunk_start + concurrency).min(total_count);
                let _ = this.update(cx, |this, cx| {
                    if let Some(s) = this.sftp_state_mut(tab_id) {
                        if let Some(ref mut batch) = s.active_transfer {
                            if batch.id == batch_id {
                                for i in chunk_start..chunk_end {
                                    if let Some(it) = batch.items.get_mut(i) {
                                        it.status = TransferItemStatus::Running;
                                    }
                                }
                                cx.notify();
                            }
                        }
                    }
                });

                let mut handles = Vec::new();
                for idx in chunk_start..chunk_end {
                    let it = items[idx].clone();
                    let host_c = host.clone();
                    let p_counter = progress_counters[idx].clone();
                    let t_counter = total_counters[idx].clone();
                    let handle = cx.background_executor().spawn(async move {
                        let res: Result<u64, String> = match direction {
                            SftpTransferDirection::Upload => sftp_upload_file_with_progress(
                                &host_c,
                                &PathBuf::from(&it.src_path),
                                &it.dst_path,
                                resume,
                                chunk_kb,
                                move |done, tot| {
                                    p_counter.store(done, Ordering::Relaxed);
                                    t_counter.store(tot, Ordering::Relaxed);
                                },
                            )
                            .map_err(|e| format!("{e:#}")),
                            SftpTransferDirection::Download => sftp_download_file_with_progress(
                                &host_c,
                                &it.src_path,
                                &PathBuf::from(&it.dst_path),
                                resume,
                                chunk_kb,
                                move |done, tot| {
                                    p_counter.store(done, Ordering::Relaxed);
                                    t_counter.store(tot, Ordering::Relaxed);
                                },
                            )
                            .map_err(|e| format!("{e:#}")),
                            SftpTransferDirection::LocalCopy => {
                                let src_p = PathBuf::from(&it.src_path);
                                let dst_p = PathBuf::from(&it.dst_path);
                                if src_p == dst_p {
                                    Ok(it.total_bytes)
                                } else {
                                    if dst_p.exists() {
                                        if dst_p.is_dir() {
                                            let _ = std::fs::remove_dir_all(&dst_p);
                                        } else {
                                            let _ = std::fs::remove_file(&dst_p);
                                        }
                                    }
                                    copy_local_recursive(&src_p, &dst_p)
                                        .map(|()| {
                                            p_counter.store(it.total_bytes, Ordering::Relaxed);
                                            it.total_bytes
                                        })
                                        .map_err(|e| format!("{e}"))
                                }
                            }
                            SftpTransferDirection::LocalMove => {
                                let src_p = PathBuf::from(&it.src_path);
                                let dst_p = PathBuf::from(&it.dst_path);
                                if src_p == dst_p {
                                    Ok(it.total_bytes)
                                } else {
                                    if dst_p.exists() {
                                        if dst_p.is_dir() {
                                            let _ = std::fs::remove_dir_all(&dst_p);
                                        } else {
                                            let _ = std::fs::remove_file(&dst_p);
                                        }
                                    }
                                    std::fs::rename(&src_p, &dst_p)
                                        .map(|()| {
                                            p_counter.store(it.total_bytes, Ordering::Relaxed);
                                            it.total_bytes
                                        })
                                        .map_err(|e| format!("{e}"))
                                }
                            }
                            SftpTransferDirection::RemoteCopy => {
                                if it.src_path == it.dst_path {
                                    Ok(it.total_bytes)
                                } else {
                                    let cmd = format!(
                                        "cp -rf -- {} {}",
                                        shell_quote_single(&it.src_path),
                                        shell_quote_single(&it.dst_path)
                                    );
                                    match exec_ssh_command(&host_c, &cmd, 120) {
                                        Ok(out) if out.exit_code == 0 => {
                                            p_counter.store(it.total_bytes, Ordering::Relaxed);
                                            Ok(it.total_bytes)
                                        }
                                        _ => sftp_read_file(&host_c, &it.src_path)
                                            .and_then(|data| {
                                                let len = data.len() as u64;
                                                sftp_write_file(&host_c, &it.dst_path, &data)
                                                    .map(|()| {
                                                        p_counter.store(len, Ordering::Relaxed);
                                                        len
                                                    })
                                            })
                                            .map_err(|e| format!("{e:#}")),
                                    }
                                }
                            }
                            SftpTransferDirection::RemoteMove => {
                                if it.src_path == it.dst_path {
                                    Ok(it.total_bytes)
                                } else {
                                    let first_try = sftp_rename(&host_c, &it.src_path, &it.dst_path);
                                    let final_res = if first_try.is_ok() {
                                        first_try
                                    } else {
                                        // SFTP v3 rename fails if destination exists; remove existing destination and retry
                                        let rm_cmd = format!(
                                            "rm -rf -- {}",
                                            shell_quote_single(&it.dst_path)
                                        );
                                        let rm_ok = exec_ssh_command(&host_c, &rm_cmd, 60)
                                            .map(|o| o.exit_code == 0)
                                            .unwrap_or(false);
                                        if !rm_ok {
                                            let _ = sftp_remove(&host_c, &it.dst_path, false);
                                        }
                                        sftp_rename(&host_c, &it.src_path, &it.dst_path)
                                    };
                                    final_res
                                        .map(|()| {
                                            p_counter.store(it.total_bytes, Ordering::Relaxed);
                                            it.total_bytes
                                        })
                                        .map_err(|e| format!("{e:#}"))
                                }
                            }
                        };
                        (idx, it.name, res)
                    });
                    handles.push(handle);
                }

                for h in handles {
                    let (idx, name, res) = h.await;
                    let _ = this.update(cx, |this, cx| {
                        let total_for_rec = items.get(idx).map(|it| it.total_bytes).unwrap_or(0);
                        let act = direction.action_label();
                        let (status, done_for_rec) = match &res {
                            Ok(bytes) => {
                                ok_count += 1;
                                let mut undo_entry: Option<SftpUndoEntry> = None;
                                let mut cmd_str = format!("{name} ({bytes} B)");
                                if let Some(it_ref) = items.get(idx) {
                                    succeeded_dsts.push(it_ref.dst_path.clone());
                                    if matches!(
                                        direction,
                                        SftpTransferDirection::LocalMove
                                            | SftpTransferDirection::RemoteMove
                                            | SftpTransferDirection::LocalCopy
                                            | SftpTransferDirection::RemoteCopy
                                    ) {
                                        cmd_str = format!("{} -> {}", it_ref.src_path, it_ref.dst_path);
                                    }
                                    if it_ref.src_path != it_ref.dst_path {
                                        if matches!(direction, SftpTransferDirection::LocalMove) {
                                            undo_entry = Some(SftpUndoEntry::RenameLocal {
                                                old_path: PathBuf::from(&it_ref.src_path),
                                                new_path: PathBuf::from(&it_ref.dst_path),
                                            });
                                        } else if matches!(direction, SftpTransferDirection::RemoteMove) {
                                            undo_entry = Some(SftpUndoEntry::RenameRemote {
                                                old_path: it_ref.src_path.clone(),
                                                new_path: it_ref.dst_path.clone(),
                                            });
                                        }
                                    }
                                }
                                if let Some(ref u) = undo_entry {
                                    if let Some(s) = this.sftp_state_mut(tab_id) {
                                        s.undo_stack.push(u.clone());
                                    }
                                }
                                this.sftp_record_op_with_undo(tab_id, act, cmd_str, true, undo_entry);
                                (TransferItemStatus::Done, (*bytes).max(total_for_rec))
                            }
                            Err(e) => {
                                fail_reasons.push(format!("{name}: {e}"));
                                this.sftp_record_op(tab_id, act, format!("{name}: {e}"), false);
                                (TransferItemStatus::Failed(e.clone()), 0)
                            }
                        };
                        if let Some(s) = this.sftp_state_mut(tab_id) {
                            s.transfer_history.insert(
                                0,
                                SftpTransferRecord {
                                    direction,
                                    name: name.clone(),
                                    done_bytes: done_for_rec,
                                    total_bytes: total_for_rec.max(done_for_rec),
                                    status: status.clone(),
                                },
                            );
                            if s.transfer_history.len() > 200 {
                                s.transfer_history.truncate(200);
                            }
                            if let Some(ref mut batch) = s.active_transfer {
                                if batch.id == batch_id {
                                    if let Some(it) = batch.items.get_mut(idx) {
                                        if let Ok(b) = res {
                                            it.done_bytes = b.max(it.total_bytes);
                                        }
                                        it.status = status;
                                    }
                                }
                            }
                        }
                        cx.notify();
                    });
                }
            }

            done_flag.store(true, Ordering::Relaxed);
            let was_cancelled = cancelled.load(Ordering::Relaxed);
            let _ = this.update(cx, |this, cx| {
                let auto_hide = this.settings.sftp_auto_hide_transfers;
                if let Some(s) = this.sftp_state_mut(tab_id) {
                    if matches!(
                        direction,
                        SftpTransferDirection::LocalMove | SftpTransferDirection::RemoteMove
                    ) && ok_count > 0
                    {
                        s.clipboard = None;
                    }
                    if !direction.is_remote_dst() {
                        s.active_pane_is_remote = false;
                        let target_pb = PathBuf::from(&target_dir);
                        if target_pb.is_dir() && s.local_dir != target_pb {
                            s.local_history.truncate(s.local_history_idx + 1);
                            s.local_history.push(target_pb.clone());
                            s.local_history_idx = s.local_history.len().saturating_sub(1);
                            s.local_dir = target_pb.clone();
                            let disp = target_pb.display().to_string();
                            let inp = s.local_path_input.clone();
                            inp.update(cx, |i, cx| i.set_value(disp, cx));
                        }
                        s.local_entries = list_local_dir(&s.local_dir);
                        if !succeeded_dsts.is_empty() {
                            s.selected_local_set.clear();
                            for d in &succeeded_dsts {
                                let p = PathBuf::from(d);
                                s.selected_local_set.insert(p.clone());
                                s.selected_local = Some(p);
                            }
                        }
                    } else {
                        s.active_pane_is_remote = true;
                        if !succeeded_dsts.is_empty() {
                            if s.remote_dir != target_dir {
                                s.remote_history.truncate(s.remote_history_idx + 1);
                                s.remote_history.push(target_dir.clone());
                                s.remote_history_idx = s.remote_history.len().saturating_sub(1);
                                s.remote_dir = target_dir.clone();
                                let inp = s.remote_path_input.clone();
                                let td = target_dir.clone();
                                inp.update(cx, |i, cx| i.set_value(td, cx));
                            }
                            s.selected_remote_set.clear();
                            for d in &succeeded_dsts {
                                s.selected_remote_set.insert(d.clone());
                                s.selected_remote = Some(d.clone());
                            }
                        }
                    }
                    if auto_hide {
                        s.active_transfer = None;
                    }
                }
                if direction.is_remote_dst() {
                    this.sftp_refresh_remote(tab_id, cx);
                }
                let action_word = direction.action_label();
                if was_cancelled {
                    this.push_toast(
                        ToastLevel::Warning,
                        format!("{action_word}已取消"),
                        format!("已完成 {ok_count}/{total_count} 个文件"),
                        cx,
                    );
                } else if fail_reasons.is_empty() {
                    this.push_toast(
                        ToastLevel::Success,
                        format!("{action_word}完成"),
                        format!("成功{action_word} {ok_count} 个文件到 {target_dir}"),
                        cx,
                    );
                } else {
                    this.push_toast(
                        ToastLevel::Error,
                        format!("{action_word}部分失败 ({}/{total_count})", fail_reasons.len()),
                        fail_reasons.first().cloned().unwrap_or_default(),
                        cx,
                    );
                }
                cx.notify();
            });
        })
        .detach();
    }

    pub(crate) fn sftp_queue_local_paths_upload(
        &mut self,
        tab_id: usize,
        target_dir: String,
        items: Vec<(PathBuf, String, u64)>,
        cx: &mut Context<Self>,
    ) {
        let base = target_dir.trim_end_matches('/');
        let mut pending = Vec::new();
        fn walk_local(dir: &std::path::Path, remote_prefix: &str, out: &mut Vec<PendingTransferItem>) {
            let Ok(rd) = std::fs::read_dir(dir) else {
                return;
            };
            for ent in rd.flatten() {
                let p = ent.path();
                let name = ent.file_name().to_string_lossy().into_owned();
                let rpath = format!("{remote_prefix}/{name}");
                if p.is_dir() {
                    walk_local(&p, &rpath, out);
                } else if p.is_file() {
                    let sz = ent.metadata().map(|m| m.len()).unwrap_or(0);
                    out.push(PendingTransferItem {
                        name,
                        src_path: p.display().to_string(),
                        dst_path: rpath,
                        total_bytes: sz,
                    });
                }
            }
        }
        for (lpath, name, sz) in items {
            let dst = if base.is_empty() {
                format!("/{name}")
            } else {
                format!("{base}/{name}")
            };
            if lpath.is_dir() {
                walk_local(&lpath, &dst, &mut pending);
            } else if lpath.is_file() {
                pending.push(PendingTransferItem {
                    name,
                    src_path: lpath.display().to_string(),
                    dst_path: dst,
                    total_bytes: sz,
                });
            }
        }
        if pending.is_empty() {
            self.push_toast(
                ToastLevel::Info,
                "无可上传文件",
                "所选目录中没有文件可上传",
                cx,
            );
            return;
        }
        self.sftp_queue_transfers(tab_id, SftpTransferDirection::Upload, target_dir, pending, cx);
    }

    pub(crate) fn sftp_move_remote_items(
        &mut self,
        tab_id: usize,
        target_dir: String,
        items: Vec<(String, String)>,
        cx: &mut Context<Self>,
    ) {
        if items.is_empty() {
            return;
        }
        let Some(Some(host_id)) = self.sftp_state(tab_id).map(|s| s.host_id.clone()) else {
            return;
        };
        let Some(host) = self.ssh_hosts.iter().find(|h| h.id == host_id).cloned() else {
            return;
        };
        let base = target_dir.trim_end_matches('/');
        let pairs: Vec<(String, String)> = items
            .into_iter()
            .filter_map(|(src, name)| {
                let dst = if base.is_empty() {
                    format!("/{name}")
                } else {
                    format!("{base}/{name}")
                };
                if src == dst || src == target_dir {
                    None
                } else {
                    Some((src, dst))
                }
            })
            .collect();
        if pairs.is_empty() {
            return;
        }
        if let Some(s) = self.sftp_state_mut(tab_id) {
            s.remote_loading = true;
        }
        cx.notify();
        let td = target_dir.clone();
        cx.spawn(async move |this, cx| {
            let res = cx
                .background_executor()
                .spawn(async move {
                    let mut moved = Vec::new();
                    let mut errs = Vec::new();
                    for (src, dst) in pairs {
                        match sftp_rename(&host, &src, &dst) {
                            Ok(()) => moved.push((src, dst)),
                            Err(e) => errs.push(format!("{src}: {e:#}")),
                        }
                    }
                    (moved, errs)
                })
                .await;
            let _ = this.update(cx, |this, cx| {
                let (moved, errs) = res;
                if let Some(s) = this.sftp_state_mut(tab_id) {
                    s.remote_loading = false;
                    if !moved.is_empty() {
                        if s.remote_dir != td {
                            s.remote_history.truncate(s.remote_history_idx + 1);
                            s.remote_history.push(td.clone());
                            s.remote_history_idx = s.remote_history.len().saturating_sub(1);
                            s.remote_dir = td.clone();
                            let inp = s.remote_path_input.clone();
                            let td_c = td.clone();
                            inp.update(cx, |i, cx| i.set_value(td_c, cx));
                        }
                        s.selected_remote_set.clear();
                        for (src, dst) in &moved {
                            s.undo_stack.push(SftpUndoEntry::RenameRemote {
                                old_path: src.clone(),
                                new_path: dst.clone(),
                            });
                            s.selected_remote_set.insert(dst.clone());
                            s.selected_remote = Some(dst.clone());
                        }
                    }
                }
                if !moved.is_empty() {
                    let msg = format!("已移动 {} 个项目到 {td}", moved.len());
                    let undo = if moved.len() == 1 {
                        SftpUndoEntry::RenameRemote {
                            old_path: moved[0].0.clone(),
                            new_path: moved[0].1.clone(),
                        }
                    } else {
                        SftpUndoEntry::Batch(
                            moved
                                .iter()
                                .map(|(s, d)| SftpUndoEntry::RenameRemote {
                                    old_path: s.clone(),
                                    new_path: d.clone(),
                                })
                                .collect(),
                        )
                    };
                    this.sftp_record_op_with_undo(tab_id, "远程移动", msg.clone(), true, Some(undo));
                    this.push_toast(ToastLevel::Success, "移动完成", msg, cx);
                }
                if let Some(first_err) = errs.first() {
                    this.push_toast(ToastLevel::Error, "移动失败", first_err.clone(), cx);
                }
                this.sftp_refresh_remote(tab_id, cx);
            });
        })
        .detach();
    }

    pub(crate) fn sftp_move_local_items(
        &mut self,
        tab_id: usize,
        target_dir: PathBuf,
        items: Vec<(PathBuf, String)>,
        cx: &mut Context<Self>,
    ) {
        let mut moved: Vec<(PathBuf, PathBuf)> = Vec::new();
        let mut first_err: Option<String> = None;
        for (src, name) in items {
            let dst = target_dir.join(&name);
            if src == dst || src == target_dir {
                continue;
            }
            match std::fs::rename(&src, &dst) {
                Ok(()) => moved.push((src, dst)),
                Err(e) => {
                    self.sftp_record_op(
                        tab_id,
                        "本地移动",
                        format!("{} -> {} ({e})", src.display(), dst.display()),
                        false,
                    );
                    if first_err.is_none() {
                        first_err = Some(format!("{name}: {e}"));
                    }
                }
            }
        }
        if !moved.is_empty() {
            if let Some(s) = self.sftp_state_mut(tab_id) {
                if s.local_dir != target_dir {
                    s.local_history.truncate(s.local_history_idx + 1);
                    s.local_history.push(target_dir.clone());
                    s.local_history_idx = s.local_history.len().saturating_sub(1);
                    s.local_dir = target_dir.clone();
                    let disp = target_dir.display().to_string();
                    let inp = s.local_path_input.clone();
                    inp.update(cx, |i, cx| i.set_value(disp, cx));
                }
                s.local_entries = list_local_dir(&s.local_dir);
                s.selected_local_set.clear();
                for (src, dst) in &moved {
                    s.undo_stack.push(SftpUndoEntry::RenameLocal {
                        old_path: src.clone(),
                        new_path: dst.clone(),
                    });
                    s.selected_local_set.insert(dst.clone());
                    s.selected_local = Some(dst.clone());
                }
            }
            let msg = format!("已移动 {} 个项目到 {}", moved.len(), target_dir.display());
            let undo = if moved.len() == 1 {
                SftpUndoEntry::RenameLocal {
                    old_path: moved[0].0.clone(),
                    new_path: moved[0].1.clone(),
                }
            } else {
                SftpUndoEntry::Batch(
                    moved
                        .iter()
                        .map(|(s, d)| SftpUndoEntry::RenameLocal {
                            old_path: s.clone(),
                            new_path: d.clone(),
                        })
                        .collect(),
                )
            };
            self.sftp_record_op_with_undo(tab_id, "本地移动", msg.clone(), true, Some(undo));
            self.push_toast(ToastLevel::Success, "本地移动完成", msg, cx);
        }
        if let Some(e) = first_err {
            self.push_toast(ToastLevel::Error, "本地移动失败", e, cx);
        }
        cx.notify();
    }

    pub(crate) fn sftp_copy_local_items(
        &mut self,
        tab_id: usize,
        target_dir: PathBuf,
        items: Vec<(PathBuf, String)>,
        cx: &mut Context<Self>,
    ) {
        let mut copied: Vec<PathBuf> = Vec::new();
        let mut first_err: Option<String> = None;
        for (src, name) in items {
            let mut dst = target_dir.join(&name);
            if src == dst {
                let mut cand = make_copy_path(&dst.display().to_string(), false);
                while PathBuf::from(&cand).exists() {
                    cand = make_copy_path(&cand, false);
                }
                dst = PathBuf::from(cand);
            }
            if src == target_dir {
                continue;
            }
            match copy_local_recursive(&src, &dst) {
                Ok(()) => copied.push(dst),
                Err(e) => {
                    self.sftp_record_op(
                        tab_id,
                        "本地复制",
                        format!("{} -> {} ({e})", src.display(), dst.display()),
                        false,
                    );
                    if first_err.is_none() {
                        first_err = Some(format!("{name}: {e}"));
                    }
                }
            }
        }
        if !copied.is_empty() {
            if let Some(s) = self.sftp_state_mut(tab_id) {
                s.local_entries = list_local_dir(&s.local_dir);
                s.selected_local_set.clear();
                for d in &copied {
                    s.selected_local_set.insert(d.clone());
                    s.selected_local = Some(d.clone());
                }
            }
            let msg = format!("已复制 {} 个项目到 {}", copied.len(), target_dir.display());
            self.sftp_record_op(tab_id, "本地复制", msg.clone(), true);
            self.push_toast(ToastLevel::Success, "本地复制完成", msg, cx);
        }
        if let Some(e) = first_err {
            self.push_toast(ToastLevel::Error, "本地复制失败", e, cx);
        }
        cx.notify();
    }

    pub(crate) fn sftp_copy_remote_items(
        &mut self,
        tab_id: usize,
        target_dir: String,
        items: Vec<(String, String)>,
        cx: &mut Context<Self>,
    ) {
        if items.is_empty() {
            return;
        }
        let Some(Some(host_id)) = self.sftp_state(tab_id).map(|s| s.host_id.clone()) else {
            return;
        };
        let Some(host) = self.ssh_hosts.iter().find(|h| h.id == host_id).cloned() else {
            return;
        };
        let base = target_dir.trim_end_matches('/');
        let pairs: Vec<(String, String)> = items
            .into_iter()
            .filter_map(|(src, name)| {
                let mut dst = if base.is_empty() {
                    format!("/{name}")
                } else {
                    format!("{base}/{name}")
                };
                if src == target_dir {
                    return None;
                }
                if src == dst {
                    dst = make_copy_path(&dst, true);
                }
                Some((src, dst))
            })
            .collect();
        if pairs.is_empty() {
            return;
        }
        if let Some(s) = self.sftp_state_mut(tab_id) {
            s.remote_loading = true;
        }
        cx.notify();
        let td = target_dir.clone();
        cx.spawn(async move |this, cx| {
            let res = cx
                .background_executor()
                .spawn(async move {
                    let mut copied = Vec::new();
                    let mut errs = Vec::new();
                    for (src, dst) in pairs {
                        match sftp_read_file(&host, &src)
                            .and_then(|data| sftp_write_file(&host, &dst, &data))
                        {
                            Ok(()) => copied.push((src, dst)),
                            Err(e) => errs.push(format!("{src}: {e:#}")),
                        }
                    }
                    (copied, errs)
                })
                .await;
            let _ = this.update(cx, |this, cx| {
                let (copied, errs) = res;
                if let Some(s) = this.sftp_state_mut(tab_id) {
                    s.remote_loading = false;
                }
                if !copied.is_empty() {
                    let msg = format!("已复制 {} 个远程项目到 {td}", copied.len());
                    this.sftp_record_op(tab_id, "远程复制", msg.clone(), true);
                    this.push_toast(ToastLevel::Success, "复制完成", msg, cx);
                }
                if let Some(first_err) = errs.first() {
                    this.sftp_record_op(tab_id, "远程复制", first_err.clone(), false);
                    this.push_toast(ToastLevel::Error, "复制失败", first_err.clone(), cx);
                }
                this.sftp_refresh_remote(tab_id, cx);
            });
        })
        .detach();
    }

    pub(crate) fn sftp_start_sync(&mut self, tab_id: usize, cx: &mut Context<Self>) {
        let Some(state) = self.sftp_state(tab_id) else {
            return;
        };
        let direction = state.sync_direction;
        let exclude_raw = state.sync_exclude_input.read(cx).value().to_string();
        let rules: Vec<String> = exclude_raw
            .split([',', '，'])
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty())
            .collect();
        let local_dir = state.local_dir.clone();
        let remote_dir = state.remote_dir.clone();
        let base_r = remote_dir.trim_end_matches('/');

        let remote_names: std::collections::HashSet<String> = state
            .remote_entries
            .iter()
            .map(|e| e.name.clone())
            .collect();
        let local_names: std::collections::HashSet<String> = state
            .local_entries
            .iter()
            .map(|e| e.name.clone())
            .collect();

        let to_upload: Vec<PendingTransferItem> = if direction == 0 || direction == 2 {
            state
                .local_entries
                .iter()
                .filter(|e| {
                    !e.is_dir
                        && !matches_exclude_rules(&e.name, &rules)
                        && (direction == 0 || !remote_names.contains(&e.name))
                })
                .map(|e| PendingTransferItem {
                    name: e.name.clone(),
                    src_path: e.path.display().to_string(),
                    dst_path: if base_r.is_empty() {
                        format!("/{}", e.name)
                    } else {
                        format!("{base_r}/{}", e.name)
                    },
                    total_bytes: e.size,
                })
                .collect()
        } else {
            Vec::new()
        };

        let to_download: Vec<PendingTransferItem> = if direction == 1 || direction == 2 {
            state
                .remote_entries
                .iter()
                .filter(|e| {
                    !e.is_dir
                        && !matches_exclude_rules(&e.name, &rules)
                        && (direction == 1 || !local_names.contains(&e.name))
                })
                .map(|e| PendingTransferItem {
                    name: e.name.clone(),
                    src_path: e.path.clone(),
                    dst_path: local_dir.join(&e.name).display().to_string(),
                    total_bytes: e.size,
                })
                .collect()
        } else {
            Vec::new()
        };

        if to_upload.is_empty() && to_download.is_empty() {
            self.push_toast(
                ToastLevel::Info,
                "目录已同步",
                "没有需要同步的文件（或均已被排除规则过滤）",
                cx,
            );
            return;
        }

        let dir_label = match direction {
            0 => "本地 -> 远程",
            1 => "远程 -> 本地",
            _ => "双向同步",
        };
        self.sftp_record_op(
            tab_id,
            "目录同步",
            format!(
                "{dir_label}: 上传 {} 项, 下载 {} 项",
                to_upload.len(),
                to_download.len()
            ),
            true,
        );

        if !to_upload.is_empty() {
            self.sftp_queue_transfers(
                tab_id,
                SftpTransferDirection::Upload,
                remote_dir,
                to_upload,
                cx,
            );
        }
        if !to_download.is_empty() {
            self.sftp_queue_transfers(
                tab_id,
                SftpTransferDirection::Download,
                local_dir.display().to_string(),
                to_download,
                cx,
            );
        }
    }
}
