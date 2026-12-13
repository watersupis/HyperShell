use anyhow::Result;
use hypershell_core::config_dir;
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::PathBuf;
use std::process::Command;

#[cfg(windows)]
use std::os::windows::process::CommandExt;

#[cfg(windows)]
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PluginDescriptor {
    pub id: String,
    pub name: String,
    pub version: String,
    pub description: String,
    #[serde(default)]
    pub builtin: bool,
    #[serde(default)]
    pub command: Option<String>,
    #[serde(default)]
    pub args: Vec<String>,
    #[serde(skip)]
    pub root_dir: Option<PathBuf>,
}

pub fn external_plugins_dir() -> PathBuf {
    config_dir().join("plugins")
}

pub fn builtin_plugins() -> Vec<PluginDescriptor> {
    vec![
        PluginDescriptor {
            id: "local-terminal".into(),
            name: "本地终端 / Local Terminal".into(),
            version: "0.4.0".into(),
            description: "PowerShell、CMD、Git Bash 与全部 WSL 发行版自动检测".into(),
            builtin: true,
            command: None,
            args: vec![],
            root_dir: None,
        },
        PluginDescriptor {
            id: "ssh".into(),
            name: "SSH 客户端 / SSH Client".into(),
            version: "0.4.0".into(),
            description: "基于 russh 的纯 Rust SSH 交互终端、私钥与密码认证".into(),
            builtin: true,
            command: None,
            args: vec![],
            root_dir: None,
        },
        PluginDescriptor {
            id: "sftp".into(),
            name: "SFTP 文件管理 / SFTP".into(),
            version: "0.4.0".into(),
            description: "基于 russh-sftp 的持久连接池双栏文件管理器（支持独立启动）".into(),
            builtin: true,
            command: None,
            args: vec![],
            root_dir: None,
        },
        PluginDescriptor {
            id: "host-monitor".into(),
            name: "主机性能监控 / Host Monitor".into(),
            version: "0.4.0".into(),
            description: "多主机实时 CPU / 内存 / 磁盘 / 负载监控".into(),
            builtin: true,
            command: None,
            args: vec![],
            root_dir: None,
        },
        PluginDescriptor {
            id: "process-manager".into(),
            name: "进程与端口管理 / Process & Port".into(),
            version: "0.4.0".into(),
            description: "远程进程目录查看、端口占用分析与信号终止".into(),
            builtin: true,
            command: None,
            args: vec![],
            root_dir: None,
        },
        PluginDescriptor {
            id: "docker-manager".into(),
            name: "Docker 管理 / Docker".into(),
            version: "0.4.0".into(),
            description: "远程容器列表查看与启停 / 重启管理".into(),
            builtin: true,
            command: None,
            args: vec![],
            root_dir: None,
        },
        PluginDescriptor {
            id: "tunnels".into(),
            name: "SSH 隧道 / SSH Tunnels".into(),
            version: "0.4.0".into(),
            description: "基于 russh direct-tcpip 的本地端口转发管理".into(),
            builtin: true,
            command: None,
            args: vec![],
            root_dir: None,
        },
        PluginDescriptor {
            id: "mcp".into(),
            name: "MCP 服务器 / MCP Server".into(),
            version: "0.4.0".into(),
            description: "基于 axum 的原生 Streamable HTTP MCP 服务端（支持 --mcp-only）".into(),
            builtin: true,
            command: None,
            args: vec![],
            root_dir: None,
        },
        PluginDescriptor {
            id: "system-logs".into(),
            name: "系统日志 / System Logs".into(),
            version: "0.4.0".into(),
            description: "SQLite 审计日志，实时记录 SSH / SFTP / MCP 调用详情".into(),
            builtin: true,
            command: None,
            args: vec![],
            root_dir: None,
        },
    ]
}

pub fn discover_external_plugins() -> Vec<PluginDescriptor> {
    let dir = external_plugins_dir();
    let _ = fs::create_dir_all(&dir);
    let mut list = Vec::new();
    let Ok(rd) = fs::read_dir(&dir) else {
        return list;
    };
    for entry in rd.flatten() {
        let path = entry.path();
        if !path.is_dir() {
            continue;
        }
        let manifest_path = path.join("plugin.json");
        if let Ok(raw) = fs::read_to_string(&manifest_path) {
            if let Ok(mut desc) = serde_json::from_str::<PluginDescriptor>(&raw) {
                desc.builtin = false;
                desc.root_dir = Some(path);
                list.push(desc);
            }
        }
    }
    list.sort_by(|a, b| a.id.cmp(&b.id));
    list
}

pub fn list_all_plugins() -> Vec<PluginDescriptor> {
    let mut all = builtin_plugins();
    all.extend(discover_external_plugins());
    all
}

pub fn run_external_plugin(plugin: &PluginDescriptor) -> Result<String> {
    let Some(ref cmd_str) = plugin.command else {
        anyhow::bail!("Plugin {} has no executable command in plugin.json", plugin.id);
    };
    let mut cmd = Command::new(cmd_str);
    cmd.args(&plugin.args);
    if let Some(ref root) = plugin.root_dir {
        cmd.current_dir(root);
    }
    #[cfg(windows)]
    cmd.creation_flags(CREATE_NO_WINDOW);

    let out = cmd.output()?;
    let stdout = String::from_utf8_lossy(&out.stdout).into_owned();
    let stderr = String::from_utf8_lossy(&out.stderr).into_owned();
    if out.status.success() {
        Ok(stdout)
    } else {
        anyhow::bail!("{}", if stderr.is_empty() { stdout } else { stderr })
    }
}
