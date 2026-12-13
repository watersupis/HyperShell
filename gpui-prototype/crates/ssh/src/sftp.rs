use crate::{SshClientHandler, connect_and_auth, runtime};
use anyhow::{Context, Result};
use hypershell_core::SshHostEntry;
use russh_sftp::client::SftpSession;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::path::Path;
use std::sync::{Arc, OnceLock};
use std::time::Duration;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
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
            }
        })
        .collect();

    entries.sort_by(|a, b| b.is_dir.cmp(&a.is_dir).then_with(|| a.name.cmp(&b.name)));
    Ok(entries)
}

pub async fn sftp_list_dir_async(
    host: &SshHostEntry,
    remote_path: &str,
) -> Result<Vec<RemoteFileEntry>> {
    match list_dir_once(host, remote_path).await {
        Ok(list) => Ok(list),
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

pub async fn sftp_remove_async(
    host: &SshHostEntry,
    remote_path: &str,
    is_dir: bool,
) -> Result<()> {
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

pub fn sftp_remove(host: &SshHostEntry, remote_path: &str, is_dir: bool) -> Result<()> {
    runtime().block_on(sftp_remove_async(host, remote_path, is_dir))
}
