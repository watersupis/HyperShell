# HyperShell Native (Rust + GPUI)

Native cross-platform terminal, SSH, SFTP, Ops Center, and MCP Server built in pure Rust on open-source crates.

## Crate Architecture (7-Crate Cargo Workspace)

| Crate | Purpose | Open-Source Crates |
|---|---|---|
| `crates/core` | Settings, 7 themes (1:1 Electron palette), zh-CN/en i18n | `serde`, `serde_json`, `dirs` |
| `crates/storage` | Local SQLite persistence (`~/.hypershell-gpui/hypershell.db`, WAL mode) for hosts, settings, tunnels, system logs & connection history | `rusqlite (bundled)`, `chrono`, `uuid` |
| `crates/terminal` | Native GPUI terminal (`NativeTerminalView`), scrollback, selection/clipboard, Nerd Font + CJK fallback, local PTY & WSL distro enumeration | `alacritty_terminal`, `portable-pty`, `arboard`, `flume` |
| `crates/ssh` | Interactive SSH shell, remote command exec, SFTP file ops, local port forwarding (`direct-tcpip`), Host Monitor / Process / Port / Docker ops | `russh (ring)`, `russh-sftp`, `tokio` |
| `crates/mcp` | Native Streamable HTTP JSON-RPC 2.0 MCP Server (`/mcp`, `/health`) with Bearer auth and SQLite audit logging | `axum`, `tokio`, `serde_json` |
| `crates/ui` | Frameless GPUI Workbench UI: Custom Title Bar, Activity Bar, Sidebar, Tabs, Split Pane, SFTP, Monitor, Ops Center, Logs, Host CRUD, Settings, Quick Search | `gpui 0.2.2`, embedded Lucide SVGs |
| `apps/hypershell-gpui` | Desktop GUI binary + `--mcp-only` headless daemon CLI | `clap`, `gpui` |

## Run

```bash
# GUI mode (auto-starts embedded MCP server on http://127.0.0.1:17891/mcp)
cargo run --workspace --bin hypershell-gpui

# Headless MCP-only mode (no GUI window, ~27MB debug / ~10MB release)
cargo run --workspace --bin hypershell-gpui -- --mcp-only --mcp-port 17891
```
