import { describe, expect, it } from "vitest";
import { openDatabase, createProjectLogsRepository } from "../../../src";

describe("ProjectLogsRepository", () => {
  it("stores logs by level, orders newest first, filters, and clears", () => {
    const repo = createProjectLogsRepository(openDatabase());
    repo.append({ id: "log-1", timestamp: 10, level: "info", source: "renderer", message: "ready" });
    repo.append({ id: "log-2", timestamp: 20, level: "error", source: "plugin:test", message: "failed" });

    expect(repo.list()).toEqual([
      { id: "log-2", timestamp: 20, level: "error", source: "plugin:test", message: "failed" },
      { id: "log-1", timestamp: 10, level: "info", source: "renderer", message: "ready" },
    ]);
    expect(repo.list({ level: "error" }).map((entry) => entry.id)).toEqual(["log-2"]);
    repo.clear();
    expect(repo.list()).toEqual([]);
  });
});
