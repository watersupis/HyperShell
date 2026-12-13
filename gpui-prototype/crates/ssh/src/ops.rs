use crate::exec_ssh_command;
use anyhow::Result;
use hypershell_core::SshHostEntry;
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

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RemoteProcess {
    pub pid: u32,
    pub user: String,
    pub cpu: String,
    pub mem: String,
    pub elapsed: String,
    pub command: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RemotePort {
    pub proto: String,
    pub local_addr: String,
    pub port: String,
    pub program: String,
    pub pid: String,
    pub state: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DockerContainer {
    pub id: String,
    pub name: String,
    pub image: String,
    pub status: String,
    pub state: String,
    pub ports: String,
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

pub fn fetch_processes(host: &SshHostEntry) -> Result<Vec<RemoteProcess>> {
    let cmd = "ps -eo pid=,user=,pcpu=,pmem=,etime=,args= --sort=-pcpu | head -n 80";
    let out = exec_ssh_command(host, cmd, 15)?;
    let mut list = Vec::new();
    for line in out.stdout.lines() {
        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }
        let mut parts = trimmed.splitn(6, char::is_whitespace);
        let pid_str = parts.next().unwrap_or("").trim();
        let Ok(pid) = pid_str.parse::<u32>() else {
            continue;
        };
        let rest: Vec<&str> = trimmed.split_whitespace().collect();
        if rest.len() < 6 {
            continue;
        }
        list.push(RemoteProcess {
            pid,
            user: rest[1].to_string(),
            cpu: rest[2].to_string(),
            mem: rest[3].to_string(),
            elapsed: rest[4].to_string(),
            command: rest[5..].join(" "),
        });
    }
    Ok(list)
}

pub fn fetch_process_cwd(host: &SshHostEntry, pid: u32) -> Result<String> {
    let cmd = format!(
        "echo \"CWD:$(readlink -f /proc/{pid}/cwd 2>/dev/null || echo unknown)\"; echo \"EXE:$(readlink -f /proc/{pid}/exe 2>/dev/null || echo unknown)\""
    );
    let out = exec_ssh_command(host, &cmd, 10)?;
    Ok(out.stdout.trim().replace('\n', " | "))
}

pub fn kill_remote_process(host: &SshHostEntry, pid: u32, force: bool) -> Result<String> {
    let sig = if force { "-9" } else { "-15" };
    let cmd = format!("kill {sig} {pid}");
    let out = exec_ssh_command(host, &cmd, 10)?;
    if out.exit_code == 0 {
        Ok(format!("Sent signal {sig} to PID {pid}"))
    } else {
        anyhow::bail!("{}", out.stderr.trim())
    }
}

pub fn fetch_ports(host: &SshHostEntry) -> Result<Vec<RemotePort>> {
    let cmd = "ss -tulnpH 2>/dev/null | head -n 100";
    let out = exec_ssh_command(host, cmd, 15)?;
    let mut list = Vec::new();
    for line in out.stdout.lines() {
        let cols: Vec<&str> = line.split_whitespace().collect();
        if cols.len() < 5 {
            continue;
        }
        let proto = cols[0].to_uppercase();
        let state = cols[1].to_string();
        let local = cols[4];
        let (addr, port) = match local.rsplit_once(':') {
            Some((a, p)) => (a.to_string(), p.to_string()),
            None => (local.to_string(), "".to_string()),
        };
        let proc_col = if cols.len() >= 7 {
            cols[6..].join(" ")
        } else {
            String::new()
        };
        let program = proc_col
            .split('"')
            .nth(1)
            .unwrap_or("—")
            .to_string();
        let pid = proc_col
            .split("pid=")
            .nth(1)
            .and_then(|s| s.split(|c: char| !c.is_ascii_digit()).next())
            .unwrap_or("—")
            .to_string();
        list.push(RemotePort {
            proto,
            local_addr: addr,
            port,
            program,
            pid,
            state,
        });
    }
    Ok(list)
}

pub fn fetch_docker_containers(host: &SshHostEntry) -> Result<Vec<DockerContainer>> {
    let cmd = r#"docker ps -a --format '{{.ID}}||{{.Names}}||{{.Image}}||{{.Status}}||{{.State}}||{{.Ports}}' 2>&1"#;
    let out = exec_ssh_command(host, cmd, 15)?;
    if out.exit_code != 0 {
        anyhow::bail!("{}", out.stdout.trim());
    }
    let mut list = Vec::new();
    for line in out.stdout.lines() {
        let parts: Vec<&str> = line.split("||").collect();
        if parts.len() >= 6 {
            list.push(DockerContainer {
                id: parts[0].to_string(),
                name: parts[1].to_string(),
                image: parts[2].to_string(),
                status: parts[3].to_string(),
                state: parts[4].to_string(),
                ports: parts[5].to_string(),
            });
        }
    }
    Ok(list)
}

pub fn docker_action(host: &SshHostEntry, container_id: &str, action: &str) -> Result<String> {
    let safe_action = match action {
        "start" | "stop" | "restart" => action,
        _ => anyhow::bail!("Unsupported docker action: {}", action),
    };
    let out = exec_ssh_command(host, &format!("docker {safe_action} {container_id}"), 20)?;
    if out.exit_code == 0 {
        Ok(format!("docker {safe_action} {container_id} ok"))
    } else {
        anyhow::bail!("{}", out.stderr.trim())
    }
}
