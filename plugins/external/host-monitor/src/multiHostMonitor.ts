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
      *{box-sizing:border-box}[hidden]{display:none!important}.monitor{display:grid;align-content:start;gap:14px;width:100%;height:100%;min-height:0;margin:0;color:var(--plugin-text);font:12px/1.45 system-ui,sans-serif}
      .heading{display:flex;align-items:center;justify-content:space-between;gap:10px;min-height:36px;flex-wrap:wrap}.heading-title{display:flex;align-items:center;gap:8px;min-width:0}.heading h1{margin:0;font-size:16px;font-weight:650}.live-badge{display:inline-flex;align-items:center;gap:5px;padding:2px 9px;border-radius:999px;border:1px solid var(--plugin-border);background:var(--plugin-raised);color:var(--plugin-muted);font-size:11px;line-height:1.4}.live-badge::before{content:"";width:6px;height:6px;border-radius:999px;background:#10b981}
      .controls{display:flex;justify-content:flex-end;gap:8px;align-items:center}.controls select,.controls button,.host-actions button{display:inline-flex;align-items:center;justify-content:center;gap:6px;height:32px;border:1px solid var(--plugin-border);border-radius:6px;background:var(--plugin-panel);color:var(--plugin-text);padding:0 11px;font:inherit;font-weight:500;transition:background-color .15s,border-color .15s,opacity .15s}.controls button,.host-actions button{cursor:pointer;white-space:nowrap}.controls button:hover:not(:disabled),.host-actions button:hover:not(:disabled){background:var(--plugin-raised)}.controls button:disabled,.host-actions button:disabled{opacity:.55;cursor:default}.controls .primary-button{background:var(--plugin-accent);border-color:transparent;color:var(--plugin-accent-contrast)}.controls .primary-button:hover:not(:disabled){opacity:.9;background:var(--plugin-accent)}.controls select{min-width:84px;cursor:pointer}.controls .pause-button{width:32px;min-width:32px;padding:0}.pause-button svg,.primary-button svg{width:14px;height:14px;flex-shrink:0}
      .toolbar{display:flex;align-items:center;gap:10px;flex-wrap:wrap}.search{flex:1 1 240px;min-width:0;height:34px;padding:0 12px;border:1px solid var(--plugin-border);border-radius:7px;background:var(--plugin-panel);color:var(--plugin-text);font:inherit;outline:none;transition:border-color .15s}.search:focus{border-color:var(--plugin-accent,#0284c7)}.views{display:inline-flex;align-items:center;gap:3px;height:34px;padding:3px;border:1px solid var(--plugin-border);border-radius:7px;background:var(--plugin-raised)}.views button{flex:1;height:26px;min-width:68px;border:1px solid transparent;border-radius:5px;background:transparent;color:var(--plugin-muted);padding:0 14px;font:inherit;font-weight:500;cursor:pointer;transition:background-color .15s,color .15s,box-shadow .15s}.views button:hover{color:var(--plugin-text)}.views button[aria-selected="true"]{border-color:var(--plugin-border);background:var(--plugin-panel);color:var(--plugin-text);box-shadow:0 1px 2px rgba(0,0,0,.06)}
      .host-grid{display:grid;gap:12px;min-width:0;align-content:start}
      .host-card{display:grid;grid-template-columns:minmax(0,1fr);gap:12px;min-width:0;padding:14px 16px;border:1px solid var(--plugin-border);border-radius:10px;background:var(--plugin-panel);box-shadow:0 1px 3px rgba(0,0,0,.03)}
      .host-heading{display:flex;align-items:center;justify-content:space-between;gap:12px;min-width:0;flex-wrap:wrap}
      .host-meta{display:flex;align-items:center;gap:10px;min-width:0;flex:1;flex-wrap:wrap}
      .host-name-wrap{display:inline-flex;align-items:center;gap:7px;min-width:0}.host-name-wrap::before{content:"";width:7px;height:7px;border-radius:999px;background:#10b981;flex-shrink:0}.host-name-wrap strong{overflow:hidden;text-overflow:ellipsis;white-space:nowrap;font-size:14px;font-weight:650}
      .host-status{color:var(--plugin-muted);font-size:11px;font-variant-numeric:tabular-nums}.host-status[data-error="true"]{color:var(--plugin-danger)}
      .host-actions{display:inline-flex;align-items:center;gap:6px;flex-shrink:0}.host-actions button{height:28px;padding:0 10px;font-size:11px}.host-actions button svg{width:13px;height:13px;flex-shrink:0}.host-actions .remove-button{color:var(--plugin-danger);border-color:color-mix(in srgb,var(--plugin-danger) 35%,var(--plugin-border))}.host-actions .remove-button:hover:not(:disabled){background:color-mix(in srgb,var(--plugin-danger) 12%,var(--plugin-panel));border-color:var(--plugin-danger)}
      .contextual-bar{display:none}
      .metrics{display:grid;grid-template-columns:repeat(4,minmax(0,1fr));gap:12px}.metric{display:grid;gap:6px;min-width:0;padding:11px 12px;border:1px solid var(--plugin-border);border-radius:8px;background:var(--plugin-raised)}.metric-head{display:flex;justify-content:space-between;align-items:baseline;gap:8px;min-width:0}.metric-name{overflow:hidden;color:var(--metric-color);font-size:11px;font-weight:600;text-overflow:ellipsis;white-space:nowrap}.metric-value{font-size:18px;font-weight:700;font-variant-numeric:tabular-nums;white-space:nowrap;color:var(--metric-color)}.metric-detail{min-height:14px;color:var(--plugin-muted);font-size:11px;overflow:hidden;text-overflow:ellipsis;white-space:nowrap}.track{height:5px;margin-top:2px;border-radius:999px;background:var(--plugin-border);overflow:hidden}.fill{height:100%;width:0;border-radius:inherit;background:var(--metric-color);transition:width .2s}.summary{display:none}.disk-panel{display:none;overflow:hidden;border:1px solid var(--plugin-border);border-radius:7px}.disk-panel summary{cursor:pointer;padding:8px 10px;background:var(--plugin-raised);font-size:11px;font-weight:600}.disk-details{display:grid;gap:8px;padding:10px}.disk-row{display:grid;grid-template-columns:minmax(0,1fr) auto;gap:6px;font-size:11px}.disk-track{grid-column:1/-1;height:5px;border-radius:999px;background:var(--plugin-raised);overflow:hidden}.disk-track span{display:block;height:100%;background:#0d9488}.empty{padding:36px 16px;border:1px dashed var(--plugin-border);border-radius:10px;color:var(--plugin-muted);text-align:center;font-size:12px}
      .add-dialog{width:min(420px,calc(100vw - 32px));max-height:72vh;padding:0;border:1px solid var(--plugin-border);border-radius:12px;background:var(--plugin-panel);color:var(--plugin-text);box-shadow:0 20px 50px rgba(0,0,0,.22);overflow:hidden}.add-dialog::backdrop{background:rgba(15,23,42,.38);backdrop-filter:blur(2px)}
      .dialog-head{display:flex;align-items:center;justify-content:space-between;gap:8px;padding:14px 16px;border-bottom:1px solid var(--plugin-border)}.dialog-head h2{margin:0;font-size:14px;font-weight:650}.dialog-close{display:grid;place-items:center;width:28px;height:28px;border:0;border-radius:6px;background:transparent;color:var(--plugin-muted);cursor:pointer}.dialog-close:hover{background:var(--plugin-raised);color:var(--plugin-text)}
      .dialog-body{display:grid;gap:8px;padding:14px 16px;max-height:50vh;overflow:auto}.dialog-host-btn{display:flex;align-items:center;justify-content:space-between;gap:10px;width:100%;padding:10px 12px;border:1px solid var(--plugin-border);border-radius:8px;background:var(--plugin-panel);color:var(--plugin-text);font:inherit;cursor:pointer;text-align:left;transition:background-color .15s,border-color .15s}.dialog-host-btn:hover{background:var(--plugin-raised);border-color:var(--plugin-accent,#0284c7)}.dialog-host-name{display:inline-flex;align-items:center;gap:8px;font-weight:500;min-width:0;overflow:hidden;text-overflow:ellipsis;white-space:nowrap}.dialog-host-action{font-size:11px;font-weight:500;color:var(--plugin-accent,#0284c7);flex-shrink:0}
      .dialog-foot{display:flex;justify-content:flex-end;padding:10px 16px;border-top:1px solid var(--plugin-border);background:var(--plugin-raised)}.dialog-foot button{height:30px;padding:0 14px;border:1px solid var(--plugin-border);border-radius:6px;background:var(--plugin-panel);color:var(--plugin-text);font:inherit;cursor:pointer}.dialog-foot button:hover{background:var(--plugin-raised)}
      .contextual{gap:8px;overflow-y:auto;padding:0 1px 8px}.contextual .heading,.contextual .controls,.contextual .toolbar .search{display:none}.contextual .toolbar{display:block}.contextual .views{display:flex;width:100%;min-width:0}.contextual .host-grid{gap:0}.contextual .host-card{gap:8px;padding:0;border:0;background:transparent;box-shadow:none}.contextual .host-heading{display:none}.contextual .contextual-bar{display:flex;align-items:center;justify-content:space-between;gap:8px;min-height:24px;padding:2px 2px 0}.contextual .contextual-host{display:inline-flex;align-items:center;gap:6px;min-width:0;font-size:12px;font-weight:600;color:var(--plugin-text)}.contextual .contextual-host::before{content:"";width:6px;height:6px;border-radius:999px;background:#10b981;flex-shrink:0}.contextual .contextual-host span{overflow:hidden;text-overflow:ellipsis;white-space:nowrap}.contextual .contextual-updated{flex-shrink:0;font-size:11px;color:var(--plugin-muted);font-variant-numeric:tabular-nums}.contextual .contextual-updated[data-error="true"]{color:var(--plugin-danger)}.contextual .metrics{grid-template-columns:repeat(2,minmax(0,1fr));gap:8px}.contextual .metric{min-height:106px;padding:9px;border-radius:6px;background:var(--plugin-panel)}.contextual .metric-name{font-size:10px}.contextual .metric-detail{font-size:10px;white-space:normal;overflow-wrap:anywhere}.contextual .track{margin-top:auto;height:4px}.contextual .summary{display:grid;gap:7px;padding:9px;border:1px solid var(--plugin-border);border-radius:6px;background:var(--plugin-panel)}.summary-row{display:flex;justify-content:space-between;gap:8px;color:var(--plugin-muted);font-size:10px}.summary-row strong{color:var(--plugin-text);font-variant-numeric:tabular-nums;text-align:right}.contextual .disk-panel{display:block}
      @media(max-width:760px){.metrics{grid-template-columns:repeat(2,minmax(0,1fr));gap:8px}}
    `;
    document.head.append(style);
    document.body.replaceChildren(root);

    const heading = element("div");
    heading.className = "heading";
    const headingTitle = element("div");
    headingTitle.className = "heading-title";
    const liveBadge = element("span", label("Live metrics", "实时监控"));
    liveBadge.className = "live-badge";
    headingTitle.append(element("h1", label("Host Monitor", "主机监控")), liveBadge);
    const controls = element("div");
    controls.className = "controls";
    const addHostButton = element("button");
    addHostButton.className = "primary-button";
    addHostButton.type = "button";
    addHostButton.innerHTML = `<svg viewBox="0 0 16 16" fill="none" aria-hidden="true"><path d="M8 3.25v9.5M3.25 8h9.5" stroke="currentColor" stroke-width="1.7" stroke-linecap="round"/></svg><span>${label("Add host", "新增主机")}</span>`;
    const search = document.createElement("input");
    search.className = "search";
    search.type = "search";
    search.placeholder = label("Search hosts, addresses or labels", "搜索主机、地址或标签");
    search.setAttribute("aria-label", search.placeholder);
    const intervalSelect = document.createElement("select");
    intervalSelect.setAttribute("aria-label", label("Refresh interval", "刷新间隔"));
    for (const seconds of [2, 5, 10, 30]) {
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
    controls.append(addHostButton, intervalSelect, pauseButton);
    heading.append(headingTitle, controls);

    const views = element("div");
    views.className = "views";
    views.setAttribute("role", "tablist");
    const toolbar = element("div");
    toolbar.className = "toolbar";
    toolbar.append(search, views);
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
    let disposed = false;
    let timer: ReturnType<typeof setTimeout> | undefined;
    let refreshGeneration = 0;

    const empty = element("div", label("No hosts added to monitoring.", "尚未添加要监控的主机。"));
    empty.className = "empty";
    const grid = element("div");
    grid.className = "host-grid";
    root.append(heading, toolbar, empty, grid);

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
          const hidden = activeView === "overview" ? false : definition.group !== activeView;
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
      const hostMeta = element("div");
      hostMeta.className = "host-meta";
      const hostNameWrap = element("div");
      hostNameWrap.className = "host-name-wrap";
      const hostName = element("strong", session.hostName);
      hostName.title = session.hostName;
      hostNameWrap.append(hostName);
      const status = element("div", label("Waiting for metrics…", "等待性能数据…"));
      status.className = "host-status";
      hostMeta.append(hostNameWrap, status);
      const hostActions = element("div");
      hostActions.className = "host-actions";
      const pauseSvg = '<svg viewBox="0 0 16 16" fill="none" aria-hidden="true"><path d="M5 3.5v9m6-9v9" stroke="currentColor" stroke-width="1.6" stroke-linecap="round"/></svg>';
      const playSvg = '<svg viewBox="0 0 16 16" fill="none" aria-hidden="true"><path d="m5 3.5 7 4.5-7 4.5z" fill="currentColor"/></svg>';
      const trashSvg = '<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="M3 6h18m-2 0v14a2 2 0 0 1-2 2H7a2 2 0 0 1-2-2V6m3 0V4a2 2 0 0 1 2-2h4a2 2 0 0 1 2 2v2"/></svg>';
      const monitorButton = element("button");
      monitorButton.className = "monitor-button";
      monitorButton.type = "button";
      monitorButton.disabled = false;
      monitorButton.innerHTML = `${pauseSvg}<span>${label("Stop monitoring", "停止监控")}</span>`;
      let hostCard: HostCard;
      monitorButton.onclick = () => {
        hostCard.monitoring = !hostCard.monitoring;
        monitorButton.innerHTML = `${hostCard.monitoring ? pauseSvg : playSvg}<span>${label(hostCard.monitoring ? "Stop monitoring" : "Start monitoring", hostCard.monitoring ? "停止监控" : "开始监控")}</span>`;
        if (hostCard.monitoring) void refreshCard(hostCard);
        else hostCard.status.textContent = label("Monitoring stopped.", "监控已停止。");
      };
      const removeButton = element("button");
      removeButton.className = "remove-button";
      removeButton.type = "button";
      removeButton.innerHTML = `${trashSvg}<span>${label("Remove", "移除")}</span>`;
      removeButton.setAttribute("aria-label", `${label("Remove", "移除")} ${session.hostName}`);
      removeButton.onclick = () => {
        cards.delete(session.hostId);
        previousNetwork.delete(session.hostId);
        cardRoot.remove();
        empty.hidden = cards.size > 0;
      };
      hostActions.append(monitorButton, removeButton);
      hostHeading.append(hostMeta, hostActions);
      const contextualBar = element("div");
      contextualBar.className = "contextual-bar";
      const contextualHost = element("div");
      contextualHost.className = "contextual-host";
      contextualHost.title = session.hostName;
      contextualHost.append(element("span", session.hostName));
      const contextualUpdated = element("span", label("Waiting for metrics…", "等待性能数据…"));
      contextualUpdated.className = "contextual-updated";
      contextualBar.append(contextualHost, contextualUpdated);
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
      cardRoot.append(hostHeading, contextualBar, metrics, summary, diskPanel);
      hostCard = { session, monitoring: true, root: cardRoot, status, metrics: metricRefs, diskDetails, diskLoaded: false, summary, summaryValues };
      return hostCard;
    }

    function inspectTargetFor(card: HostCard): string | null {
      if (card.session.id) return card.session.id;
      if (!contextual) return `host:${card.session.hostId}`;
      return null;
    }

    async function loadDiskDetails(card: HostCard) {
      if (card.diskLoaded) return;
      const target = inspectTargetFor(card);
      if (!target) return;
      card.diskLoaded = true;
      try {
        const raw = await context.host.systems.inspect(target, "disk-details");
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
      const target = inspectTargetFor(card);
      if (!card.monitoring || !target || sampling.has(card.session.hostId)) return;
      sampling.add(card.session.hostId);
      card.status.removeAttribute("data-error");
      try {
        const raw = await context.host.systems.inspect(target, "metrics");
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
        const updatedText = `${label("Updated", "更新于")} ${new Date().toLocaleTimeString()}`;
        card.status.textContent = `${label("Uptime", "运行时长")} ${formatDuration(sample.uptimeSeconds ?? 0)} · ${updatedText}`;
        const contextualUpdatedEl = card.root.querySelector<HTMLElement>(".contextual-updated");
        if (contextualUpdatedEl) {
          contextualUpdatedEl.removeAttribute("data-error");
          contextualUpdatedEl.textContent = updatedText;
        }
      } catch (error) {
        const message = error instanceof Error ? error.message : String(error);
        card.status.dataset.error = "true";
        card.status.textContent = message;
        const contextualUpdatedEl = card.root.querySelector<HTMLElement>(".contextual-updated");
        if (contextualUpdatedEl) {
          contextualUpdatedEl.dataset.error = "true";
          contextualUpdatedEl.textContent = message;
        }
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
        if (current) {
          card.session = current;
        } else if (contextual) {
          card.session = { ...card.session, id: undefined };
          const msg = label("Connect to this host before starting monitoring.", "请先连接此主机，再开始监控。");
          card.status.dataset.error = "true";
          card.status.textContent = msg;
          const contextualUpdatedEl = card.root.querySelector<HTMLElement>(".contextual-updated");
          if (contextualUpdatedEl) {
            contextualUpdatedEl.dataset.error = "true";
            contextualUpdatedEl.textContent = msg;
          }
        } else {
          // Main host-monitor tab works independently of whether a terminal tab is open.
          card.session = { ...card.session, id: undefined };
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
      void refreshCard(card);
    }

    async function showAddHostDialog() {
      const hosts = await context.host.hosts.list();
      const dialog = element("dialog");
      dialog.className = "add-dialog";
      const head = element("div");
      head.className = "dialog-head";
      head.append(element("h2", label("Add hosts to monitor", "新增监控主机")));
      const closeIcon = element("button");
      closeIcon.className = "dialog-close";
      closeIcon.type = "button";
      closeIcon.setAttribute("aria-label", label("Close", "关闭"));
      closeIcon.innerHTML = '<svg width="14" height="14" viewBox="0 0 16 16" fill="none" aria-hidden="true"><path d="M4 4l8 8M12 4l-8 8" stroke="currentColor" stroke-width="1.5" stroke-linecap="round"/></svg>';
      closeIcon.onclick = () => { dialog.close(); dialog.remove(); };
      head.append(closeIcon);

      const hostList = element("div");
      hostList.className = "dialog-body";
      const available = hosts.filter((host) => !cards.has(host.id));
      if (!available.length) {
        const emptyText = element("div", label("All saved hosts have been added.", "所有已保存的主机均已添加。"));
        emptyText.className = "empty";
        hostList.append(emptyText);
      }
      for (const host of available) {
        const button = element("button");
        button.className = "dialog-host-btn";
        button.type = "button";
        const nameSpan = element("span");
        nameSpan.className = "dialog-host-name";
        nameSpan.innerHTML = `<svg width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><rect x="3" y="4" width="18" height="7" rx="2"/><rect x="3" y="13" width="18" height="7" rx="2"/></svg>`;
        nameSpan.append(element("span", host.name));
        const addTag = element("span", `+ ${label("Add", "添加")}`);
        addTag.className = "dialog-host-action";
        button.append(nameSpan, addTag);
        button.onclick = () => { dialog.close(); dialog.remove(); void addHost(host); };
        hostList.append(button);
      }

      const foot = element("div");
      foot.className = "dialog-foot";
      const close = element("button", label("Close", "关闭"));
      close.type = "button";
      close.onclick = () => { dialog.close(); dialog.remove(); };
      foot.append(close);

      dialog.append(head, hostList, foot);
      dialog.onclick = (event) => { if (event.target === dialog) { dialog.close(); dialog.remove(); } };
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

    function clearScheduledRefresh() {
      if (timer !== undefined) {
        clearTimeout(timer);
        timer = undefined;
      }
    }

    function scheduleNextRefresh(generation: number) {
      clearScheduledRefresh();
      if (paused || disposed || generation !== refreshGeneration) return;
      const intervalMs = Math.max(1000, Number(intervalSelect.value) * 1000);
      timer = setTimeout(() => {
        timer = undefined;
        void runRefreshLoop(generation);
      }, intervalMs);
    }

    async function runRefreshLoop(generation: number) {
      if (paused || disposed || generation !== refreshGeneration) return;
      await refresh();
      scheduleNextRefresh(generation);
    }

    function restartTimer(triggerImmediately = false) {
      refreshGeneration += 1;
      const generation = refreshGeneration;
      clearScheduledRefresh();
      if (paused || disposed) return;
      if (triggerImmediately) void runRefreshLoop(generation);
      else scheduleNextRefresh(generation);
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
            options: [2, 5, 10, 30].map((seconds) => ({ value: String(seconds), label: `${seconds} ${label("sec", "秒")}` })),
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
          if (id === "refresh-interval" && ["2", "5", "10", "30"].includes(value ?? "")) {
            intervalSelect.value = value!;
            publishSidebarHeader();
            restartTimer(true);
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
      publishSidebarHeader();
      restartTimer(true);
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
      publishSidebarHeader();
      restartTimer(!paused);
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
        disposed = true;
        refreshGeneration += 1;
        clearScheduledRefresh();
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
