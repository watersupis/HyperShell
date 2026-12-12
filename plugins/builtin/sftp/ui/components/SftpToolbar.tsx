import type React from "react";
import { useEffect, useState } from "react";
import { useStore } from "zustand";
import type { StoreApi } from "zustand";

import type { SftpPanelId } from "./SftpBottomPanel";
import type { SftpStoreState } from "../sftpStore";
import { useSftpI18n, useSftpUiHost } from "../hostServices";
import { transferStore } from "../transferStore";

export interface SftpToolbarProps {
  store: StoreApi<SftpStoreState>;
  singlePane: boolean;
  onTogglePaneMode: () => void;
  hostId: string;
  onDisconnect: () => void;
  filterText: string;
  onFilterChange: (text: string) => void;
  filterMatchCount: number;
  filterTotalCount: number;
  filterInputRef: React.RefObject<HTMLInputElement | null>;
  filterCaseSensitive: boolean;
  filterRegex: boolean;
  onToggleCaseSensitive: () => void;
  onToggleRegex: () => void;
  onOpenPanel: (panel: SftpPanelId) => void;
  activePanel: SftpPanelId | null;
  canCopy: boolean;
  canPaste: boolean;
  onCopySelected: () => void;
  onCutSelected: () => void;
  onPaste: (targetDirectory?: string) => void;
  onUndo: () => void;
  canUndo: boolean;
}

export function SftpToolbar({
  store,
  singlePane,
  onTogglePaneMode,
  hostId,
  onDisconnect,
  filterText,
  onFilterChange,
  filterMatchCount,
  filterTotalCount,
  filterInputRef,
  filterCaseSensitive,
  filterRegex,
  onToggleCaseSensitive,
  onToggleRegex,
  onOpenPanel,
  activePanel,
  canCopy,
  canPaste,
  onCopySelected,
  onCutSelected,
  onPaste,
  onUndo,
  canUndo,
}: SftpToolbarProps) {
  const { t } = useSftpI18n();
  const host = useSftpUiHost();
  const operationLogs = useStore(store, (state) => state.operationLogs);
  const transferCount = useStore(transferStore, (state) => state.transfers.length);
  const [bookmarkCount, setBookmarkCount] = useState(0);
  const [syncCount, setSyncCount] = useState(0);
  const [filterExpanded, setFilterExpanded] = useState(Boolean(filterText));
  const panelCounts = {
    bookmarks: bookmarkCount,
    logs: operationLogs.length,
    sync: syncCount,
    transfers: transferCount
  };

  useEffect(() => {
    if (filterText) setFilterExpanded(true);
  }, [filterText]);

  useEffect(() => {
    const onKeyDown = (event: KeyboardEvent) => {
      if ((event.ctrlKey || event.metaKey) && event.key.toLowerCase() === "f") {
        event.preventDefault();
        setFilterExpanded(true);
        requestAnimationFrame(() => filterInputRef.current?.focus());
      }
    };
    window.addEventListener("keydown", onKeyDown);
    return () => window.removeEventListener("keydown", onKeyDown);
  }, [filterInputRef]);

  const panelIcon = (panel: SftpPanelId) => {
    const common = { width: 15, height: 15, viewBox: "0 0 24 24", fill: "none", stroke: "currentColor", strokeWidth: 1.8, strokeLinecap: "round" as const, strokeLinejoin: "round" as const, "aria-hidden": true as const };
    if (panel === "bookmarks") return <svg {...common}><path d="M6 4.75A1.75 1.75 0 0 1 7.75 3h8.5A1.75 1.75 0 0 1 18 4.75V21l-6-3.8L6 21V4.75Z" /></svg>;
    if (panel === "logs") return <svg {...common}><path d="M5 4h14v16H5zM8 8h8M8 12h8M8 16h5" /></svg>;
    if (panel === "sync") return <svg {...common}><path d="M20 7v5h-5M4 17v-5h5" /><path d="M5.5 9a7 7 0 0 1 11.8-2L20 12M4 12l2.7 5a7 7 0 0 0 11.8-2" /></svg>;
    return <svg {...common}><path d="M7 7h13m0 0-4-4m4 4-4 4M17 17H4m0 0 4 4m-4-4 4-4" /></svg>;
  };

  useEffect(() => {
    let cancelled = false;
    void Promise.all([
      host.sftp.bookmarksList({ hostId }).catch(() => []),
      host.sftp.syncList().catch(() => ({ syncs: [] }))
    ]).then(([bookmarks, syncResult]) => {
      if (cancelled) return;
      setBookmarkCount(bookmarks?.length ?? 0);
      setSyncCount(syncResult?.syncs.length ?? 0);
    });
    return () => {
      cancelled = true;
    };
  }, [activePanel, host, hostId]);

  return (
    <div className="flex items-center gap-1 border-b border-base-700 bg-base-900/80 px-2 py-1">
      <button type="button" title={`${t("Undo")} (CTRL+Z)`} aria-label={t("Undo")} disabled={!canUndo} onClick={onUndo} className="flex size-7 items-center justify-center rounded text-text-secondary hover:bg-base-700 focus-ring disabled:opacity-35">
        <svg width="16" height="16" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="1.8" strokeLinecap="round" strokeLinejoin="round" aria-hidden="true"><path d="M3 7v6h6"/><path d="M5.2 13a8 8 0 1 0 2.3-6L3 11"/></svg>
      </button>

      <button
        type="button"
        title={singlePane ? t("Show both panes") : t("Show remote only")}
        aria-label={singlePane ? t("Show both panes") : t("Show remote only")}
        aria-pressed={!singlePane}
        onClick={onTogglePaneMode}
        className="flex size-7 items-center justify-center rounded text-text-secondary hover:bg-base-700 focus-ring"
      >
        <svg width="16" height="16" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="1.7" strokeLinecap="round" strokeLinejoin="round" aria-hidden="true">
          <rect x="3.5" y="4.5" width="17" height="15" rx="1.5" />
          {singlePane ? <path d="M12 4.5v15" /> : <path d="M7.5 4.5v15" />}
        </svg>
      </button>

      <div className="flex-1" />

      <div className="flex min-w-0 items-center gap-0.5">
        <button type="button" title={`${t("Copy")} (CTRL+C)`} aria-label={t("Copy")} disabled={!canCopy} onClick={onCopySelected} className="flex size-7 items-center justify-center rounded text-text-secondary hover:bg-base-700 focus-ring disabled:opacity-40"><svg width="15" height="15" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="1.8" strokeLinecap="round" strokeLinejoin="round" aria-hidden="true"><rect x="8" y="8" width="12" height="12" rx="1.5"/><path d="M16 8V5.5A1.5 1.5 0 0 0 14.5 4h-9A1.5 1.5 0 0 0 4 5.5v9A1.5 1.5 0 0 0 5.5 16H8"/></svg></button>
        <button type="button" title={`${t("Cut")} (CTRL+X)`} aria-label={t("Cut")} disabled={!canCopy} onClick={onCutSelected} className="flex size-7 items-center justify-center rounded text-text-secondary hover:bg-base-700 focus-ring disabled:opacity-40"><svg width="15" height="15" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="1.8" strokeLinecap="round" strokeLinejoin="round" aria-hidden="true"><circle cx="6" cy="6" r="2.5"/><circle cx="6" cy="18" r="2.5"/><path d="m8 8 12 12M8 16 20 4"/></svg></button>
        <button type="button" title={`${t("Paste")} (CTRL+V)`} aria-label={t("Paste")} disabled={!canPaste} onClick={() => onPaste()} className="flex size-7 items-center justify-center rounded text-text-secondary hover:bg-base-700 focus-ring disabled:opacity-40"><svg width="15" height="15" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="1.8" strokeLinecap="round" strokeLinejoin="round" aria-hidden="true"><rect x="5" y="4" width="14" height="17" rx="2"/><path d="M9 4.5h6v3H9z"/></svg></button>
      </div>

      <div
        onBlur={(event) => {
          if (!event.currentTarget.contains(event.relatedTarget as Node | null) && !filterText) {
            setFilterExpanded(false);
          }
        }}
        className={`flex shrink-0 items-center gap-1 rounded border px-1.5 py-0.5 transition-colors ${filterExpanded ? "border-border/70 bg-base-800/70" : "border-transparent"}`}
      >
        {filterExpanded && <input
          ref={filterInputRef}
          type="text"
          value={filterText}
          onChange={(e) => onFilterChange(e.target.value)}
          onKeyDown={(event) => { if (event.key === "Escape" && !filterText) setFilterExpanded(false); }}
          placeholder={t("Filter (Ctrl+F)")}
          className="w-24 min-w-0 rounded border border-border/50 bg-base-800 px-1.5 py-1 text-xs text-text-primary placeholder:text-text-muted/50 outline-none focus:border-accent/50 sm:w-32"
        />}
        {filterText && (
          <span className="text-[10px] text-text-muted whitespace-nowrap">
            {filterMatchCount}/{filterTotalCount}
          </span>
        )}
        <button type="button" title={t("Filter (Ctrl+F)")} aria-label={t("Filter (Ctrl+F)")} aria-pressed={filterExpanded} onClick={() => {
          if (filterExpanded && !filterText) setFilterExpanded(false);
          else { setFilterExpanded(true); requestAnimationFrame(() => filterInputRef.current?.focus()); }
        }} className={`flex size-7 items-center justify-center rounded ${filterExpanded ? "bg-accent/15 text-accent" : "text-text-secondary hover:bg-base-700"}`}>
          <svg width="15" height="15" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="1.8" strokeLinecap="round" aria-hidden="true"><circle cx="10.8" cy="10.8" r="6.8"/><path d="m16 16 4.5 4.5"/></svg>
        </button>
        {filterExpanded && <button
          type="button"
          title={t("Match case")}
          onClick={onToggleCaseSensitive}
          className={`flex items-center justify-center w-5 h-5 rounded text-[10px] font-bold transition-colors ${
            filterCaseSensitive
              ? "bg-accent/20 text-accent border border-accent/40"
              : "text-text-muted hover:text-text-secondary border border-transparent"
          }`}
        >
          Aa
        </button>}
        {filterExpanded && <button
          type="button"
          title={t("Use regular expression")}
          onClick={onToggleRegex}
          className={`flex items-center justify-center w-5 h-5 rounded text-[10px] font-mono transition-colors ${
            filterRegex
              ? "bg-accent/20 text-accent border border-accent/40"
              : "text-text-muted hover:text-text-secondary border border-transparent"
          }`}
        >
          .*
        </button>}
      </div>

      <div className="flex shrink-0 items-center gap-0.5">
      {(["bookmarks", "logs", "sync", "transfers"] as const).map((panel) => (
        <button
          key={panel}
          type="button"
          title={`${t(panel === "logs" ? "Logs" : panel === "bookmarks" ? "Bookmarks" : panel === "sync" ? "Sync" : "Transfers")}${panelCounts[panel] > 0 ? ` (${panelCounts[panel]})` : ""}`}
          aria-label={t(panel === "logs" ? "Logs" : panel === "bookmarks" ? "Bookmarks" : panel === "sync" ? "Sync" : "Transfers")}
          aria-pressed={activePanel === panel}
          onClick={() => onOpenPanel(panel)}
          className={`relative flex size-7 items-center justify-center rounded transition-colors ${activePanel === panel ? "bg-accent/20 text-accent" : "text-text-secondary hover:bg-base-700 hover:text-text-primary"}`}
        >
          {panelIcon(panel)}
          {panelCounts[panel] > 0 && <span className="absolute -right-0.5 -top-0.5 min-w-3 rounded-full bg-base-700 px-0.5 text-[8px] leading-3 text-text-secondary">{panelCounts[panel] > 99 ? "99+" : panelCounts[panel]}</span>}
        </button>
      ))}
      </div>

      <button
        type="button"
        title={t("Disconnect")}
        aria-label={t("Disconnect")}
        onClick={onDisconnect}
        className="flex size-7 shrink-0 items-center justify-center rounded text-red-400/80 transition-colors hover:bg-red-400/10 hover:text-red-300"
      >
        <svg width="15" height="15" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="1.8" strokeLinecap="round" strokeLinejoin="round" aria-hidden="true"><path d="M10 4H5.5A1.5 1.5 0 0 0 4 5.5v13A1.5 1.5 0 0 0 5.5 20H10M14 8l4 4-4 4M8 12h10" /></svg>
      </button>
    </div>
  );
}
