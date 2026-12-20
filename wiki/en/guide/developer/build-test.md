# Build, Test, and Package

## Local Development Checks

```powershell
# Type check workspace
cargo check --workspace

# Run unit tests
cargo test --workspace

# Debug build
cargo build --workspace
```

## Release Builds

```powershell
cargo build --release --bin hypershell
```

Artifacts:
- Windows: `target/release/hypershell.exe` (embedded app icon, console window hidden)
- macOS / Linux: `target/release/hypershell`

## CI & Release Workflows (GitHub Actions)

| Workflow | Trigger | Description |
| --- | --- | --- |
| `pr-gates.yml` | Pull Request / Merge Group | Runs `cargo check --workspace` and `cargo test --workspace` on Windows, Ubuntu, and macOS |
| `windows-release.yml` | `v*` tag / manual dispatch | Builds Windows release binary and uploads `hypershell-<ver>-win-x64.zip` |
| `macos-release.yml` | `v*` tag / manual dispatch | Builds macOS release binary and uploads `hypershell-<ver>-macos.tar.gz` |
| `linux-release.yml` | `v*` tag / manual dispatch | Installs Linux GUI dependencies, builds release binary, and uploads `hypershell-<ver>-linux-x64.tar.gz` |
| `wiki-pages.yml` | `main` push to `wiki/**` | Builds and deploys the VitePress site via `npx vitepress build wiki` |
