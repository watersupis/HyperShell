<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="assets/logo.svg">
    <source media="(prefers-color-scheme: light)" srcset="assets/logo-light.svg">
    <img alt="HyperShell" src="assets/logo.svg" width="420">
  </picture>
</p>

<p align="center">
  基于原生 Rust + GPUI 构建的桌面 SSH 运维工作台，集成双栏 SFTP、原生 MCP 服务与可扩展插件系统。
</p>

<p align="center">
  <a href="README.md">English</a> ·
  <a href="https://watersupis.github.io/HyperShell/">中文 Wiki</a> ·
  <a href="https://github.com/watersupis/HyperShell/releases">下载</a>
</p>

<p align="center">
  <img alt="Windows x64" src="https://img.shields.io/badge/Windows-x64-0078D4?logo=windows">
  <img alt="macOS" src="https://img.shields.io/badge/macOS-Apple%20Silicon%20%2F%20x64-000000?logo=apple">
  <img alt="Linux x64" src="https://img.shields.io/badge/Linux-x64-FCC624?logo=linux&logoColor=black">
  <img alt="Rust + GPUI" src="https://img.shields.io/badge/Rust-GPUI-dea584?logo=rust">
  <img alt="MIT License" src="https://img.shields.io/badge/License-MIT-green">
</p>

HyperShell 将 SSH 主机、本地终端（PowerShell / CMD / WSL）、双栏 SFTP 文件管理、原生 MCP 服务与运维工具整合在一个轻量、GPU 加速的原生桌面工作台中，基于 **Rust**、**GPUI**、**russh** 与 **alacritty_terminal** 构建。

> **说明**：旧版 Electron / TypeScript 实现（v0.3.3）已归档至 `legacy/electron` 分支与 `v0.3.3-electron-archive` 标签。

## 核心功能

- **SSH 与本地终端**：支持主机分组、标签、私钥/密码/SSH Agent、跳板机（ProxyJump）、环境变量、连通性探测、多标签与任意分屏、快捷搜索（`Ctrl+K`）、自定义本地终端配置及会话恢复。
- **双栏 SFTP 管理器**：支持双栏/仅远程切换、初始目录配置、多选拖拽上传/下载/移动、统一冲突决策弹窗（替换/跳过/重命名副本）、断点续传与并发传输、远程压缩/解压、删除前自动打包备份到本地、书签管理、目录同步，以及与全局系统日志联通的可撤销操作记录。
- **独立启动模式**：支持单独启动 SFTP 窗口（`--sftp-only`）或无头 MCP 服务模式（`--mcp-only`）。
- **原生 MCP 服务**：内置 HTTP + Bearer Token MCP 服务，支持仅本机或 WSL / 局域网（`0.0.0.0`）访问，让 Claude Code、Codex、Antigravity 无需暴露主机 IP 与凭据即可安全操作已保存主机。
- **运维与插件系统**：集成主机性能监控、远程进程/端口/Docker 管理、SSH 隧道、快捷指令中心与命令广播，支持内置插件与 `.hsplugin` 外置插件打包/安装。

## 仓库结构

```text
apps/hypershell-gpui   # 桌面可执行程序入口
crates/core            # 配置、主题与多语言
crates/storage         # SQLite 持久化（主机、日志、属性缓存）
crates/terminal        # PTY 与 alacritty_terminal 终端引擎
crates/ssh             # 原生 russh SSH / SFTP 连接池
crates/mcp             # 原生 Axum HTTP MCP 服务
crates/plugin-api      # 插件描述与接口定义
crates/plugins         # 内置与外置 .hsplugin 插件管理
crates/ui              # GPUI 主工作区、SFTP、弹窗与面板
plugins/builtin        # sftp、tunnels、mcp
plugins/external       # host-monitor、process-manager、docker-manager
```

## 从源码运行

环境要求：Rust（Edition 2024 / stable 工具链）。

```powershell
# 运行完整桌面工作台
cargo run --bin hypershell-gpui

# 单独启动 SFTP 窗口
cargo run --bin hypershell-gpui -- --sftp-only

# 后台无头启动 MCP 服务
cargo run --bin hypershell-gpui -- --mcp-only

# 构建 Release 发布版本
cargo build --release --bin hypershell-gpui
```

## 构建与测试

```powershell
cargo check --workspace
cargo test --workspace
cargo build --workspace
```

## 许可证

HyperShell 使用 [MIT 许可证](LICENSE)发布。
