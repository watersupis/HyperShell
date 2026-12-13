# HyperShell GPUI Prototype (Rust)

Native GPU-accelerated prototype built with:
- `gpui` (`0.2.2`) — native window & layout rendering
- `gpui-terminal` (`0.1.0`) — `alacritty_terminal`-backed VTE terminal view
- `portable-pty` (`0.9`) — local PowerShell / CMD / WSL / Bash / Zsh PTY
- `russh` (`0.66`, pure-Rust crypto) — async SSH2 PTY sessions

## Run

```powershell
cd gpui-prototype
cargo run
```

## SSH Hosts Configuration

On first launch, a template file is created at:

```text
~/.hypershell-gpui/hosts.json
```

Edit it to add your SSH hosts (password or `identity_file`), then click **Reload** in the sidebar.
