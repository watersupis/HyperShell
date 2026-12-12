export const AGENT_BRIDGE_PLUGIN_ID = "agent-bridge";
export const DEFAULT_AGENT_BRIDGE_PORT = 17890;

export type AgentBridgeBindHost = "127.0.0.1" | "0.0.0.0";

export interface AgentBridgeConfig {
  enabled: boolean;
  bindHost: AgentBridgeBindHost;
  port: number;
  token: string;
  allowAllHosts: boolean;
  allowedHostIds: string[];
  allowExec: boolean;
  allowLocalExec: boolean;
  allowFileRead: boolean;
  allowFileWrite: boolean;
  maxCommandTimeoutSec: number;
}

export type AgentBridgeConfigUpdate = Partial<Omit<AgentBridgeConfig, "token">>;

export interface AgentBridgeAuditEntry {
  id: string;
  timestamp: number;
  tool: string;
  caller: string;
  hostName: string | null;
  summary: string;
  command?: string;
  resultPreview?: string;
  ok: boolean;
  durationMs: number;
  error?: string;
}

export interface AgentBridgeHostSummary {
  id: string;
  name: string;
  notes: string | null;
}

export interface AgentBridgeStatus {
  running: boolean;
  url: string;
  networkUrls: string[];
  error: string | null;
  config: AgentBridgeConfig;
  hosts: AgentBridgeHostSummary[];
  auditLogs: AgentBridgeAuditEntry[];
}

export function parseStoredAgentBridgeConfig(raw: unknown): AgentBridgeConfig | null {
  if (!raw || typeof raw !== "object" || Array.isArray(raw)) return null;
  const record = raw as Record<string, unknown>;
  if (typeof record.token !== "string" || record.token.length < 16 || record.token.length > 256) {
    return null;
  }
  const port =
    typeof record.port === "number" && Number.isInteger(record.port) && record.port >= 1024 && record.port <= 65535
      ? record.port
      : DEFAULT_AGENT_BRIDGE_PORT;
  const maxCommandTimeoutSec =
    typeof record.maxCommandTimeoutSec === "number" &&
    Number.isInteger(record.maxCommandTimeoutSec) &&
    record.maxCommandTimeoutSec >= 5 &&
    record.maxCommandTimeoutSec <= 600
      ? record.maxCommandTimeoutSec
      : 60;
  const allowedHostIds = Array.isArray(record.allowedHostIds)
    ? record.allowedHostIds.filter((item): item is string => typeof item === "string" && item.length > 0)
    : [];

  const bindHost: AgentBridgeBindHost =
    record.bindHost === "0.0.0.0" ? "0.0.0.0" : "127.0.0.1";

  return {
    enabled: typeof record.enabled === "boolean" ? record.enabled : true,
    bindHost,
    port,
    token: record.token,
    allowAllHosts: typeof record.allowAllHosts === "boolean" ? record.allowAllHosts : true,
    allowedHostIds,
    allowExec: typeof record.allowExec === "boolean" ? record.allowExec : true,
    allowLocalExec: typeof record.allowLocalExec === "boolean" ? record.allowLocalExec : false,
    allowFileRead: typeof record.allowFileRead === "boolean" ? record.allowFileRead : true,
    allowFileWrite: typeof record.allowFileWrite === "boolean" ? record.allowFileWrite : true,
    maxCommandTimeoutSec,
  };
}

export function parseAgentBridgeConfigUpdate(raw: unknown): AgentBridgeConfigUpdate {
  if (!raw || typeof raw !== "object" || Array.isArray(raw)) return {};
  const record = raw as Record<string, unknown>;
  const patch: AgentBridgeConfigUpdate = {};

  if (typeof record.enabled === "boolean") patch.enabled = record.enabled;
  if (record.bindHost === "127.0.0.1" || record.bindHost === "0.0.0.0") {
    patch.bindHost = record.bindHost;
  }
  if (typeof record.port === "number") {
    if (!Number.isInteger(record.port) || record.port < 1024 || record.port > 65535) {
      throw new Error("Port must be an integer between 1024 and 65535");
    }
    patch.port = record.port;
  }
  if (typeof record.allowAllHosts === "boolean") patch.allowAllHosts = record.allowAllHosts;
  if (Array.isArray(record.allowedHostIds)) {
    patch.allowedHostIds = record.allowedHostIds.filter(
      (item): item is string => typeof item === "string" && item.length > 0,
    );
  }
  if (typeof record.allowExec === "boolean") patch.allowExec = record.allowExec;
  if (typeof record.allowLocalExec === "boolean") patch.allowLocalExec = record.allowLocalExec;
  if (typeof record.allowFileRead === "boolean") patch.allowFileRead = record.allowFileRead;
  if (typeof record.allowFileWrite === "boolean") patch.allowFileWrite = record.allowFileWrite;
  if (typeof record.maxCommandTimeoutSec === "number") {
    if (
      !Number.isInteger(record.maxCommandTimeoutSec) ||
      record.maxCommandTimeoutSec < 5 ||
      record.maxCommandTimeoutSec > 600
    ) {
      throw new Error("Command timeout must be an integer between 5 and 600 seconds");
    }
    patch.maxCommandTimeoutSec = record.maxCommandTimeoutSec;
  }

  return patch;
}
