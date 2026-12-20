use anyhow::Result;
use hypershell_core::SshHostEntry;
use hypershell_plugin_api::{HyperShellPlugin, PluginDescriptor};
use hypershell_ssh::exec_ssh_command;
use serde::{Deserialize, Serialize};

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
        let program = proc_col.split('"').nth(1).unwrap_or("—").to_string();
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

pub struct ProcessManagerPlugin;

impl HyperShellPlugin for ProcessManagerPlugin {
    fn descriptor(&self) -> PluginDescriptor {
        let mut desc: PluginDescriptor = serde_json::from_str(include_str!("../plugin.json"))
            .expect("valid process-manager plugin.json");
        desc.builtin = false;
        desc
    }
}
