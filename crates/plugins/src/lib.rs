use anyhow::{Context, Result};
use hypershell_core::config_dir;
pub use hypershell_plugin_api::{HyperShellPlugin, PluginCategory, PluginDescriptor};
pub use hypershell_plugin_docker_manager as docker_manager;
pub use hypershell_plugin_host_monitor as host_monitor;
pub use hypershell_plugin_mcp as mcp;
pub use hypershell_plugin_process_manager as process_manager;
pub use hypershell_plugin_sftp as sftp;
pub use hypershell_plugin_tunnels as tunnels;
use std::fs;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::process::Command;
use zip::write::SimpleFileOptions;
use zip::{CompressionMethod, ZipArchive, ZipWriter};

#[cfg(windows)]
use std::os::windows::process::CommandExt;

#[cfg(windows)]
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

pub fn external_plugins_dir() -> PathBuf {
    config_dir().join("plugins")
}

pub fn plugin_packages_dir() -> PathBuf {
    config_dir().join("packages")
}

fn validate_plugin_id(id: &str) -> Result<()> {
    if id.is_empty()
        || id.contains("..")
        || id.contains('/')
        || id.contains('\\')
        || !id
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '_'))
    {
        anyhow::bail!("Invalid plugin id: {id}");
    }
    Ok(())
}

fn zip_dir_recursive(
    root: &Path,
    dir: &Path,
    zip: &mut ZipWriter<fs::File>,
    options: SimpleFileOptions,
) -> Result<()> {
    for entry in fs::read_dir(dir)? {
        let entry = entry?;
        let path = entry.path();
        let name = entry.file_name();
        let name_str = name.to_string_lossy();
        if matches!(name_str.as_ref(), "target" | ".git" | "node_modules") {
            continue;
        }
        let rel = path.strip_prefix(root)?;
        let rel_str = rel.to_string_lossy().replace('\\', "/");
        if path.is_dir() {
            zip.add_directory(format!("{rel_str}/"), options)?;
            zip_dir_recursive(root, &path, zip, options)?;
        } else if path.is_file() {
            zip.start_file(rel_str, options)?;
            let mut f = fs::File::open(&path)?;
            let mut buf = Vec::new();
            f.read_to_end(&mut buf)?;
            zip.write_all(&buf)?;
        }
    }
    Ok(())
}

/// Package an external plugin directory (must contain `plugin.json`) into a `.hsplugin` archive.
pub fn package_external_plugin(plugin_dir: &Path, output_path: Option<&Path>) -> Result<PathBuf> {
    let manifest_path = plugin_dir.join("plugin.json");
    let raw = fs::read_to_string(&manifest_path)
        .with_context(|| format!("Missing plugin.json in {}", plugin_dir.display()))?;
    let desc: PluginDescriptor = serde_json::from_str(raw.trim_start_matches('\u{feff}'))
        .with_context(|| format!("Invalid plugin.json in {}", plugin_dir.display()))?;
    validate_plugin_id(&desc.id)?;

    let out_file = match output_path {
        Some(p) => p.to_path_buf(),
        None => {
            let pkg_dir = plugin_packages_dir();
            fs::create_dir_all(&pkg_dir)?;
            pkg_dir.join(format!("{}-{}.hsplugin", desc.id, desc.version))
        }
    };
    if let Some(parent) = out_file.parent() {
        fs::create_dir_all(parent)?;
    }

    let file = fs::File::create(&out_file)?;
    let mut zip = ZipWriter::new(file);
    let options = SimpleFileOptions::default().compression_method(CompressionMethod::Deflated);
    zip_dir_recursive(plugin_dir, plugin_dir, &mut zip, options)?;
    zip.finish()?;
    Ok(out_file)
}

/// Install an external plugin from a `.hsplugin` (or `.zip`) package into `~/.hypershell-gpui/plugins/<id>/`.
pub fn install_external_plugin(package_path: &Path) -> Result<PluginDescriptor> {
    let file = fs::File::open(package_path)
        .with_context(|| format!("Cannot open package {}", package_path.display()))?;
    let mut archive = ZipArchive::new(file)
        .with_context(|| format!("Invalid .hsplugin zip archive: {}", package_path.display()))?;

    let mut manifest_entry_name: Option<String> = None;
    for i in 0..archive.len() {
        let f = archive.by_index(i)?;
        let Some(rel) = f.enclosed_name() else {
            continue;
        };
        if rel.file_name().and_then(|n| n.to_str()) == Some("plugin.json")
            && rel.components().count() <= 2
        {
            manifest_entry_name = Some(f.name().to_string());
            break;
        }
    }
    let manifest_name = manifest_entry_name
        .ok_or_else(|| anyhow::anyhow!("Package does not contain plugin.json"))?;
    let strip_prefix: Option<String> = Path::new(&manifest_name)
        .parent()
        .and_then(|p| p.to_str())
        .filter(|s| !s.is_empty())
        .map(|s| format!("{}/", s.trim_end_matches('/')));

    let mut manifest_raw = String::new();
    archive.by_name(&manifest_name)?.read_to_string(&mut manifest_raw)?;
    let mut desc: PluginDescriptor = serde_json::from_str(manifest_raw.trim_start_matches('\u{feff}'))
        .context("Failed to parse plugin.json inside package")?;
    validate_plugin_id(&desc.id)?;

    let dest_root = external_plugins_dir().join(&desc.id);
    if dest_root.exists() {
        fs::remove_dir_all(&dest_root)?;
    }
    fs::create_dir_all(&dest_root)?;

    for i in 0..archive.len() {
        let mut entry = archive.by_index(i)?;
        let Some(enclosed) = entry.enclosed_name() else {
            continue;
        };
        let norm = enclosed.to_string_lossy().replace('\\', "/");
        let rel_str = match &strip_prefix {
            Some(prefix) => match norm.strip_prefix(prefix) {
                Some(rest) => rest,
                None => continue,
            },
            None => norm.as_str(),
        };
        if rel_str.is_empty() {
            continue;
        }
        let out_path = dest_root.join(rel_str);
        if entry.is_dir() {
            fs::create_dir_all(&out_path)?;
        } else {
            if let Some(parent) = out_path.parent() {
                fs::create_dir_all(parent)?;
            }
            let mut out_file = fs::File::create(&out_path)?;
            std::io::copy(&mut entry, &mut out_file)?;
        }
    }

    desc.builtin = false;
    desc.root_dir = Some(dest_root);
    Ok(desc)
}

/// Uninstall a user-installed external plugin from `~/.hypershell-gpui/plugins/<id>/`.
pub fn uninstall_external_plugin(plugin_id: &str) -> Result<()> {
    validate_plugin_id(plugin_id)?;
    let target = external_plugins_dir().join(plugin_id);
    if !target.exists() {
        anyhow::bail!("External plugin {plugin_id} is not installed in {}", target.display());
    }
    fs::remove_dir_all(&target)?;
    Ok(())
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
                if let Ok(mut desc) =
                    serde_json::from_str::<PluginDescriptor>(raw.trim_start_matches('\u{feff}'))
                {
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
