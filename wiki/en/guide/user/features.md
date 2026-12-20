# Features and Plugins

HyperShell v0.4.0 is built natively with **Rust + GPUI**, combining SSH operations, dual-pane SFTP, local shells, a built-in MCP server, and an extensible plugin system in one GPU-accelerated desktop workbench.

## Core Workbench Features

- **SSH Host Management**: Groups, color markers, reusable tags, key file / password / SSH Agent authentication, ProxyJump, keepalive intervals, environment variables, TCP reachability indicator dots, cached system properties (including uptime & negotiated SSH algorithms), and connection history.
- **Tabs & Recursive Split Panes**: Multi-tab management, arbitrary horizontal/vertical split panes, drag-and-drop reordering, quick search (`Ctrl+K`), saved workspace presets, and session recovery.
- **Local Terminals**: Auto-detects PowerShell 7, Windows PowerShell, CMD, and WSL distros; supports creating/editing custom local profiles (executable, arguments, starting directory, icon, color, environment variables, and Claude Code session toggle).
- **Dual-Pane SFTP File Manager**:
  - Switch between dual-pane (Local + Remote) and remote-only view, with configurable initial local/remote directories and dual-mode breadcrumb/editable address bars.
  - Multi-select drag-and-drop upload/download/move/copy, unified conflict resolution modal (Replace / Skip / Cancel / Decide per file: Replace, Skip, Rename copy), resume & concurrent chunked transfer.
  - Remote archive compress/extract, visual R/W/X chmod modal, and backup-before-delete (archives remote items locally before removal).
  - Dynamic bottom drawer for **Bookmarks** (local/remote split for files and folders), **Operation Logs** (synced with global system logs and undoable), **Sync**, and **Transfers**.
- **Standalone Launch Modes**:
  - `hypershell --sftp-only [--host <name-or-id>]`: Opens only the host sidebar and SFTP tabs.
  - `hypershell --mcp-only`: Runs the native HTTP MCP server headlessly.
- **Native MCP Server**: Built-in HTTP + Bearer token MCP server supporting `127.0.0.1` or WSL/LAN (`0.0.0.0`), dynamic port changes, token reveal/copy/reset, and granular command/file permissions.
- **Quick Command Center & Broadcast**: Categorized command library, personal shortcuts, and multi-tab input broadcasting.

## Plugin Catalog

### Built-in Plugins (`plugins/builtin/`)
- **SFTP File Manager** (`sftp`): Native `russh-sftp` pooled connection and dual-pane browser.
- **SSH Tunnels** (`tunnels`): Local port forwarding profiles and lifecycle control.
- **Native MCP Server** (`mcp`): Exposes hosts, local shell execution, and SFTP tools to AI agents.

### External Plugins (`plugins/external/` & `.hsplugin`)
- **Host Monitor** (`host-monitor`): Real-time CPU, memory, disk, and network metrics.
- **Process & Port Manager** (`process-manager`): Remote processes, listening ports, CWD inspection, and process termination.
- **Docker Manager** (`docker-manager`): Inspect and control remote Docker containers.
- Supports scaffolding external plugin templates, packaging `.hsplugin` archives, and installing/uninstalling plugins directly from the UI.
