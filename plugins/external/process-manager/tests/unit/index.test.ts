// @vitest-environment jsdom
import { afterEach, describe, expect, it, vi } from "vitest";
import type { PluginContext } from "@hypershell/plugin-api";
import { plugin } from "../../src/index";

describe("process manager refresh", () => {
  afterEach(() => {
    document.body.replaceChildren();
    document.head.querySelectorAll("style").forEach((style) => style.remove());
  });

  it("keeps process rows and the scroll container mounted between refreshes", async () => {
    document.documentElement.lang = "zh-CN";
    let processListCalls = 0;
    const inspect = vi.fn(async (_sessionId: string, action: string) => {
      if (action === "process-details") {
        return "CWD=/srv/app\nEXE=/usr/bin/node\nCMD=node server.js";
      }
      processListCalls += 1;
      if (processListCalls === 1) {
        return `42 root 0.9 1.3 4-18:24:33 ${"long-command-part ".repeat(30)}`;
      }
      return `42 root 1.1 1.3 4-18:24:33 ${"long-command-part ".repeat(30)}`;
    });
    const context = {
      manifest: { id: "org.hypershell.process-manager", name: "Remote Process Manager" },
      grantedPermissions: ["processes.read"],
      launchContext: { hostId: "host-1" },
      registrations: { registerView: () => ({ dispose() {} }) },
      host: {
        sessions: { active: async () => [{ id: "session-1", hostId: "host-1", hostName: "Test host" }] },
        systems: { inspect },
      },
    } as unknown as PluginContext;

    const disposable = await plugin.activate(context);
    await vi.waitFor(() => expect(document.querySelector("tbody tr")).not.toBeNull());
    const row = document.querySelector("tbody tr");
    const tableWrap = document.querySelector(".table-wrap");
    if (!(row instanceof HTMLTableRowElement) || !(tableWrap instanceof HTMLElement)) throw new Error("Process table did not render");
    tableWrap.scrollTop = 24;

    const refreshInterval = document.querySelector<HTMLSelectElement>('select[aria-label="自动刷新"]');
    const commandCell = row.children[5];
    if (!refreshInterval || !commandCell) throw new Error("Process controls did not render");
    expect(window.getComputedStyle(commandCell).whiteSpace).toBe("nowrap");
    row.click();
    expect(refreshInterval.value).toBe("0");
    expect(row.getAttribute("aria-selected")).toBe("true");
    expect(window.getComputedStyle(commandCell).whiteSpace).toBe("pre-wrap");

    const refresh = document.querySelector<HTMLButtonElement>('button[aria-label="立即刷新"]');
    if (!refresh) throw new Error("Refresh button did not render");
    refresh.click();

    await vi.waitFor(() => expect(processListCalls).toBe(2));
    await vi.waitFor(() => expect(row.children[2]?.textContent).toBe("1.1"));
    expect(document.querySelector("tbody tr")).toBe(row);
    expect(document.querySelector(".table-wrap")).toBe(tableWrap);
    expect(tableWrap.scrollTop).toBe(24);

    disposable.dispose();
  });
});
