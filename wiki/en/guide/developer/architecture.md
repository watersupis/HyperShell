# Architecture and Code Map

HyperShell is structured as a modular Cargo workspace separating core domain models, SQLite storage, terminal emulation, SSH/SFTP transports, native MCP serving, plugin management, and GPUI rendering.

## Workspace Layout

```text
HyperShell/
├── apps/
│   └── hypershell/               # Desktop executable entry point (CLI args, window boot, icon)
├── crates/
│   ├── core/                     # AppSettings / SftpSettings / McpSettings, themes, i18n
│   ├── storage/                  # SQLite persistence (hosts, history, properties, logs)
│   ├── terminal/                 # portable-pty shell discovery & alacritty_terminal view
│   ├── ssh/                      # russh SSH sessions, pooled SFTP, resume, host info, tunnels
│   ├── mcp/                      # Axum native HTTP MCP server (Bearer auth)
│   ├── plugin-api/               # Plugin descriptors & extension traits
│   ├── plugins/                  # Built-in & external .hsplugin discovery/packaging/install
│   └── ui/                       # GPUI workspace, SFTP panel, modals, sidebars, logs, toasts
├── plugins/
│   ├── builtin/                  # sftp, tunnels, mcp
│   └── external/                 # host-monitor, process-manager, docker-manager
└── wiki/                         # Bilingual VitePress documentation
```

## Key Subsystems

### 1. GPUI Workspace & Split Tree (`crates/ui/src/workspace.rs`)
- Manages multi-tab sessions (`WorkspaceTab`) and a recursive split pane tree (`SplitNode`), with drag-and-drop tab movement.
- Centralizes modal dialogs under `ActiveModal` (`crates/ui/src/modals.rs`) and notifications under `crates/ui/src/toast.rs`.

### 2. Pooled SSH & SFTP Transport (`crates/ssh/src/sftp.rs`)
- Maintains reusable per-host SFTP sessions to eliminate repeated handshake overhead.
- Uses `is_sftp_protocol_error` to distinguish SFTP protocol errors (`Permission denied`, `No such file`) from transport failures so healthy pooled sessions are never evicted unnecessarily.

### 3. Unified SFTP Transfer & Conflict Pipeline (`crates/ui/src/sftp_ops.rs`, `sftp_panel.rs`)
- `SftpTransferDirection` covers `Upload`, `Download`, `LocalCopy`, `LocalMove`, `RemoteCopy`, and `RemoteMove`.
- All operations flow through `sftp_queue_transfers` for conflict detection, unified conflict resolution, centered collapsible transfer progress, post-completion pane focus & selection, and global undoable operation logging (`global_sftp_logs`).

### 4. Native MCP Server (`crates/mcp/src/lib.rs`)
- Axum HTTP server exposing `/mcp` with Bearer authentication and configurable permissions for hosts, remote execution, local shells, and SFTP operations.
