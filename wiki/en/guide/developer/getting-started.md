# Environment and Startup

HyperShell v0.4.0 is a pure Rust Cargo workspace and no longer requires Node.js, pnpm, or Electron.

## Requirements

- **Rust Toolchain**: Stable Rust supporting Edition 2024 (install via [rustup](https://rustup.rs/)).
- **Windows**: Visual Studio Build Tools 2022 with the "Desktop development with C++" workload.
- **Linux**: X11 / Wayland / Vulkan and font development libraries:
  ```bash
  sudo apt-get update
  sudo apt-get install -y libxcb-shape0-dev libxcb-xfixes0-dev libxkbcommon-dev libxkbcommon-x11-dev libfontconfig1-dev libvulkan-dev pkg-config
  ```
- **macOS**: Xcode Command Line Tools (`xcode-select --install`).

## Clone and Run

```powershell
git clone https://github.com/watersupis/HyperShell.git
cd HyperShell

# Run full desktop workbench
cargo run --bin hypershell
```

## Standalone Launch Modes

```powershell
# Launch standalone SFTP window
cargo run --bin hypershell -- --sftp-only

# Launch standalone SFTP window for a specific host
cargo run --bin hypershell -- --sftp-only --host <name-or-id>

# Run headless native MCP server
cargo run --bin hypershell -- --mcp-only
```

## Preview Wiki Locally

```bash
npx --yes vitepress@1.6.3 dev wiki
```
