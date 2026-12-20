# 架构与代码地图

HyperShell 采用标准 Cargo Workspace 分层结构，将核心领域模型、存储、终端、SSH/SFTP、MCP、插件系统与 GPUI 界面解耦。

## Workspace 目录总览

```text
HyperShell/
├── apps/
│   └── hypershell/               # 桌面可执行入口（CLI 参数、窗口启动、图标资源）
├── crates/
│   ├── core/                     # AppSettings / SftpSettings / McpSettings、主题、i18n
│   ├── storage/                  # SQLite 持久化（hosts、connection_history、host_properties、logs）
│   ├── terminal/                 # portable-pty 本地终端探测与 alacritty_terminal 渲染视图
│   ├── ssh/                      # russh SSH 会话、SFTP 持久连接池、断点续传、主机属性采集、隧道
│   ├── mcp/                      # Axum 原生 HTTP MCP 服务（Bearer 鉴权）
│   ├── plugin-api/               # 插件描述结构与扩展接口
│   ├── plugins/                  # 内置插件注册与外置 .hsplugin 扫描/打包/安装/卸载
│   └── ui/                       # GPUI 主工作区、SFTP 面板、模态弹窗、侧边栏、全局日志、Toast
├── plugins/
│   ├── builtin/                  # sftp、tunnels、mcp
│   └── external/                 # host-monitor、process-manager、docker-manager
└── wiki/                         # VitePress 中英文文档站
```

## 核心子系统设计

### 1. GPUI 工作区与分屏（`crates/ui/src/workspace.rs`）
- 维护多标签页（`WorkspaceTab`）与递归分屏树（`SplitNode`），支持标签跨窗格拖拽与任意方向拆分。
- 所有模态弹窗由 `ActiveModal` 统一管理并在 `crates/ui/src/modals.rs` 中渲染；通知卡片由 `crates/ui/src/toast.rs` 统一呈现。

### 2. SSH 与 SFTP 持久连接池（`crates/ssh/src/sftp.rs`）
- 按主机维护可复用的 SFTP 会话池，显著降低高频浏览目录与文件传输的握手延迟。
- 通过 `is_sftp_protocol_error` 严格区分协议错误（如 `Permission denied`、`No such file`）与底层连接断开，协议错误不会误驱逐健康连接。

### 3. SFTP 统一传输与冲突决策（`crates/ui/src/sftp_ops.rs`、`sftp_panel.rs`）
- `SftpTransferDirection` 统一涵盖 `Upload`、`Download`、`LocalCopy`、`LocalMove`、`RemoteCopy`、`RemoteMove`。
- 所有传输/复制/移动均经过 `sftp_queue_transfers` 检测同名冲突，命中冲突时弹出统一决策弹窗，执行时复用居中可折叠的传输进度弹窗，并在完成后自动聚焦目标窗格、定位目标目录并选中结果文件。
- 所有 SFTP 操作日志同步写入 `HyperShellWorkspace::global_sftp_logs` 与 SQLite 全局日志，可在全局「系统日志」页跨 SFTP 标签页生命周期执行撤销。

### 4. 原生 MCP 服务（`crates/mcp/src/lib.rs`）
- 基于 Axum 提供 `/mcp` HTTP 接口与 Bearer Token 鉴权，支持按权限开关暴露主机列表、远程命令、本地终端与 SFTP 文件工具。
