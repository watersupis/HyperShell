use crate::{connect_and_auth, runtime};
use anyhow::{Context, Result};
use hypershell_core::SshHostEntry;
use russh_sftp::client::SftpSession;
use serde::{Deserialize, Serialize};
use std::path::Path;
use tokio::io::{AsyncReadExt, AsyncWriteExt};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RemoteFileEntry {
    pub name: String,
    pub path: String,
    pub is_dir: bool,
    pub size: u64,
    pub permissions: u32,
    pub modified: u32,
}

async fn open_sftp(host: &SshHostEntry) -> Result<(russh::client::Handle<crate::SshClientHandler>, SftpSession)> {
    let session = connect_and_auth(host).await?;
    let channel = session.channel_open_session().await?;
    channel.request_subsystem(true, "sftp").await?;
    let sftp = SftpSession::new(channel.into_stream())
        .await
        .context("Failed to initialize SFTP subsystem")?;
    Ok((session, sftp))
}

pub async fn sftp_list_dir_async(host: &SshHostEntry, remote_path: &str) -> Result<Vec<RemoteFileEntry>> {
    let (session, sftp) = open_sftp(host).await?;
    let dir = sftp
        .read_dir(remote_path)
        .await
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
    let _ = sftp.close().await;
    let _ = session
        .disconnect(russh::Disconnect::ByApplication, "done", "en")
        .await;
    Ok(entries)
}

pub fn sftp_list_dir(host: &SshHostEntry, remote_path: &str) -> Result<Vec<RemoteFileEntry>> {
    runtime().block_on(sftp_list_dir_async(host, remote_path))
}

pub async fn sftp_read_file_async(host: &SshHostEntry, remote_path: &str) -> Result<Vec<u8>> {
    let (session, sftp) = open_sftp(host).await?;
    let mut file = sftp
        .open(remote_path)
        .await
        .with_context(|| format!("Failed to open remote file {}", remote_path))?;
    let mut buf = Vec::new();
    file.read_to_end(&mut buf).await?;
    let _ = sftp.close().await;
    let _ = session
        .disconnect(russh::Disconnect::ByApplication, "done", "en")
        .await;
    Ok(buf)
}

pub fn sftp_read_file(host: &SshHostEntry, remote_path: &str) -> Result<Vec<u8>> {
    runtime().block_on(sftp_read_file_async(host, remote_path))
}

pub async fn sftp_write_file_async(host: &SshHostEntry, remote_path: &str, data: &[u8]) -> Result<()> {
    let (session, sftp) = open_sftp(host).await?;
    let mut file = sftp
        .create(remote_path)
        .await
        .with_context(|| format!("Failed to create remote file {}", remote_path))?;
    file.write_all(data).await?;
    file.flush().await?;
    let _ = sftp.close().await;
    let _ = session
        .disconnect(russh::Disconnect::ByApplication, "done", "en")
        .await;
    Ok(())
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

pub fn sftp_upload_file(host: &SshHostEntry, local_path: &Path, remote_path: &str) -> Result<usize> {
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

pub fn sftp_download_file(host: &SshHostEntry, remote_path: &str, local_path: &Path) -> Result<usize> {
    runtime().block_on(sftp_download_file_async(host, remote_path, local_path))
}

pub async fn sftp_mkdir_async(host: &SshHostEntry, remote_path: &str) -> Result<()> {
    let (session, sftp) = open_sftp(host).await?;
    sftp.create_dir(remote_path)
        .await
        .with_context(|| format!("Failed to mkdir {}", remote_path))?;
    let _ = sftp.close().await;
    let _ = session
        .disconnect(russh::Disconnect::ByApplication, "done", "en")
        .await;
    Ok(())
}

pub fn sftp_mkdir(host: &SshHostEntry, remote_path: &str) -> Result<()> {
    runtime().block_on(sftp_mkdir_async(host, remote_path))
}

pub async fn sftp_remove_async(host: &SshHostEntry, remote_path: &str, is_dir: bool) -> Result<()> {
    let (session, sftp) = open_sftp(host).await?;
    if is_dir {
        sftp.remove_dir(remote_path).await?;
    } else {
        sftp.remove_file(remote_path).await?;
    }
    let _ = sftp.close().await;
    let _ = session
        .disconnect(russh::Disconnect::ByApplication, "done", "en")
        .await;
    Ok(())
}

pub fn sftp_remove(host: &SshHostEntry, remote_path: &str, is_dir: bool) -> Result<()> {
    runtime().block_on(sftp_remove_async(host, remote_path, is_dir))
}
