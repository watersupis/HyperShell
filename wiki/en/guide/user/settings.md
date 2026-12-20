# Settings and Data

## Data Directory Layout

HyperShell (Rust + GPUI) stores configuration and persistent state under `~/.hypershell-gpui/`:

| File / Directory | Purpose |
| --- | --- |
| `~/.hypershell-gpui/hypershell.db` | SQLite database: SSH host entries, connection history, cached host system properties, and global system logs |
| `~/.hypershell-gpui/settings.json` | Global `AppSettings` (theme, terminal font, SFTP settings, MCP settings, `host_extras`, `custom_local_profiles`) |
| `~/.hypershell-gpui/sftp_bookmarks.json` | Local and remote SFTP bookmarks |
| `~/.hypershell-gpui/workspaces.json` | Saved multi-session workspace presets |
| `~/.hypershell-gpui/plugins/` | User-installed external `.hsplugin` packages |
| `~/.hypershell/backups/` | Default local backup directory for SFTP backup-before-delete (configurable in SFTP settings) |

## Key Settings

### SFTP Settings
- **Initial Directories**: Configure default local and remote directories automatically opened when launching a new dual-pane SFTP tab (leave empty for default home / `/`).
- **File Browser**: Multi-tab per host toggle, show hidden files, and connection pool keepalive interval.
- **Transfers**: Max concurrent transfers (1–4), resume support, chunk size, and auto-hide completed transfer popups.
- **Backup Directory**: Local path where remote items are archived before deletion.
- **File Type Mappings**: Customizable bilingual (Chinese / English) file type labels by extension.

### MCP Settings
- **Enable Local MCP Server**: Start/stop the native HTTP MCP server; top status card shows live state and bound address.
- **Allow WSL / LAN Access (`0.0.0.0`)**: Bind to `0.0.0.0` (Bearer token required) so WSL2 and LAN CLIs can connect directly.
- **Port & Access Token**: Customize port (`1024–65535`) with instant server restart; reveal, copy, or reset the access token.
- **Permissions**: Independently toggle remote command execution (`exec_command`), local shell execution, remote file read/download, and remote file write/upload.
