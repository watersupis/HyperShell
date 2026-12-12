import { afterEach, describe, expect, it, vi } from "vitest";
import { appendProjectLog, projectLogStore } from "../../../../src/workbench/logs/projectLogStore";

describe("projectLogStore", () => {
  afterEach(() => {
    vi.useRealTimers();
    projectLogStore.getState().clear();
  });

  it("stores structured entries and persists them for the next app load", () => {
    vi.useFakeTimers();
    appendProjectLog("error", "plugin:example", "connection failed", { code: "ECONNRESET" });

    const [entry] = projectLogStore.getState().entries;
    expect(entry).toMatchObject({
      level: "error",
      source: "plugin:example",
      message: 'connection failed {"code":"ECONNRESET"}',
    });
    vi.advanceTimersByTime(1000);
    expect(JSON.parse(localStorage.getItem("hypershell.project-logs.v1") ?? "[]")).toContainEqual(entry);
  });

  it("clears both the page state and persisted entries", () => {
    appendProjectLog("info", "renderer", "started");
    projectLogStore.getState().clear();

    expect(projectLogStore.getState().entries).toEqual([]);
    expect(localStorage.getItem("hypershell.project-logs.v1")).toBe("[]");
  });

  it("redacts common credential fields before persisting a message", () => {
    appendProjectLog("info", "renderer", '{"password":"p@ss","token": abc123}', "Authorization: BearerXYZ");
    expect(projectLogStore.getState().entries[0]?.message).toBe(`{"password":"[REDACTED]","token": "[REDACTED]"} Authorization: "[REDACTED]"`);
  });
});
