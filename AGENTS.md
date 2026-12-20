# AGENTS.md — HyperShell (Rust + GPUI)

本文件为 HyperShell 仓库的项目级开发指引，适用于所有在本仓库工作的开发者与 AI Agent。

## 项目概览

HyperShell 是基于 **Rust + GPUI** 构建的原生桌面 SSH 运维工作台，集成多标签/分屏终端、双栏 SFTP 文件管理器、原生 HTTP MCP 服务、运维监控（主机性能 / 进程 / 端口 / Docker）与内置/外置 `.hsplugin` 插件系统。

> 旧版 Electron / TypeScript（v0.3.3）已归档于 `legacy/electron` 分支及 `v0.3.3-electron-archive` 标签，本分支及主线仅维护 Rust + GPUI 实现。

## 仓库目录结构

```text
apps/hypershell/          # 桌面可执行程序入口（main.rs / build.rs / icon.ico）
crates/core/              # 配置（AppSettings / SftpSettings / McpSettings）、主题、i18n
crates/storage/           # SQLite 持久化（hosts、system_logs、host_properties）
crates/terminal/          # portable-pty 与 alacritty_terminal 终端封装
crates/ssh/               # russh SSH 会话、SFTP 连接池、主机属性采集、端口转发
crates/mcp/               # Axum 原生 HTTP MCP 服务（Bearer Token 鉴权）
crates/plugin-api/        # 插件描述与接口定义
crates/plugins/           # 内置与外置 .hsplugin 插件加载、打包与安装
crates/ui/                # GPUI 工作区、SFTP 面板、模态弹窗、侧边栏、全局日志、Toast
plugins/builtin/          # 内置插件（sftp、tunnels、mcp）
plugins/external/         # 外置插件示例（host-monitor、process-manager、docker-manager）
wiki/                     # 中英文 VitePress 文档站
```

## 常用构建与运行命令

```powershell
# 类型与编译检查
cargo check --workspace

# 运行单元测试
cargo test --workspace

# 完整调试构建
cargo build --workspace

# 运行完整桌面端
cargo run --bin hypershell

# 独立 SFTP 模式
cargo run --bin hypershell -- --sftp-only

# 无头 MCP 服务模式
cargo run --bin hypershell -- --mcp-only

# Release 发布构建
cargo build --release --bin hypershell
```

## 运行时数据目录（务必保持向后兼容）

用户数据默认存放在 `~/.hypershell-gpui/`（为兼容已存量用户配置，暂不随意改名）：
- `hypershell.db`：SQLite 数据库（主机列表、连接历史、主机系统属性缓存、系统日志）
- `settings.json`：`AppSettings`（含 `sftp`、`mcp`、`host_extras`、`custom_local_profiles` 等，新增字段必须加 `#[serde(default)]`）
- `sftp_bookmarks.json`：SFTP 本地/远程收藏书签
- `workspaces.json`：已保存的工作区预设
- `plugins/`：用户安装的外置 `.hsplugin` 插件目录

## 工程约定与注意事项

1. **主题字段**：`AppTheme` 使用 `bg_canvas`、`bg_surface`、`bg_sidebar`、`bg_hover`、`bg_active`、`border`、`accent`、`text_primary`、`text_secondary`、`text_muted`、`success`、`warning`、`danger`（不存在 `bg_input`）。
2. **SFTP 连接池错误处理**：在 `crates/ssh/src/sftp.rs` 中，SFTP 协议层错误（如 `Permission denied`、`No such file`、`Failure`）不得驱逐底层 SSH/SFTP 连接池会话；仅传输/连接中断才重建连接。
3. **SFTP 传输与冲突管线**：上传、下载、本地复制/移动、远程复制/移动统一走 `SftpTransferDirection` + `sftp_queue_transfers` 管线，复用冲突决策弹窗与传输进度弹窗；跨窗格禁止剪切，仅允许复制粘贴（上传/下载）。
4. **Windows 无黑窗**：`apps/hypershell/src/main.rs` 启用 `#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]`（或按需隐藏控制台），调用子进程时注意 `CREATE_NO_WINDOW`。
5. **编码与 Git 纪律**：新增/修改文件统一使用 UTF-8 无 BOM；未经用户明确要求，不自动执行 `git commit`、`git push` 或修改远程分支；操作本地进程时避免误杀当前正在提供 MCP 服务的 `hypershell` 进程。
