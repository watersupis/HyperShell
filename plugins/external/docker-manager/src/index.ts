import type { HyperShellPlugin } from "@hypershell/plugin-api";

type View = "containers" | "images" | "volumes" | "networks" | "compose";
type Session = { id: string; hostId: string; hostName: string };

function element<K extends keyof HTMLElementTagNameMap>(tag: K, text?: string): HTMLElementTagNameMap[K] {
  const node = document.createElement(tag);
  if (text !== undefined) node.textContent = text;
  return node;
}

function confirmAction(message: string, chinese: boolean): Promise<boolean> {
  return new Promise((resolve) => {
    const overlay = element("div");
    overlay.className = "confirm-overlay";
    const dialog = element("section");
    dialog.className = "confirm-dialog";
    dialog.setAttribute("role", "dialog");
    dialog.setAttribute("aria-modal", "true");
    const text = element("p", message);
    const actions = element("div");
    actions.className = "confirm-actions";
    const finish = (value: boolean) => { overlay.remove(); resolve(value); };
    const cancel = element("button", chinese ? "取消" : "Cancel");
    const confirm = element("button", chinese ? "确认" : "Confirm");
    cancel.onclick = () => finish(false);
    confirm.className = "danger-button";
    confirm.onclick = () => finish(true);
    actions.append(cancel, confirm);
    dialog.append(text, actions);
    overlay.append(dialog);
    document.body.append(overlay);
    confirm.focus();
  });
}

export const plugin: HyperShellPlugin = {
  async activate(context) {
    const chinese = document.documentElement.lang.toLowerCase().startsWith("zh");
    const label = (english: string, translated: string) => chinese ? translated : english;
    const root = element("main");
    root.className = "tools";
    const style = element("style");
    style.textContent = `
      *{box-sizing:border-box}[hidden]{display:none!important}.tools{display:grid;grid-template-rows:auto auto auto auto auto minmax(180px,1fr) auto;gap:8px;width:100%;height:calc(100vh - 24px);min-height:0;margin:0;color:var(--plugin-text);font:12px/1.45 system-ui,sans-serif}
      .heading{display:flex;align-items:center;justify-content:space-between;gap:8px}.heading h1{margin:0;font-size:15px;font-weight:650}
      .subtle,.status{color:var(--plugin-muted);font-size:11px}.controls{display:grid;grid-template-columns:minmax(0,1fr) auto auto;gap:7px;align-items:center}
      select,button,input{min-height:32px;border:1px solid var(--plugin-border);border-radius:6px;background:var(--plugin-panel);color:var(--plugin-text);padding:0 10px;font:inherit;transition:background-color .15s,border-color .15s,color .15s,opacity .15s}
      select{width:100%;min-width:0;cursor:pointer}button{display:inline-flex;align-items:center;justify-content:center;gap:6px;cursor:pointer;white-space:nowrap;font-weight:500}button svg{width:14px;height:14px;flex-shrink:0}button:hover:not(:disabled){background:var(--plugin-raised);border-color:color-mix(in srgb,var(--plugin-accent) 45%,var(--plugin-border))}button:disabled{opacity:.48;cursor:default}
      .icon-btn{width:32px;min-width:32px;padding:0}.accent-button{background:color-mix(in srgb,var(--plugin-accent) 12%,var(--plugin-panel));border-color:color-mix(in srgb,var(--plugin-accent) 40%,var(--plugin-border));color:var(--plugin-accent)}.accent-button:hover:not(:disabled){background:color-mix(in srgb,var(--plugin-accent) 20%,var(--plugin-panel))}
      input[type="search"]{width:100%;min-width:0;height:34px;outline:none}input[type="search"]:focus{border-color:var(--plugin-accent)}
      .status{min-height:15px;overflow-wrap:anywhere}.status[data-error="true"]{color:var(--plugin-danger)}.tabs{display:flex;gap:3px;overflow-x:auto;padding:3px;border:1px solid var(--plugin-border);border-radius:8px;background:var(--plugin-raised)}
      .tab{min-width:max-content;flex:1;height:30px;padding:0 12px;border-color:transparent;border-radius:6px;background:transparent;color:var(--plugin-muted)}.tab:hover:not(:disabled){color:var(--plugin-text);background:transparent;border-color:transparent}.tab[aria-selected="true"]{border-color:var(--plugin-border);background:var(--plugin-panel);color:var(--plugin-text);box-shadow:0 1px 2px rgba(0,0,0,.06)}
      .table-wrap{height:100%;min-height:0;overflow:auto;border:1px solid var(--plugin-border);border-radius:8px;background:var(--plugin-panel)}
      .tools>section{min-height:0}table{width:100%;border-collapse:collapse;text-align:left;font-size:11px}th,td{padding:8px 10px;border-bottom:1px solid var(--plugin-border);vertical-align:middle}th{position:sticky;top:0;z-index:1;background:var(--plugin-raised);color:var(--plugin-muted);font-weight:600;white-space:nowrap}th button{min-height:0;padding:0;border:0;background:transparent;color:inherit}th button:hover:not(:disabled){background:transparent;border-color:transparent;color:var(--plugin-text)}td{max-width:280px;overflow:hidden;text-overflow:ellipsis;white-space:nowrap;overflow-wrap:normal}td button{min-height:26px;padding:0 9px;font-size:11px}tbody tr:last-child td{border-bottom:0}tbody tr:hover{background:var(--plugin-raised)}tbody tr[aria-selected="true"]{background:color-mix(in srgb,var(--plugin-accent) 10%,var(--plugin-panel));box-shadow:inset 2px 0 var(--plugin-accent)}tbody tr[aria-selected="true"] td{max-width:none;overflow:visible;text-overflow:clip;white-space:normal;overflow-wrap:anywhere}tbody tr{cursor:pointer}
      .empty{padding:26px 12px;border:1px dashed var(--plugin-border);border-radius:8px;color:var(--plugin-muted);text-align:center}
      .danger-button{color:var(--plugin-danger);border-color:color-mix(in srgb,var(--plugin-danger) 35%,var(--plugin-border))}.danger-button:hover:not(:disabled){background:color-mix(in srgb,var(--plugin-danger) 12%,var(--plugin-panel));border-color:var(--plugin-danger)}
      .confirm-overlay{position:fixed;inset:0;z-index:1000;display:grid;place-items:center;padding:16px;background:rgba(15,23,42,.42);backdrop-filter:blur(2px)}.confirm-dialog{display:grid;gap:14px;width:min(360px,100%);padding:16px;border:1px solid var(--plugin-border);border-radius:10px;background:var(--plugin-panel);color:var(--plugin-text);box-shadow:0 20px 50px rgba(0,0,0,.24)}.confirm-dialog p{margin:0}.confirm-actions{display:flex;justify-content:flex-end;gap:8px}
      @media(max-width:600px){.controls{grid-template-columns:minmax(0,1fr) auto auto}.tab{padding:5px 7px}th,td{padding:7px 6px}}
    `;
    document.head.append(style);
    document.body.replaceChildren(root);

    const heading = element("div");
    heading.className = "heading";
    const title = element("h1", label("Docker Manager", "Docker 管理"));
    const subtitle = element("span", label("Remote containers & resources", "远程容器与资源"));
    subtitle.className = "subtle";
    heading.append(title, subtitle);

    const controls = element("div");
    controls.className = "controls";
    const sessionSelect = document.createElement("select");
    sessionSelect.setAttribute("aria-label", label("Remote host", "远程主机"));
    const autoRefresh = document.createElement("select");
    autoRefresh.setAttribute("aria-label", label("Auto refresh", "自动刷新"));
    for (const seconds of [0, 2, 5, 10]) {
      const option = element("option", seconds ? `${seconds} ${label("sec", "秒")}` : label("Off", "关闭"));
      option.value = String(seconds);
      autoRefresh.append(option);
    }
    autoRefresh.value = "5";
    const svgIcon = (pathD: string) =>
      `<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">${pathD}</svg>`;
    const icons = {
      refresh: svgIcon('<path d="M21 12a9 9 0 1 1-2.64-6.36L21 8m0-5v5h-5"/>'),
      containers: svgIcon('<path d="M21 8l-9-5-9 5v8l9 5 9-5V8z"/><path d="M3 8l9 5 9-5M12 13v9"/>'),
      images: svgIcon('<rect x="3" y="5" width="18" height="14" rx="2"/><path d="M3 10h18M8 5v14"/>'),
      volumes: svgIcon('<ellipse cx="12" cy="6" rx="8" ry="3"/><path d="M4 6v12c0 1.66 3.58 3 8 3s8-1.34 8-3V6M4 12c0 1.66 3.58 3 8 3s8-1.34 8-3"/>'),
      networks: svgIcon('<circle cx="6" cy="12" r="2.5"/><circle cx="18" cy="6" r="2.5"/><circle cx="18" cy="18" r="2.5"/><path d="M8.3 10.9 15.7 7.1M8.3 13.1l7.4 3.8"/>'),
      compose: svgIcon('<path d="M12 3 2 8l10 5 10-5-10-5zM2 13l10 5 10-5M2 18l10 5 10-5"/>'),
      play: svgIcon('<polygon points="7 5 19 12 7 19 7 5" fill="currentColor" stroke="none"/>'),
      stop: svgIcon('<rect x="6" y="6" width="12" height="12" rx="2" fill="currentColor" stroke="none"/>'),
    };
    const refreshButton = element("button");
    refreshButton.className = "icon-btn";
    refreshButton.type = "button";
    refreshButton.innerHTML = icons.refresh;
    refreshButton.title = label("Refresh now", "立即刷新");
    refreshButton.setAttribute("aria-label", refreshButton.title);
    controls.append(sessionSelect, refreshButton, autoRefresh);

    const status = element("div");
    status.className = "status";
    const tabs = element("nav");
    tabs.className = "tabs";
    tabs.setAttribute("role", "tablist");
    const content = element("section");
    const filterInput = document.createElement("input");
    filterInput.type = "search";
    filterInput.placeholder = label("Container, image, volume, network or compose name", "容器、镜像、卷、网络或 Compose 名称");
    filterInput.setAttribute("aria-label", filterInput.placeholder);
    const resultCount = element("span");
    resultCount.className = "subtle";

    root.append(heading, tabs, controls, filterInput, status, content, resultCount);

    let sessions: Session[] = [];
    let activeView: View = "containers";
    let selectedRowKey: string | null = null;
    let requestSeq = 0;
    let inFlight = false;
    let lastHeaders: string[] = [];
    let lastRows: string[][] = [];
    let sortColumn = -1;
    let sortDescending = true;
    let autoTimer: ReturnType<typeof setInterval> | undefined;

    const rowNodes = new Map<string, HTMLTableRowElement>();
    const renderedCells = new WeakMap<HTMLTableRowElement, string[]>();
    const tableWrap = element("div"); tableWrap.className = "table-wrap";
    const table = element("table");
    const thead = element("thead");
    const tbody = element("tbody");
    table.append(thead, tbody);
    tableWrap.append(table);
    const emptyPanel = element("div"); emptyPanel.className = "empty"; emptyPanel.hidden = true;
    content.append(tableWrap, emptyPanel);
    showEmpty(label("Loading data…", "正在加载数据…"));

    const actions: Array<{ id: View; en: string; zh: string }> = [
      { id: "containers", en: "Containers", zh: "容器" },
      { id: "images", en: "Images", zh: "镜像" },
      { id: "volumes", en: "Volumes", zh: "卷" },
      { id: "networks", en: "Networks", zh: "网络" },
      { id: "compose", en: "Compose", zh: "Compose" },
    ];

    function showEmpty(message: string) {
      emptyPanel.textContent = message;
      emptyPanel.hidden = false;
      tableWrap.hidden = true;
    }

    function showTable(headers: string[], rows: string[][]) {
      lastHeaders = headers;
      lastRows = rows;
      const query = filterInput.value.trim().toLowerCase();
      const visibleRows = rows.filter((row) => row.join(" ").toLowerCase().includes(query));
      if (sortColumn >= 0) {
        visibleRows.sort((left, right) => {
          const result = (left[sortColumn] ?? "").localeCompare(right[sortColumn] ?? "", undefined, { numeric: true, sensitivity: "base" });
          return sortDescending ? -result : result;
        });
      }
      resultCount.textContent = `${visibleRows.length} / ${rows.length} ${label("items", "项")}`;
      if (!visibleRows.length) {
        showEmpty(label("No results.", "没有找到结果。"));
        return;
      }
      emptyPanel.hidden = true;
      tableWrap.hidden = false;
      const headerSignature = JSON.stringify(headers);
      if (thead.dataset.signature !== headerSignature) {
        thead.dataset.signature = headerSignature;
        const headerRow = element("tr");
        headers.forEach((header, index) => {
          const th = element("th");
          const sortButton = element("button", `${header} ${sortColumn === index ? sortDescending ? "↓" : "↑" : "↕"}`);
          sortButton.onclick = () => { sortDescending = sortColumn === index ? !sortDescending : true; sortColumn = index; showTable(lastHeaders, lastRows); };
          th.append(sortButton);
          headerRow.append(th);
        });
        thead.replaceChildren(headerRow);
      } else {
        thead.querySelectorAll("th button").forEach((button, index) => {
          button.textContent = `${headers[index]} ${sortColumn === index ? sortDescending ? "↓" : "↑" : "↕"}`;
        });
      }
      const liveKeys = new Set<string>();
      const duplicateKeys = new Map<string, number>();
      for (const cells of visibleRows) {
        const baseKey = cells[0] ?? "";
        const duplicate = duplicateKeys.get(baseKey) ?? 0;
        duplicateKeys.set(baseKey, duplicate + 1);
        const key = `${activeView}\u0000${baseKey}\u0000${duplicate}`;
        liveKeys.add(key);
        let row = rowNodes.get(key);
        if (!row) {
          row = element("tr");
          row.tabIndex = 0;
          const selectRow = () => {
            selectedRowKey = key;
            tbody.querySelectorAll("tr").forEach((item) => item.setAttribute("aria-selected", String(item === row)));
          };
          row.onclick = selectRow;
          rowNodes.set(key, row);
        }
        const previous = renderedCells.get(row) ?? [];
        while (row.children.length < cells.length) row.append(element("td"));
        while (row.children.length > cells.length) row.lastElementChild?.remove();
        cells.forEach((cell, index) => {
          const td = row!.children[index] as HTMLTableCellElement;
          if (previous[index] !== cell) td.textContent = cell;
          td.title = cell;
        });
        renderedCells.set(row, cells);
        row.setAttribute("aria-selected", String(selectedRowKey === key));
        tbody.append(row);
      }
      for (const [key, row] of rowNodes) {
        if (!liveKeys.has(key)) { row.remove(); rowNodes.delete(key); }
      }
    }

    function setError(error: unknown) {
      status.dataset.error = "true";
      status.textContent = error instanceof Error ? error.message : String(error);
    }

    async function refresh(force = false) {
      if (!sessionSelect.value) return;
      if (inFlight && !force) return;
      inFlight = true;
      const seq = ++requestSeq;
      const viewAtRequest = activeView;
      status.removeAttribute("data-error");
      status.textContent = sessions.find((session) => session.id === sessionSelect.value)?.hostName ?? "";
      try {
        const operation = viewAtRequest === "containers" ? "docker" : viewAtRequest;
        const raw = await context.host.systems.inspect(sessionSelect.value, operation);
        if (seq !== requestSeq || viewAtRequest !== activeView) return;
        let entries: Array<Record<string, unknown>> = [];
        if (viewAtRequest === "compose") {
          try {
            const parsed: unknown = JSON.parse(raw);
            entries = Array.isArray(parsed) ? parsed as Array<Record<string, unknown>> : [];
          } catch { entries = []; }
        } else {
          entries = raw.split(/\r?\n/).filter((line) => line.trim()).flatMap((line) => {
            try { return [JSON.parse(line) as Record<string, unknown>]; } catch { return []; }
          });
        }
        if (!entries.length) {
          resultCount.textContent = `0 / 0 ${label("items", "项")}`;
          showEmpty(raw.toLowerCase().includes("not found")
            ? label("Docker is not installed or this Docker feature is unavailable.", "此主机未安装 Docker 或当前 Docker 功能不可用。")
            : label("No resources found.", "没有找到资源。"));
        } else {
          const columns = viewAtRequest === "containers" ? ["Names", "Image", "Status", "Ports"]
            : viewAtRequest === "images" ? ["Repository", "Tag", "ID", "CreatedSince", "Size"]
              : viewAtRequest === "volumes" ? ["Name", "Driver", "Scope"]
                : viewAtRequest === "networks" ? ["ID", "Name", "Driver", "Scope"]
                  : ["Name", "Status", "ConfigFiles"];
          const rows = entries.map((entry) => columns.map((key) => String(entry[key] ?? "—")));
          const headers = columns.map((key) => label(key, ({ Repository: "镜像仓库", Tag: "标签", ID: "ID", CreatedSince: "创建时间", Size: "大小", Name: "名称", Driver: "驱动", Scope: "范围", Status: "状态", ConfigFiles: "配置文件", Names: "名称", Image: "镜像", Ports: "端口" } as Record<string, string>)[key] ?? key));
          if (viewAtRequest === "containers") headers.push(label("Action", "操作"));
          const displayRows = rows.map((row, index) => viewAtRequest === "containers"
            ? [...row, String(entries[index].Status ?? "").toLowerCase().startsWith("up") ? label("Stop", "停止") : label("Start", "启动")]
            : row);
          showTable(headers, displayRows);
          if (viewAtRequest === "containers") {
            content.querySelectorAll("tbody tr").forEach((row) => {
              const rowName = row.firstElementChild?.textContent;
              const entry = entries.find((item) => String(item.Names ?? item.ID ?? "") === rowName);
              if (!entry) return;
              const running = String(entry.Status ?? "").toLowerCase().startsWith("up");
              const action = element("button");
              action.type = "button";
              action.className = running ? "danger-button" : "accent-button";
              action.innerHTML = `${running ? icons.stop : icons.play}<span>${running ? label("Stop", "停止") : label("Start", "启动")}</span>`;
              action.onclick = async (event) => {
                event.stopPropagation();
                if (!await confirmAction(label(`${running ? "Stop" : "Start"} container ${entry.Names ?? entry.ID}?`, `确定${running ? "停止" : "启动"}容器 ${entry.Names ?? entry.ID}？`), chinese)) return;
                try {
                  await context.host.systems.inspect(sessionSelect.value, running ? "stop-container" : "start-container", String(entry.ID ?? ""));
                  await refresh(true);
                } catch (error) { setError(error); }
              };
              const actionCell = row.lastElementChild;
              if (actionCell) {
                const existingAction = actionCell.querySelector("button");
                if (existingAction) {
                  existingAction.innerHTML = action.innerHTML;
                  existingAction.className = action.className;
                  existingAction.onclick = action.onclick;
                } else actionCell.replaceChildren(action);
              }
            });
          }
        }
        status.textContent = `${sessions.find((session) => session.id === sessionSelect.value)?.hostName ?? ""} · ${new Date().toLocaleTimeString()}`;
      } catch (error) {
        if (seq === requestSeq) setError(error);
      } finally {
        if (seq === requestSeq) inFlight = false;
      }
    }

    async function reloadSessions() {
      sessions = await context.host.sessions.active();
      if (context.launchContext?.hostId) sessions = sessions.filter((session) => session.hostId === context.launchContext!.hostId);
      sessionSelect.replaceChildren();
      const placeholder = element("option", sessions.length ? label("Select a host", "选择主机") : label("No connected SSH hosts", "没有已连接的 SSH 主机"));
      placeholder.value = "";
      placeholder.disabled = true;
      placeholder.selected = true;
      sessionSelect.append(placeholder);
      for (const session of sessions) {
        const option = element("option", session.hostName);
        option.value = session.id;
        sessionSelect.append(option);
      }
      const connected = sessions.length > 0;
      sessionSelect.disabled = !connected;
      if (connected) {
        sessionSelect.value = sessions[0].id;
        void refresh(true);
      } else {
        status.textContent = label("Connect to an SSH host to inspect Docker containers and resources.", "连接 SSH 主机后即可查看和管理 Docker 资源。");
        showEmpty(label("No connected SSH hosts.", "当前没有已连接的 SSH 主机。"));
      }
    }

    for (const item of actions) {
      const button = element("button");
      button.type = "button";
      button.className = "tab";
      button.innerHTML = `${icons[item.id]}<span>${label(item.en, item.zh)}</span>`;
      button.setAttribute("role", "tab");
      button.setAttribute("aria-selected", String(activeView === item.id));
      button.onclick = () => {
        activeView = item.id;
        selectedRowKey = null;
        tabs.querySelectorAll("button").forEach((tab) => tab.setAttribute("aria-selected", String(tab === button)));
        filterInput.value = "";
        sortColumn = -1;
        void refresh(true);
      };
      tabs.append(button);
    }

    sessionSelect.onchange = () => void refresh(true);
    refreshButton.onclick = () => void refresh(true);
    filterInput.oninput = () => showTable(lastHeaders, lastRows);
    autoRefresh.onchange = () => {
      if (autoTimer) clearInterval(autoTimer);
      const seconds = Number(autoRefresh.value);
      autoTimer = seconds ? setInterval(() => void refresh(), seconds * 1000) : undefined;
    };
    autoTimer = setInterval(() => void refresh(), Number(autoRefresh.value) * 1000);
    const view = context.registrations.registerView({
      id: "docker-manager.main",
      title: label("Docker Manager", "Docker 管理"),
      entrypoint: "dist/index.js",
      slot: "workspace.tab",
    });
    await reloadSessions();
    return {
      dispose() {
        if (autoTimer) clearInterval(autoTimer);
        view.dispose();
        style.remove();
        root.remove();
      },
    };
  },
};
