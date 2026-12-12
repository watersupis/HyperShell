import { describe, expect, it, vi } from "vitest";
import { ipcChannels } from "@hypershell/shared";
import { createProjectLogsApi } from "../../../../src/preload/api/projectLogsApi";
import type { PreloadIpcRenderer } from "../../../../src/preload/api/types";

describe("project logs preload API", () => {
  it("validates structured appends, lists, clear requests, and log events", async () => {
    const handlers = new Map<string, (event: unknown, payload: unknown) => void>();
    const entry = { id: "log-1", timestamp: 10, level: "error", source: "plugin:test", message: "failed" };
    const ipcRenderer = {
      invoke: vi.fn(async (channel: string) => channel === ipcChannels.projectLogs.append ? entry : channel === ipcChannels.projectLogs.list ? [entry] : undefined),
      send: vi.fn(),
      on: vi.fn((channel: string, listener: (event: unknown, payload: unknown) => void) => handlers.set(channel, listener)),
      removeListener: vi.fn((channel: string) => handlers.delete(channel)),
    } as unknown as PreloadIpcRenderer;
    const api = createProjectLogsApi(ipcRenderer, {});

    await expect(api.projectLogAppend({ level: "error", source: "plugin:test", message: "failed" })).resolves.toEqual(entry);
    await expect(api.projectLogsList()).resolves.toEqual([entry]);
    await expect(api.projectLogsClear()).resolves.toBeUndefined();
    const listener = vi.fn();
    const unsubscribe = api.onProjectLog(listener);
    handlers.get(ipcChannels.projectLogs.event)?.({}, entry);
    expect(listener).toHaveBeenCalledWith(entry);
    unsubscribe();
    expect(ipcRenderer.removeListener).toHaveBeenCalledWith(ipcChannels.projectLogs.event, expect.any(Function));
  });

  it("rejects malformed log levels before invoking IPC", async () => {
    const invoke = vi.fn();
    const ipcRenderer = { invoke, send: vi.fn(), on: vi.fn(), removeListener: vi.fn() } as unknown as PreloadIpcRenderer;
    const api = createProjectLogsApi(ipcRenderer, {});
    await expect(api.projectLogAppend({ level: "trace" as "info", source: "plugin:test", message: "x" })).rejects.toThrow();
    expect(invoke).not.toHaveBeenCalled();
  });
});
