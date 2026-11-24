import type { HyperShellPlugin } from "@hypershell/plugin-api";

type Session = { id?: string; hostId: string; hostName: string };
type Sample = Record<string, number>;
type MetricKey = "cpuPercent" | "memoryPercent" | "diskPercent" | "networkRxBytes";
type MetricRefs = { value: HTMLElement; detail: HTMLElement; fill: HTMLElement };
type HostCard = {
  session: Session;
  monitoring: boolean;
  root: HTMLElement;
  status: HTMLElement;
  metrics: Map<MetricKey, MetricRefs>;
  diskDetails: HTMLElement;
  diskLoaded: boolean;
  summary: HTMLElement;
  summaryValues: Map<string, HTMLElement>;
};

function element<K extends keyof HTMLElementTagNameMap>(tag: K, text?: string): HTMLElementTagNameMap[K] {
  const node = document.createElement(tag);
  if (text !== undefined) node.textContent = text;
  return node;
}

export const plugin: HyperShellPlugin = {
  async activate(context) {
    const chinese = document.documentElement.lang.toLowerCase().startsWith("zh");
    const label = (english: string, translated: string) => chinese ? translated : english;
    const root = element("main");
    root.className = "monitor";
    const contextualHostId = context.launchContext?.hostId;
    const contextual = context.launchContext?.surface === "workspace.secondarySidebar";
    if (contextual) root.classList.add("contextual");
    const style = element("style");
    style.textContent = `
      *{box-sizing:border-box}[hidden]{display:none!important}.monitor{display:grid;align-content:start;gap:12px;width:100%;height:100%;min-height:0;margin:0;color:var(--plugin-text);font:12px/1.45 system-ui,sans-serif}
      .heading,.host-heading{display:flex;align-items:center;justify-content:space-between;gap:8px}.heading{min-height:36px}.heading h1{margin:0;font-size:16px;font-weight:650}.subtle{color:var(--plugin-muted);font-size:11px}
      .controls{display:flex;justify-content:flex-end;gap:7px;align-items:center}.controls select,.controls button,.host-heading button,.heading button{min-height:34px;border:1px solid var(--plugin-border);border-radius:5px;background:var(--plugin-panel);color:var(--plugin-text);padding:6px 9px;font:inherit}.controls button,.host-heading button,.heading button{cursor:pointer;white-space:nowrap}.controls button:hover:not(:disabled),.host-heading button:hover,.heading button:hover{background:var(--plugin-raised)}.controls button:disabled{opacity:.55;cursor:default}.controls select{min-width:98px}.controls .pause-button{display:grid;width:34px;min-width:34px;height:34px;place-items:center;padding:0}.pause-button svg{width:15px;height:15px}
      .search{width:100%;min-width:0;min-height:36px;padding:7px 10px;border:1px solid var(--plugin-border);border-radius:6px;background:var(--plugin-panel);color:var(--plugin-text);font:inherit}.views{display:flex;gap:3px;padding:3px;border-radius:6px;background:var(--plugin-raised)}.views button{flex:1;min-height:30px;border:1px solid transparent;border-radius:4px;background:transparent;color:var(--plugin-muted);padding:5px 12px;font:inherit;cursor:pointer}.views button[aria-selected="true"]{border-color:var(--plugin-border);background:var(--plugin-panel);color:var(--plugin-text)}
      .list-header{display:grid;grid-template-columns:minmax(160px,220px) minmax(0,1fr);gap:14px;padding:8px;color:var(--plugin-muted);font-size:10px}.host-grid{display:grid;gap:0;min-width:0;align-content:start;border-top:1px solid var(--plugin-border)}.host-card{display:grid;grid-template-columns:minmax(160px,220px) minmax(0,1fr);align-items:center;gap:14px;min-width:0;padding:12px 8px;border-bottom:1px solid var(--plugin-border)}.host-heading{justify-content:flex-start;min-width:0}.host-heading strong{overflow:hidden;text-overflow:ellipsis;white-space:nowrap;font-size:13px}.host-heading button{display:inline-flex}.host-status{grid-column:2;color:var(--plugin-muted);font-size:10px;overflow-wrap:anywhere}.host-status[data-error="true"]{color:var(--plugin-danger)}
      .metrics{display:grid;grid-template-columns:repeat(4,minmax(0,1fr));gap:12px}.metric{display:grid;gap:5px;min-width:0;padding:0;background:transparent}.metric-head{display:flex;flex-direction:column;gap:2px;min-width:0}.metric-name{overflow:hidden;color:var(--plugin-muted);font-size:10px;text-overflow:ellipsis;white-space:nowrap}.metric-value{font-size:15px;font-weight:650;font-variant-numeric:tabular-nums;white-space:nowrap;color:var(--metric-color)}.metric-detail{min-height:12px;color:var(--plugin-muted);font-size:9px;overflow-wrap:anywhere}.track{height:4px;margin-top:2px;border-radius:4px;background:var(--plugin-border);overflow:hidden}.fill{height:100%;width:0;border-radius:inherit;background:var(--metric-color);transition:width .2s}.summary{display:none}.disk-panel{display:none;overflow:hidden;border:1px solid var(--plugin-border);border-radius:5px}.disk-panel summary{cursor:pointer;padding:7px 9px;background:var(--plugin-raised);font-size:10px;font-weight:600}.disk-details{display:grid;gap:7px;padding:8px}.disk-row{display:grid;grid-template-columns:minmax(0,1fr) auto;gap:5px;font-size:10px}.disk-track{grid-column:1/-1;height:4px;border-radius:4px;background:var(--plugin-raised);overflow:hidden}.disk-track span{display:block;height:100%;background:#0d9488}.empty{padding:28px 12px;border:1px dashed var(--plugin-border);border-radius:6px;color:var(--plugin-muted);text-align:center}
      .contextual{gap:8px;overflow-y:auto;padding:0 1px 8px}.contextual .heading,.contextual .controls{display:none}.contextual .subtle{display:none}.contextual .search{display:none}.contextual .host-grid{border:0}.contextual .host-card{grid-template-columns:minmax(0,1fr);gap:8px;padding:0;border:0}.contextual .host-heading{padding:8px;border:1px solid var(--plugin-border);border-radius:6px;background:var(--plugin-panel)}.contextual .host-heading strong{font-size:12px}.contextual .metrics{grid-template-columns:repeat(2,minmax(0,1fr));gap:8px}.contextual .metric{min-height:106px;padding:9px;border:1px solid var(--plugin-border);border-radius:6px;background:var(--plugin-panel)}.contextual .metric-head{flex-direction:row;justify-content:space-between;align-items:baseline}.contextual .metric-name{color:var(--metric-color)}.contextual .metric-value{font-size:18px}.contextual .metric-detail{font-size:10px}.contextual .track{margin-top:auto}.contextual .summary{display:grid;gap:7px;padding:9px;border:1px solid var(--plugin-border);border-radius:6px;background:var(--plugin-panel)}.summary-row{display:flex;justify-content:space-between;gap:8px;color:var(--plugin-muted);font-size:10px}.summary-row strong{color:var(--plugin-text);font-variant-numeric:tabular-nums;text-align:right}.contextual .disk-panel{display:block}.contextual .host-status{grid-column:auto;min-height:12px}
      @media(max-width:620px){.host-card{grid-template-columns:minmax(100px,130px) minmax(0,1fr);gap:8px;padding:10px 2px}.metrics{grid-template-columns:repeat(2,minmax(0,1fr));gap:8px}.host-status{grid-column:1/-1}.metric:nth-child(n+3){display:none}.contextual .metric:nth-child(n+3){display:grid}}
    `;
    document.head.append(style);
    document.body.replaceChildren(root);

    const heading = element("div");
    heading.className = "heading";
    heading.append(element("h1", label("Host Monitor", "主机监控")));
    const addHostButton = element("button", label("Add host", "新增主机"));
    addHostButton.type = "button";
    heading.append(addHostButton, element("span", label("Live metrics", "实时监控")));
    heading.lastElementChild!.className = "subtle";
    const controls = element("div");
    controls.className = "controls";
    const search = document.createElement("input");
    search.className = "search";
    search.type = "search";
    search.placeholder = label("Search hosts, addresses or labels", "搜索主机、地址或标签");
    search.setAttribute("aria-label", search.placeholder);
    const intervalSelect = document.createElement("select");
    intervalSelect.setAttribute("aria-label", label("Refresh interval", "刷新间隔"));
    for (const seconds of [2, 5, 10]) {
      const option = element("option", `${seconds} ${label("sec", "秒")}`);
      option.value = String(seconds);
      intervalSelect.append(option);
    }
    intervalSelect.value = "5";
    const pauseButton = element("button");
    pauseButton.className = "pause-button";
    pauseButton.setAttribute("aria-label", label("Pause updates", "暂停刷新"));
    pauseButton.title = label("Pause updates", "暂停刷新");
    pauseButton.setAttribute("aria-pressed", "false");
    pauseButton.innerHTML = '<svg viewBox="0 0 16 16" fill="none" aria-hidden="true"><path d="M5 3.5v9m6-9v9" stroke="currentColor" stroke-width="1.7" stroke-linecap="round"/></svg>';
    controls.append(intervalSelect, pauseButton);

    const views = element("div");
    views.className = "views";
    views.setAttribute("role", "tablist");
    const viewNames = [
      { id: "overview", en: "Overview", zh: "概览" },
      { id: "disk", en: "Disk", zh: "磁盘" },
      { id: "network", en: "Network", zh: "网络" },
    ];
    let activeView = "overview";
    const cards = new Map<string, HostCard>();
    const previousNetwork = new Map<string, { rx: number; tx: number; at: number }>();
    const sampling = new Set<string>();
    let sessions: Session[] = [];
    let paused = false;
    let timer: ReturnType<typeof setInterval> | undefined;

    const empty = element("div", label("No hosts added to monitoring.", "尚未添加要监控的主机。"));
    empty.className = "empty";
    const listHeader = element("div");
    listHeader.className = "list-header";
    listHeader.append(element("span", label("Host", "主机")), element("span", label("Resource metrics", "资源指标")));
    listHeader.hidden = contextual;
    const grid = element("div");
    grid.className = "host-grid";
    root.append(heading, search, controls, views, listHeader, empty, grid);

    const definitions: Array<{ key: MetricKey; title: string; zh: string; color: string; group: string }> = [
      { key: "cpuPercent", title: "CPU", zh: "处理器", color: "#0d9488", group: "overview" },
      { key: "memoryPercent", title: "Memory", zh: "内存", color: "#2563eb", group: "overview" },
      { key: "diskPercent", title: "Disk", zh: "磁盘", color: "#d97706", group: "disk" },
      { key: "networkRxBytes", title: "Network", zh: "网络", color: "#db2777", group: "network" },
    ];

    function updateView() {
      for (const card of cards.values()) {
        for (const [key, refs] of card.metrics) {
          const definition = definitions.find((item) => item.key === key)!;
          const showOverviewMetric = activeView === "overview" && (contextual || key !== "networkRxBytes");
          const hidden = activeView === "overview" ? !showOverviewMetric : definition.group !== activeView;
          refs.value.closest(".metric")!.toggleAttribute("hidden", hidden);
        }
        const disk = card.root.querySelector<HTMLDetailsElement>(".disk-panel")!;
        disk.hidden = contextual ? false : activeView !== "disk";
        if (activeView === "disk" && disk.open) void loadDiskDetails(card);
      }
    }

    function createCard(session: Session): HostCard {
      const cardRoot = element("article");
      cardRoot.className = "host-card";
      const hostHeading = element("div");
      hostHeading.className = "host-heading";
      const hostName = element("strong", session.hostName);
      hostName.title = session.hostName;
      const monitorButton = element("button", label("Start monitoring", "开始监控"));
      monitorButton.className = "monitor-button";
      monitorButton.type = "button";
      monitorButton.disabled = !session.id;
      monitorButton.title = session.id ? "" : label("Connect to this host first", "请先连接此主机");
      let hostCard: HostCard;
      monitorButton.onclick = () => {
        hostCard.monitoring = !hostCard.monitoring;
        monitorButton.textContent = label(hostCard.monitoring ? "Stop monitoring" : "Start monitoring", hostCard.monitoring ? "停止监控" : "开始监控");
        if (hostCard.monitoring) void refreshCard(hostCard);
        else hostCard.status.textContent = label("Monitoring stopped.", "监控已停止。");
      };
      const removeButton = element("button", label("Remove", "移除"));
      removeButton.setAttribute("aria-label", `${label("Remove", "移除")} ${session.hostName}`);
      removeButton.onclick = () => {
        cards.delete(session.hostId);
        previousNetwork.delete(session.hostId);
        cardRoot.remove();
        empty.hidden = cards.size > 0;
      };
      hostHeading.append(hostName, monitorButton, removeButton);
      const status = element("div", label("Waiting for metrics…", "等待性能数据…"));
      status.className = "host-status";
      const metrics = element("div");
      metrics.className = "metrics";
      const metricRefs = new Map<MetricKey, MetricRefs>();
      for (const definition of definitions) {
        const metric = element("section");
        metric.className = "metric";
        metric.dataset.group = definition.group;
        metric.style.setProperty("--metric-color", definition.color);
        const metricHead = element("div");
        metricHead.className = "metric-head";
        const name = element("span", label(definition.title, definition.zh));
        name.className = "metric-name";
        const value = element("strong", "--");
        value.className = "metric-value";
        metricHead.append(name, value);
        const detail = element("div");
        detail.className = "metric-detail";
        const track = element("div");
        track.className = "track";
        const fill = element("div");
        fill.className = "fill";
        track.append(fill);
        metric.append(metricHead, detail, track);
        metrics.append(metric);
        metricRefs.set(definition.key, { value, detail, fill });
      }
      const diskPanel = element("details");
      diskPanel.className = "disk-panel";
      diskPanel.open = contextual;
      diskPanel.append(element("summary", label("Disk partitions", "磁盘分区")));
      const diskDetails = element("div");
      diskDetails.className = "disk-details";
      diskPanel.append(diskDetails);
      diskPanel.ontoggle = () => { if (diskPanel.open) void loadDiskDetails(hostCard); };
      const summary = element("section");
      summary.className = "summary";
      const summaryValues = new Map<string, HTMLElement>();
      for (const [key, title] of [
        ["memory", label("Available memory", "可用内存")],
        ["load", label("Load average", "系统负载")],
        ["uptime", label("Uptime", "运行时长")],
      ]) {
        const row = element("div");
        row.className = "summary-row";
        row.append(element("span", title));
        const value = element("strong", "—");
        row.append(value);
        summary.append(row);
        summaryValues.set(key, value);
      }
      cardRoot.append(hostHeading, status, metrics, summary, diskPanel);
      hostCard = { session, monitoring: false, root: cardRoot, status, metrics: metricRefs, diskDetails, diskLoaded: false, summary, summaryValues };
      return hostCard;
    }

    async function loadDiskDetails(card: HostCard) {
      if (card.diskLoaded) return;
      card.diskLoaded = true;
      try {
        if (!card.session.id) return;
        const raw = await context.host.systems.inspect(card.session.id, "disk-details");
        card.diskDetails.replaceChildren();
        for (const line of raw.split(/\r?\n/).filter(Boolean)) {
          const fields = line.split("\t");
          const [device, size, used, , percent, mount] = fields;
          const row = element("div");
          row.className = "disk-row";
          row.append(element("span", mount || device || ""), element("strong", `${used ?? ""} / ${size ?? ""} · ${percent ?? ""}`));
          const track = element("div");
          track.className = "disk-track";
          const fill = element("span");
          fill.style.width = `${Math.min(100, Number.parseInt(percent ?? "0", 10) || 0)}%`;
          track.append(fill);
          row.append(track);
          card.diskDetails.append(row);
        }
        if (!card.diskDetails.childElementCount) card.diskDetails.append(element("span", label("No disk details available.", "没有可用的磁盘信息。")));
      } catch {
        card.diskLoaded = false;
      }
    }

    async function refreshCard(card: HostCard) {
      if (!card.monitoring || !card.session.id || sampling.has(card.session.hostId)) return;
      sampling.add(card.session.hostId);
      card.status.removeAttribute("data-error");
      try {
        const raw = await context.host.systems.inspect(card.session.id, "metrics");
        const sample = JSON.parse(raw) as Sample;
        const now = Date.now();
        const previous = previousNetwork.get(card.session.hostId);
        const elapsed = previous ? Math.max(1, (now - previous.at) / 1000) : 1;
        const rxRate = previous ? Math.max(0, sample.networkRxBytes - previous.rx) / elapsed : 0;
        const txRate = previous ? Math.max(0, sample.networkTxBytes - previous.tx) / elapsed : 0;
        previousNetwork.set(card.session.hostId, { rx: sample.networkRxBytes, tx: sample.networkTxBytes, at: now });
        card.summaryValues.get("memory")!.textContent = formatBytes((sample.memoryAvailableKb ?? 0) * 1024);
        card.summaryValues.get("load")!.textContent = `${sample.load1 ?? "—"}`;
        card.summaryValues.get("uptime")!.textContent = formatDuration(sample.uptimeSeconds ?? 0);
        for (const [key, refs] of card.metrics) {
          if (key === "cpuPercent") {
            const value = Math.max(0, sample.cpuPercent ?? 0);
            refs.value.textContent = `${value.toFixed(1)}%`;
            refs.detail.textContent = `${sample.cpuCores ?? "—"} ${label("cores", "核")} · ${label("load", "负载")} ${sample.load1 ?? "—"}`;
            refs.fill.style.width = `${Math.min(100, value)}%`;
          } else if (key === "memoryPercent") {
            const value = Math.max(0, sample.memoryPercent ?? 0);
            const total = sample.memoryTotalKb ?? 0;
            const available = sample.memoryAvailableKb ?? 0;
            refs.value.textContent = `${value.toFixed(1)}%`;
            refs.detail.textContent = total ? `${formatBytes((total - available) * 1024)} / ${formatBytes(total * 1024)}` : "";
            refs.fill.style.width = `${Math.min(100, value)}%`;
          } else if (key === "diskPercent") {
            const value = Math.max(0, sample.diskPercent ?? 0);
            refs.value.textContent = `${value.toFixed(1)}%`;
            refs.detail.textContent = label("Used space", "已用空间");
            refs.fill.style.width = `${Math.min(100, value)}%`;
          } else {
            refs.value.textContent = `↓ ${formatBytes(rxRate)}/s`;
            refs.detail.textContent = `↑ ${formatBytes(txRate)}/s`;
            refs.fill.style.width = rxRate > 0 ? "100%" : "0%";
          }
        }
        card.status.textContent = `${label("Uptime", "运行时长")} ${formatDuration(sample.uptimeSeconds ?? 0)} · ${label("Updated", "更新于")} ${new Date().toLocaleTimeString()}`;
      } catch (error) {
        card.status.dataset.error = "true";
        card.status.textContent = error instanceof Error ? error.message : String(error);
      } finally {
        sampling.delete(card.session.hostId);
      }
    }

    async function loadSessions() {
      const active = await context.host.sessions.active() as Session[];
      const byHost = new Map<string, Session>();
      for (const session of active) {
        if (contextualHostId && session.hostId !== contextualHostId) continue;
        if (!byHost.has(session.hostId)) byHost.set(session.hostId, session);
      }
      sessions = [...byHost.values()];
      if (contextualHostId && sessions.length && !cards.has(contextualHostId)) {
        const card = createCard(sessions[0]);
        cards.set(contextualHostId, card);
        grid.append(card.root);
      }
      for (const [hostId, card] of cards) {
        const current = byHost.get(hostId);
        if (current) card.session = current;
        else {
          card.session = { ...card.session, id: undefined };
          card.root.querySelector<HTMLButtonElement>(".monitor-button")!.disabled = true;
          card.status.dataset.error = "true";
          card.status.textContent = label("Connect to this host before starting monitoring.", "请先连接此主机，再开始监控。");
        }
        if (current) {
          card.root.querySelector<HTMLButtonElement>(".monitor-button")!.disabled = false;
          if (!card.monitoring) card.status.textContent = label("Ready to monitor.", "已就绪，可开始监控。");
        }
      }
      const query = search.value.trim().toLowerCase();
      for (const card of cards.values()) {
        card.root.hidden = !contextualHostId && Boolean(query) && !card.session.hostName.toLowerCase().includes(query);
      }
    }

    async function addHost(host: { id: string; name: string }) {
      if (cards.has(host.id)) return;
      const session = sessions.find((item) => item.hostId === host.id);
      const card = createCard(session ?? { hostId: host.id, hostName: host.name });
      cards.set(host.id, card);
      grid.append(card.root);
      empty.hidden = cards.size > 0;
      await loadSessions();
    }

    async function showAddHostDialog() {
      const hosts = await context.host.hosts.list();
      const dialog = element("dialog");
      dialog.style.cssText = "max-width:min(420px,calc(100vw - 32px));width:100%;max-height:70vh;border:1px solid var(--plugin-border);border-radius:6px;background:var(--plugin-panel);color:var(--plugin-text);padding:16px";
      const title = element("h2", label("Add hosts to monitor", "新增监控主机"));
      title.style.cssText = "margin:0 0 12px;font-size:14px";
      const hostList = element("div");
      hostList.style.cssText = "display:grid;gap:6px;max-height:50vh;overflow:auto";
      const available = hosts.filter((host) => !cards.has(host.id));
      if (!available.length) hostList.append(element("p", label("All saved hosts have been added.", "所有已保存的主机均已添加。")));
      for (const host of available) {
        const button = element("button", host.name);
        button.type = "button";
        button.style.cssText = "text-align:left;padding:8px;border:1px solid var(--plugin-border);border-radius:4px;background:transparent;color:inherit;cursor:pointer";
        button.onclick = () => { dialog.close(); dialog.remove(); void addHost(host); };
        hostList.append(button);
      }
      const close = element("button", label("Close", "关闭"));
      close.type = "button";
      close.style.cssText = "margin-top:12px;padding:6px 10px;border:1px solid var(--plugin-border);border-radius:4px;background:transparent;color:inherit;cursor:pointer";
      close.onclick = () => { dialog.close(); dialog.remove(); };
      dialog.append(title, hostList, close);
      dialog.onclose = () => dialog.remove();
      document.body.append(dialog);
      dialog.showModal();
    }

    addHostButton.onclick = () => { void showAddHostDialog(); };

    async function refresh() {
      await loadSessions();
      await Promise.all([...cards.values()].filter((card) => card.monitoring).map((card) => refreshCard(card)));
      empty.hidden = cards.size > 0;
    }

    function restartTimer() {
      if (timer) clearInterval(timer);
      timer = paused ? undefined : setInterval(() => void refresh(), Number(intervalSelect.value) * 1000);
    }

    let headerRegistration: { dispose(): void } | undefined;
    function publishSidebarHeader() {
      if (!contextual) return;
      headerRegistration?.dispose();
      headerRegistration = context.registrations.registerSecondarySidebarHeader({
        controls: [
          {
            type: "select",
            id: "refresh-interval",
            label: label("Refresh interval", "刷新间隔"),
            value: intervalSelect.value,
            options: [2, 5, 10].map((seconds) => ({ value: String(seconds), label: `${seconds} ${label("sec", "秒")}` })),
          },
          {
            type: "icon-button",
            id: "pause-updates",
            label: label(paused ? "Resume updates" : "Pause updates", paused ? "继续刷新" : "暂停刷新"),
            icon: paused ? "play" : "pause",
            pressed: paused,
          },
        ],
        onAction(id, value) {
          if (id === "refresh-interval" && ["2", "5", "10"].includes(value ?? "")) {
            intervalSelect.value = value!;
            restartTimer();
            publishSidebarHeader();
          } else if (id === "pause-updates") {
            pauseButton.click();
          }
        },
      });
    }

    search.oninput = () => {
      const query = search.value.trim().toLowerCase();
      for (const card of cards.values()) {
        card.root.hidden = Boolean(query) && !card.session.hostName.toLowerCase().includes(query);
      }
    };
    intervalSelect.onchange = () => {
      restartTimer();
      publishSidebarHeader();
    };
    pauseButton.onclick = () => {
      paused = !paused;
      const actionLabel = label(paused ? "Resume updates" : "Pause updates", paused ? "继续刷新" : "暂停刷新");
      pauseButton.setAttribute("aria-label", actionLabel);
      pauseButton.title = actionLabel;
      pauseButton.setAttribute("aria-pressed", String(paused));
      pauseButton.innerHTML = paused
        ? '<svg viewBox="0 0 16 16" fill="none" aria-hidden="true"><path d="m5 3.5 7 4.5-7 4.5z" fill="currentColor"/></svg>'
        : '<svg viewBox="0 0 16 16" fill="none" aria-hidden="true"><path d="M5 3.5v9m6-9v9" stroke="currentColor" stroke-width="1.7" stroke-linecap="round"/></svg>';
      restartTimer();
      publishSidebarHeader();
    };
    publishSidebarHeader();
    for (const view of viewNames) {
      const button = element("button", label(view.en, view.zh));
      button.setAttribute("role", "tab");
      button.setAttribute("aria-selected", String(view.id === activeView));
      button.onclick = () => {
        activeView = view.id;
        views.querySelectorAll("button").forEach((tab) => tab.setAttribute("aria-selected", String(tab === button)));
        updateView();
        if (view.id === "disk") void Promise.all([...cards.values()].map((card) => loadDiskDetails(card)));
        if (view.id === "network") void refresh();
      };
      views.append(button);
    }

    await refresh();
    restartTimer();
    const view = context.registrations.registerView({
      id: "host-monitor.main",
      title: label("Host Monitor", "主机监控"),
      entrypoint: "dist/index.js",
      slot: context.launchContext?.surface === "workspace.secondarySidebar" ? "workspace.secondarySidebar" : "workspace.tab",
    });
    return {
      dispose() {
        if (timer) clearInterval(timer);
        headerRegistration?.dispose();
        view.dispose();
        style.remove();
        root.remove();
      },
    };
  },
};

function formatBytes(value: number): string {
  if (value < 1024) return `${value.toFixed(0)} B`;
  if (value < 1024 * 1024) return `${(value / 1024).toFixed(1)} KB`;
  if (value < 1024 * 1024 * 1024) return `${(value / (1024 * 1024)).toFixed(1)} MB`;
  return `${(value / (1024 * 1024 * 1024)).toFixed(1)} GB`;
}

function formatDuration(value: number): string {
  const days = Math.floor(value / 86400);
  const hours = Math.floor((value % 86400) / 3600);
  const minutes = Math.floor((value % 3600) / 60);
  return days ? `${days}d ${hours}h` : hours ? `${hours}h ${minutes}m` : `${minutes}m`;
}
