use anyhow::{Context, Result};
use parking_lot::Mutex;
use portable_pty::{Child, CommandBuilder, MasterPty, PtySize, native_pty_system};
use std::io::{Read, Write};
use std::path::Path;
use std::process::Command;
use std::sync::Arc;

#[cfg(windows)]
use std::os::windows::process::CommandExt;

#[cfg(windows)]
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

#[derive(Debug, Clone)]
pub struct LocalShellProfile {
    pub id: String,
    pub label: String,
    pub program: String,
    pub args: Vec<String>,
}

pub struct PtyStreams {
    pub writer: Box<dyn Write + Send>,
    pub reader: Box<dyn Read + Send>,
    pub master: Arc<Mutex<Box<dyn MasterPty + Send>>>,
    pub child: Box<dyn Child + Send + Sync>,
}

fn hidden_command(program: &str) -> Command {
    let mut cmd = Command::new(program);
    #[cfg(windows)]
    cmd.creation_flags(CREATE_NO_WINDOW);
    cmd
}

fn command_exists(program: &str) -> bool {
    let probe = if cfg!(windows) { "where" } else { "which" };
    hidden_command(probe)
        .arg(program)
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .status()
        .map(|s| s.success())
        .unwrap_or(false)
}

/// `wsl.exe -l -q` writes UTF-16LE on Windows; decode cleanly and strip BOM / NULs.
fn parse_wsl_distros(stdout: &[u8]) -> Vec<String> {
    let text = if stdout.len() >= 2 && stdout.iter().skip(1).step_by(2).take(8).any(|&b| b == 0) {
        let u16s: Vec<u16> = stdout
            .chunks_exact(2)
            .map(|c| u16::from_le_bytes([c[0], c[1]]))
            .collect();
        String::from_utf16_lossy(&u16s)
    } else {
        String::from_utf8_lossy(stdout).into_owned()
    };

    text.lines()
        .map(|line| line.trim_matches(|c: char| c == '\u{feff}' || c == '\0' || c.is_whitespace()))
        .filter(|line| !line.is_empty())
        .filter(|line| {
            let lower = line.to_ascii_lowercase();
            lower != "docker-desktop" && lower != "docker-desktop-data"
        })
        .map(|s| s.to_string())
        .collect()
}

fn detect_wsl_distros() -> Vec<String> {
    let output = hidden_command("wsl.exe")
        .args(["-l", "-q"])
        .output();
    match output {
        Ok(out) if out.status.success() => parse_wsl_distros(&out.stdout),
        _ => Vec::new(),
    }
}

pub fn detect_local_shells() -> Vec<LocalShellProfile> {
    let mut shells = Vec::new();
    if cfg!(windows) {
        if command_exists("pwsh.exe") {
            shells.push(LocalShellProfile {
                id: "pwsh".into(),
                label: "PowerShell 7".into(),
                program: "pwsh.exe".into(),
                args: vec!["-NoLogo".into()],
            });
        }
        if command_exists("powershell.exe") {
            shells.push(LocalShellProfile {
                id: "powershell".into(),
                label: "Windows PowerShell".into(),
                program: "powershell.exe".into(),
                args: vec!["-NoLogo".into()],
            });
        }
        if command_exists("cmd.exe") {
            shells.push(LocalShellProfile {
                id: "cmd".into(),
                label: "Command Prompt".into(),
                program: "cmd.exe".into(),
                args: vec![],
            });
        }
        let program_files = std::env::var("ProgramFiles").unwrap_or_else(|_| r"C:\Program Files".into());
        let git_bash = format!(r"{program_files}\Git\bin\bash.exe");
        if Path::new(&git_bash).exists() {
            shells.push(LocalShellProfile {
                id: "git-bash".into(),
                label: "Git Bash".into(),
                program: git_bash,
                args: vec!["--login".into()],
            });
        }
        if command_exists("wsl.exe") {
            let distros = detect_wsl_distros();
            if distros.is_empty() {
                shells.push(LocalShellProfile {
                    id: "wsl".into(),
                    label: "WSL".into(),
                    program: "wsl.exe".into(),
                    args: vec![],
                });
            } else {
                for distro in distros {
                    shells.push(LocalShellProfile {
                        id: format!("wsl:{distro}"),
                        label: format!("{distro} (WSL)"),
                        program: "wsl.exe".into(),
                        args: vec!["-d".into(), distro],
                    });
                }
            }
        }
    } else {
        if command_exists("zsh") {
            shells.push(LocalShellProfile {
                id: "zsh".into(),
                label: "Zsh".into(),
                program: "zsh".into(),
                args: vec![],
            });
        }
        if command_exists("bash") {
            shells.push(LocalShellProfile {
                id: "bash".into(),
                label: "Bash".into(),
                program: "bash".into(),
                args: vec![],
            });
        }
        shells.push(LocalShellProfile {
            id: "sh".into(),
            label: "POSIX sh".into(),
            program: "/bin/sh".into(),
            args: vec![],
        });
    }
    shells
}

pub fn spawn_local_pty(profile: &LocalShellProfile, cols: u16, rows: u16) -> Result<PtyStreams> {
    let pty_system = native_pty_system();
    let pair = pty_system
        .openpty(PtySize {
            rows,
            cols,
            pixel_width: 0,
            pixel_height: 0,
        })
        .context("Failed to open local PTY")?;

    let mut cmd = CommandBuilder::new(&profile.program);
    for arg in &profile.args {
        cmd.arg(arg);
    }
    if !profile.id.starts_with("wsl") {
        if let Some(home) = dirs::home_dir() {
            cmd.cwd(home);
        }
    }
    cmd.env("TERM", "xterm-256color");
    cmd.env("COLORTERM", "truecolor");
    cmd.env("TERM_PROGRAM", "HyperShell");
    cmd.env("WT_SESSION", "hypershell-gpui");
    cmd.env_remove("NO_COLOR");

    let child = pair
        .slave
        .spawn_command(cmd)
        .with_context(|| format!("Failed to spawn {}", profile.program))?;
    drop(pair.slave);

    let reader = pair
        .master
        .try_clone_reader()
        .context("Failed to clone PTY reader")?;
    let writer = pair
        .master
        .take_writer()
        .context("Failed to take PTY writer")?;
    let master = Arc::new(Mutex::new(pair.master));

    Ok(PtyStreams {
        writer,
        reader,
        master,
        child,
    })
}
