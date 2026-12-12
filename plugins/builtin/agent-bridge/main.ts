import { randomBytes } from "node:crypto";
import { networkInterfaces } from "node:os";
import {
  createPluginStorageRepositoryFromDatabase,
  type HostRecord,
  type SqliteDatabase,
} from "@hypershell/db";
import type { PluginMainMethodRegistry } from "@hypershell/plugin-api";
import type { Ssh2ConnectionPool } from "@hypershell/session-core";
import {
  AGENT_BRIDGE_PLUGIN_ID,
  DEFAULT_AGENT_BRIDGE_PORT,
  parseAgentBridgeConfigUpdate,
  parseStoredAgentBridgeConfig,
  type AgentBridgeAuditEntry,
  type AgentBridgeConfig,
  type AgentBridgeStatus,
} from "./types";
import { createAgentBridgeMcpServer } from "./main/mcpServer";
import type { AgentBridgeRemoteServices } from "./main/remoteExecutor";

const CONFIG_COLLECTION = "config";
const CONFIG_KEY = "settings";
const MAX_AUDIT_ENTRIES = 200;

export const agentBridgePluginDescriptor = {
  id: AGENT_BRIDGE_PLUGIN_ID,
} as const;

export interface AgentBridgePluginServices {
  getDatabase(): SqliteDatabase;
  getHostsRepository(): { list(): HostRecord[] };
  credentials: {
    resolvePassword: AgentBridgeRemoteServices["resolvePassword"];
    normalizeUsername: AgentBridgeRemoteServices["normalizeUsername"];
  };
  ssh: {
    connectionPool: Ssh2ConnectionPool;
  };
  pluginMainMethods: PluginMainMethodRegistry;
  logProjectEvent?: (entry: {
    level: "debug" | "info" | "warn" | "error";
    source: string;
    message: string;
  }) => void;
}

function formatAuditForProjectLog(entry: AgentBridgeAuditEntry): string {
  const header = [
    `[MCP]`,
    `Caller: ${entry.caller}`,
    `Tool: ${entry.tool}`,
    entry.hostName ? `Target: ${entry.hostName}` : null,
    `Status: ${entry.ok ? "OK" : "FAILED"} (${entry.durationMs}ms)`,
  ]
    .filter(Boolean)
    .join(" | ");
  const lines = [header];
  if (entry.command) {
    lines.push(`Command: ${entry.command}`);
  }
  if (entry.error) {
    lines.push(`Error: ${entry.error}`);
  } else if (entry.resultPreview) {
    lines.push(`Result: ${entry.resultPreview}`);
  }
  return lines.join("\n");
}

function generateToken(): string {
  return randomBytes(24).toString("hex");
}

function createDefaultConfig(): AgentBridgeConfig {
  return {
    enabled: true,
    bindHost: "127.0.0.1",
    port: DEFAULT_AGENT_BRIDGE_PORT,
    token: generateToken(),
    allowAllHosts: true,
    allowedHostIds: [],
    allowExec: true,
    allowLocalExec: false,
    allowFileRead: true,
    allowFileWrite: true,
    maxCommandTimeoutSec: 60,
  };
}

function listNetworkUrls(port: number): string[] {
  const interfaces = networkInterfaces();
  const seen = new Set<string>();
  const urls: string[] = [];
  for (const entries of Object.values(interfaces)) {
    if (!entries) continue;
    for (const info of entries) {
      if (info.family !== "IPv4" || info.internal || seen.has(info.address)) continue;
      seen.add(info.address);
      urls.push(`http://${info.address}:${port}/mcp`);
    }
  }
  return urls;
}

export function registerAgentBridgePlugin(services: AgentBridgePluginServices): () => void {
  const storage = createPluginStorageRepositoryFromDatabase(services.getDatabase());
  const stored = storage.get(AGENT_BRIDGE_PLUGIN_ID, CONFIG_COLLECTION, CONFIG_KEY);
  const parsed = stored?.value ? parseStoredAgentBridgeConfig(stored.value) : null;

  let config: AgentBridgeConfig = parsed ?? createDefaultConfig();
  if (!parsed) {
    storage.upsert(AGENT_BRIDGE_PLUGIN_ID, CONFIG_COLLECTION, CONFIG_KEY, config);
  }

  let lastError: string | null = null;
  let auditLogs: AgentBridgeAuditEntry[] = [];

  const mcpServer = createAgentBridgeMcpServer({
    getConfig: () => config,
    remote: {
      listHosts: () => services.getHostsRepository().list(),
      resolvePassword: services.credentials.resolvePassword,
      normalizeUsername: services.credentials.normalizeUsername,
      connectionPool: services.ssh.connectionPool,
    },
    onAudit: (entry) => {
      auditLogs = [entry, ...auditLogs].slice(0, MAX_AUDIT_ENTRIES);
      services.logProjectEvent?.({
        level: entry.ok ? "info" : "error",
        source: "mcp",
        message: formatAuditForProjectLog(entry),
      });
    },
  });

  async function syncServerState(): Promise<void> {
    if (!config.enabled) {
      await mcpServer.stop();
      lastError = null;
      return;
    }
    try {
      await mcpServer.start(config.port, config.bindHost);
      lastError = null;
    } catch (error) {
      lastError = error instanceof Error ? error.message : String(error);
    }
  }

  function buildStatus(): AgentBridgeStatus {
    const activePort = mcpServer.getPort() ?? config.port;
    const hosts = services.getHostsRepository().list().map((host) => ({
      id: host.id,
      name: host.name,
      notes: host.notes ?? null,
    }));
    return {
      running: mcpServer.isRunning(),
      url: `http://127.0.0.1:${activePort}/mcp`,
      networkUrls: config.bindHost === "0.0.0.0" ? listNetworkUrls(activePort) : [],
      error: lastError,
      config,
      hosts,
      auditLogs,
    };
  }

  void syncServerState();

  const unregisterStatus = services.pluginMainMethods.register(
    AGENT_BRIDGE_PLUGIN_ID,
    "getStatus",
    async () => buildStatus(),
  );

  const unregisterUpdateConfig = services.pluginMainMethods.register(
    AGENT_BRIDGE_PLUGIN_ID,
    "updateConfig",
    async (payload: unknown) => {
      const patch = parseAgentBridgeConfigUpdate(payload);
      const next: AgentBridgeConfig = {
        ...config,
        ...patch,
      };
      const needsRestart =
        next.enabled !== config.enabled ||
        next.port !== config.port ||
        next.bindHost !== config.bindHost;
      config = next;
      storage.upsert(AGENT_BRIDGE_PLUGIN_ID, CONFIG_COLLECTION, CONFIG_KEY, config);
      if (needsRestart) {
        await syncServerState();
      }
      return buildStatus();
    },
  );

  const unregisterRotateToken = services.pluginMainMethods.register(
    AGENT_BRIDGE_PLUGIN_ID,
    "rotateToken",
    async () => {
      config = { ...config, token: generateToken() };
      storage.upsert(AGENT_BRIDGE_PLUGIN_ID, CONFIG_COLLECTION, CONFIG_KEY, config);
      return buildStatus();
    },
  );

  const unregisterClearAudit = services.pluginMainMethods.register(
    AGENT_BRIDGE_PLUGIN_ID,
    "clearAuditLogs",
    async () => {
      auditLogs = [];
      return buildStatus();
    },
  );

  return () => {
    unregisterStatus();
    unregisterUpdateConfig();
    unregisterRotateToken();
    unregisterClearAudit();
    void mcpServer.stop();
  };
}
