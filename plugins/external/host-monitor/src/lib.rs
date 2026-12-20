use anyhow::Result;
use hypershell_core::SshHostEntry;
use hypershell_plugin_api::{HyperShellPlugin, PluginDescriptor};
use hypershell_ssh::exec_ssh_command;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HostMetrics {
    pub hostname: String,
    pub cpu_percent: f32,
    pub mem_used_mb: u64,
    pub mem_total_mb: u64,
    pub disk_percent: f32,
    pub load_avg: String,
    pub uptime: String,
}

pub fn fetch_host_metrics(host: &SshHostEntry) -> Result<HostMetrics> {
    let script = r#"
echo "HOST:$(hostname)"
echo "LOAD:$(cat /proc/loadavg 2>/dev/null | awk '{print $1" "$2" "$3}')"
echo "UP:$(uptime -p 2>/dev/null || uptime | sed 's/.*up //' | sed 's/,.*//')"
echo "MEM:$(free -m 2>/dev/null | awk '/Mem:/ {print $3" "$2}')"
echo "DISK:$(df -P / 2>/dev/null | awk 'NR==2 {gsub("%","",$5); print $5}')"
echo "CPU:$(top -bn1 2>/dev/null | awk -F'[, ]+' '/Cpu\(s\)/ {for(i=1;i<=NF;i++) if($i=="id") print 100-$(i-1)}' | head -n1)"
"#;
    let out = exec_ssh_command(host, script, 15)?;
    let mut metrics = HostMetrics {
        hostname: host.name.clone(),
        cpu_percent: 0.0,
        mem_used_mb: 0,
        mem_total_mb: 0,
        disk_percent: 0.0,
        load_avg: "—".into(),
        uptime: "—".into(),
    };
    for line in out.stdout.lines() {
        if let Some(v) = line.strip_prefix("HOST:") {
            if !v.trim().is_empty() {
                metrics.hostname = v.trim().to_string();
            }
        } else if let Some(v) = line.strip_prefix("LOAD:") {
            if !v.trim().is_empty() {
                metrics.load_avg = v.trim().to_string();
            }
        } else if let Some(v) = line.strip_prefix("UP:") {
            if !v.trim().is_empty() {
                metrics.uptime = v.trim().to_string();
            }
        } else if let Some(v) = line.strip_prefix("MEM:") {
            let parts: Vec<&str> = v.split_whitespace().collect();
            if parts.len() >= 2 {
                metrics.mem_used_mb = parts[0].parse().unwrap_or(0);
                metrics.mem_total_mb = parts[1].parse().unwrap_or(0);
            }
        } else if let Some(v) = line.strip_prefix("DISK:") {
            metrics.disk_percent = v.trim().parse().unwrap_or(0.0);
        } else if let Some(v) = line.strip_prefix("CPU:") {
            metrics.cpu_percent = v.trim().parse().unwrap_or(0.0);
        }
    }
    Ok(metrics)
}

pub struct HostMonitorPlugin;

impl HyperShellPlugin for HostMonitorPlugin {
    fn descriptor(&self) -> PluginDescriptor {
        let mut desc: PluginDescriptor = serde_json::from_str(include_str!("../plugin.json"))
            .expect("valid host-monitor plugin.json");
        desc.builtin = false;
        desc
    }
}
