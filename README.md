<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="assets/logo.svg">
    <source media="(prefers-color-scheme: light)" srcset="assets/logo-light.svg">
    <img alt="HyperShell" src="assets/logo.svg" width="420">
  </picture>
</p>

<p align="center">
  A native Rust + GPUI desktop terminal workbench for SSH operations, dual-pane SFTP, MCP automation, and extensible plugins.
</p>

<p align="center">
  <a href="README_zh.md">简体中文</a> ·
  <a href="https://watersupis.github.io/HyperShell/">Wiki</a> ·
  <a href="https://github.com/watersupis/HyperShell/releases">Download</a>
</p>

<p align="center">
  <img alt="Windows x64" src="https://img.shields.io/badge/Windows-x64-0078D4?logo=windows">
  <img alt="macOS" src="https://img.shields.io/badge/macOS-Apple%20Silicon%20%2F%20x64-000000?logo=apple">
  <img alt="Linux x64" src="https://img.shields.io/badge/Linux-x64-FCC624?logo=linux&logoColor=black">
  <img alt="Rust + GPUI" src="https://img.shields.io/badge/Rust-GPUI-dea584?logo=rust">
  <img alt="MIT License" src="https://img.shields.io/badge/License-MIT-green">
</p>

HyperShell brings SSH hosts, local shells (PowerShell / CMD / WSL), dual-pane SFTP, native MCP server integration, and operational tools into one lightweight GPU-accelerated desktop workbench built with **Rust**, **GPUI**, **russh**, and **alacritty_terminal**.

> **Note**: The legacy Electron/TypeScript version (v0.3.3) is archived at branch `legacy/electron` and tag `v0.3.3-electron-archive`.

## Features

- **SSH & Local Terminals**: Manage SSH hosts (keys, passwords, ProxyJump, tags, env vars, reachability probing) and custom local profiles (PowerShell, CMD, WSL) in tabs or split panes, with quick search (`Ctrl+K`) and session recovery.
- **Dual-Pane SFTP**: Local + remote dual-pane or remote-only view, drag-and-drop upload/download/move, multi-file conflict resolution, resume & concurrent chunked transfer, remote archive compress/extract, backup-before-delete, bookmarks, directory sync, and undoable operation logs synced with global system logs.
- **Standalone Modes**: Launch directly into SFTP-only mode (`--sftp-only`) or headless MCP server mode (`--mcp-only`).
- **Built-in MCP Server**: Expose saved hosts, local shell execution, and SFTP tools to AI agents (Claude Code, Codex, Antigravity) over HTTP + Bearer token without sharing raw credentials.
- **Ops & Plugin System**: Built-in host performance monitor, remote process/port/Docker management, SSH tunnels, quick command center with broadcast, and `.hsplugin` external plugin packaging/installation.

## Workspace Layout

```text
apps/hypershell-gpui   # Desktop executable entry point
crates/core            # Config, themes, i18n
crates/storage         # SQLite persistence (hosts, logs, properties)
crates/terminal        # PTY & alacritty_terminal integration
crates/ssh             # Native russh SSH & SFTP connection pool
crates/mcp             # Native Axum HTTP MCP server
crates/plugin-api      # Plugin descriptor & traits
crates/plugins         # Built-in & external .hsplugin manager
crates/ui              # GPUI workspace, SFTP, modals, panels
plugins/builtin        # sftp, tunnels, mcp
plugins/external       # host-monitor, process-manager, docker-manager
```

## Run from Source

Requirements: Rust (Edition 2024 / stable toolchain).

```powershell
# Run full desktop workbench
cargo run --bin hypershell-gpui

# Run standalone SFTP window
cargo run --bin hypershell-gpui -- --sftp-only

# Run headless MCP server
cargo run --bin hypershell-gpui -- --mcp-only

# Build optimized release binary
cargo build --release --bin hypershell-gpui
```

## Build & Test

```powershell
cargo check --workspace
cargo test --workspace
cargo build --workspace
```

## License

HyperShell is distributed under the [MIT License](LICENSE).
