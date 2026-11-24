import { describe, expect, it } from "vitest";
import { parseSshConnectionInfo, waitForSshNegotiationLog } from "../../../../../src/main/platform/ipc/hostConnectionInfo";

describe("parseSshConnectionInfo", () => {
  it("keeps system fields separate when an optional value is empty", () => {
    const info = parseSshConnectionInfo(
      "os=Ubuntu 24.04\nhostname=app-01\nkernel=6.8\narchitecture=x86_64\ncpu=\ncores=8\nmemory=15.6 GiB\nuptime=up 3 days",
      "",
    );

    expect(info.cpu).toBe("8 cores");
    expect(info.memory).toBe("15.6 GiB");
    expect(info.uptime).toBe("up 3 days");
  });

  it("reads negotiated OpenSSH algorithms by traffic direction", () => {
    const info = parseSshConnectionInfo(
      "hostname=app-01",
      [
        "debug1: kex: algorithm: curve25519-sha256",
        "debug1: kex: host key algorithm: ssh-ed25519",
        "debug1: kex: server->client cipher: chacha20-poly1305@openssh.com MAC: <implicit> compression: none",
        "debug1: kex: client->server cipher: aes256-gcm@openssh.com MAC: <implicit> compression: none",
      ].join("\n"),
    );

    expect(info.keyExchange).toBe("curve25519-sha256");
    expect(info.hostKey).toBe("ssh-ed25519");
    expect(info.cipherClientToServer).toBe("aes256-gcm@openssh.com");
    expect(info.macClientToServer).toBe("<implicit>");
    expect(info.cipherServerToClient).toBe("chacha20-poly1305@openssh.com");
    expect(info.macServerToClient).toBe("<implicit>");
  });

  it("parses CRLF logs with timestamped debug prefixes and variable spacing", () => {
    const info = parseSshConnectionInfo(
      "hostname=app-01",
      [
        "2026-11-21T17:35:47.000Z debug1: kex: algorithm: sntrup761x25519-sha512",
        "2026-11-21T17:35:47.000Z debug1: kex: host key algorithm: ssh-ed25519",
        "2026-11-21T17:35:47.000Z debug1: kex: client->server cipher: aes256-gcm@openssh.com MAC: <implicit> compression: none",
        "2026-11-21T17:35:47.000Z debug1: kex: server->client cipher: chacha20-poly1305@openssh.com MAC: <implicit> compression: none",
      ].join("\r\n"),
    );

    expect(info.keyExchange).toBe("sntrup761x25519-sha512");
    expect(info.hostKey).toBe("ssh-ed25519");
    expect(info.cipherClientToServer).toBe("aes256-gcm@openssh.com");
    expect(info.cipherServerToClient).toBe("chacha20-poly1305@openssh.com");
  });

  it("waits for OpenSSH to flush the negotiated algorithms to its log", async () => {
    const completeLog = [
      "debug1: kex: algorithm: curve25519-sha256",
      "debug1: kex: host key algorithm: ssh-ed25519",
      "debug1: kex: client->server cipher: aes256-gcm@openssh.com MAC: <implicit> compression: none",
      "debug1: kex: server->client cipher: chacha20-poly1305@openssh.com MAC: <implicit> compression: none",
    ].join("\n");
    let reads = 0;

    await expect(waitForSshNegotiationLog(() => {
      reads += 1;
      return reads < 3 ? "" : completeLog;
    }, async () => undefined)).resolves.toBe(completeLog);
    expect(reads).toBe(3);
  });
});
