import { describe, expect, it } from "vitest";
import { ipcChannels } from "@hypershell/shared";
import { registerProjectLogsIpc } from "../../../../../src/main/platform/ipc/projectLogsIpc";
import type { IpcMainLike } from "../../../../../src/main/platform/ipc/registerIpc";

function createFakeDatabase() {
  const rows = new Map<string, Record<string, unknown>>();
  let clearedAt = 0;
  return {
    prepare(sql: string) {
      if (sql.includes("INSERT OR REPLACE INTO project_logs")) return { run: (row: Record<string, unknown>) => rows.set(String(row.id), row) };
      if (sql.includes("SELECT id, timestamp, level, source, message")) return { all: ({ limit, level }: { limit: number; level: string | null }) => [...rows.values()].filter((row) => !level || row.level === level).sort((a, b) => Number(b.timestamp) - Number(a.timestamp)).slice(0, limit) };
      if (sql.includes("DELETE FROM project_logs WHERE id IN")) return { run: () => {} };
      if (sql.includes("DELETE FROM project_logs")) return { run: () => rows.clear() };
      if (sql.includes("SELECT cleared_at")) return { get: () => ({ cleared_at: clearedAt }) };
      if (sql.includes("UPDATE project_log_state")) return { run: (value: number) => { clearedAt = value; } };
      throw new Error(`Unexpected SQL: ${sql}`);
    },
    transaction: (callback: () => void) => callback,
  };
}

describe("project logs IPC", () => {
  it("persists structured entries, clears atomically, and rejects stale appends", async () => {
    const handlers = new Map<string, (_event: unknown, request?: unknown) => unknown>();
    const ipc = {
      handle: (channel: string, handler: (_event: unknown, request?: unknown) => unknown) => handlers.set(channel, handler),
      removeHandler: (channel: string) => handlers.delete(channel),
    } as unknown as IpcMainLike;
    const cleanup = registerProjectLogsIpc(ipc, createFakeDatabase() as never);
    const invoke = (channel: string, request?: unknown) => handlers.get(channel)?.({}, request);

    try {
      const entry = await invoke(ipcChannels.projectLogs.append, { id: "log-1", timestamp: 1, level: "info", source: "plugin:test", message: 'connected password="s3cret"' });
      expect(entry).toMatchObject({ id: "log-1", level: "info", source: "plugin:test", message: 'connected password="[REDACTED]"' });
      expect(await invoke(ipcChannels.projectLogs.list, { limit: 20 })).toEqual([entry]);
      await invoke(ipcChannels.projectLogs.clear);
      await invoke(ipcChannels.projectLogs.append, { id: "stale", timestamp: 2, level: "error", source: "renderer", message: "late" });
      expect(await invoke(ipcChannels.projectLogs.list, { limit: 20 })).toEqual([]);
    } finally {
      cleanup();
    }
  });
});
