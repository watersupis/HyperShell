# 版本更新记录

## v0.4.0 — 原生 Rust + GPUI 架构重构

HyperShell v0.4.0 将桌面端全面重构为 **Rust + GPUI** 原生工作台，大幅降低内存占用与启动延迟，并将 Rust Workspace 正式提升为仓库主线：

- **原生渲染与终端引擎**：采用 `gpui` + `alacritty_terminal` + `portable-pty` + `russh` + `russh-sftp`，无需 Electron / Chromium 运行时。
- **完整双栏 SFTP**：支持持久连接池、断点续传、并发分块传输、统一冲突决策弹窗（含同端复制/移动冲突）、远程压缩/解压、删除前备份、紧凑自适应书签栏与全局可撤销操作日志。
- **独立运行模式**：新增 `--sftp-only` 独立 SFTP 窗口与 `--mcp-only` 无头 MCP 服务模式。
- **全面对齐交互弹窗**：重构主机新增/编辑（SSH 密钥、Method、Tags、环境变量、ProxyJump、保活与 tmux 选项）、本地终端新建/编辑、MCP 服务设置及 SFTP 初始目录配置。
- **插件体系**：内置插件（SFTP / 隧道 / MCP）与外置 `.hsplugin` 插件模板、打包与安装卸载管理。

> **旧版归档**：原 Electron / TypeScript 最终版本（v0.3.3）已完整保留在 Git 分支 `legacy/electron` 与标签 `v0.3.3-electron-archive`。

## v0.3.x 及更早版本

完整的历史变更记录请参阅仓库根目录的 `CHANGELOG.md` 或查看 [GitHub Releases](https://github.com/watersupis/HyperShell/releases)。
