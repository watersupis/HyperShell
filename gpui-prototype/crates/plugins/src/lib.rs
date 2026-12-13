use anyhow::Result;
use hypershell_core::config_dir;
pub use hypershell_plugin_api::{HyperShellPlugin, PluginCategory, PluginDescriptor};
pub use hypershell_plugin_docker_manager as docker_manager;
pub use hypershell_plugin_host_monitor as host_monitor;
pub use hypershell_plugin_mcp as mcp;
pub use hypershell_plugin_process_manager as process_manager;
pub use hypershell_plugin_sftp as sftp;
pub use hypershell_plugin_tunnels as tunnels;
use std::fs;
use std::path::PathBuf;
use std::process::Command;

#[cfg(windows)]
use std::os::windows::process::CommandExt;

#[cfg(windows)]
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

pub fn external_plugins_dir() -> PathBuf {
    config_dir().join("plugins")
}

/// Core + built-in plugin crates registered via `HyperShellPlugin` trait.
pub fn builtin_plugins() -> Vec<PluginDescriptor> {
    let crate_plugins: Vec<Box<dyn HyperShellPlugin>> = vec![
        Box::new(sftp::SftpPlugin),
        Box::new(tunnels::TunnelsPlugin),
        Box::new(mcp::McpPlugin),
    ];

    let mut list = vec![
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
            id: "system-logs".into(),
            name: "系统日志".into(),
            version: "0.4.0".into(),
            description: "SQLite 审计日志，实时记录 SSH / SFTP / MCP 调用详情".into(),
            builtin: true,
            command: None,
            args: vec![],
            root_dir: None,
        },
    ];

    for p in crate_plugins {
        list.push(p.descriptor());
    }
    list
}

/// External plugin crates (`org.*`) + dynamically discovered user plugins in `~/.hypershell-gpui/plugins/*/plugin.json`.
pub fn discover_external_plugins() -> Vec<PluginDescriptor> {
    let official_external: Vec<Box<dyn HyperShellPlugin>> = vec![
        Box::new(host_monitor::HostMonitorPlugin),
        Box::new(process_manager::ProcessManagerPlugin),
        Box::new(docker_manager::DockerManagerPlugin),
    ];

    let mut list: Vec<PluginDescriptor> = official_external
        .into_iter()
        .map(|p| p.descriptor())
        .collect();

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

/// Scaffold a runnable external plugin template under `~/.hypershell-gpui/plugins/org.hypershell.<slug>/`.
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
        description: "通过「新建外置插件模板」自动生成，可直接修改 plugin.json 自定义命令。".into(),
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
