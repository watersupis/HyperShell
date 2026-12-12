import { useMemo, useState } from "react";
import { useStore } from "zustand";
import { toast } from "sonner";
import { useI18n } from "../shared/i18n";
import { getShell } from "../shared/shell";
import { projectLogStore, type ProjectLogLevel } from "./projectLogStore";

const LEVELS: ProjectLogLevel[] = ["debug", "info", "warn", "error"];
const LEVEL_STYLES: Record<ProjectLogLevel, string> = {
  debug: "text-text-muted",
  info: "text-sky-400",
  warn: "text-amber-400",
  error: "text-red-400",
};

export function ProjectLogsPage() {
  const { t } = useI18n();
  const entries = useStore(projectLogStore, (state) => state.entries);
  const [level, setLevel] = useState<ProjectLogLevel | "all">("all");
  const [query, setQuery] = useState("");
  const [timeRange, setTimeRange] = useState("all");
  const clearLogs = async () => {
    try {
      await getShell().projectLogsClear();
      projectLogStore.getState().clear();
    } catch {
      toast.error(t("Failed to clear project logs"));
    }
  };
  const cutoff = timeRange === "hour" ? Date.now() - 60 * 60 * 1000
    : timeRange === "today" ? new Date().setHours(0, 0, 0, 0)
      : timeRange === "week" ? Date.now() - 7 * 24 * 60 * 60 * 1000 : 0;
  const visibleEntries = useMemo(() => entries.filter((entry) =>
    (level === "all" || entry.level === level)
    && entry.timestamp >= cutoff
    && (!query || `${entry.source} ${entry.message}`.toLowerCase().includes(query.toLowerCase()))
  ), [entries, level, query, cutoff]);

  return (
    <section className="flex h-full min-h-0 flex-col" aria-label={t("Project logs")}>
      <div className="flex shrink-0 items-center gap-2 border-b border-border px-3 py-2">
          <label className="shrink-0 text-[11px] text-text-muted" htmlFor="project-log-time-range">{t("Time")}</label>
          <select id="project-log-time-range" value={timeRange} onChange={(event) => setTimeRange(event.target.value)} className="rounded border border-border bg-base-900 px-2 py-1 text-[11px] text-text-primary outline-none focus:border-accent/50">
            <option value="all">{t("All time")}</option><option value="hour">{t("Last hour")}</option><option value="today">{t("Today")}</option><option value="week">{t("Last 7 days")}</option>
          </select>
          <input value={query} onChange={(event) => setQuery(event.target.value)} placeholder={t("Search logs")} aria-label={t("Search logs")} className="min-w-24 flex-1 rounded border border-border bg-base-900 px-2 py-1 text-[11px] text-text-primary outline-none focus:border-accent/50" />
          <div className="ml-auto flex shrink-0 items-center gap-2">
            <span className="text-[10px] text-text-muted">{visibleEntries.length} / {entries.length}</span>
            <button type="button" onClick={() => void clearLogs()} disabled={entries.length === 0} className="rounded px-2 py-1 text-xs text-text-secondary hover:bg-base-700 disabled:opacity-40">{t("Clear")}</button>
          </div>
      </div>
      <div className="flex min-h-0 flex-1 gap-3 p-3">
        <nav className="flex w-20 shrink-0 flex-col gap-1" aria-label={t("Log level")}>
          {(["all", ...LEVELS] as const).map((item) => (
            <button key={item} type="button" aria-pressed={level === item} onClick={() => setLevel(item)} className={`rounded px-2 py-1 text-left text-[11px] ${level === item ? "bg-accent/15 text-accent" : "text-text-secondary hover:bg-base-700"}`}>
              {item === "all" ? t("All levels") : t(item.toUpperCase())}
            </button>
          ))}
        </nav>
        <div className="min-h-0 min-w-0 flex-1 overflow-auto rounded-md border border-border bg-base-900/30">
          <div className="sticky top-0 z-10 grid grid-cols-[180px_64px_minmax(0,1fr)] gap-x-3 border-b border-border bg-base-800 px-3 py-2 text-[10px] font-medium text-text-muted">
            <span>{t("Time")}</span><span>{t("Level")}</span><span>{t("Content")}</span>
          </div>
          {visibleEntries.length === 0 ? (
            <div className="px-3 py-6 text-center text-xs text-text-muted">{entries.length === 0 ? t("No project logs") : t("No matching logs")}</div>
          ) : visibleEntries.map((entry) => (
            <article key={entry.id} className="grid grid-cols-[180px_64px_minmax(0,1fr)] gap-x-3 border-b border-border/50 px-3 py-2 text-[11px] last:border-b-0 hover:bg-base-800/60">
              <time className="whitespace-nowrap font-mono text-[10px] text-text-muted" dateTime={new Date(entry.timestamp).toISOString()}>{new Date(entry.timestamp).toLocaleString()}</time>
              <span className={`font-semibold uppercase ${LEVEL_STYLES[entry.level]}`}>{t(entry.level.toUpperCase())}</span>
              <div className="min-w-0">
                <div className="truncate text-text-secondary">{entry.source}</div>
                <pre className="whitespace-pre-wrap break-words font-mono text-text-primary">{entry.message}</pre>
              </div>
            </article>
          ))}
        </div>
      </div>
    </section>
  );
}
