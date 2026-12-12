import { describe, expect, it, vi } from "vitest";
import type { HostRecord } from "@hypershell/db";
import type { Ssh2ConnectionPool } from "@hypershell/session-core";
import { createAgentBridgeMcpServer } from "../../../main/mcpServer";
import type { AgentBridgeAuditEntry, AgentBridgeConfig } from "../../../types";

const sampleHost: HostRecord = {
  id: "host-prod-1",
  name: "prod-api",
  hostname: "10.20.30.40",
  port: 2222,
  username: "deploy",
  identityFile: "/home/user/.ssh/id_ed25519",
  hostProfileId: null,
  authProfileId: "auth-1",
  groupId: null,
  notes: "Production API server",
  authMethod: "password",
  agentKind: "system",
  opReference: null,
  isFavorite: false,
  sortOrder: null,
  color: null,
  proxyJump: null,
  proxyJumpHostIds: null,
  keepAliveInterval: 30,
  autoReconnect: false,
  reconnectMaxAttempts: 5,
  reconnectBaseInterval: 1,
  tmuxDetect: false,
  shellIntegration: true,
};

function createConfig(overrides: Partial<AgentBridgeConfig> = {}): AgentBridgeConfig {
  return {
    enabled: true,
    bindHost: "127.0.0.1",
    port: 0,
    token: "0123456789abcdef0123456789abcdef",
    allowAllHosts: true,
    allowedHostIds: [],
    allowExec: true,
    allowLocalExec: false,
    allowFileRead: true,
    allowFileWrite: true,
    maxCommandTimeoutSec: 30,
    ...overrides,
  };
}

describe("Agent Bridge MCP server", () => {
  it("rejects unauthorized requests and lists hosts without exposing IP or credentials", async () => {
    const config = createConfig();
    const audits: AgentBridgeAuditEntry[] = [];
    const pool = {
      acquire: vi.fn(),
      release: vi.fn(),
      destroy: vi.fn(),
      destroyAll: vi.fn(),
      getStats: vi.fn(() => []),
    } satisfies Ssh2ConnectionPool;

    const server = createAgentBridgeMcpServer({
      getConfig: () => config,
      remote: {
        listHosts: () => [sampleHost],
        resolvePassword: vi.fn(async () => "super-secret-password"),
        normalizeUsername: (u) => u,
        connectionPool: pool,
      },
      onAudit: (entry) => audits.push(entry),
    });

    await server.start(0);
    const port = server.getPort()!;
    const url = `http://127.0.0.1:${port}/mcp`;

    try {
      const unauth = await fetch(url, {
        method: "POST",
        headers: { "Content-Type": "application/json" },
        body: JSON.stringify({ jsonrpc: "2.0", id: 1, method: "tools/list" }),
      });
      expect(unauth.status).toBe(401);

      const listRes = await fetch(url, {
        method: "POST",
        headers: {
          "Content-Type": "application/json",
          Authorization: `Bearer ${config.token}`,
        },
        body: JSON.stringify({
          jsonrpc: "2.0",
          id: 2,
          method: "tools/call",
          params: { name: "list_hosts", arguments: {} },
        }),
      });
      expect(listRes.status).toBe(200);
      const body = (await listRes.json()) as {
        result: { content: Array<{ text: string }> };
      };
      const payload = body.result.content[0]?.text ?? "";
      expect(payload).toContain("prod-api");
      expect(payload).not.toContain("10.20.30.40");
      expect(payload).not.toContain("deploy");
      expect(payload).not.toContain("super-secret-password");
      expect(payload).not.toContain("id_ed25519");
      expect(audits).toHaveLength(1);
      expect(audits[0]?.tool).toBe("list_hosts");
      expect(audits[0]?.ok).toBe(true);
    } finally {
      await server.stop();
    }
  });

  it("blocks exec_command when command execution is disabled", async () => {
    const config = createConfig({ allowExec: false });
    const server = createAgentBridgeMcpServer({
      getConfig: () => config,
      remote: {
        listHosts: () => [sampleHost],
        resolvePassword: vi.fn(async () => undefined),
        normalizeUsername: (u) => u,
        connectionPool: {
          acquire: vi.fn(),
          release: vi.fn(),
          destroy: vi.fn(),
          destroyAll: vi.fn(),
          getStats: vi.fn(() => []),
        },
      },
      onAudit: () => {},
    });

    await server.start(0);
    const port = server.getPort()!;
    try {
      const res = await fetch(`http://127.0.0.1:${port}/mcp`, {
        method: "POST",
        headers: {
          "Content-Type": "application/json",
          Authorization: `Bearer ${config.token}`,
        },
        body: JSON.stringify({
          jsonrpc: "2.0",
          id: 3,
          method: "tools/call",
          params: { name: "exec_command", arguments: { host: "prod-api", command: "ls" } },
        }),
      });
      const body = (await res.json()) as {
        result: { isError?: boolean; content: Array<{ text: string }> };
      };
      expect(body.result.isError).toBe(true);
      expect(body.result.content[0]?.text).toContain("disabled");
    } finally {
      await server.stop();
    }
  });

  it("blocks exec_local_command when local terminal execution is disabled and runs it when enabled", async () => {
    const config = createConfig({ allowLocalExec: false });
    const audits: AgentBridgeAuditEntry[] = [];
    const server = createAgentBridgeMcpServer({
      getConfig: () => config,
      remote: {
        listHosts: () => [sampleHost],
        resolvePassword: vi.fn(async () => undefined),
        normalizeUsername: (u) => u,
        connectionPool: {
          acquire: vi.fn(),
          release: vi.fn(),
          destroy: vi.fn(),
          destroyAll: vi.fn(),
          getStats: vi.fn(() => []),
        },
      },
      onAudit: (entry) => audits.push(entry),
    });

    await server.start(0);
    const port = server.getPort()!;
    const url = `http://127.0.0.1:${port}/mcp`;
    const headers = {
      "Content-Type": "application/json",
      Authorization: `Bearer ${config.token}`,
    };

    try {
      const blockedRes = await fetch(url, {
        method: "POST",
        headers,
        body: JSON.stringify({
          jsonrpc: "2.0",
          id: 4,
          method: "tools/call",
          params: { name: "exec_local_command", arguments: { command: "echo blocked" } },
        }),
      });
      const blockedBody = (await blockedRes.json()) as {
        result: { isError?: boolean; content: Array<{ text: string }> };
      };
      expect(blockedBody.result.isError).toBe(true);
      expect(blockedBody.result.content[0]?.text).toContain("disabled");

      config.allowLocalExec = true;
      await fetch(url, {
        method: "POST",
        headers,
        body: JSON.stringify({
          jsonrpc: "2.0",
          id: 40,
          method: "initialize",
          params: { clientInfo: { name: "antigravity", version: "2.0" } },
        }),
      });
      const listRes = await fetch(url, {
        method: "POST",
        headers,
        body: JSON.stringify({
          jsonrpc: "2.0",
          id: 5,
          method: "tools/call",
          params: { name: "list_local_shells", arguments: {} },
        }),
      });
      const listBody = (await listRes.json()) as {
        result: { isError?: boolean; content: Array<{ text: string }> };
      };
      expect(listBody.result.isError).toBeUndefined();
      expect(listBody.result.content[0]?.text).toContain("shells");

      const execRes = await fetch(url, {
        method: "POST",
        headers,
        body: JSON.stringify({
          jsonrpc: "2.0",
          id: 6,
          method: "tools/call",
          params: { name: "exec_local_command", arguments: { command: "echo hypershell-local-ok" } },
        }),
      });
      const execBody = (await execRes.json()) as {
        result: { isError?: boolean; content: Array<{ text: string }> };
      };
      expect(execBody.result.isError).toBeUndefined();
      const parsed = JSON.parse(execBody.result.content[0]?.text ?? "{}") as {
        stdout: string;
        exitCode: number;
      };
      expect(parsed.exitCode).toBe(0);
      expect(parsed.stdout).toContain("hypershell-local-ok");
      const lastAudit = audits.at(-1);
      expect(lastAudit?.tool).toBe("exec_local_command");
      expect(lastAudit?.hostName).toMatch(/^local:/);
      expect(lastAudit?.caller).toContain("antigravity/2.0");
      expect(lastAudit?.command).toContain("echo hypershell-local-ok");
      expect(lastAudit?.resultPreview).toContain("hypershell-local-ok");
    } finally {
      await server.stop();
    }
  });
});
