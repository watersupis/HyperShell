import { useCallback, useEffect, useMemo, useState, type ReactNode } from "react";
import type { PluginSettingsPageProps } from "@hypershell/plugin-api";
import { usePluginI18n } from "@hypershell/plugin-sdk";
import {
  AGENT_BRIDGE_PLUGIN_ID,
  type AgentBridgeConfigUpdate,
  type AgentBridgeStatus,
} from "../types";

type ClientTab = "claude" | "codex" | "antigravity";

function buildClientSnippet(client: ClientTab, url: string, token: string): string {
  if (client === "claude") {
    return `claude mcp add --transport http hypershell ${url} --header "Authorization: Bearer ${token}"`;
  }
  if (client === "codex") {
    return `[mcp_servers.hypershell]\nurl = "${url}"\nhttp_headers = { Authorization = "Bearer ${token}" }`;
  }
  return JSON.stringify(
    {
      mcpServers: {
        hypershell: {
          url,
          headers: {
            Authorization: `Bearer ${token}`,
          },
        },
      },
    },
    null,
    2,
  );
}

export function AgentBridgeSettingsPage({ host }: PluginSettingsPageProps) {
  const { t } = usePluginI18n(host);
  const [status, setStatus] = useState<AgentBridgeStatus | null>(null);
  const [loading, setLoading] = useState(true);
  const [saving, setSaving] = useState(false);
  const [portInput, setPortInput] = useState("17890");
  const [timeoutInput, setTimeoutInput] = useState("60");
  const [showToken, setShowToken] = useState(false);
  const [activeClient, setActiveClient] = useState<ClientTab>("claude");
  const [selectedEndpoint, setSelectedEndpoint] = useState<string>("");
  const [copiedKey, setCopiedKey] = useState<string | null>(null);
  const [loadError, setLoadError] = useState<string | null>(null);

  const loadStatus = useCallback(async () => {
    try {
      const result = (await host.pluginMain.invoke(
        AGENT_BRIDGE_PLUGIN_ID,
        "getStatus",
        {},
      )) as AgentBridgeStatus;
      setStatus(result);
      setPortInput(String(result.config.port));
      setTimeoutInput(String(result.config.maxCommandTimeoutSec));
      setLoadError(null);
    } catch (error) {
      setLoadError(error instanceof Error ? error.message : String(error));
    } finally {
      setLoading(false);
    }
  }, [host]);

  useEffect(() => {
    void loadStatus();
  }, [loadStatus]);

  const applyPatch = useCallback(
    async (patch: AgentBridgeConfigUpdate) => {
      setSaving(true);
      try {
        const next = (await host.pluginMain.invoke(
          AGENT_BRIDGE_PLUGIN_ID,
          "updateConfig",
          patch,
        )) as AgentBridgeStatus;
        setStatus(next);
        setPortInput(String(next.config.port));
        setTimeoutInput(String(next.config.maxCommandTimeoutSec));
      } finally {
        setSaving(false);
      }
    },
    [host],
  );

  const rotateToken = useCallback(async () => {
    setSaving(true);
    try {
      const next = (await host.pluginMain.invoke(
        AGENT_BRIDGE_PLUGIN_ID,
        "rotateToken",
        {},
      )) as AgentBridgeStatus;
      setStatus(next);
    } finally {
      setSaving(false);
    }
  }, [host]);

  const clearAudit = useCallback(async () => {
    const next = (await host.pluginMain.invoke(
      AGENT_BRIDGE_PLUGIN_ID,
      "clearAuditLogs",
      {},
    )) as AgentBridgeStatus;
    setStatus(next);
  }, [host]);

  const copyText = useCallback(async (key: string, text: string) => {
    try {
      await navigator.clipboard?.writeText(text);
      setCopiedKey(key);
      window.setTimeout(() => setCopiedKey((current) => (current === key ? null : current)), 1800);
    } catch {
      // Clipboard may be unavailable in restricted environments.
    }
  }, []);

  const availableEndpoints = useMemo(() => {
    if (!status) return [];
    return [status.url, ...status.networkUrls];
  }, [status]);

  const effectiveEndpoint =
    selectedEndpoint && availableEndpoints.includes(selectedEndpoint)
      ? selectedEndpoint
      : (status?.url ?? "");

  const snippet = useMemo(() => {
    if (!status) return "";
    return buildClientSnippet(activeClient, effectiveEndpoint, status.config.token);
  }, [activeClient, effectiveEndpoint, status]);

  if (loading) {
    return <div className="py-4 text-sm text-text-muted">{t("Loading...")}</div>;
  }

  if (loadError || !status) {
    return (
      <div className="rounded-lg border border-error/30 bg-error/10 p-3 text-sm text-error">
        {loadError ?? t("Unable to load AI CLI Bridge status. Make sure the plugin is enabled and restart HyperShell.")}
      </div>
    );
  }

  const { config } = status;
  const maskedToken = `${config.token.slice(0, 6)}••••••••••••••••${config.token.slice(-4)}`;

  return (
    <div className="space-y-4">
      <div className="rounded-lg border border-border bg-base-900/70 p-3">
        <div className="flex items-center justify-between gap-3">
          <div>
            <div className="flex items-center gap-2 text-sm font-medium text-text-primary">
              <span
                className={`inline-block size-2 rounded-full ${
                  status.running ? "bg-emerald-400" : "bg-text-muted"
                }`}
              />
              {status.running
                ? t("MCP Server Running")
                : t("MCP Server Stopped")}
            </div>
            <div className="mt-0.5 font-mono text-xs text-text-muted">
              {config.bindHost === "0.0.0.0"
                ? `0.0.0.0:${config.port} (${status.url})`
                : status.url}
            </div>
          </div>
          <button
            type="button"
            onClick={() => void loadStatus()}
            className="rounded-md border border-border px-2.5 py-1 text-xs text-text-secondary hover:bg-base-800 hover:text-text-primary"
          >
            {t("Refresh")}
          </button>
        </div>
        {status.error && (
          <div className="mt-2 rounded bg-error/10 px-2.5 py-1.5 text-xs text-error">
            {status.error}
          </div>
        )}
      </div>

      <div>
        <div className="select-none pb-1 pt-1 text-[10px] font-medium uppercase tracking-widest text-text-muted/70">
          {t("Server")}
        </div>

        <SettingRow
          label={t("Enable local MCP bridge")}
          description={t("Start the MCP server so Claude Code, Codex, and Antigravity can operate saved hosts without seeing IPs or passwords")}
        >
          <input
            type="checkbox"
            disabled={saving}
            checked={config.enabled}
            onChange={(event) => void applyPatch({ enabled: event.target.checked })}
            className="size-4 accent-accent"
          />
        </SettingRow>

        <SettingRow
          label={t("Allow WSL / LAN access (0.0.0.0)")}
          description={t("Bind to 0.0.0.0 instead of 127.0.0.1 so CLIs inside WSL2 or LAN can connect with the Bearer token")}
        >
          <input
            type="checkbox"
            disabled={saving}
            checked={config.bindHost === "0.0.0.0"}
            onChange={(event) =>
              void applyPatch({ bindHost: event.target.checked ? "0.0.0.0" : "127.0.0.1" })
            }
            className="size-4 accent-accent"
          />
        </SettingRow>

        <SettingRow
          label={t("Port")}
          description={t("Localhost TCP port (1024–65535)")}
        >
          <div className="flex items-center gap-2">
            <input
              type="number"
              min={1024}
              max={65535}
              value={portInput}
              onChange={(event) => setPortInput(event.target.value)}
              className="w-28 rounded-lg border border-border bg-base-900 px-3 py-1.5 text-sm text-text-primary focus-ring"
            />
            <button
              type="button"
              disabled={saving}
              onClick={() => {
                const parsed = Number.parseInt(portInput, 10);
                if (Number.isInteger(parsed) && parsed >= 1024 && parsed <= 65535) {
                  void applyPatch({ port: parsed });
                }
              }}
              className="rounded-md border border-border px-2.5 py-1.5 text-xs text-text-primary hover:bg-base-800"
            >
              {t("Apply")}
            </button>
          </div>
        </SettingRow>

        <div className="border-b border-border/40 py-2.5 last:border-b-0">
          <div className="text-sm font-medium text-text-primary">{t("Access Token")}</div>
          <div className="mt-0.5 text-xs text-text-muted">
            {t("Required in the Authorization: Bearer header for every MCP request")}
          </div>
          <div className="mt-2 flex items-center gap-1.5">
            <code className="min-w-0 flex-1 truncate rounded-md border border-border bg-base-900 px-2.5 py-1.5 font-mono text-xs text-text-primary">
              {showToken ? config.token : maskedToken}
            </code>
            <button
              type="button"
              onClick={() => setShowToken((value) => !value)}
              className="shrink-0 whitespace-nowrap rounded-md border border-border px-2.5 py-1.5 text-xs text-text-secondary hover:bg-base-800 hover:text-text-primary"
            >
              {showToken ? t("Hide") : t("Show")}
            </button>
            <button
              type="button"
              onClick={() => void copyText("token", config.token)}
              className="shrink-0 whitespace-nowrap rounded-md border border-border px-2.5 py-1.5 text-xs text-text-secondary hover:bg-base-800 hover:text-text-primary"
            >
              {copiedKey === "token" ? t("Copied") : t("Copy")}
            </button>
            <button
              type="button"
              disabled={saving}
              onClick={() => void rotateToken()}
              className="shrink-0 whitespace-nowrap rounded-md border border-border px-2.5 py-1.5 text-xs text-text-secondary hover:bg-base-800 hover:text-text-primary"
            >
              {t("Rotate")}
            </button>
          </div>
        </div>
      </div>

      <div>
        <div className="select-none pb-1 pt-1 text-[10px] font-medium uppercase tracking-widest text-text-muted/70">
          {t("Permissions")}
        </div>

        <SettingRow
          label={t("Allow remote command execution")}
          description={t("Enable the exec_command MCP tool")}
        >
          <input
            type="checkbox"
            disabled={saving}
            checked={config.allowExec}
            onChange={(event) => void applyPatch({ allowExec: event.target.checked })}
            className="size-4 accent-accent"
          />
        </SettingRow>

        <SettingRow
          label={t("Allow local terminal execution")}
          description={t("Enable list_local_shells and exec_local_command (PowerShell / CMD / Shell on this machine)")}
        >
          <input
            type="checkbox"
            disabled={saving}
            checked={config.allowLocalExec}
            onChange={(event) => void applyPatch({ allowLocalExec: event.target.checked })}
            className="size-4 accent-accent"
          />
        </SettingRow>

        <SettingRow
          label={t("Allow file listing, reading, and download")}
          description={t("Enable list_files, read_remote_file, and download_file")}
        >
          <input
            type="checkbox"
            disabled={saving}
            checked={config.allowFileRead}
            onChange={(event) => void applyPatch({ allowFileRead: event.target.checked })}
            className="size-4 accent-accent"
          />
        </SettingRow>

        <SettingRow
          label={t("Allow file writing and upload")}
          description={t("Enable write_remote_file and upload_file")}
        >
          <input
            type="checkbox"
            disabled={saving}
            checked={config.allowFileWrite}
            onChange={(event) => void applyPatch({ allowFileWrite: event.target.checked })}
            className="size-4 accent-accent"
          />
        </SettingRow>

        <SettingRow
          label={t("Command timeout (seconds)")}
          description={t("Maximum execution time per remote command (5–600)")}
        >
          <div className="flex items-center gap-2">
            <input
              type="number"
              min={5}
              max={600}
              value={timeoutInput}
              onChange={(event) => setTimeoutInput(event.target.value)}
              className="w-24 rounded-lg border border-border bg-base-900 px-3 py-1.5 text-sm text-text-primary focus-ring"
            />
            <button
              type="button"
              disabled={saving}
              onClick={() => {
                const parsed = Number.parseInt(timeoutInput, 10);
                if (Number.isInteger(parsed) && parsed >= 5 && parsed <= 600) {
                  void applyPatch({ maxCommandTimeoutSec: parsed });
                }
              }}
              className="rounded-md border border-border px-2.5 py-1.5 text-xs text-text-primary hover:bg-base-800"
            >
              {t("Apply")}
            </button>
          </div>
        </SettingRow>

        <SettingRow
          label={t("Allow all saved hosts")}
          description={t("Uncheck to restrict AI CLIs to specific hosts below")}
        >
          <input
            type="checkbox"
            disabled={saving}
            checked={config.allowAllHosts}
            onChange={(event) => void applyPatch({ allowAllHosts: event.target.checked })}
            className="size-4 accent-accent"
          />
        </SettingRow>

        {!config.allowAllHosts && (
          <div className="mt-2 max-h-40 space-y-1.5 overflow-y-auto rounded-lg border border-border bg-base-900/60 p-2.5">
            {status.hosts.length === 0 ? (
              <div className="text-xs text-text-muted">{t("No saved SSH hosts found.")}</div>
            ) : (
              status.hosts.map((item) => {
                const checked = config.allowedHostIds.includes(item.id);
                return (
                  <label key={item.id} className="flex cursor-pointer items-center gap-2 text-xs text-text-primary">
                    <input
                      type="checkbox"
                      disabled={saving}
                      checked={checked}
                      onChange={(event) => {
                        const nextIds = event.target.checked
                          ? [...config.allowedHostIds, item.id]
                          : config.allowedHostIds.filter((id) => id !== item.id);
                        void applyPatch({ allowedHostIds: nextIds });
                      }}
                      className="size-3.5 accent-accent"
                    />
                    <span className="font-medium">{item.name}</span>
                    {item.notes && <span className="truncate text-text-muted">— {item.notes}</span>}
                  </label>
                );
              })
            )}
          </div>
        )}
      </div>

      <div>
        <div className="select-none pb-2 pt-1 text-[10px] font-medium uppercase tracking-widest text-text-muted/70">
          {t("CLI Quick Setup")}
        </div>

        <div className="flex items-center justify-between gap-2 pb-2">
          <div className="flex gap-1.5">
            {([
              ["claude", "Claude Code"],
              ["codex", "Codex CLI"],
              ["antigravity", "Antigravity"],
            ] as const).map(([id, label]) => (
              <button
                key={id}
                type="button"
                onClick={() => setActiveClient(id)}
                className={`rounded-md px-2.5 py-1 text-xs transition-colors ${
                  activeClient === id
                    ? "bg-accent text-base-950 font-medium"
                    : "border border-border text-text-secondary hover:bg-base-800 hover:text-text-primary"
                }`}
              >
                {label}
              </button>
            ))}
          </div>
          <button
            type="button"
            onClick={() => void copyText("snippet", snippet)}
            className="rounded-md border border-border px-2.5 py-1 text-xs text-text-secondary hover:bg-base-800 hover:text-text-primary"
          >
            {copiedKey === "snippet" ? t("Copied") : t("Copy")}
          </button>
        </div>

        {availableEndpoints.length > 1 && (
          <div className="mb-2 flex items-center gap-2">
            <span className="shrink-0 text-xs text-text-muted">{t("Endpoint")}</span>
            <select
              value={effectiveEndpoint}
              onChange={(event) => setSelectedEndpoint(event.target.value)}
              className="min-w-0 flex-1 rounded-md border border-border bg-base-900 px-2.5 py-1 font-mono text-xs text-text-primary focus-ring"
            >
              {availableEndpoints.map((endpoint) => (
                <option key={endpoint} value={endpoint}>
                  {endpoint}
                </option>
              ))}
            </select>
          </div>
        )}

        <pre className="overflow-x-auto rounded-lg border border-border bg-base-900 p-3 font-mono text-xs leading-relaxed text-text-primary">
          <code>{snippet}</code>
        </pre>
      </div>

      <div>
        <div className="flex items-center justify-between pb-1.5 pt-1">
          <span className="select-none text-[10px] font-medium uppercase tracking-widest text-text-muted/70">
            {t("Recent Activity")}
          </span>
          <div className="flex items-center gap-3">
            <button
              type="button"
              onClick={() => window.dispatchEvent(new CustomEvent("hypershell:open-project-logs"))}
              className="text-xs text-accent hover:underline"
            >
              {t("View in System Logs")}
            </button>
            {status.auditLogs.length > 0 && (
              <button
                type="button"
                onClick={() => void clearAudit()}
                className="text-xs text-text-muted hover:text-text-primary"
              >
                {t("Clear")}
              </button>
            )}
          </div>
        </div>

        <div className="max-h-56 overflow-y-auto rounded-lg border border-border bg-base-900/50">
          {status.auditLogs.length === 0 ? (
            <div className="p-3 text-xs text-text-muted">
              {t("No AI CLI tool calls recorded yet.")}
            </div>
          ) : (
            <div className="divide-y divide-border/50">
              {status.auditLogs.slice(0, 50).map((entry) => (
                <div key={entry.id} className="flex items-start justify-between gap-3 px-3 py-2 text-xs">
                  <div className="min-w-0 flex-1 space-y-0.5">
                    <div className="flex flex-wrap items-center gap-1.5">
                      <span className={entry.ok ? "text-emerald-400" : "text-error"}>
                        {entry.ok ? "●" : "✕"}
                      </span>
                      <span className="font-mono font-medium text-text-primary">{entry.tool}</span>
                      {entry.caller && (
                        <span className="rounded border border-border/70 bg-base-800/80 px-1.5 py-0.5 font-mono text-[10px] text-text-secondary">
                          {entry.caller}
                        </span>
                      )}
                      {entry.hostName && (
                        <span className="rounded bg-base-800 px-1.5 py-0.5 text-[11px] text-text-secondary">
                          {entry.hostName}
                        </span>
                      )}
                    </div>
                    <div className="truncate font-mono text-[11px] text-text-primary/90">
                      {entry.command ?? entry.summary}
                    </div>
                    {(entry.error || entry.resultPreview) && (
                      <div className={`truncate font-mono text-[11px] ${entry.error ? "text-error" : "text-text-muted"}`}>
                        {entry.error ?? entry.resultPreview}
                      </div>
                    )}
                  </div>
                  <div className="shrink-0 text-right text-[11px] text-text-muted">
                    <div>{entry.durationMs}ms</div>
                    <div>{new Date(entry.timestamp).toLocaleTimeString()}</div>
                  </div>
                </div>
              ))}
            </div>
          )}
        </div>
      </div>
    </div>
  );
}

function SettingRow({
  label,
  description,
  children,
}: {
  label: string;
  description?: string;
  children: ReactNode;
}) {
  return (
    <div className="flex items-center justify-between gap-4 border-b border-border/40 py-2.5 last:border-b-0">
      <div className="min-w-0">
        <div className="text-sm font-medium text-text-primary">{label}</div>
        {description && <div className="mt-0.5 text-xs text-text-muted">{description}</div>}
      </div>
      <div className="shrink-0">{children}</div>
    </div>
  );
}
