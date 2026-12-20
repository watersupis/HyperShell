use crate::{connect_and_auth, runtime};
use anyhow::{Context, Result};
use hypershell_core::{SshHostEntry, TunnelProfile};
use std::sync::Arc;
use tokio::net::TcpListener;
use tokio::sync::oneshot;

pub struct TunnelHandle {
    pub profile_id: String,
    stop_tx: Option<oneshot::Sender<()>>,
}

impl TunnelHandle {
    pub fn stop(&mut self) {
        if let Some(tx) = self.stop_tx.take() {
            let _ = tx.send(());
        }
    }
}

impl Drop for TunnelHandle {
    fn drop(&mut self) {
        self.stop();
    }
}

pub fn start_local_tunnel(host: SshHostEntry, profile: TunnelProfile) -> Result<TunnelHandle> {
    let bind_addr = format!("{}:{}", profile.local_host, profile.local_port);
    let profile_id = profile.id.clone();
    let (stop_tx, mut stop_rx) = oneshot::channel::<()>();
    let (ready_tx, ready_rx) = std::sync::mpsc::channel::<Result<()>>();

    runtime().spawn(async move {
        let listener = match TcpListener::bind(&bind_addr).await {
            Ok(l) => l,
            Err(err) => {
                let _ = ready_tx.send(Err(anyhow::anyhow!("Bind {} failed: {}", bind_addr, err)));
                return;
            }
        };

        let session = match connect_and_auth(&host).await {
            Ok(s) => Arc::new(s),
            Err(err) => {
                let _ = ready_tx.send(Err(err));
                return;
            }
        };

        let _ = ready_tx.send(Ok(()));

        loop {
            tokio::select! {
                _ = &mut stop_rx => {
                    break;
                }
                accepted = listener.accept() => {
                    let Ok((mut tcp_stream, peer_addr)) = accepted else {
                        break;
                    };
                    let sess = session.clone();
                    let remote_host = profile.remote_host.clone();
                    let remote_port = profile.remote_port as u32;
                    tokio::spawn(async move {
                        if let Ok(channel) = sess
                            .channel_open_direct_tcpip(
                                remote_host,
                                remote_port,
                                peer_addr.ip().to_string(),
                                peer_addr.port() as u32,
                            )
                            .await
                        {
                            let mut ssh_stream = channel.into_stream();
                            let _ = tokio::io::copy_bidirectional(&mut tcp_stream, &mut ssh_stream).await;
                        }
                    });
                }
            }
        }

        let _ = session
            .disconnect(russh::Disconnect::ByApplication, "tunnel closed", "en")
            .await;
    });

    ready_rx
        .recv()
        .context("Tunnel startup channel dropped")??;

    Ok(TunnelHandle {
        profile_id,
        stop_tx: Some(stop_tx),
    })
}
