import type { HyperShellPlugin } from "@hypershell/plugin-api";

type View = "processes" | "ports";
type Session = { id: string; hostId: string; hostName: string };

interface ParsedPortRow {
  proto: string;
  address: string;
  port: string;
  program: string;
  pid: string;
  state: string;
  raw: string;
}

interface ProcessDetails {
  pid: string;
  user: string;
  comm: string;
  cwd: string;
  exe: string;
  args: string;
}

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

function splitHostPort(endpoint: string): { address: string; port: string } {
  const trimmed = endpoint.trim();
  const bracketed = trimmed.match(/^\[([^\]]+)\]:([^:]+)$/);
  if (bracketed) return { address: bracketed[1], port: bracketed[2] };
  const lastColon = trimmed.lastIndexOf(":");
  if (lastColon <= 0) return { address: trimmed, port: "—" };
  return {
    address: trimmed.slice(0, lastColon),
    port: trimmed.slice(lastColon + 1),
  };
}

export function parsePortLines(raw: string): ParsedPortRow[] {
  const results: ParsedPortRow[] = [];
  for (const rawLine of raw.split(/\r?\n/)) {
    const line = rawLine.trim();
    if (!line) continue;
    if (/^(?:Netid|Proto|Active)\b/i.test(line)) continue;

    // ss -lntup format:
    // tcp LISTEN 0 128 0.0.0.0:22 0.0.0.0:* users:(("sshd",pid=1234,fd=3))
    const ssMatch = line.match(
      /^(tcp6?|udp6?|raw6?|icmp6?|sctp)\s+(LISTEN|UNCONN|ESTAB|TIME-WAIT|CLOSE-WAIT|\S+)\s+\d+\s+\d+\s+(\S+)\s+(\S+)(?:\s+(.*))?$/i,
    );
    if (ssMatch) {
      const proto = ssMatch[1].toLowerCase();
      const state = ssMatch[2].toUpperCase();
      const { address, port } = splitHostPort(ssMatch[3]);
      const extra = ssMatch[5] ?? "";
      const userEntries = [...extra.matchAll(/\("([^"]+)",pid=(\d+)/g)];
      const program = userEntries.length
        ? [...new Set(userEntries.map((m) => m[1]))].join(", ")
        : "—";
      const pid = userEntries.length
        ? [...new Set(userEntries.map((m) => m[2]))].join(", ")
        : "";
      results.push({ proto, address, port, program, pid, state, raw: line });
      continue;
    }

    // netstat -lntup format:
    // tcp 0 0 0.0.0.0:22 0.0.0.0:* LISTEN 1234/sshd
    const netstatMatch = line.match(
      /^(tcp6?|udp6?)\s+\d+\s+\d+\s+(\S+)\s+(\S+)\s+(?:(LISTEN|ESTABLISHED)\s+)?(\S.*)$/i,
    );
    if (netstatMatch) {
      const proto = netstatMatch[1].toLowerCase();
      const { address, port } = splitHostPort(netstatMatch[2]);
      const state = (netstatMatch[4] ?? (proto.startsWith("udp") ? "UNCONN" : "LISTEN")).toUpperCase();
      const procField = netstatMatch[5].trim();
      const procMatch = procField.match(/^(\d+)\/(.+)$/);
      const pid = procMatch ? procMatch[1] : "";
      const program = procMatch ? procMatch[2].trim() : procField === "-" ? "—" : procField;
      results.push({ proto, address, port, program, pid, state, raw: line });
    }
  }
  return results;
}

function parseProcessDetails(raw: string, fallbackPid: string): ProcessDetails {
  const map = new Map<string, string>();
  for (const line of raw.split(/\r?\n/)) {
    const idx = line.indexOf("=");
    if (idx <= 0) continue;
    map.set(line.slice(0, idx).trim(), line.slice(idx + 1).trim());
  }
  return {
    pid: map.get("PID") || fallbackPid,
    user: map.get("USER") || "—",
    comm: map.get("COMM") || "—",
    cwd: map.get("CWD") || "",
    exe: map.get("EXE") || "",
    args: map.get("ARGS") || "",
  };
}

export const plugin: HyperShellPlugin = {
  async activate(context) {
    const chinese = document.documentElement.lang.toLowerCase().startsWith("zh");
    const label = (english: string, translated: string) => chinese ? translated : english;
    const root = element("main");
    root.className = "tools";
    const style = element("style");
    style.textContent = `
      *{box-sizing:border-box}[hidden]{display:none!important}.tools{display:grid;grid-template-rows:auto auto auto auto auto minmax(180px,1fr) auto auto auto;gap:8px;width:100%;height:calc(100vh - 24px);min-height:0;margin:0;color:var(--plugin-text);font:12px/1.45 system-ui,sans-serif}
      .heading{display:flex;align-items:center;justify-content:space-between;gap:8px}.heading h1{margin:0;font-size:15px;font-weight:650}
      .subtle,.status{color:var(--plugin-muted);font-size:11px}.controls{display:grid;grid-template-columns:minmax(0,1fr) auto auto;gap:7px;align-items:center}
      select,button,input{min-height:32px;border:1px solid var(--plugin-border);border-radius:6px;background:var(--plugin-panel);color:var(--plugin-text);padding:0 10px;font:inherit;transition:background-color .15s,border-color .15s,color .15s,opacity .15s}
      select{width:100%;min-width:0;cursor:pointer}button{display:inline-flex;align-items:center;justify-content:center;gap:6px;cursor:pointer;white-space:nowrap;font-weight:500}button svg{width:14px;height:14px;flex-shrink:0}button:hover:not(:disabled){background:var(--plugin-raised);border-color:color-mix(in srgb,var(--plugin-accent) 45%,var(--plugin-border))}button:disabled{opacity:.48;cursor:default}
      .icon-btn{width:32px;min-width:32px;padding:0}.accent-button{background:color-mix(in srgb,var(--plugin-accent) 12%,var(--plugin-panel));border-color:color-mix(in srgb,var(--plugin-accent) 40%,var(--plugin-border));color:var(--plugin-accent)}.accent-button:hover:not(:disabled){background:color-mix(in srgb,var(--plugin-accent) 20%,var(--plugin-panel))}
      input[type="search"]{width:100%;min-width:0;height:34px;outline:none}input[type="search"]:focus{border-color:var(--plugin-accent)}
      .status{min-height:15px;overflow-wrap:anywhere}.status[data-error="true"]{color:var(--plugin-danger)}.tabs{display:flex;gap:3px;overflow-x:auto;padding:3px;border:1px solid var(--plugin-border);border-radius:8px;background:var(--plugin-raised)}
      .tab{min-width:max-content;flex:1;height:30px;padding:0 12px;border-color:transparent;border-radius:6px;background:transparent;color:var(--plugin-muted)}.tab:hover:not(:disabled){color:var(--plugin-text);background:transparent;border-color:transparent}.tab[aria-selected="true"]{border-color:var(--plugin-border);background:var(--plugin-panel);color:var(--plugin-text);box-shadow:0 1px 2px rgba(0,0,0,.06)}
      .toolbar{display:flex;flex-wrap:wrap;gap:6px;align-items:center}.toolbar button{min-height:30px;padding:0 10px;font-size:11px}.table-wrap{height:100%;min-height:0;overflow:auto;border:1px solid var(--plugin-border);border-radius:8px;background:var(--plugin-panel)}
      .tools>section{min-height:0}table{width:100%;border-collapse:collapse;text-align:left;font-size:11px}th,td{padding:8px 10px;border-bottom:1px solid var(--plugin-border);vertical-align:top}th{position:sticky;top:0;z-index:1;background:var(--plugin-raised);color:var(--plugin-muted);font-weight:600;white-space:nowrap}th button{min-height:0;padding:0;border:0;background:transparent;color:inherit}th button:hover:not(:disabled){background:transparent;border-color:transparent;color:var(--plugin-text)}td{max-width:280px;overflow:hidden;text-overflow:ellipsis;white-space:nowrap;overflow-wrap:normal}tbody tr:last-child td{border-bottom:0}tbody tr:hover{background:var(--plugin-raised)}tbody tr[aria-selected="true"]{background:color-mix(in srgb,var(--plugin-accent) 10%,var(--plugin-panel));box-shadow:inset 2px 0 var(--plugin-accent)}tbody tr[aria-selected="true"] td{max-width:none;overflow:visible;text-overflow:clip;white-space:normal;overflow-wrap:anywhere}tbody tr{cursor:pointer}
      .mono{font:11px/1.45 ui-monospace,Consolas,monospace;white-space:nowrap;overflow-wrap:normal}tbody tr[aria-selected="true"] .mono{white-space:pre-wrap;overflow-wrap:anywhere}.empty{padding:26px 12px;border:1px dashed var(--plugin-border);border-radius:8px;color:var(--plugin-muted);text-align:center}
      .detail-bar{display:flex;flex-wrap:wrap;align-items:center;gap:12px;padding:7px 11px;border:1px solid var(--plugin-border);border-radius:7px;background:var(--plugin-raised);font-size:11px}.detail-bar code{font-family:ui-monospace,Consolas,monospace;color:var(--plugin-text);word-break:break-all}.detail-item{display:inline-flex;align-items:center;gap:5px;min-width:0}
      .ctx-menu{position:fixed;z-index:1200;min-width:205px;padding:5px;border:1px solid var(--plugin-border);border-radius:8px;background:var(--plugin-panel);box-shadow:0 10px 28px rgba(0,0,0,.22);display:grid;gap:2px}.ctx-menu button{justify-content:flex-start;min-height:30px;border:0;border-radius:5px;background:transparent;text-align:left;padding:0 10px;font-size:12px;font-weight:450;gap:8px}.ctx-menu button:hover:not(:disabled){background:var(--plugin-raised);border-color:transparent}.ctx-menu .danger-button{color:var(--plugin-danger);background:transparent}.ctx-menu .danger-button:hover:not(:disabled){background:color-mix(in srgb,var(--plugin-danger) 12%,transparent)}.ctx-sep{height:1px;background:var(--plugin-border);margin:3px 6px}
      .danger-button{color:var(--plugin-danger);border-color:color-mix(in srgb,var(--plugin-danger) 35%,var(--plugin-border))}.danger-button:hover:not(:disabled){background:color-mix(in srgb,var(--plugin-danger) 12%,var(--plugin-panel));border-color:var(--plugin-danger)}
      .confirm-overlay{position:fixed;inset:0;z-index:1000;display:grid;place-items:center;padding:16px;background:rgba(15,23,42,.42);backdrop-filter:blur(2px)}.confirm-dialog{display:grid;gap:12px;width:min(480px,100%);padding:16px;border:1px solid var(--plugin-border);border-radius:10px;background:var(--plugin-panel);color:var(--plugin-text);box-shadow:0 20px 50px rgba(0,0,0,.24)}.confirm-dialog h3{margin:0;font-size:14px}.confirm-dialog p{margin:0}.confirm-actions{display:flex;justify-content:flex-end;gap:8px}.kv-grid{display:grid;grid-template-columns:84px minmax(0,1fr);gap:6px 10px;font-size:11px}.kv-grid dt{color:var(--plugin-muted)}.kv-grid dd{margin:0;word-break:break-all;font-family:ui-monospace,Consolas,monospace}
      @media(max-width:600px){.controls{grid-template-columns:minmax(0,1fr) auto auto}.tab{padding:5px 7px}th,td{padding:7px 6px}}
    `;
    document.head.append(style);
    document.body.replaceChildren(root);

    const heading = element("div");
    heading.className = "heading";
    const title = element("h1", label("Process & Port Manager", "进程与端口管理"));
    const subtitle = element("span", label("Right-click a row for program & directory details", "右键条目可查看占用程序与所在目录"));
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
    autoRefresh.value = "2";
    const svgIcon = (pathD: string) =>
      `<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">${pathD}</svg>`;
    const icons = {
      refresh: svgIcon('<path d="M21 12a9 9 0 1 1-2.64-6.36L21 8m0-5v5h-5"/>'),
      folder: svgIcon('<path d="M3 7h7l2 2h9v11H3z M3 7V4h7l2 3"/>'),
      locate: svgIcon('<circle cx="12" cy="12" r="7"/><path d="M12 2v3m0 14v3M2 12h3m14 0h3"/>'),
      copy: svgIcon('<rect x="9" y="9" width="11" height="11" rx="2"/><path d="M5 15H4a2 2 0 0 1-2-2V4a2 2 0 0 1 2-2h9a2 2 0 0 1 2 2v1"/>'),
      stop: svgIcon('<circle cx="12" cy="12" r="9"/><rect x="9" y="9" width="6" height="6" rx="1"/>'),
      kill: svgIcon('<circle cx="12" cy="12" r="9"/><path d="m15 9-6 6m0-6 6 6"/>'),
      down: svgIcon('<path d="M12 5v14m0 0-5-5m5 5 5-5"/>'),
      reset: svgIcon('<path d="M3 12a9 9 0 1 0 3-6.7L3 8m0-5v5h5"/>'),
      up: svgIcon('<path d="M12 19V5m0 0-5 5m5-5 5 5"/>'),
      cpu: svgIcon('<rect x="6" y="6" width="12" height="12" rx="2"/><path d="M9 2v4m6-4v4M9 18v4m6-4v4M2 9h4m-4 6h4m12-6h4m-4 6h4"/>'),
      port: svgIcon('<circle cx="12" cy="12" r="9"/><path d="M3 12h18M12 3a14 14 0 0 1 0 18M12 3a14 14 0 0 0 0 18"/>'),
    };
    const makeButton = (iconHtml: string, text: string, className = "") => {
      const btn = element("button");
      if (className) btn.className = className;
      btn.type = "button";
      btn.innerHTML = `${iconHtml}<span>${text}</span>`;
      return btn;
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
    filterInput.placeholder = label("PID, user, port, program or command", "PID、用户、端口、程序或命令");
    filterInput.setAttribute("aria-label", filterInput.placeholder);
    const resultCount = element("span");
    resultCount.className = "subtle";

    const detailBar = element("div");
    detailBar.className = "detail-bar";
    detailBar.hidden = true;

    const processActions = element("div");
    processActions.className = "toolbar";
    let selectedPid: string | null = null;
    let selectedRowKey: string | null = null;
    let requestSeq = 0;
    let autoTimer: ReturnType<typeof setInterval> | undefined;
    let activeContextMenu: HTMLElement | null = null;

    const closeContextMenu = () => {
      activeContextMenu?.remove();
      activeContextMenu = null;
    };
    const onGlobalPointerDown = (event: MouseEvent) => {
      if (activeContextMenu && !activeContextMenu.contains(event.target as Node)) closeContextMenu();
    };
    const onGlobalKeyDown = (event: KeyboardEvent) => {
      if (event.key === "Escape") closeContextMenu();
    };
    document.addEventListener("mousedown", onGlobalPointerDown);
    document.addEventListener("keydown", onGlobalKeyDown);

    const selectedProcess = element("span", label("No process selected", "未选择进程"));
    selectedProcess.className = "subtle";
    const inspectDirButton = makeButton(icons.folder, label("Directory & details", "查看目录 / 详情"), "accent-button");
    const terminateButton = makeButton(icons.stop, label("Terminate", "终止"), "danger-button");
    const forceButton = makeButton(icons.kill, label("Force end", "强制结束"), "danger-button");
    const lowerPriorityButton = makeButton(icons.down, label("Lower priority +10", "降低优先级 +10"));
    const resetPriorityButton = makeButton(icons.reset, label("Restore priority 0", "恢复优先级 0"));
    const raisePriorityButton = makeButton(icons.up, label("Raise priority -5", "提高优先级 -5"));
    const processActionButtons = [inspectDirButton, terminateButton, forceButton, lowerPriorityButton, resetPriorityButton, raisePriorityButton];
    for (const button of processActionButtons) button.disabled = true;

    const pauseAutoRefresh = () => {
      if (autoRefresh.value === "0") return;
      autoRefresh.value = "0";
      if (autoTimer) clearInterval(autoTimer);
      autoTimer = undefined;
    };

    const fetchProcessDetails = async (pid: string): Promise<ProcessDetails> => {
      const firstPid = pid.split(",")[0]?.trim() ?? pid;
      const raw = await context.host.systems.inspect(sessionSelect.value, "process-details", firstPid);
      return parseProcessDetails(raw, firstPid);
    };

    const showProcessDetailDialog = async (pid: string, extraPortInfo?: ParsedPortRow) => {
      if (!sessionSelect.value) return;
      const overlay = element("div");
      overlay.className = "confirm-overlay";
      const dialog = element("section");
      dialog.className = "confirm-dialog";
      dialog.setAttribute("role", "dialog");
      dialog.setAttribute("aria-modal", "true");
      const titleEl = element(
        "h3",
        extraPortInfo
          ? `${label("Port", "端口")} ${extraPortInfo.port} (${extraPortInfo.proto.toUpperCase()})`
          : `${label("Process details", "进程详情")} · PID ${pid}`,
      );
      const body = element("div", label("Loading directory and process details…", "正在查询进程目录与程序信息…"));
      const actionsRow = element("div");
      actionsRow.className = "confirm-actions";
      const closeBtn = element("button", label("Close", "关闭"));
      closeBtn.onclick = () => overlay.remove();
      actionsRow.append(closeBtn);
      dialog.append(titleEl, body, actionsRow);
      overlay.append(dialog);
      overlay.onclick = (e) => { if (e.target === overlay) overlay.remove(); };
      document.body.append(overlay);

      const kv = element("dl");
      kv.className = "kv-grid";
      const addRow = (k: string, v: string) => {
        kv.append(element("dt", k), element("dd", v || "—"));
      };

      if (extraPortInfo) {
        addRow(label("Listen", "监听地址"), `${extraPortInfo.address}:${extraPortInfo.port}`);
        addRow(label("Program", "占用程序"), extraPortInfo.program);
        addRow("PID", extraPortInfo.pid || label("Unavailable (requires root/sudo)", "无权限获取（需要 root）"));
      }

      if (pid) {
        try {
          const details = await fetchProcessDetails(pid);
          addRow(label("User", "用户"), details.user);
          addRow(label("Working Dir", "工作目录"), details.cwd || label("Unavailable (permission denied)", "无权限读取"));
          addRow(label("Executable", "程序路径"), details.exe || label("Unavailable (permission denied)", "无权限读取"));
          addRow(label("Command", "完整命令"), details.args || details.comm);
          if (details.cwd) {
            const copyCwd = element("button", label("Copy working dir", "复制工作目录"));
            copyCwd.onclick = () => { void navigator.clipboard?.writeText(details.cwd); };
            actionsRow.prepend(copyCwd);
          }
        } catch (error) {
          addRow(label("Error", "查询失败"), error instanceof Error ? error.message : String(error));
        }
      }
      body.replaceChildren(kv);
    };

    const loadInlineProcessDetail = async (pid: string) => {
      if (!sessionSelect.value) return;
      detailBar.hidden = false;
      detailBar.replaceChildren(element("span", `${label("Querying working directory for PID", "正在查询进程目录 PID")} ${pid}…`));
      try {
        const details = await fetchProcessDetails(pid);
        if (selectedPid !== pid) return;
        detailBar.replaceChildren();
        const cwdItem = element("span");
        cwdItem.className = "detail-item";
        cwdItem.append(element("strong", `${label("Dir", "目录")}:`), element("code", details.cwd || label("Permission denied / unavailable", "无权限读取")));
        const exeItem = element("span");
        exeItem.className = "detail-item";
        exeItem.append(element("strong", `${label("Bin", "程序")}:`), element("code", details.exe || "—"));
        detailBar.append(cwdItem, exeItem);
      } catch (error) {
        if (selectedPid !== pid) return;
        detailBar.replaceChildren(element("span", error instanceof Error ? error.message : String(error)));
      }
    };

    const setSelectedPid = (pid: string | null) => {
      selectedPid = pid;
      selectedProcess.textContent = selectedPid ? `${label("Selected PID", "已选 PID")}: ${selectedPid}` : label("No process selected", "未选择进程");
      for (const button of processActionButtons) button.disabled = !selectedPid;
      if (selectedPid && activeView === "processes") {
        void loadInlineProcessDetail(selectedPid);
      } else {
        detailBar.hidden = true;
      }
    };

    const runProcessAction = async (
      operation: "terminate-process" | "renice-process",
      value: string,
      confirmation?: string,
      clearSelection = false,
    ) => {
      if (!sessionSelect.value) return;
      if (confirmation && !await confirmAction(confirmation, chinese)) return;
      try {
        await context.host.systems.inspect(sessionSelect.value, operation, value);
        if (clearSelection) {
          selectedPid = null;
          selectedRowKey = null;
          setSelectedPid(null);
        }
        await refresh(true);
      } catch (error) { setError(error); }
    };

    inspectDirButton.onclick = () => { if (selectedPid) void showProcessDetailDialog(selectedPid); };
    terminateButton.onclick = () => selectedPid && void runProcessAction("terminate-process", `${selectedPid}:TERM`, label(`Send TERM to process ${selectedPid}?`, `确定向进程 ${selectedPid} 发送终止信号？`), true);
    forceButton.onclick = () => selectedPid && void runProcessAction("terminate-process", `${selectedPid}:KILL`, label(`Force kill process ${selectedPid}?`, `确定强制结束进程 ${selectedPid}？`), true);
    lowerPriorityButton.onclick = () => selectedPid && void runProcessAction("renice-process", `${selectedPid}:10`);
    resetPriorityButton.onclick = () => selectedPid && void runProcessAction("renice-process", `${selectedPid}:0`);
    raisePriorityButton.onclick = () => selectedPid && void runProcessAction("renice-process", `${selectedPid}:-5`);
    processActions.append(selectedProcess, ...processActionButtons);

    root.append(heading, tabs, controls, filterInput, status, content, detailBar, resultCount, processActions);

    let sessions: Session[] = [];
    let activeView: View = "processes";
    let lastHeaders: string[] = [];
    let lastRows: string[][] = [];
    let lastPortRows: ParsedPortRow[] = [];
    let sortColumn = -1;
    let sortDescending = true;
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
      { id: "processes", en: "Processes", zh: "进程" },
      { id: "ports", en: "Ports", zh: "端口" },
    ];

    function showContextMenu(
      x: number,
      y: number,
      items: Array<{ label: string; icon?: string; danger?: boolean; disabled?: boolean; separator?: boolean; action?: () => void }>,
    ) {
      closeContextMenu();
      const menu = element("div");
      menu.className = "ctx-menu";
      for (const item of items) {
        if (item.separator) {
          const sep = element("div");
          sep.className = "ctx-sep";
          menu.append(sep);
          continue;
        }
        const btn = element("button");
        btn.type = "button";
        btn.innerHTML = `${item.icon ?? ""}<span>${item.label}</span>`;
        if (item.danger) btn.className = "danger-button";
        btn.disabled = Boolean(item.disabled);
        btn.onclick = () => {
          closeContextMenu();
          item.action?.();
        };
        menu.append(btn);
      }
      menu.style.left = `${Math.min(x, Math.max(8, window.innerWidth - 220))}px`;
      menu.style.top = `${Math.min(y, Math.max(8, window.innerHeight - 200))}px`;
      document.body.append(menu);
      activeContextMenu = menu;
    }

    function showEmpty(message: string) {
      emptyPanel.textContent = message;
      emptyPanel.hidden = false;
      tableWrap.hidden = true;
    }

    function switchView(nextView: View, initialFilter = "") {
      activeView = nextView;
      selectedRowKey = null;
      setSelectedPid(null);
      processActions.hidden = activeView !== "processes";
      tabs.querySelectorAll("button").forEach((tab, index) => {
        tab.setAttribute("aria-selected", String(actions[index]?.id === activeView));
      });
      filterInput.value = initialFilter;
      sortColumn = -1;
      void refresh(true);
    }

    function showTable(headers: string[], rows: string[][]) {
      lastHeaders = headers;
      lastRows = rows;
      const query = filterInput.value.trim().toLowerCase();
      const indexedRows = rows
        .map((cells, originalIndex) => ({ cells, originalIndex }))
        .filter(({ cells }) => cells.join(" ").toLowerCase().includes(query));
      if (sortColumn >= 0) {
        indexedRows.sort((left, right) => {
          const result = (left.cells[sortColumn] ?? "").localeCompare(right.cells[sortColumn] ?? "", undefined, { numeric: true, sensitivity: "base" });
          return sortDescending ? -result : result;
        });
      }
      resultCount.textContent = `${indexedRows.length} / ${rows.length} ${label("items", "项")}`;
      if (!indexedRows.length) {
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
      for (const { cells, originalIndex } of indexedRows) {
        const baseKey = activeView === "ports" ? `${cells[0]}:${cells[1]}:${cells[2]}:${cells[4]}` : (cells[0] ?? "");
        const duplicate = duplicateKeys.get(baseKey) ?? 0;
        duplicateKeys.set(baseKey, duplicate + 1);
        const key = `${activeView}\u0000${baseKey}\u0000${duplicate}`;
        liveKeys.add(key);
        let row = rowNodes.get(key);
        if (!row) {
          row = element("tr");
          row.tabIndex = 0;
          rowNodes.set(key, row);
        }
        const selectRow = () => {
          pauseAutoRefresh();
          selectedRowKey = key;
          setSelectedPid(activeView === "processes" ? (cells[0] ?? null) : null);
          tbody.querySelectorAll("tr").forEach((item) => item.setAttribute("aria-selected", String(item === row)));
        };
        row.onclick = selectRow;
        row.onkeydown = (event) => {
          if (event.key !== "Enter" && event.key !== " ") return;
          event.preventDefault();
          selectRow();
        };
        row.oncontextmenu = (event) => {
          event.preventDefault();
          selectRow();
          if (activeView === "ports") {
            const portRow = lastPortRows[originalIndex];
            if (!portRow) return;
            const firstPid = portRow.pid.split(",")[0]?.trim() ?? "";
            showContextMenu(event.clientX, event.clientY, [
              {
                label: label("Show occupying program & directory", "查看占用程序与目录"),
                icon: icons.folder,
                action: () => void showProcessDetailDialog(firstPid, portRow),
              },
              {
                label: label("Locate in Processes tab", "在进程列表中定位"),
                icon: icons.locate,
                disabled: !firstPid,
                action: () => switchView("processes", firstPid),
              },
              {
                label: `${label("Copy port", "复制端口")} (${portRow.port})`,
                icon: icons.copy,
                action: () => { void navigator.clipboard?.writeText(portRow.port); },
              },
              { label: "", separator: true },
              {
                label: label("Terminate occupying process (TERM)", "终止占用进程 (TERM)"),
                icon: icons.stop,
                danger: true,
                disabled: !firstPid,
                action: () => void runProcessAction("terminate-process", `${firstPid}:TERM`, label(`Terminate process ${firstPid} (${portRow.program}) on port ${portRow.port}?`, `确定终止占用端口 ${portRow.port} 的进程 ${firstPid} (${portRow.program})？`)),
              },
              {
                label: label("Force kill occupying process (KILL)", "强制结束占用进程 (KILL)"),
                icon: icons.kill,
                danger: true,
                disabled: !firstPid,
                action: () => void runProcessAction("terminate-process", `${firstPid}:KILL`, label(`Force kill process ${firstPid} (${portRow.program}) on port ${portRow.port}?`, `确定强制结束占用端口 ${portRow.port} 的进程 ${firstPid} (${portRow.program})？`)),
              },
            ]);
          } else {
            const pid = cells[0] ?? "";
            if (!pid) return;
            showContextMenu(event.clientX, event.clientY, [
              {
                label: label("Show working directory & details", "查看进程目录与详情"),
                icon: icons.folder,
                action: () => void showProcessDetailDialog(pid),
              },
              {
                label: `${label("Copy PID", "复制 PID")} (${pid})`,
                icon: icons.copy,
                action: () => { void navigator.clipboard?.writeText(pid); },
              },
              { label: "", separator: true },
              {
                label: label("Terminate process (TERM)", "终止进程 (TERM)"),
                icon: icons.stop,
                danger: true,
                action: () => void runProcessAction("terminate-process", `${pid}:TERM`, label(`Send TERM to process ${pid}?`, `确定向进程 ${pid} 发送终止信号？`), true),
              },
              {
                label: label("Force kill process (KILL)", "强制结束进程 (KILL)"),
                icon: icons.kill,
                danger: true,
                action: () => void runProcessAction("terminate-process", `${pid}:KILL`, label(`Force kill process ${pid}?`, `确定强制结束进程 ${pid}？`), true),
              },
            ]);
          }
        };
        const previous = renderedCells.get(row) ?? [];
        while (row.children.length < cells.length) row.append(element("td"));
        while (row.children.length > cells.length) row.lastElementChild?.remove();
        cells.forEach((cell, index) => {
          const td = row!.children[index] as HTMLTableCellElement;
          if (previous[index] !== cell) td.textContent = cell;
          td.className = (activeView === "processes" && (index === 0 || index === 5)) || (activeView === "ports" && (index === 1 || index === 2 || index === 4)) ? "mono" : "";
          td.title = cell;
        });
        renderedCells.set(row, cells);
        row.setAttribute("aria-selected", String(selectedRowKey === key));
        tbody.append(row);
      }
      for (const [key, row] of rowNodes) {
        if (!liveKeys.has(key)) { row.remove(); rowNodes.delete(key); }
      }
      if (selectedRowKey && !liveKeys.has(selectedRowKey)) {
        selectedRowKey = null;
        setSelectedPid(null);
      }
    }

    function renderProcesses(raw: string) {
      const lines = raw.split(/\r?\n/).filter((line) => line.trim());
      const rows = lines.map((line) => {
        const match = line.trim().match(/^(\S+)\s+(\S+)\s+([\d.]+)\s+([\d.]+)\s+(\S+)\s+(.*)$/);
        return match ? [match[1], match[2], match[3], match[4], match[5], match[6]] : [line.trim(), "", "", "", "", ""];
      });
      showTable(
        ["PID", label("User", "用户"), "CPU %", label("Memory %", "内存 %"), label("Runtime", "运行时长"), label("Command", "命令")],
        rows,
      );
    }

    function renderPorts(raw: string) {
      const parsed = parsePortLines(raw);
      lastPortRows = parsed;
      if (!parsed.length) {
        showEmpty(label("No listening ports found.", "未发现监听中的端口。"));
        resultCount.textContent = `0 / 0 ${label("items", "项")}`;
        return;
      }
      showTable(
        [
          label("Protocol", "协议"),
          label("Address", "监听地址"),
          label("Port", "端口"),
          label("Program", "占用程序"),
          "PID",
          label("State", "状态"),
        ],
        parsed.map((item) => [item.proto.toUpperCase(), item.address, item.port, item.program, item.pid || "—", item.state]),
      );
    }

    function setError(error: unknown) {
      status.dataset.error = "true";
      status.textContent = error instanceof Error ? error.message : String(error);
    }

    let inFlight = false;
    async function refresh(force = false) {
      if (!sessionSelect.value) return;
      if (inFlight && !force) return;
      inFlight = true;
      const seq = ++requestSeq;
      const viewAtRequest = activeView;
      status.removeAttribute("data-error");
      status.textContent = sessions.find((session) => session.id === sessionSelect.value)?.hostName ?? "";
      try {
        const raw = await context.host.systems.inspect(sessionSelect.value, viewAtRequest);
        if (seq !== requestSeq || viewAtRequest !== activeView) return;
        if (viewAtRequest === "ports") renderPorts(raw);
        else renderProcesses(raw);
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
        status.textContent = label("Connect to an SSH host to inspect processes and listening ports.", "连接 SSH 主机后即可查看进程与监听端口。");
        showEmpty(label("No connected SSH hosts.", "当前没有已连接的 SSH 主机。"));
      }
    }

    for (const item of actions) {
      const button = makeButton(item.id === "processes" ? icons.cpu : icons.port, label(item.en, item.zh), "tab");
      button.setAttribute("role", "tab");
      button.setAttribute("aria-selected", String(activeView === item.id));
      button.onclick = () => switchView(item.id);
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
    processActions.hidden = activeView !== "processes";
    autoTimer = setInterval(() => void refresh(), Number(autoRefresh.value) * 1000);
    const view = context.registrations.registerView({
      id: "process-manager.main",
      title: label("Process & Port Manager", "进程与端口管理"),
      entrypoint: "dist/index.js",
      slot: "workspace.tab",
    });
    await reloadSessions();
    return {
      dispose() {
        closeContextMenu();
        document.removeEventListener("mousedown", onGlobalPointerDown);
        document.removeEventListener("keydown", onGlobalKeyDown);
        if (autoTimer) clearInterval(autoTimer);
        view.dispose();
        style.remove();
        root.remove();
      },
    };
  },
};
