pub mod ops;
pub mod sftp;
pub mod tunnel;

use anyhow::{Context, Result};
use hypershell_core::SshHostEntry;
use russh::ChannelMsg;
use russh::client;
use russh::keys::{PrivateKeyWithHashAlg, PublicKeyOrCertificate, load_secret_key};
use std::io::{self, Read, Write};
use std::path::PathBuf;
use std::sync::{Arc, OnceLock, mpsc};
use std::time::Duration;
use tokio::runtime::Runtime;
use tokio::sync::mpsc as tokio_mpsc;

pub use ops::{
    DockerContainer, HostMetrics, RemotePort, RemoteProcess, docker_action,
    fetch_docker_containers, fetch_host_metrics, fetch_ports, fetch_process_cwd, fetch_processes,
    kill_remote_process,
};
pub use sftp::{
    RemoteFileEntry, sftp_download_file, sftp_list_dir, sftp_mkdir, sftp_read_file, sftp_remove,
    sftp_upload_file, sftp_write_file,
};
pub use tunnel::{TunnelHandle, start_local_tunnel};

static TOKIO_RT: OnceLock<Runtime> = OnceLock::new();

pub fn runtime() -> &'static Runtime {
    TOKIO_RT.get_or_init(|| {
        tokio::runtime::Builder::new_multi_thread()
            .enable_all()
            .thread_name("hypershell-ssh")
            .build()
            .expect("Failed to create Tokio runtime for SSH")
    })
}

pub(crate) struct SshClientHandler;

impl client::Handler for SshClientHandler {
    type Error = russh::Error;

    async fn check_server_key(
        &mut self,
        _server_public_key: &PublicKeyOrCertificate,
    ) -> Result<bool, Self::Error> {
        Ok(true)
    }
}

fn expand_tilde(raw: &str) -> PathBuf {
    if let Some(rest) = raw.strip_prefix("~/").or_else(|| raw.strip_prefix("~\\")) {
        if let Some(home) = dirs::home_dir() {
            return home.join(rest);
        }
    }
    PathBuf::from(raw)
}

pub(crate) async fn connect_and_auth(
    host: &SshHostEntry,
) -> Result<client::Handle<SshClientHandler>> {
    let config = Arc::new(client::Config {
        inactivity_timeout: Some(Duration::from_secs(300)),
        keepalive_interval: Some(Duration::from_secs(30)),
        ..Default::default()
    });

    let mut session = tokio::time::timeout(
        Duration::from_secs(15),
        client::connect(config, (host.hostname.as_str(), host.port), SshClientHandler),
    )
    .await
    .with_context(|| format!("Timed out connecting to {}:{}", host.hostname, host.port))?
    .with_context(|| format!("Failed to connect to {}:{}", host.hostname, host.port))?;

    let mut authenticated = false;

    if let Some(ref key_raw) = host.identity_file {
        let trimmed = key_raw.trim();
        if !trimmed.is_empty() {
            let key_path = expand_tilde(trimmed);
            if key_path.exists() {
                let key_pair = load_secret_key(&key_path, host.passphrase.as_deref())
                    .with_context(|| format!("Failed to load key {:?}", key_path))?;
                let hash_alg = session.best_supported_rsa_hash().await?.flatten();
                let res = session
                    .authenticate_publickey(
                        host.username.clone(),
                        PrivateKeyWithHashAlg::new(Arc::new(key_pair), hash_alg),
                    )
                    .await?;
                authenticated = res.success();
            }
        }
    }

    if !authenticated {
        if let Some(ref password) = host.password {
            if !password.is_empty() {
                let res = session
                    .authenticate_password(host.username.clone(), password.clone())
                    .await?;
                authenticated = res.success();
            }
        }
    }

    if !authenticated {
        anyhow::bail!(
            "SSH authentication failed for {}@{}:{}",
            host.username,
            host.hostname,
            host.port
        );
    }

    Ok(session)
}

#[derive(Debug, Clone)]
pub struct ExecOutput {
    pub stdout: String,
    pub stderr: String,
    pub exit_code: u32,
}

pub async fn exec_ssh_command_async(
    host: &SshHostEntry,
    command: &str,
    timeout_secs: u64,
) -> Result<ExecOutput> {
    let session = connect_and_auth(host).await?;
    let mut channel = session.channel_open_session().await?;
    channel.exec(true, command).await?;

    let mut stdout = Vec::new();
    let mut stderr = Vec::new();
    let mut exit_code: u32 = 0;

    let read_fut = async {
        while let Some(msg) = channel.wait().await {
            match msg {
                ChannelMsg::Data { ref data } => stdout.extend_from_slice(data),
                ChannelMsg::ExtendedData { ref data, ext } => {
                    if ext == 1 {
                        stderr.extend_from_slice(data);
                    }
                }
                ChannelMsg::ExitStatus { exit_status } => {
                    exit_code = exit_status;
                }
                ChannelMsg::Eof | ChannelMsg::Close => break,
                _ => {}
            }
        }
    };

    let _ = tokio::time::timeout(Duration::from_secs(timeout_secs.max(5)), read_fut).await;
    let _ = session
        .disconnect(russh::Disconnect::ByApplication, "done", "en")
        .await;

    Ok(ExecOutput {
        stdout: String::from_utf8_lossy(&stdout).into_owned(),
        stderr: String::from_utf8_lossy(&stderr).into_owned(),
        exit_code,
    })
}

pub fn exec_ssh_command(host: &SshHostEntry, command: &str, timeout_secs: u64) -> Result<ExecOutput> {
    runtime().block_on(exec_ssh_command_async(host, command, timeout_secs))
}

enum SshControl {
    Data(Vec<u8>),
    Resize(u32, u32),
    Close,
}

pub struct SshStreamReader {
    rx: mpsc::Receiver<Vec<u8>>,
    buf: Vec<u8>,
    pos: usize,
}

impl Read for SshStreamReader {
    fn read(&mut self, out: &mut [u8]) -> io::Result<usize> {
        if self.pos < self.buf.len() {
            let n = (self.buf.len() - self.pos).min(out.len());
            out[..n].copy_from_slice(&self.buf[self.pos..self.pos + n]);
            self.pos += n;
            if self.pos >= self.buf.len() {
                self.buf.clear();
                self.pos = 0;
            }
            return Ok(n);
        }

        match self.rx.recv() {
            Ok(chunk) => {
                if chunk.is_empty() {
                    return Ok(0);
                }
                let n = chunk.len().min(out.len());
                out[..n].copy_from_slice(&chunk[..n]);
                if n < chunk.len() {
                    self.buf = chunk;
                    self.pos = n;
                }
                Ok(n)
            }
            Err(_) => Ok(0),
        }
    }
}

pub struct SshStreamWriter {
    tx: tokio_mpsc::UnboundedSender<SshControl>,
}

impl Write for SshStreamWriter {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        self.tx
            .send(SshControl::Data(buf.to_vec()))
            .map_err(|_| io::Error::new(io::ErrorKind::BrokenPipe, "SSH channel closed"))?;
        Ok(buf.len())
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

impl Drop for SshStreamWriter {
    fn drop(&mut self) {
        let _ = self.tx.send(SshControl::Close);
    }
}

pub struct SshStreams {
    pub writer: SshStreamWriter,
    pub reader: SshStreamReader,
    pub resizer: Box<dyn Fn(usize, usize) + Send + Sync>,
}

async fn run_ssh_session(
    host: SshHostEntry,
    cols: u32,
    rows: u32,
    out_tx: mpsc::Sender<Vec<u8>>,
    mut ctrl_rx: tokio_mpsc::UnboundedReceiver<SshControl>,
) -> Result<()> {
    let banner = format!(
        "\x1b[36m[HyperShell russh]\x1b[0m Connecting to {}@{}:{}...\r\n",
        host.username, host.hostname, host.port
    );
    let _ = out_tx.send(banner.into_bytes());

    let session = connect_and_auth(&host).await?;
    let mut channel = session.channel_open_session().await?;
    channel
        .request_pty(false, "xterm-256color", cols, rows, 0, 0, &[])
        .await?;
    channel.request_shell(true).await?;

    let _ = out_tx.send(b"\x1b[32m[Connected]\x1b[0m\r\n".to_vec());

    loop {
        tokio::select! {
            ctrl = ctrl_rx.recv() => {
                match ctrl {
                    Some(SshControl::Data(bytes)) => {
                        if channel.data(&bytes[..]).await.is_err() {
                            break;
                        }
                    }
                    Some(SshControl::Resize(new_cols, new_rows)) => {
                        let _ = channel.window_change(new_cols, new_rows, 0, 0).await;
                    }
                    Some(SshControl::Close) | None => {
                        let _ = channel.eof().await;
                        break;
                    }
                }
            }
            msg = channel.wait() => {
                match msg {
                    Some(ChannelMsg::Data { ref data }) => {
                        if out_tx.send(data.to_vec()).is_err() {
                            break;
                        }
                    }
                    Some(ChannelMsg::ExtendedData { ref data, .. }) => {
                        if out_tx.send(data.to_vec()).is_err() {
                            break;
                        }
                    }
                    Some(ChannelMsg::Eof) | Some(ChannelMsg::Close) | None => {
                        break;
                    }
                    _ => {}
                }
            }
        }
    }

    let _ = out_tx.send(b"\r\n\x1b[33m[SSH session closed]\x1b[0m\r\n".to_vec());
    let _ = session
        .disconnect(russh::Disconnect::ByApplication, "closed", "en")
        .await;
    Ok(())
}

pub fn spawn_ssh_session(host: SshHostEntry, cols: u16, rows: u16) -> SshStreams {
    let (out_tx, out_rx) = mpsc::channel::<Vec<u8>>();
    let (ctrl_tx, ctrl_rx) = tokio_mpsc::unbounded_channel::<SshControl>();

    let err_tx = out_tx.clone();
    runtime().spawn(async move {
        if let Err(err) = run_ssh_session(host, cols as u32, rows as u32, out_tx, ctrl_rx).await {
            let msg = format!("\r\n\x1b[31m[SSH Error] {err:#}\x1b[0m\r\n");
            let _ = err_tx.send(msg.into_bytes());
        }
    });

    let resize_tx = ctrl_tx.clone();
    let resizer = Box::new(move |new_cols: usize, new_rows: usize| {
        let _ = resize_tx.send(SshControl::Resize(new_cols as u32, new_rows as u32));
    });

    SshStreams {
        writer: SshStreamWriter { tx: ctrl_tx },
        reader: SshStreamReader {
            rx: out_rx,
            buf: Vec::new(),
            pos: 0,
        },
        resizer,
    }
}
