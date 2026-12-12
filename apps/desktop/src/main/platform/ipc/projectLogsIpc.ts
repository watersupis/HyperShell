import { randomUUID } from "node:crypto";
import type { ProjectLogLevel } from "@hypershell/db";
import {
  ipcChannels,
  projectLogAppendRequestSchema,
  projectLogClearRequestSchema,
  projectLogEntrySchema,
  projectLogListRequestSchema,
} from "@hypershell/shared";
import type { ProjectLogRecord } from "@hypershell/db";
import type { SqliteDatabase } from "@hypershell/db";
import { createProjectLogsRepository } from "@hypershell/db";
import type { IpcMainLike } from "./registerIpc";

function formatValue(value: unknown): string {
  if (typeof value === "string") return value;
  if (value instanceof Error) return value.stack ?? `${value.name}: ${value.message}`;
  try {
    const result = JSON.stringify(value);
    return result === undefined ? String(value) : result;
  } catch {
    return String(value);
  }
}

function redactMessage(message: string): string {
  return message.replace(/(["']?\b(?:password|passwd|token|secret|authorization|private[_-]?key)["']?\s*[:=]\s*)(?:"[^"]*"|'[^']*'|[^\s,;}]+)/gi, "$1\"[REDACTED]\"");
}

export function appendSystemProjectLog(
  db: SqliteDatabase,
  input: { level: ProjectLogLevel; source: string; message: string },
  emit?: (entry: ProjectLogRecord) => void,
): ProjectLogRecord | null {
  try {
    const repository = createProjectLogsRepository(db);
    const entry = projectLogEntrySchema.parse({
      id: randomUUID(),
      timestamp: Date.now(),
      level: input.level,
      source: input.source.slice(0, 120),
      message: redactMessage(input.message).slice(0, 8000),
    });
    if (repository.append(entry)) {
      emit?.(entry);
    }
    return entry;
  } catch {
    return null;
  }
}

export function registerProjectLogsIpc(
  ipcMain: IpcMainLike,
  db: SqliteDatabase,
  emit?: (entry: ProjectLogRecord) => void,
  captureConsole = true,
): () => void {
  const repository = createProjectLogsRepository(db);
  ipcMain.handle(ipcChannels.projectLogs.append, (_event, request: unknown) => {
    const parsed = projectLogAppendRequestSchema.parse(request);
    const entry = projectLogEntrySchema.parse({ ...parsed, message: redactMessage(parsed.message), id: parsed.id ?? randomUUID(), timestamp: parsed.timestamp ?? Date.now() });
    repository.append(entry);
    return entry;
  });
  ipcMain.handle(ipcChannels.projectLogs.list, (_event, request: unknown) => {
    const parsed = projectLogListRequestSchema.parse(request ?? {});
    return repository.list(parsed);
  });
  ipcMain.handle(ipcChannels.projectLogs.clear, (_event, request: unknown) => {
    projectLogClearRequestSchema.parse(request);
    repository.clear();
  });

  const methods = ["debug", "info", "warn", "error"] as const satisfies readonly ProjectLogLevel[];
  const original: Record<ProjectLogLevel, (...values: unknown[]) => void> = {
    debug: console.debug.bind(console),
    info: console.info.bind(console),
    warn: console.warn.bind(console),
    error: console.error.bind(console),
  };
  const originalLog = console.log;
  const capture = (level: ProjectLogLevel, values: unknown[]) => {
    try {
      const entry = projectLogEntrySchema.parse({
        id: randomUUID(),
        timestamp: Date.now(),
        level,
        source: "main",
        message: redactMessage(values.map(formatValue).join(" ")).slice(0, 8000),
      });
      if (repository.append(entry)) emit?.(entry);
    } catch {
      // A logging failure must never interfere with application behavior.
    }
  };
  if (captureConsole) {
    for (const level of methods) {
      console[level] = (...values: unknown[]) => {
        original[level](...values);
        capture(level, values);
      };
    }
    console.log = (...values: unknown[]) => {
      originalLog.apply(console, values);
      capture("info", values);
    };
  }

  return () => {
    if (captureConsole) {
      for (const level of methods) console[level] = original[level];
      console.log = originalLog;
    }
    for (const channel of Object.values(ipcChannels.projectLogs)) {
      if (channel !== ipcChannels.projectLogs.event) ipcMain.removeHandler?.(channel);
    }
  };
}
