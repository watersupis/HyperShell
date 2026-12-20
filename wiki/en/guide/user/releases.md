# Release Notes

## v0.4.0 — Native Rust + GPUI Rewrite

HyperShell v0.4.0 rewrites the desktop workbench in native **Rust + GPUI** and promotes the Rust workspace to the repository root:

- **Native GPU UI & Terminal Stack**: Built on `gpui`, `alacritty_terminal`, `portable-pty`, `russh`, and `russh-sftp` with no Electron/Chromium runtime overhead.
- **Full Dual-Pane SFTP**: Pooled SFTP sessions, resume & concurrent chunked transfers, unified conflict resolution modal (including same-pane copy/move), remote compress/extract, backup-before-delete, compact bookmarks, and global undoable operation logs.
- **Standalone Launch Modes**: `--sftp-only` for a dedicated SFTP window and `--mcp-only` for a headless MCP server.
- **Upgraded Forms & Settings**: Redesigned host editor (SSH keys, auth method, tags, env vars, ProxyJump, keepalive, tmux), custom local shell profile editor, MCP settings panel, and SFTP initial directories.
- **Plugin System**: Built-in plugins (SFTP, tunnels, MCP) and external `.hsplugin` scaffolding, packaging, and installation.

> **Legacy Archive**: The final Electron / TypeScript release (`v0.3.3`) is archived on branch `legacy/electron` and tag `v0.3.3-electron-archive`.

## v0.3.x and Earlier

See `CHANGELOG.md` in the repository root or [GitHub Releases](https://github.com/watersupis/HyperShell/releases).
