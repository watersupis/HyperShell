# HyperShell 技术上下文（CONTEXT）

本文档记录 HyperShell（Rust + GPUI v0.4.0）的核心领域概念、模块边界与关键设计决策。

## 1. 核心架构与 Crate 分层

| 模块 | 职责 |
| --- | --- |
| `apps/hypershell` | 桌面入口、CLI 参数解析（`--sftp-only` / `--mcp-only` / `--host`）、Windows 图标嵌入 |
| `crates/core` | `AppSettings`、`SftpSettings`、`McpSettings`、`SshHostEntry`、`HostExtraConfig`、`CustomLocalProfile`、主题系统、中英文 i18n |
| `crates/storage` | SQLite 封装（主机 CRUD、连接历史、主机系统属性 JSON 缓存、系统日志） |
| `crates/terminal` | `portable-pty` 本地终端探测（PowerShell 7 / Windows PowerShell / CMD / WSL）与 `alacritty_terminal` 终端渲染 |
| `crates/ssh` | `russh` + `russh-sftp` 原生 SSH 会话、持久 SFTP 连接池、断点续传分块读写、远程归档/备份、SSH 隧道与主机属性采集 |
| `crates/mcp` | Axum 原生 HTTP MCP 服务（Bearer Token 鉴权，支持本机 `127.0.0.1` 或 WSL/LAN `0.0.0.0`） |
| `crates/plugin-api` / `crates/plugins` | 内置与外置 `.hsplugin` 插件发现、元数据解析、打包、安装与卸载 |
| `crates/ui` | GPUI 主工作区、多标签与任意分屏树、双栏 SFTP 面板、模态弹窗、右侧运维侧边栏、全局日志与 Toast 通知 |

## 2. 关键领域机制

### 主机配置与扩展属性
- 基础连接字段（`id`、`name`、`hostname`、`port`、`username`、`group_name`、`color`、`password`、`identity_file`、`passphrase`）存储在 SQLite `hosts` 表中。
- 高级字段（`auth_method`、`tags`、`env_vars`、`proxy_jump`、`keepalive_secs`、`auto_reconnect`、`detect_tmux`、`show_running_cmd`）以 `host_id` 为键保存在 `settings.json` 的 `host_extras` 中，保证无需破坏性 SQLite schema 迁移即可向后兼容。
- 主机系统属性（OS、内核、CPU、内存、磁盘、运行时间、SSH 协商算法）在 SSH 连接时自动采集并缓存在 SQLite，查看属性时优先秒开缓存。

### SFTP 持久连接池与统一传输/冲突管线
- **连接池保护**：`crates/ssh/src/sftp.rs` 通过 `is_sftp_protocol_error` 区分协议错误与网络断连，避免因权限不足或目标不存在导致健康连接被错误驱逐。
- **统一传输方向（`SftpTransferDirection`）**：`Upload`、`Download`、`LocalCopy`、`LocalMove`、`RemoteCopy`、`RemoteMove` 全部经过 `sftp_queue_transfers` 进行冲突检测（含远程子目录异步列举），命中同名冲突时弹出统一决策面板（替换 / 跳过 / 取消 / 让我决定：逐项替换、跳过、重命名副本）。
- **跨窗格剪贴板规则**：本地与远程之间禁止剪切，仅允许复制粘贴（自动转为上传/下载）；同端支持批量复制、移动及远程覆盖替换。
- **删除前备份**：支持将待删远程项先打包下载至本地备份目录（默认 `~/.hypershell/backups`）再删除，并生成可撤销记录。

### 全局操作日志与撤销（Global SFTP Undo）
- SFTP 操作日志（重命名、移动、新建目录、备份删除等）不仅展示在 SFTP 底部抽屉，还会同步写入全局系统日志（`source = "sftp"`）和 SQLite。
- 关闭 SFTP 标签页后，内存中的可撤销元数据（`global_sftp_logs`）仍保留在 `HyperShellWorkspace` 中，可在左侧「系统日志」页面直接点击「撤销」执行本地或远程恢复（完整重启应用后历史日志仍保留展示，但不保留过期的撤销动作）。

### 启动模式与原生 MCP 服务
- **完整模式**：`hypershell` 启动完整工作台并按配置在后台拉起原生 MCP 服务。
- **独立 SFTP 模式**：`hypershell --sftp-only [--host <名称或ID>]` 仅显示左侧主机列表与 SFTP 标签页。
- **无头 MCP 模式**：`hypershell --mcp-only` 不打开 GUI 窗口，仅运行 HTTP MCP 服务供外部 AI Agent 连接。

## 3. 历史版本说明

- Electron / TypeScript 最终版本（v0.3.3）已完整归档于分支 `legacy/electron` 与标签 `v0.3.3-electron-archive`。
