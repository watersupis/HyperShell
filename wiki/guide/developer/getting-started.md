# 环境搭建与启动

HyperShell v0.4.0 为纯 Rust Workspace 项目，不再依赖 Node.js、pnpm 或 Electron。

## 环境要求

- **Rust 工具链**：Stable（支持 Edition 2024，建议通过 [rustup](https://rustup.rs/) 安装最新稳定版）。
- **Windows**：Visual Studio Build Tools 2022（勾选「使用 C++ 的桌面开发」与 Windows SDK）。
- **Linux**：需安装 X11 / Wayland / Vulkan 与字体开发库：
  ```bash
  sudo apt-get update
  sudo apt-get install -y libxcb-shape0-dev libxcb-xfixes0-dev libxkbcommon-dev libxkbcommon-x11-dev libfontconfig1-dev libvulkan-dev pkg-config
  ```
- **macOS**：Xcode Command Line Tools（`xcode-select --install`）。

## 克隆并启动

```powershell
git clone https://github.com/watersupis/HyperShell.git
cd HyperShell

# 启动完整桌面工作台
cargo run --bin hypershell
```

## 其他启动模式

```powershell
# 仅启动独立 SFTP 窗口
cargo run --bin hypershell -- --sftp-only

# 指定主机启动独立 SFTP 窗口
cargo run --bin hypershell -- --sftp-only --host <主机名或ID>

# 无头启动原生 MCP 服务
cargo run --bin hypershell -- --mcp-only
```

## 本地预览 Wiki

Wiki 仍使用 VitePress 编写，无需在仓库根目录安装依赖，可直接通过 `npx` 预览：

```bash
npx --yes vitepress@1.6.3 dev wiki
```
