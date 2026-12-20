# 构建、测试与打包

## 日常开发验证

```powershell
# 快速类型检查
cargo check --workspace

# 运行全部单元测试
cargo test --workspace

# 调试构建整个工作区
cargo build --workspace
```

## Release 发布构建

```powershell
cargo build --release --bin hypershell
```

编译产物位于：
- Windows：`target/release/hypershell.exe`（已嵌入应用图标并隐藏控制台黑窗）
- macOS / Linux：`target/release/hypershell`

## CI 与自动发布（GitHub Actions）

仓库 `.github/workflows/` 包含以下自动化流程：

| Workflow | 触发条件 | 说明 |
| --- | --- | --- |
| `pr-gates.yml` | Pull Request / Merge Group | 在 Windows、Ubuntu、macOS 上执行 `cargo check --workspace` 与 `cargo test --workspace` |
| `windows-release.yml` | `v*` 标签或手动触发 | 构建 Windows Release 二进制并打包 `hypershell-<ver>-win-x64.zip` 上传至 GitHub Release |
| `macos-release.yml` | `v*` 标签或手动触发 | 构建 macOS Release 二进制并打包 `hypershell-<ver>-macos.tar.gz` |
| `linux-release.yml` | `v*` 标签或手动触发 | 安装系统图形依赖后构建 Linux Release 并打包 `hypershell-<ver>-linux-x64.tar.gz` |
| `wiki-pages.yml` | `main` 分支 `wiki/**` 变更 | 使用 `npx vitepress build wiki` 构建并发布到 GitHub Pages |
