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

/// Built-in core plugins (no `com.` prefix, matching Electron HyperShell)
pub fn builtin_plugins() -> Vec<PluginDescriptor> {
    vec![
        PluginDescriptor {
            id: "local-terminal".into(),
            name: "本地终端".into(),
            version: "0.4.0".into(),
            description: "PowerShell、CMD、Git Bash 与全部 WSL 发行版自动检测".into(),
            builtin: true,
            command: None,
            args: vec![],
            root_dir: None,
        },
        PluginDescriptor {
            id: "ssh".into(),
            name: "SSH 客户端".into(),
            version: "0.4.0".into(),
            description: "基于 russh 的纯 Rust SSH 交互终端、私钥与密码认证".into(),
            builtin: true,
            command: None,
            args: vec![],
            root_dir: None,
        },
        PluginDescriptor {
            id: "sftp".into(),
            name: "SFTP 文件管理".into(),
            version: "0.4.0".into(),
            description: "基于 russh-sftp 的持久连接池双栏文件管理器（支持独立启动）".into(),
            builtin: true,
            command: None,
            args: vec![],
            root_dir: None,
        },
        PluginDescriptor {
            id: "tunnels".into(),
            name: "SSH 隧道".into(),
            version: "0.4.0".into(),
            description: "基于 russh direct-tcpip 的本地端口转发管理".into(),
            builtin: true,
            command: None,
            args: vec![],
            root_dir: None,
        },
        PluginDescriptor {
            id: "mcp".into(),
            name: "MCP 服务器".into(),
            version: "0.4.0".into(),
            description: "基于 axum 的原生 Streamable HTTP MCP 服务端（支持 --mcp-only）".into(),
            builtin: true,
            command: None,
            args: vec![],
            root_dir: None,
        },
        PluginDescriptor {
            id: "system-logs".into(),
            name: "系统日志".into(),
            version: "0.4.0".into(),
            description: "SQLite 审计日志，实时记录 SSH / SFTP / MCP 调用详情".into(),
            builtin: true,
            command: None,
            args: vec![],
            root_dir: None,
        },
    ]
}

/// Official external plugins (`org.` prefix) + user plugins discovered from `~/.hypershell-gpui/plugins/*/plugin.json`
pub fn discover_external_plugins() -> Vec<PluginDescriptor> {
    let mut list = vec![
        PluginDescriptor {
            id: "org.hypershell.host-monitor".into(),
            name: "主机性能监控".into(),
            version: "0.4.0".into(),
            description: "多主机实时 CPU / 内存 / 磁盘 / 负载监控（支持定时刷新）".into(),
            builtin: false,
            command: None,
            args: vec![],
            root_dir: None,
        },
        PluginDescriptor {
            id: "org.hypershell.process-manager".into(),
            name: "进程与端口管理".into(),
            version: "0.4.0".into(),
            description: "远程进程目录查看、端口占用分析、定位与信号终止".into(),
            builtin: false,
            command: None,
            args: vec![],
            root_dir: None,
        },
        PluginDescriptor {
            id: "org.hypershell.docker-manager".into(),
            name: "Docker 管理".into(),
            version: "0.4.0".into(),
            description: "远程 Docker 容器列表查看与启动 / 停止 / 重启管理".into(),
            builtin: false,
            command: None,
            args: vec![],
            root_dir: None,
        },
    ];

    let dir = external_plugins_dir();
    let _ = fs::create_dir_all(&dir);
    if let Ok(rd) = fs::read_dir(&dir) {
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
    }
    list
}

pub fn list_all_plugins() -> Vec<PluginDescriptor> {
    let mut all = builtin_plugins();
    all.extend(discover_external_plugins());
    all
}

/// Scaffold a runnable external plugin template under `~/.hypershell-gpui/plugins/org.hypershell.<slug>/`
pub fn scaffold_external_plugin(slug: &str) -> Result<PathBuf> {
    let clean: String = slug
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || *c == '-' || *c == '_')
        .collect();
    let suffix = if clean.is_empty() { "hello" } else { &clean };
    let plugin_id = format!("org.hypershell.{suffix}");
    let plugin_dir = external_plugins_dir().join(&plugin_id);
    fs::create_dir_all(&plugin_dir)?;

    let (cmd, args) = if cfg!(windows) {
        (
            "pwsh.exe".to_string(),
            vec![
                "-NoLogo".into(),
                "-NoProfile".into(),
                "-Command".into(),
                format!("Write-Output 'Hello from external plugin {plugin_id}!'"),
            ],
        )
    } else {
        (
            "/bin/sh".to_string(),
            vec![
                "-c".into(),
                format!("echo 'Hello from external plugin {plugin_id}!'"),
            ],
        )
    };

    let manifest = PluginDescriptor {
        id: plugin_id.clone(),
        name: format!("自定义插件 ({suffix})"),
        version: "0.1.0".into(),
        description: "通过「新建插件模板」自动生成的外置插件，可直接修改 plugin.json 自定义命令。".into(),
        builtin: false,
        command: Some(cmd),
        args,
        root_dir: None,
    };
    let manifest_path = plugin_dir.join("plugin.json");
    fs::write(&manifest_path, serde_json::to_string_pretty(&manifest)?)?;
    Ok(plugin_dir)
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
