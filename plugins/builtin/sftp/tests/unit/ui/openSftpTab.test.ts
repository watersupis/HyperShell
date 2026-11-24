import { describe, expect, it, vi } from "vitest";
import type { PluginTabRequest } from "@hypershell/plugin-api";
import { activateExistingSftpTab, connectSftpOncePerHost, findSftpTabForHost } from "../../../ui/openSftpTab";

const tabs: PluginTabRequest[] = [
  { sessionId: "ssh-1", title: "shell", hostId: "host-1", transport: "ssh" },
  { sessionId: "sftp-1", title: "files", hostId: "host-1", transport: "sftp", pluginId: "sftp" },
  { sessionId: "sftp-2", title: "other files", hostId: "host-2", transport: "sftp", pluginId: "sftp" },
];

describe("SFTP browser reuse", () => {
  it("finds an SFTP tab only for the matching host", () => {
    expect(findSftpTabForHost(tabs, "host-1")?.sessionId).toBe("sftp-1");
    expect(findSftpTabForHost(tabs, "host-3")).toBeUndefined();
  });

  it("activates the existing host tab when multiple browsers are disabled", () => {
    const activate = vi.fn();
    expect(activateExistingSftpTab(tabs, "host-1", false, activate)).toBe(true);
    expect(activate).toHaveBeenCalledWith("sftp-1");
    expect(activateExistingSftpTab(tabs, "host-1", true, activate)).toBe(false);
  });

  it("shares in-flight connections by host unless multiple browsers are enabled", async () => {
    let resolve!: (value: string) => void;
    const connect = vi.fn(() => new Promise<string>((done) => { resolve = done; }));
    const first = connectSftpOncePerHost("host-pending", false, connect);
    const second = connectSftpOncePerHost("host-pending", false, connect);
    expect(connect).toHaveBeenCalledTimes(1);
    resolve("session-1");
    await expect(Promise.all([first, second])).resolves.toEqual(["session-1", "session-1"]);

    const connectMultiple = vi.fn().mockResolvedValueOnce("session-a").mockResolvedValueOnce("session-b");
    await Promise.all([
      connectSftpOncePerHost("host-multiple", true, connectMultiple),
      connectSftpOncePerHost("host-multiple", true, connectMultiple),
    ]);
    expect(connectMultiple).toHaveBeenCalledTimes(2);
  });
});
