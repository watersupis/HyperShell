use crate::expand_tilde;
use anyhow::{Context, Result};
use hypershell_core::SshHostEntry;
use russh::ChannelMsg;
use russh::client;
use russh::keys::{PrivateKeyWithHashAlg, PublicKeyOrCertificate, load_secret_key};
use serde::{Deserialize, Serialize};
use std::sync::{Arc, Mutex};
use std::time::Duration;

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct HostSystemProperties {
    pub os_name: String,
    pub hostname: String,
    pub kernel: String,
    pub arch: String,
    pub cpu: String,
    pub memory: String,
    pub uptime: String,
    pub kex_algorithm: Option<String>,
    pub host_key_algorithm: Option<String>,
    pub cipher_c2s: Option<String>,
    pub mac_c2s: Option<String>,
    pub cipher_s2c: Option<String>,
    pub mac_s2c: Option<String>,
    pub collected_at: String,
}

struct HostInfoHandler {
    server_key_alg: Arc<Mutex<Option<String>>>,
}

impl client::Handler for HostInfoHandler {
    type Error = russh::Error;

    async fn check_server_key(
        &mut self,
        server_public_key: &PublicKeyOrCertificate,
    ) -> Result<bool, Self::Error> {
        let alg = match server_public_key {
            PublicKeyOrCertificate::PublicKey { key, .. } => key.algorithm().as_str().to_string(),
            PublicKeyOrCertificate::Certificate(cert) => cert.algorithm().as_str().to_string(),
        };
        if let Ok(mut guard) = self.server_key_alg.lock() {
            *guard = Some(alg);
        }
        Ok(true)
    }
}

const HOST_INFO_PROBE_CMD: &str = r#"
os_name=$(grep -m1 '^PRETTY_NAME=' /etc/os-release 2>/dev/null | cut -d= -f2- | tr -d '"')
[ -z "$os_name" ] && os_name=$(uname -s 2>/dev/null || echo "—")
host_name=$(hostname 2>/dev/null || uname -n 2>/dev/null || echo "—")
kernel=$(uname -r 2>/dev/null || echo "—")
arch=$(uname -m 2>/dev/null || echo "—")
cpu_model=$(grep -m1 'model name' /proc/cpuinfo 2>/dev/null | cut -d: -f2- | sed 's/^ *//')
cpu_cores=$(nproc 2>/dev/null || grep -c '^processor' /proc/cpuinfo 2>/dev/null || echo "")
if [ -n "$cpu_model" ] && [ -n "$cpu_cores" ]; then
  cpu="${cpu_model} · ${cpu_cores} cores"
elif [ -n "$cpu_model" ]; then
  cpu="$cpu_model"
elif [ -n "$cpu_cores" ]; then
  cpu="${cpu_cores} cores"
else
  cpu="—"
fi
mem_kb=$(awk '/^MemTotal:/ {print $2; exit}' /proc/meminfo 2>/dev/null)
if [ -n "$mem_kb" ]; then
  mem=$(awk -v kb="$mem_kb" 'BEGIN { printf "%.1f GiB", kb/1048576 }')
else
  mem="—"
fi
up=$(uptime -p 2>/dev/null || echo "")
up_secs=$(cut -d' ' -f1 /proc/uptime 2>/dev/null || echo "")
collected=$(date "+%Y/%m/%d %H:%M:%S" 2>/dev/null || echo "")
printf 'OS=%s\nHOST=%s\nKERNEL=%s\nARCH=%s\nCPU=%s\nMEM=%s\nUPTIME=%s\nUPTIME_SECS=%s\nCOLLECTED=%s\n' \
  "$os_name" "$host_name" "$kernel" "$arch" "$cpu" "$mem" "$up" "$up_secs" "$collected"
"#;

fn format_uptime_secs(secs_f: f64) -> String {
    let total_mins = (secs_f.max(0.0) as u64) / 60;
    let weeks = total_mins / (60 * 24 * 7);
    let rem = total_mins % (60 * 24 * 7);
    let days = rem / (60 * 24);
    let rem = rem % (60 * 24);
    let hours = rem / 60;
    let mins = rem % 60;

    let mut parts = Vec::new();
    if weeks > 0 {
        parts.push(format!("{weeks} {}", if weeks == 1 { "week" } else { "weeks" }));
    }
    if days > 0 {
        parts.push(format!("{days} {}", if days == 1 { "day" } else { "days" }));
    }
    if hours > 0 {
        parts.push(format!("{hours} {}", if hours == 1 { "hour" } else { "hours" }));
    }
    if mins > 0 || parts.is_empty() {
        parts.push(format!("{mins} {}", if mins == 1 { "minute" } else { "minutes" }));
    }
    format!("up {}", parts.join(", "))
}

pub async fn fetch_host_properties_async(host: &SshHostEntry) -> Result<HostSystemProperties> {
    let config = Arc::new(client::Config {
        inactivity_timeout: Some(Duration::from_secs(60)),
        keepalive_interval: Some(Duration::from_secs(15)),
        ..Default::default()
    });
    let preferred = config.preferred.clone();
    let server_key_alg = Arc::new(Mutex::new(None::<String>));
    let handler = HostInfoHandler {
        server_key_alg: server_key_alg.clone(),
    };

    let mut session = tokio::time::timeout(
        Duration::from_secs(15),
        client::connect(config, (host.hostname.as_str(), host.port), handler),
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

    let mut channel = session.channel_open_session().await?;
    channel.exec(true, HOST_INFO_PROBE_CMD).await?;

    let mut stdout = Vec::new();
    let read_fut = async {
        while let Some(msg) = channel.wait().await {
            match msg {
                ChannelMsg::Data { ref data } => stdout.extend_from_slice(data),
                ChannelMsg::Eof | ChannelMsg::Close => break,
                _ => {}
            }
        }
    };
    let _ = tokio::time::timeout(Duration::from_secs(15), read_fut).await;
    let _ = session
        .disconnect(russh::Disconnect::ByApplication, "done", "en")
        .await;

    let stdout_str = String::from_utf8_lossy(&stdout);
    let mut props = HostSystemProperties::default();
    let mut uptime_secs_raw = String::new();
    for line in stdout_str.lines() {
        let Some((k, v)) = line.split_once('=') else {
            continue;
        };
        let val = v.trim();
        match k.trim() {
            "OS" if !val.is_empty() => props.os_name = val.to_string(),
            "HOST" if !val.is_empty() => props.hostname = val.to_string(),
            "KERNEL" if !val.is_empty() => props.kernel = val.to_string(),
            "ARCH" if !val.is_empty() => props.arch = val.to_string(),
            "CPU" if !val.is_empty() => props.cpu = val.to_string(),
            "MEM" if !val.is_empty() => props.memory = val.to_string(),
            "UPTIME" if !val.is_empty() => props.uptime = val.to_string(),
            "UPTIME_SECS" if !val.is_empty() => uptime_secs_raw = val.to_string(),
            "COLLECTED" if !val.is_empty() => props.collected_at = val.to_string(),
            _ => {}
        }
    }

    if props.uptime.is_empty() || props.uptime == "—" {
        if let Ok(secs) = uptime_secs_raw.parse::<f64>() {
            props.uptime = format_uptime_secs(secs);
        }
    }

    if props.os_name.is_empty() {
        props.os_name = "—".into();
    }
    if props.hostname.is_empty() {
        props.hostname = host.hostname.clone();
    }
    if props.kernel.is_empty() {
        props.kernel = "—".into();
    }
    if props.arch.is_empty() {
        props.arch = "—".into();
    }
    if props.cpu.is_empty() {
        props.cpu = "—".into();
    }
    if props.memory.is_empty() {
        props.memory = "—".into();
    }
    if props.uptime.is_empty() {
        props.uptime = "—".into();
    }
    if props.collected_at.is_empty() {
        props.collected_at = "—".into();
    }

    // Populate SSH negotiated / preferred algorithms
    let kex = preferred
        .kex
        .first()
        .map(|k| k.as_ref().to_string())
        .unwrap_or_else(|| "curve25519-sha256".to_string());
    let host_key = server_key_alg
        .lock()
        .ok()
        .and_then(|g| g.clone())
        .or_else(|| preferred.key.first().map(|k| k.as_str().to_string()))
        .unwrap_or_else(|| "ssh-ed25519".to_string());
    let cipher = preferred
        .cipher
        .first()
        .map(|c| c.as_ref().to_string())
        .unwrap_or_else(|| "chacha20-poly1305@openssh.com".to_string());
    let is_aead = cipher.contains("gcm") || cipher.contains("poly1305");
    let mac = if is_aead {
        "<implicit>".to_string()
    } else {
        preferred
            .mac
            .first()
            .map(|m| m.as_ref().to_string())
            .unwrap_or_else(|| "hmac-sha2-256-etm@openssh.com".to_string())
    };

    props.kex_algorithm = Some(kex);
    props.host_key_algorithm = Some(host_key);
    props.cipher_c2s = Some(cipher.clone());
    props.mac_c2s = Some(mac.clone());
    props.cipher_s2c = Some(cipher);
    props.mac_s2c = Some(mac);

    Ok(props)
}

pub fn fetch_host_properties(host: &SshHostEntry) -> Result<HostSystemProperties> {
    crate::runtime().block_on(fetch_host_properties_async(host))
}
