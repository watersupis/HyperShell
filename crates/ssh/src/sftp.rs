use crate::{SshClientHandler, connect_and_auth, exec_ssh_command_async, runtime};
use anyhow::{Context, Result};
use hypershell_core::SshHostEntry;
use russh_sftp::client::SftpSession;
use russh_sftp::protocol::OpenFlags;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::io::SeekFrom;
use std::path::{Path, PathBuf};
use std::sync::{Arc, OnceLock};
use std::time::{Duration, SystemTime, UNIX_EPOCH};
use tokio::io::{AsyncReadExt, AsyncSeekExt, AsyncWriteExt};
use tokio::sync::Mutex as TokioMutex;

const SFTP_OP_TIMEOUT: Duration = Duration::from_secs(12);

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RemoteFileEntry {
    pub name: String,
    pub path: String,
    pub is_dir: bool,
    pub size: u64,
    pub permissions: u32,
    pub modified: u32,
    #[serde(default)]
    pub uid: u32,
    #[serde(default)]
    pub gid: u32,
}

struct PooledSftp {
    _session: russh::client::Handle<SshClientHandler>,
    sftp: SftpSession,
}

static SFTP_POOL: OnceLock<TokioMutex<HashMap<String, Arc<TokioMutex<PooledSftp>>>>> =
    OnceLock::new();

fn pool() -> &'static TokioMutex<HashMap<String, Arc<TokioMutex<PooledSftp>>>> {
    SFTP_POOL.get_or_init(|| TokioMutex::new(HashMap::new()))
}

async fn open_fresh_sftp(host: &SshHostEntry) -> Result<PooledSftp> {
    tokio::time::timeout(SFTP_OP_TIMEOUT, async {
        let session = connect_and_auth(host).await?;
        let channel = session.channel_open_session().await?;
        channel.request_subsystem(true, "sftp").await?;
        let sftp = SftpSession::new(channel.into_stream())
            .await
            .context("Failed to initialize SFTP subsystem")?;
        Ok(PooledSftp {
            _session: session,
            sftp,
        })
    })
    .await
    .context("Timed out opening SFTP session")?
}

async fn get_pooled_sftp(host: &SshHostEntry) -> Result<Arc<TokioMutex<PooledSftp>>> {
    let key = format!("{}@{}:{}", host.username, host.hostname, host.port);
    {
        let map = pool().lock().await;
        if let Some(existing) = map.get(&key) {
            return Ok(existing.clone());
        }
    }
    let fresh = Arc::new(TokioMutex::new(open_fresh_sftp(host).await?));
    let mut map = pool().lock().await;
    map.insert(key, fresh.clone());
    Ok(fresh)
}

async fn evict_pooled_sftp(host: &SshHostEntry) {
    let key = format!("{}@{}:{}", host.username, host.hostname, host.port);
    let mut map = pool().lock().await;
    map.remove(&key);
}

async fn list_dir_once(host: &SshHostEntry, remote_path: &str) -> Result<Vec<RemoteFileEntry>> {
    let entry_arc = get_pooled_sftp(host).await?;
    let guard = tokio::time::timeout(SFTP_OP_TIMEOUT, entry_arc.lock())
        .await
        .context("SFTP session busy (timed out waiting for lock)")?;
    let dir = tokio::time::timeout(SFTP_OP_TIMEOUT, guard.sftp.read_dir(remote_path))
        .await
        .with_context(|| format!("Timed out listing {}", remote_path))?
        .with_context(|| format!("Failed to list remote directory {}", remote_path))?;

    let base = remote_path.trim_end_matches('/');
    let mut entries: Vec<RemoteFileEntry> = dir
        .into_iter()
        .map(|entry| {
            let name = entry.file_name();
            let meta = entry.metadata();
            let full_path = if base.is_empty() {
                format!("/{name}")
            } else {
                format!("{base}/{name}")
            };
            RemoteFileEntry {
                name,
                path: full_path,
                is_dir: meta.is_dir(),
                size: meta.size.unwrap_or(0),
                permissions: meta.permissions.unwrap_or(0),
                modified: meta.mtime.unwrap_or(0),
                uid: meta.uid.unwrap_or(0),
                gid: meta.gid.unwrap_or(0),
            }
        })
        .collect();

    entries.sort_by(|a, b| b.is_dir.cmp(&a.is_dir).then_with(|| a.name.cmp(&b.name)));
    Ok(entries)
}

fn is_sftp_protocol_error(err: &anyhow::Error) -> bool {
    let msg = format!("{err:#}").to_ascii_lowercase();
    msg.contains("permission denied")
        || msg.contains("no such file")
        || msg.contains("not a directory")
        || msg.contains("file already exists")
        || msg.contains("failure")
        || msg.contains("op unsupported")
}

pub async fn sftp_list_dir_async(
    host: &SshHostEntry,
    remote_path: &str,
) -> Result<Vec<RemoteFileEntry>> {
    match list_dir_once(host, remote_path).await {
        Ok(list) => Ok(list),
        Err(err) if is_sftp_protocol_error(&err) => Err(err),
        Err(_) => {
            evict_pooled_sftp(host).await;
            list_dir_once(host, remote_path).await
        }
    }
}

pub fn sftp_list_dir(host: &SshHostEntry, remote_path: &str) -> Result<Vec<RemoteFileEntry>> {
    runtime().block_on(sftp_list_dir_async(host, remote_path))
}

async fn read_file_once(host: &SshHostEntry, remote_path: &str) -> Result<Vec<u8>> {
    let entry_arc = get_pooled_sftp(host).await?;
    let guard = tokio::time::timeout(SFTP_OP_TIMEOUT, entry_arc.lock())
        .await
        .context("SFTP session busy")?;
    tokio::time::timeout(Duration::from_secs(20), async {
        let mut file = guard
            .sftp
            .open(remote_path)
            .await
            .with_context(|| format!("Failed to open remote file {}", remote_path))?;
        let mut buf = Vec::new();
        file.read_to_end(&mut buf).await?;
        Ok(buf)
    })
    .await
    .with_context(|| format!("Timed out reading {}", remote_path))?
}

pub async fn sftp_read_file_async(host: &SshHostEntry, remote_path: &str) -> Result<Vec<u8>> {
    match read_file_once(host, remote_path).await {
        Ok(b) => Ok(b),
        Err(err) if is_sftp_protocol_error(&err) => Err(err),
        Err(_) => {
            evict_pooled_sftp(host).await;
            read_file_once(host, remote_path).await
        }
    }
}

pub fn sftp_read_file(host: &SshHostEntry, remote_path: &str) -> Result<Vec<u8>> {
    runtime().block_on(sftp_read_file_async(host, remote_path))
}

async fn write_file_once(host: &SshHostEntry, remote_path: &str, data: &[u8]) -> Result<()> {
    let entry_arc = get_pooled_sftp(host).await?;
    let guard = tokio::time::timeout(SFTP_OP_TIMEOUT, entry_arc.lock())
        .await
        .context("SFTP session busy")?;
    tokio::time::timeout(Duration::from_secs(30), async {
        let mut file = guard
            .sftp
            .create(remote_path)
            .await
            .with_context(|| format!("Failed to create remote file {}", remote_path))?;
        file.write_all(data).await?;
        file.flush().await?;
        Ok(())
    })
    .await
    .with_context(|| format!("Timed out writing {}", remote_path))?
}

pub async fn sftp_write_file_async(
    host: &SshHostEntry,
    remote_path: &str,
    data: &[u8],
) -> Result<()> {
    match write_file_once(host, remote_path, data).await {
        Ok(()) => Ok(()),
        Err(err) if is_sftp_protocol_error(&err) => Err(err),
        Err(_) => {
            evict_pooled_sftp(host).await;
            write_file_once(host, remote_path, data).await
        }
    }
}

pub fn sftp_write_file(host: &SshHostEntry, remote_path: &str, data: &[u8]) -> Result<()> {
    runtime().block_on(sftp_write_file_async(host, remote_path, data))
}

pub async fn sftp_upload_file_async(
    host: &SshHostEntry,
    local_path: &Path,
    remote_path: &str,
) -> Result<usize> {
    let data = tokio::fs::read(local_path)
        .await
        .with_context(|| format!("Failed to read local file {:?}", local_path))?;
    let len = data.len();
    sftp_write_file_async(host, remote_path, &data).await?;
    Ok(len)
}

pub fn sftp_upload_file(
    host: &SshHostEntry,
    local_path: &Path,
    remote_path: &str,
) -> Result<usize> {
    runtime().block_on(sftp_upload_file_async(host, local_path, remote_path))
}

pub async fn sftp_download_file_async(
    host: &SshHostEntry,
    remote_path: &str,
    local_path: &Path,
) -> Result<usize> {
    let data = sftp_read_file_async(host, remote_path).await?;
    if let Some(parent) = local_path.parent() {
        tokio::fs::create_dir_all(parent).await?;
    }
    tokio::fs::write(local_path, &data)
        .await
        .with_context(|| format!("Failed to write local file {:?}", local_path))?;
    Ok(data.len())
}

pub fn sftp_download_file(
    host: &SshHostEntry,
    remote_path: &str,
    local_path: &Path,
) -> Result<usize> {
    runtime().block_on(sftp_download_file_async(host, remote_path, local_path))
}

pub async fn sftp_mkdir_async(host: &SshHostEntry, remote_path: &str) -> Result<()> {
    let entry_arc = get_pooled_sftp(host).await?;
    let guard = tokio::time::timeout(SFTP_OP_TIMEOUT, entry_arc.lock())
        .await
        .context("SFTP session busy")?;
    tokio::time::timeout(SFTP_OP_TIMEOUT, guard.sftp.create_dir(remote_path))
        .await
        .context("Timed out creating directory")?
        .with_context(|| format!("Failed to mkdir {}", remote_path))?;
    Ok(())
}

pub fn sftp_mkdir(host: &SshHostEntry, remote_path: &str) -> Result<()> {
    runtime().block_on(sftp_mkdir_async(host, remote_path))
}

async fn remove_once(host: &SshHostEntry, remote_path: &str, is_dir: bool) -> Result<()> {
    let entry_arc = get_pooled_sftp(host).await?;
    let guard = tokio::time::timeout(SFTP_OP_TIMEOUT, entry_arc.lock())
        .await
        .context("SFTP session busy")?;
    let res = tokio::time::timeout(SFTP_OP_TIMEOUT, async {
        if is_dir {
            guard.sftp.remove_dir(remote_path).await
        } else {
            guard.sftp.remove_file(remote_path).await
        }
    })
    .await
    .context("Timed out removing remote path")?;
    res?;
    Ok(())
}

pub async fn sftp_remove_async(
    host: &SshHostEntry,
    remote_path: &str,
    is_dir: bool,
) -> Result<()> {
    let trimmed = remote_path.trim();
    if trimmed.is_empty() || trimmed == "/" {
        anyhow::bail!("Refusing to delete root or empty path");
    }
    match remove_once(host, trimmed, is_dir).await {
        Ok(()) => Ok(()),
        Err(err) if is_dir && is_sftp_protocol_error(&err) => {
            // SFTP rmdir only deletes empty directories; fall back to `rm -rf` for non-empty dirs
            let rm_cmd = format!("rm -rf -- {}", shell_quote(trimmed));
            let rm_out = exec_ssh_command_async(host, &rm_cmd, 60).await?;
            if rm_out.exit_code == 0 {
                Ok(())
            } else {
                let stderr = rm_out.stderr.trim();
                if stderr.is_empty() {
                    Err(err)
                } else {
                    anyhow::bail!("{stderr}")
                }
            }
        }
        Err(err) if is_sftp_protocol_error(&err) => Err(err),
        Err(_) => {
            evict_pooled_sftp(host).await;
            match remove_once(host, trimmed, is_dir).await {
                Ok(()) => Ok(()),
                Err(err) if is_dir && is_sftp_protocol_error(&err) => {
                    let rm_cmd = format!("rm -rf -- {}", shell_quote(trimmed));
                    let rm_out = exec_ssh_command_async(host, &rm_cmd, 60).await?;
                    if rm_out.exit_code == 0 {
                        Ok(())
                    } else {
                        let stderr = rm_out.stderr.trim();
                        if stderr.is_empty() {
                            Err(err)
                        } else {
                            anyhow::bail!("{stderr}")
                        }
                    }
                }
                Err(err) => Err(err),
            }
        }
    }
}

pub fn sftp_remove(host: &SshHostEntry, remote_path: &str, is_dir: bool) -> Result<()> {
    runtime().block_on(sftp_remove_async(host, remote_path, is_dir))
}

async fn rename_once(host: &SshHostEntry, old_path: &str, new_path: &str) -> Result<()> {
    let entry_arc = get_pooled_sftp(host).await?;
    let guard = tokio::time::timeout(SFTP_OP_TIMEOUT, entry_arc.lock())
        .await
        .context("SFTP session busy")?;
    tokio::time::timeout(SFTP_OP_TIMEOUT, guard.sftp.rename(old_path, new_path))
        .await
        .with_context(|| format!("Timed out renaming {} -> {}", old_path, new_path))?
        .with_context(|| format!("Failed to rename {} -> {}", old_path, new_path))?;
    Ok(())
}

pub async fn sftp_rename_async(host: &SshHostEntry, old_path: &str, new_path: &str) -> Result<()> {
    match rename_once(host, old_path, new_path).await {
        Ok(()) => Ok(()),
        Err(err) if is_sftp_protocol_error(&err) => Err(err),
        Err(_) => {
            evict_pooled_sftp(host).await;
            rename_once(host, old_path, new_path).await
        }
    }
}

pub fn sftp_rename(host: &SshHostEntry, old_path: &str, new_path: &str) -> Result<()> {
    runtime().block_on(sftp_rename_async(host, old_path, new_path))
}

async fn chmod_once(host: &SshHostEntry, remote_path: &str, mode: u32) -> Result<()> {
    let entry_arc = get_pooled_sftp(host).await?;
    let guard = tokio::time::timeout(SFTP_OP_TIMEOUT, entry_arc.lock())
        .await
        .context("SFTP session busy")?;
    let mut meta = russh_sftp::protocol::FileAttributes::empty();
    meta.permissions = Some(mode & 0o7777);
    tokio::time::timeout(SFTP_OP_TIMEOUT, guard.sftp.set_metadata(remote_path, meta))
        .await
        .with_context(|| format!("Timed out setting permissions on {}", remote_path))?
        .with_context(|| format!("Failed to chmod {:04o} on {}", mode & 0o7777, remote_path))?;
    Ok(())
}

pub async fn sftp_chmod_async(host: &SshHostEntry, remote_path: &str, mode: u32) -> Result<()> {
    match chmod_once(host, remote_path, mode).await {
        Ok(()) => Ok(()),
        Err(err) if is_sftp_protocol_error(&err) => Err(err),
        Err(_) => {
            evict_pooled_sftp(host).await;
            chmod_once(host, remote_path, mode).await
        }
    }
}

pub fn sftp_chmod(host: &SshHostEntry, remote_path: &str, mode: u32) -> Result<()> {
    runtime().block_on(sftp_chmod_async(host, remote_path, mode))
}

fn shell_quote(s: &str) -> String {
    format!("'{}'", s.replace('\'', "'\\''"))
}

pub async fn sftp_upload_file_with_progress_async<F>(
    host: &SshHostEntry,
    local_path: &Path,
    remote_path: &str,
    resume: bool,
    chunk_size_kb: u32,
    on_progress: F,
) -> Result<u64>
where
    F: Fn(u64, u64) + Send + 'static,
{
    let chunk_bytes = (chunk_size_kb.clamp(32, 2048) as usize) * 1024;
    let mut local_file = tokio::fs::File::open(local_path)
        .await
        .with_context(|| format!("Failed to open local file {:?}", local_path))?;
    let total = local_file
        .metadata()
        .await
        .with_context(|| format!("Failed to stat local file {:?}", local_path))?
        .len();

    let pooled = open_fresh_sftp(host).await?;

    let mut offset: u64 = 0;
    if resume {
        if let Ok(meta) = pooled.sftp.metadata(remote_path).await {
            if let Some(remote_size) = meta.size {
                if remote_size > 0 && remote_size < total {
                    offset = remote_size;
                }
            }
        }
    }

    let flags = if offset > 0 {
        OpenFlags::WRITE | OpenFlags::CREATE
    } else {
        OpenFlags::WRITE | OpenFlags::CREATE | OpenFlags::TRUNCATE
    };

    let mut remote_file = pooled
        .sftp
        .open_with_flags(remote_path, flags)
        .await
        .with_context(|| format!("Failed to open remote file {} for upload", remote_path))?;

    if offset > 0 {
        remote_file
            .seek(SeekFrom::Start(offset))
            .await
            .with_context(|| format!("Failed to seek remote file {} to {}", remote_path, offset))?;
        local_file
            .seek(SeekFrom::Start(offset))
            .await
            .with_context(|| format!("Failed to seek local file {:?} to {}", local_path, offset))?;
    }

    let mut transferred = offset;
    on_progress(transferred, total);

    let mut buf = vec![0u8; chunk_bytes];
    loop {
        let n = local_file
            .read(&mut buf)
            .await
            .with_context(|| format!("Failed to read local file {:?}", local_path))?;
        if n == 0 {
            break;
        }
        remote_file
            .write_all(&buf[..n])
            .await
            .with_context(|| format!("Failed to write chunk to remote file {}", remote_path))?;
        transferred += n as u64;
        on_progress(transferred, total);
    }

    remote_file
        .flush()
        .await
        .with_context(|| format!("Failed to flush remote file {}", remote_path))?;
    let _ = remote_file.shutdown().await;

    Ok(transferred)
}

pub fn sftp_upload_file_with_progress<F>(
    host: &SshHostEntry,
    local_path: &Path,
    remote_path: &str,
    resume: bool,
    chunk_size_kb: u32,
    on_progress: F,
) -> Result<u64>
where
    F: Fn(u64, u64) + Send + 'static,
{
    runtime().block_on(sftp_upload_file_with_progress_async(
        host,
        local_path,
        remote_path,
        resume,
        chunk_size_kb,
        on_progress,
    ))
}

pub async fn sftp_download_file_with_progress_async<F>(
    host: &SshHostEntry,
    remote_path: &str,
    local_path: &Path,
    resume: bool,
    chunk_size_kb: u32,
    on_progress: F,
) -> Result<u64>
where
    F: Fn(u64, u64) + Send + 'static,
{
    let chunk_bytes = (chunk_size_kb.clamp(32, 2048) as usize) * 1024;
    let pooled = open_fresh_sftp(host).await?;

    let remote_meta = pooled
        .sftp
        .metadata(remote_path)
        .await
        .with_context(|| format!("Failed to stat remote file {}", remote_path))?;
    let total = remote_meta.size.unwrap_or(0);

    if let Some(parent) = local_path.parent() {
        if !parent.as_os_str().is_empty() {
            tokio::fs::create_dir_all(parent).await?;
        }
    }

    let mut offset: u64 = 0;
    if resume {
        if let Ok(local_meta) = tokio::fs::metadata(local_path).await {
            let local_size = local_meta.len();
            if local_size > 0 && local_size < total {
                offset = local_size;
            }
        }
    }

    let mut remote_file = pooled
        .sftp
        .open(remote_path)
        .await
        .with_context(|| format!("Failed to open remote file {}", remote_path))?;

    let mut local_file = if offset > 0 {
        let mut f = tokio::fs::OpenOptions::new()
            .write(true)
            .create(true)
            .open(local_path)
            .await
            .with_context(|| format!("Failed to open local file {:?} for resume", local_path))?;
        f.seek(SeekFrom::Start(offset))
            .await
            .with_context(|| format!("Failed to seek local file {:?} to {}", local_path, offset))?;
        remote_file
            .seek(SeekFrom::Start(offset))
            .await
            .with_context(|| format!("Failed to seek remote file {} to {}", remote_path, offset))?;
        f
    } else {
        tokio::fs::OpenOptions::new()
            .write(true)
            .create(true)
            .truncate(true)
            .open(local_path)
            .await
            .with_context(|| format!("Failed to create local file {:?}", local_path))?
    };

    let mut transferred = offset;
    on_progress(transferred, total);

    let mut buf = vec![0u8; chunk_bytes];
    loop {
        let n = remote_file
            .read(&mut buf)
            .await
            .with_context(|| format!("Failed to read chunk from remote file {}", remote_path))?;
        if n == 0 {
            break;
        }
        local_file
            .write_all(&buf[..n])
            .await
            .with_context(|| format!("Failed to write chunk to local file {:?}", local_path))?;
        transferred += n as u64;
        on_progress(transferred, total);
    }

    local_file
        .flush()
        .await
        .with_context(|| format!("Failed to flush local file {:?}", local_path))?;

    Ok(transferred)
}

pub fn sftp_download_file_with_progress<F>(
    host: &SshHostEntry,
    remote_path: &str,
    local_path: &Path,
    resume: bool,
    chunk_size_kb: u32,
    on_progress: F,
) -> Result<u64>
where
    F: Fn(u64, u64) + Send + 'static,
{
    runtime().block_on(sftp_download_file_with_progress_async(
        host,
        remote_path,
        local_path,
        resume,
        chunk_size_kb,
        on_progress,
    ))
}

pub async fn sftp_extract_archive_async(
    host: &SshHostEntry,
    remote_archive_path: &str,
    dest_dir: &str,
) -> Result<String> {
    let lower = remote_archive_path.to_ascii_lowercase();
    let q_archive = shell_quote(remote_archive_path);
    let q_dest = shell_quote(dest_dir);

    let cmd = if lower.ends_with(".zip") {
        format!("mkdir -p {q_dest} && unzip -o {q_archive} -d {q_dest}")
    } else if lower.ends_with(".tar.gz") || lower.ends_with(".tgz") {
        format!("mkdir -p {q_dest} && tar -xzf {q_archive} -C {q_dest}")
    } else if lower.ends_with(".tar.bz2") {
        format!("mkdir -p {q_dest} && tar -xjf {q_archive} -C {q_dest}")
    } else if lower.ends_with(".tar.xz") {
        format!("mkdir -p {q_dest} && tar -xJf {q_archive} -C {q_dest}")
    } else if lower.ends_with(".tar") {
        format!("mkdir -p {q_dest} && tar -xf {q_archive} -C {q_dest}")
    } else if lower.ends_with(".gz") {
        let stem = Path::new(remote_archive_path)
            .file_name()
            .and_then(|s| s.to_str())
            .and_then(|s| {
                let len = s.len();
                if len > 3 && s[len - 3..].eq_ignore_ascii_case(".gz") {
                    Some(&s[..len - 3])
                } else {
                    None
                }
            })
            .filter(|s| !s.is_empty())
            .unwrap_or("extracted");
        let out_path = format!("{}/{}", dest_dir.trim_end_matches('/'), stem);
        let q_out = shell_quote(&out_path);
        format!("mkdir -p {q_dest} && gunzip -k -c {q_archive} > {q_out}")
    } else {
        anyhow::bail!("Unsupported archive format: {}", remote_archive_path);
    };

    let output = exec_ssh_command_async(host, &cmd, 120).await?;
    if output.exit_code != 0 {
        let detail = if !output.stderr.trim().is_empty() {
            output.stderr.trim().to_string()
        } else {
            output.stdout.trim().to_string()
        };
        anyhow::bail!(
            "Failed to extract {} (exit {}): {}",
            remote_archive_path,
            output.exit_code,
            detail
        );
    }

    let summary = output.stdout.trim();
    if summary.is_empty() {
        Ok(format!("Extracted {} to {}", remote_archive_path, dest_dir))
    } else {
        Ok(summary.to_string())
    }
}

pub fn sftp_extract_archive(
    host: &SshHostEntry,
    remote_archive_path: &str,
    dest_dir: &str,
) -> Result<String> {
    runtime().block_on(sftp_extract_archive_async(
        host,
        remote_archive_path,
        dest_dir,
    ))
}

pub async fn sftp_compress_paths_async(
    host: &SshHostEntry,
    base_dir: &str,
    names: &[String],
    archive_name: &str,
) -> Result<String> {
    if names.is_empty() {
        anyhow::bail!("No files or directories specified for compression");
    }
    let trimmed_archive = archive_name.trim();
    if trimmed_archive.is_empty() {
        anyhow::bail!("Archive name cannot be empty");
    }

    let q_base = shell_quote(base_dir);
    let q_archive = shell_quote(trimmed_archive);
    let quoted_names: Vec<String> = names.iter().map(|n| shell_quote(n)).collect();
    let cmd = format!(
        "cd {q_base} && tar -czf {q_archive} -- {}",
        quoted_names.join(" ")
    );

    let output = exec_ssh_command_async(host, &cmd, 120).await?;
    if output.exit_code != 0 {
        let detail = if !output.stderr.trim().is_empty() {
            output.stderr.trim().to_string()
        } else {
            output.stdout.trim().to_string()
        };
        anyhow::bail!(
            "Failed to create archive {} (exit {}): {}",
            trimmed_archive,
            output.exit_code,
            detail
        );
    }

    let summary = output.stdout.trim();
    if summary.is_empty() {
        let full = if base_dir == "/" {
            format!("/{}", trimmed_archive)
        } else {
            format!("{}/{}", base_dir.trim_end_matches('/'), trimmed_archive)
        };
        Ok(format!("Created archive {}", full))
    } else {
        Ok(summary.to_string())
    }
}

pub fn sftp_compress_paths(
    host: &SshHostEntry,
    base_dir: &str,
    names: &[String],
    archive_name: &str,
) -> Result<String> {
    runtime().block_on(sftp_compress_paths_async(
        host,
        base_dir,
        names,
        archive_name,
    ))
}

fn sanitize_host_name(host: &SshHostEntry) -> String {
    let raw = if host.name.trim().is_empty() {
        host.hostname.as_str()
    } else {
        host.name.as_str()
    };
    let sanitized: String = raw
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '-' || c == '_' {
                c
            } else {
                '_'
            }
        })
        .collect();
    let trimmed = sanitized.trim_matches('_');
    if trimmed.is_empty() {
        "host".to_string()
    } else {
        trimmed.to_string()
    }
}

pub async fn sftp_backup_and_delete_async(
    host: &SshHostEntry,
    remote_paths: &[(String, bool)],
    local_backup_dir: &Path,
) -> Result<PathBuf> {
    if remote_paths.is_empty() {
        anyhow::bail!("No remote paths specified for backup and delete");
    }

    let timestamp = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    let remote_tmp = format!("/tmp/hs_backup_{timestamp}.tar.gz");
    let q_remote_tmp = shell_quote(&remote_tmp);

    let quoted_targets: Vec<String> = remote_paths
        .iter()
        .map(|(path, _)| shell_quote(path))
        .collect();
    let pack_cmd = format!("tar -czf {q_remote_tmp} -- {}", quoted_targets.join(" "));
    let pack_out = exec_ssh_command_async(host, &pack_cmd, 180).await?;
    if pack_out.exit_code != 0 {
        let _ = exec_ssh_command_async(host, &format!("rm -f {q_remote_tmp}"), 30).await;
        let detail = if !pack_out.stderr.trim().is_empty() {
            pack_out.stderr.trim().to_string()
        } else {
            pack_out.stdout.trim().to_string()
        };
        anyhow::bail!(
            "Failed to create remote backup archive (exit {}): {}",
            pack_out.exit_code,
            detail
        );
    }

    tokio::fs::create_dir_all(local_backup_dir)
        .await
        .with_context(|| format!("Failed to create local backup dir {:?}", local_backup_dir))?;

    let host_safe = sanitize_host_name(host);
    let local_backup_path = local_backup_dir.join(format!("{host_safe}_{timestamp}.tar.gz"));

    let download_res = sftp_download_file_with_progress_async(
        host,
        &remote_tmp,
        &local_backup_path,
        false,
        256,
        |_, _| {},
    )
    .await;

    let _ = sftp_remove_async(host, &remote_tmp, false).await;

    if let Err(err) = download_res {
        let _ = tokio::fs::remove_file(&local_backup_path).await;
        return Err(err).context("Failed to download backup archive; remote files were not deleted");
    }

    let local_meta = tokio::fs::metadata(&local_backup_path)
        .await
        .with_context(|| {
            format!(
                "Local backup file missing at {:?}; remote files were not deleted",
                local_backup_path
            )
        })?;
    if local_meta.len() == 0 {
        let _ = tokio::fs::remove_file(&local_backup_path).await;
        anyhow::bail!(
            "Local backup file is empty at {:?}; remote files were not deleted",
            local_backup_path
        );
    }

    for (path, is_dir) in remote_paths {
        if let Err(sftp_err) = sftp_remove_async(host, path, *is_dir).await {
            if *is_dir {
                let rm_cmd = format!("rm -rf -- {}", shell_quote(path));
                let rm_out = exec_ssh_command_async(host, &rm_cmd, 60).await?;
                if rm_out.exit_code != 0 {
                    anyhow::bail!(
                        "Backup saved to {:?}, but failed to delete {}: {}",
                        local_backup_path,
                        path,
                        rm_out.stderr.trim()
                    );
                }
            } else {
                return Err(sftp_err).with_context(|| {
                    format!(
                        "Backup saved to {:?}, but failed to delete {}",
                        local_backup_path, path
                    )
                });
            }
        }
    }

    Ok(local_backup_path)
}

pub fn sftp_backup_and_delete(
    host: &SshHostEntry,
    remote_paths: &[(String, bool)],
    local_backup_dir: &Path,
) -> Result<PathBuf> {
    runtime().block_on(sftp_backup_and_delete_async(
        host,
        remote_paths,
        local_backup_dir,
    ))
}
