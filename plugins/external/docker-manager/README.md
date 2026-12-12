# Docker Manager (`org.hypershell.docker-manager`)

Standalone HyperShell external plugin for inspecting and managing remote Docker containers, images, volumes, networks, and Compose projects over connected SSH sessions.

## Build & Package

```powershell
pnpm plugin:pack -- plugins/external/docker-manager
# or package all changed external plugins:
pnpm plugin:pack:all
```

Install `plugins/.packages/org.hypershell.docker-manager-<version>.hspkg` in **Settings > Plugins**.

---

# Docker 管理（`org.hypershell.docker-manager`）

独立的 HyperShell 外置插件，用于在已连接的 SSH 主机上查看与管理 Docker 容器、镜像、卷、网络及 Compose 项目。
