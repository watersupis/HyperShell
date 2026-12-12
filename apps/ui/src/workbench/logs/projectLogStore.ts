import { createStore } from "zustand/vanilla";
import { getShell, hasShell } from "../shared/shell";

export type ProjectLogLevel = "debug" | "info" | "warn" | "error";

export interface ProjectLogEntry {
  id: string;
  timestamp: number;
  level: ProjectLogLevel;
  source: string;
  message: string;
}

interface ProjectLogState {
  entries: ProjectLogEntry[];
  clearRevision: number;
  append: (level: ProjectLogLevel, source: string, message: string) => void;
  upsert: (entry: ProjectLogEntry) => void;
  merge: (entries: ProjectLogEntry[], expectedClearRevision?: number) => void;
  clear: () => void;
}

const STORAGE_KEY = "hypershell.project-logs.v1";
const MAX_ENTRIES = 1000;
const MAX_PERSISTED_ENTRIES = 300;
const MAX_MESSAGE_LENGTH = 4000;
const PERSIST_DEBOUNCE_MS = 1000;
let clearedAt = 0;
let pendingPersistEntries: ProjectLogEntry[] | null = null;
let persistTimer: ReturnType<typeof setTimeout> | null = null;
let unloadFlushInstalled = false;

function readPersistedEntries(): ProjectLogEntry[] {
  try {
    const raw = localStorage.getItem(STORAGE_KEY);
    if (!raw) return [];
    const value: unknown = JSON.parse(raw);
    if (!Array.isArray(value)) return [];
    return (value as unknown[]).filter((entry): entry is ProjectLogEntry => {
      if (!entry || typeof entry !== "object") return false;
      const candidate = entry as Record<string, unknown>;
      return typeof candidate.id === "string"
        && typeof candidate.timestamp === "number"
        && (candidate.level === "debug" || candidate.level === "info" || candidate.level === "warn" || candidate.level === "error")
        && typeof candidate.source === "string"
        && typeof candidate.message === "string";
    }).slice(0, MAX_PERSISTED_ENTRIES);
  } catch {
    return [];
  }
}

function flushPersist(): void {
  if (persistTimer !== null) {
    clearTimeout(persistTimer);
    persistTimer = null;
  }
  if (pendingPersistEntries === null) return;
  const entriesToWrite = pendingPersistEntries;
  pendingPersistEntries = null;
  try {
    localStorage.setItem(STORAGE_KEY, JSON.stringify(entriesToWrite.slice(0, MAX_PERSISTED_ENTRIES)));
  } catch {
    // Logging must never break the feature that emitted the log.
  }
}

function ensureUnloadFlush(): void {
  if (unloadFlushInstalled || typeof window === "undefined") return;
  unloadFlushInstalled = true;
  window.addEventListener("pagehide", flushPersist);
  window.addEventListener("beforeunload", flushPersist);
}

function persist(entries: ProjectLogEntry[], immediate = false): void {
  pendingPersistEntries = entries;
  if (immediate) {
    flushPersist();
    return;
  }
  ensureUnloadFlush();
  if (persistTimer !== null) return;
  persistTimer = setTimeout(flushPersist, PERSIST_DEBOUNCE_MS);
}

export const projectLogStore = createStore<ProjectLogState>()((set) => ({
  entries: readPersistedEntries(),
  clearRevision: 0,
  append: (level, source, message) => set((state) => {
    const entries = [{ id: crypto.randomUUID(), timestamp: Date.now(), level, source, message }, ...state.entries].slice(0, MAX_ENTRIES);
    persist(entries);
    return { entries };
  }),
  upsert: (entry) => set((state) => {
    if (entry.timestamp < clearedAt) return state;
    const first = state.entries[0];
    const hasDuplicate = state.entries.some((item) => item.id === entry.id);
    const entries = !hasDuplicate && (!first || entry.timestamp >= first.timestamp)
      ? [entry, ...state.entries].slice(0, MAX_ENTRIES)
      : [entry, ...(hasDuplicate ? state.entries.filter((item) => item.id !== entry.id) : state.entries)]
          .sort((left, right) => right.timestamp - left.timestamp)
          .slice(0, MAX_ENTRIES);
    persist(entries);
    return { entries };
  }),
  merge: (incoming, expectedClearRevision) => set((state) => {
    if (expectedClearRevision !== undefined && state.clearRevision !== expectedClearRevision) return state;
    const seen = new Set<string>();
    const combined: ProjectLogEntry[] = [];
    for (const entry of incoming) {
      if (entry.timestamp < clearedAt || seen.has(entry.id)) continue;
      seen.add(entry.id);
      combined.push(entry);
    }
    for (const entry of state.entries) {
      if (seen.has(entry.id)) continue;
      seen.add(entry.id);
      combined.push(entry);
    }
    combined.sort((left, right) => right.timestamp - left.timestamp);
    const entries = combined.slice(0, MAX_ENTRIES);
    persist(entries);
    return { entries };
  }),
  clear: () => {
    clearedAt = Date.now();
    persist([], true);
    set((state) => ({ entries: [], clearRevision: state.clearRevision + 1 }));
  },
}));

function formatLogArgument(value: unknown): string {
  if (typeof value === "string") return value;
  if (value instanceof Error) return `${value.name}: ${value.message}${value.stack ? `\n${value.stack}` : ""}`;
  try {
    const serialized = JSON.stringify(value);
    return serialized === undefined ? String(value) : serialized;
  } catch {
    return String(value);
  }
}

function redactLogMessage(message: string): string {
  return message.replace(/(["']?\b(?:password|passwd|token|secret|authorization|private[_-]?key)["']?\s*[:=]\s*)(?:"[^"]*"|'[^']*'|[^\s,;}]+)/gi, "$1\"[REDACTED]\"");
}

export function appendProjectLog(level: ProjectLogLevel, source: string, ...values: unknown[]): void {
  const entry = {
    id: crypto.randomUUID(),
    timestamp: Date.now(),
    level,
    source: source.slice(0, 120),
    message: redactLogMessage(values.map(formatLogArgument).join(" ")).slice(0, MAX_MESSAGE_LENGTH),
  } satisfies ProjectLogEntry;
  projectLogStore.getState().upsert(entry);
  if (hasShell()) {
    try {
      void getShell().projectLogAppend({ id: entry.id, timestamp: entry.timestamp, level, source: entry.source, message: entry.message }).catch(() => {});
    } catch {
      // Keep logging functional if the preload bridge is unavailable.
    }
  }
}

export function installConsoleLogCapture(): () => void {
  const original = {
    debug: console.debug,
    info: console.info,
    warn: console.warn,
    error: console.error,
  };
  const originalLog = console.log;
  const wrap = (level: ProjectLogLevel) => (...values: unknown[]) => {
    original[level].apply(console, values);
    appendProjectLog(level, "renderer", ...values);
  };
  console.debug = wrap("debug");
  console.info = wrap("info");
  console.warn = wrap("warn");
  console.error = wrap("error");
  console.log = (...values: unknown[]) => {
    originalLog.apply(console, values);
    appendProjectLog("info", "renderer", ...values);
  };
  return () => {
    console.debug = original.debug;
    console.info = original.info;
    console.warn = original.warn;
    console.error = original.error;
    console.log = originalLog;
  };
}
