import { createServer, type IncomingMessage, type Server, type ServerResponse } from "node:http";
import { randomUUID, timingSafeEqual } from "node:crypto";
import type { AgentBridgeAuditEntry, AgentBridgeConfig } from "../types";
import {
  downloadRemoteFile,
  execRemoteCommand,
  listRemoteDirectory,
  listVisibleHosts,
  readRemoteTextFile,
  resolveAuthorizedHost,
  uploadLocalFile,
  writeRemoteTextFile,
  type AgentBridgeRemoteServices,
} from "./remoteExecutor";
import {
  execLocalCommand,
  listLocalShells,
  type LocalShellKind,
} from "./localExecutor";

const VALID_LOCAL_SHELLS = new Set<LocalShellKind>(["powershell", "pwsh", "cmd", "bash", "zsh", "sh"]);

function optionalLocalShell(record: Record<string, unknown>, field: string): LocalShellKind | undefined {
  const value = record[field];
  if (value === undefined) return undefined;
  if (typeof value !== "string" || !VALID_LOCAL_SHELLS.has(value as LocalShellKind)) {
    throw new Error(`Parameter "${field}" must be one of: powershell, pwsh, cmd, bash, zsh, sh.`);
  }
  return value as LocalShellKind;
}

function optionalEnvMap(record: Record<string, unknown>, field: string): Record<string, string> | undefined {
  const value = record[field];
  if (value === undefined) return undefined;
  if (!value || typeof value !== "object" || Array.isArray(value)) {
    throw new Error(`Parameter "${field}" must be a key-value object of strings.`);
  }
  const result: Record<string, string> = {};
  for (const [k, v] of Object.entries(value as Record<string, unknown>)) {
    if (typeof v !== "string") {
      throw new Error(`Environment variable "${k}" must be a string.`);
    }
    result[k] = v;
  }
  return result;
}

const MCP_PROTOCOL_VERSION = "2025-03-26";
const MAX_BODY_BYTES = 4 * 1024 * 1024;
const MAX_AUDIT_RESULT_CHARS = 1500;

function redactSensitiveText(text: string): string {
  return text.replace(
    /(["']?\b(?:password|passwd|token|secret|authorization|private[_-]?key)["']?\s*[:=]\s*)(?:"[^"]*"|'[^']*'|[^\s,;}]+)/gi,
    '$1"[REDACTED]"',
  );
}

function truncateText(text: string, maxChars: number): string {
  const cleaned = redactSensitiveText(text).trim();
  if (cleaned.length <= maxChars) return cleaned;
  return `${cleaned.slice(0, maxChars)}…`;
}

function normalizeRemoteAddress(raw: string | undefined): string {
  if (!raw) return "unknown";
  return raw.startsWith("::ffff:") ? raw.slice(7) : raw;
}

function formatCommandForAudit(toolName: string, args: Record<string, unknown>): string | undefined {
  if (toolName === "exec_command" || toolName === "exec_local_command") {
    const cmd = typeof args.command === "string" ? args.command : "";
    const cwd = typeof args.cwd === "string" && args.cwd.trim() ? ` (cwd: ${args.cwd.trim()})` : "";
    return cmd ? truncateText(`${cmd}${cwd}`, 500) : undefined;
  }
  if (toolName === "list_files" || toolName === "read_remote_file" || toolName === "write_remote_file") {
    const remotePath = typeof args.path === "string" ? args.path : "/";
    return `${toolName} ${remotePath}`;
  }
  if (toolName === "upload_file" || toolName === "download_file") {
    const localPath = typeof args.localPath === "string" ? args.localPath : "";
    const remotePath = typeof args.remotePath === "string" ? args.remotePath : "";
    return toolName === "upload_file" ? `${localPath} -> ${remotePath}` : `${remotePath} -> ${localPath}`;
  }
  const keys = Object.keys(args);
  return keys.length > 0 ? truncateText(JSON.stringify(args), 500) : undefined;
}

function formatResultPreview(data: unknown): string {
  if (typeof data === "string") {
    return truncateText(data, MAX_AUDIT_RESULT_CHARS);
  }
  if (data && typeof data === "object" && !Array.isArray(data)) {
    const record = data as Record<string, unknown>;
    if ("exitCode" in record && ("stdout" in record || "stderr" in record)) {
      const parts: string[] = [`exitCode=${String(record.exitCode)}`];
      if (record.timedOut === true) parts.push("timedOut=true");
      const stdout = typeof record.stdout === "string" ? record.stdout.trim() : "";
      const stderr = typeof record.stderr === "string" ? record.stderr.trim() : "";
      if (stdout) parts.push(`stdout:\n${stdout}`);
      if (stderr) parts.push(`stderr:\n${stderr}`);
      return truncateText(parts.join("\n"), MAX_AUDIT_RESULT_CHARS);
    }
  }
  try {
    return truncateText(JSON.stringify(data), MAX_AUDIT_RESULT_CHARS);
  } catch {
    return truncateText(String(data), MAX_AUDIT_RESULT_CHARS);
  }
}

interface JsonRpcRequest {
  jsonrpc?: string;
  id?: string | number | null;
  method?: string;
  params?: Record<string, unknown>;
}

function requireNonEmptyString(
  record: Record<string, unknown>,
  field: string,
  maxLength = 4096,
): string {
  const value = record[field];
  if (typeof value !== "string" || value.trim().length === 0) {
    throw new Error(`Parameter "${field}" must be a non-empty string.`);
  }
  if (value.length > maxLength) {
    throw new Error(`Parameter "${field}" exceeds maximum length (${maxLength}).`);
  }
  return value;
}

function optionalString(
  record: Record<string, unknown>,
  field: string,
  maxLength = 4096,
): string | undefined {
  const value = record[field];
  if (value === undefined) return undefined;
  if (typeof value !== "string" || value.length > maxLength) {
    throw new Error(`Parameter "${field}" must be a string within ${maxLength} characters.`);
  }
  return value;
}

function optionalBoundedInt(
  record: Record<string, unknown>,
  field: string,
  min: number,
  max: number,
): number | undefined {
  const value = record[field];
  if (value === undefined) return undefined;
  if (typeof value !== "number" || !Number.isInteger(value) || value < min || value > max) {
    throw new Error(`Parameter "${field}" must be an integer between ${min} and ${max}.`);
  }
  return value;
}

export const MCP_TOOLS = [
  {
    name: "list_hosts",
    description:
      "List remote hosts managed by HyperShell (returns host aliases/IDs and notes without exposing IP addresses, usernames, or passwords).",
    inputSchema: {
      type: "object",
      properties: {},
      additionalProperties: false,
    },
  },
  {
    name: "exec_command",
    description:
      "Execute a shell command on a HyperShell-managed remote host identified by host name or ID (authentication is handled automatically by HyperShell).",
    inputSchema: {
      type: "object",
      properties: {
        host: { type: "string", description: "Host name or ID from list_hosts" },
        command: { type: "string", description: "Shell command to execute on the remote host" },
        cwd: { type: "string", description: "Optional remote working directory" },
        timeoutSec: { type: "number", description: "Optional timeout in seconds" },
      },
      required: ["host", "command"],
      additionalProperties: false,
    },
  },
  {
    name: "list_files",
    description: "List files and directories at a remote path over SFTP.",
    inputSchema: {
      type: "object",
      properties: {
        host: { type: "string", description: "Host name or ID from list_hosts" },
        path: { type: "string", description: "Remote directory path (default '/')" },
      },
      required: ["host"],
      additionalProperties: false,
    },
  },
  {
    name: "read_remote_file",
    description: "Read a UTF-8 text file from a remote host over SFTP.",
    inputSchema: {
      type: "object",
      properties: {
        host: { type: "string", description: "Host name or ID from list_hosts" },
        path: { type: "string", description: "Remote file path" },
        maxBytes: { type: "number", description: "Maximum bytes to read (default 512KB, max 2MB)" },
      },
      required: ["host", "path"],
      additionalProperties: false,
    },
  },
  {
    name: "write_remote_file",
    description: "Write UTF-8 text content to a remote file over SFTP.",
    inputSchema: {
      type: "object",
      properties: {
        host: { type: "string", description: "Host name or ID from list_hosts" },
        path: { type: "string", description: "Remote file path" },
        content: { type: "string", description: "UTF-8 file content to write" },
      },
      required: ["host", "path", "content"],
      additionalProperties: false,
    },
  },
  {
    name: "upload_file",
    description: "Upload a local file to a remote host over SFTP.",
    inputSchema: {
      type: "object",
      properties: {
        host: { type: "string", description: "Host name or ID from list_hosts" },
        localPath: { type: "string", description: "Absolute local file path" },
        remotePath: { type: "string", description: "Destination remote file path" },
      },
      required: ["host", "localPath", "remotePath"],
      additionalProperties: false,
    },
  },
  {
    name: "download_file",
    description: "Download a remote file to a local path over SFTP.",
    inputSchema: {
      type: "object",
      properties: {
        host: { type: "string", description: "Host name or ID from list_hosts" },
        remotePath: { type: "string", description: "Source remote file path" },
        localPath: { type: "string", description: "Destination local file path" },
      },
      required: ["host", "remotePath", "localPath"],
      additionalProperties: false,
    },
  },
  {
    name: "list_local_shells",
    description:
      "List available local terminal shells (e.g. PowerShell, CMD, Bash, Zsh) on the machine running HyperShell.",
    inputSchema: {
      type: "object",
      properties: {},
      additionalProperties: false,
    },
  },
  {
    name: "exec_local_command",
    description:
      "Execute a command in a local terminal shell (PowerShell, pwsh, CMD, Bash, Zsh, or sh) on the machine running HyperShell. Requires 'Allow local terminal execution' to be enabled in HyperShell MCP settings.",
    inputSchema: {
      type: "object",
      properties: {
        command: { type: "string", description: "Shell command to execute locally" },
        shell: {
          type: "string",
          enum: ["powershell", "pwsh", "cmd", "bash", "zsh", "sh"],
          description: "Optional local shell to use (defaults to pwsh/powershell on Windows, bash/sh on Unix)",
        },
        cwd: { type: "string", description: "Optional local working directory path" },
        timeoutSec: { type: "number", description: "Optional timeout in seconds" },
        env: {
          type: "object",
          additionalProperties: { type: "string" },
          description: "Optional extra environment variables for this command",
        },
      },
      required: ["command"],
      additionalProperties: false,
    },
  },
] as const;

function verifyBearerToken(authHeader: string | undefined, expectedToken: string): boolean {
  if (!authHeader) return false;
  const match = /^Bearer\s+(.+)$/i.exec(authHeader.trim());
  if (!match) return false;
  const provided = Buffer.from(match[1].trim(), "utf8");
  const expected = Buffer.from(expectedToken, "utf8");
  if (provided.length !== expected.length) return false;
  return timingSafeEqual(provided, expected);
}

function readJsonBody(req: IncomingMessage): Promise<string> {
  return new Promise((resolve, reject) => {
    const chunks: Buffer[] = [];
    let total = 0;
    req.on("data", (chunk: Buffer) => {
      total += chunk.length;
      if (total > MAX_BODY_BYTES) {
        reject(new Error("Request body too large"));
        req.destroy();
        return;
      }
      chunks.push(chunk);
    });
    req.on("end", () => resolve(Buffer.concat(chunks).toString("utf8")));
    req.on("error", reject);
  });
}

function sendJson(res: ServerResponse, statusCode: number, payload: unknown): void {
  const body = JSON.stringify(payload);
  res.writeHead(statusCode, {
    "Content-Type": "application/json; charset=utf-8",
    "Content-Length": Buffer.byteLength(body),
    "Cache-Control": "no-store",
  });
  res.end(body);
}

function toolTextResult(data: unknown, isError = false) {
  return {
    content: [
      {
        type: "text",
        text: typeof data === "string" ? data : JSON.stringify(data, null, 2),
      },
    ],
    ...(isError ? { isError: true } : {}),
  };
}

export interface AgentBridgeMcpServer {
  start(port: number, host?: "127.0.0.1" | "0.0.0.0"): Promise<void>;
  stop(): Promise<void>;
  isRunning(): boolean;
  getPort(): number | null;
}

export function createAgentBridgeMcpServer(deps: {
  getConfig: () => AgentBridgeConfig;
  remote: AgentBridgeRemoteServices;
  onAudit: (entry: AgentBridgeAuditEntry) => void;
}): AgentBridgeMcpServer {
  let server: Server | null = null;
  let boundPort: number | null = null;
  const sessionClients = new Map<string, string>();
  const ipClients = new Map<string, string>();
  let lastClientName: string | null = null;

  function resolveCallerLabel(req: IncomingMessage): string {
    const remoteIp = normalizeRemoteAddress(req.socket?.remoteAddress);
    const sessionId = typeof req.headers["mcp-session-id"] === "string" ? req.headers["mcp-session-id"].trim() : "";
    const explicitHeader = typeof req.headers["x-mcp-client"] === "string" ? req.headers["x-mcp-client"].trim() : "";
    const userAgent = typeof req.headers["user-agent"] === "string" ? req.headers["user-agent"].trim() : "";
    const clientName =
      explicitHeader ||
      (sessionId ? sessionClients.get(sessionId) : undefined) ||
      ipClients.get(remoteIp) ||
      lastClientName ||
      (userAgent ? userAgent.slice(0, 64) : "");
    return clientName ? `${clientName} (${remoteIp})` : remoteIp;
  }

  async function executeToolCall(
    name: string,
    rawArgs: Record<string, unknown>,
  ): Promise<{
    result: ReturnType<typeof toolTextResult>;
    hostName: string | null;
    summary: string;
    command?: string;
    resultPreview?: string;
    ok: boolean;
    error?: string;
  }> {
    const config = deps.getConfig();
    const hosts = deps.remote.listHosts();
    const commandText = formatCommandForAudit(name, rawArgs);

    try {
      switch (name) {
        case "list_hosts": {
          const visible = listVisibleHosts(hosts, config);
          return {
            result: toolTextResult({ hosts: visible }),
            hostName: null,
            summary: `Listed ${visible.length} host(s)`,
            command: commandText,
            resultPreview: formatResultPreview({ hosts: visible.map((h) => h.name) }),
            ok: true,
          };
        }

        case "exec_command": {
          if (!config.allowExec) {
            throw new Error("Command execution is disabled in HyperShell AI CLI Bridge settings.");
          }
          const hostQuery = requireNonEmptyString(rawArgs, "host", 256);
          const command = requireNonEmptyString(rawArgs, "command", 32_768);
          const cwd = optionalString(rawArgs, "cwd", 4096);
          const requestedTimeout = optionalBoundedInt(rawArgs, "timeoutSec", 1, 600);
          const host = resolveAuthorizedHost(hosts, hostQuery, config);
          const timeoutSec = Math.min(requestedTimeout ?? config.maxCommandTimeoutSec, config.maxCommandTimeoutSec);
          const output = await execRemoteCommand(host, deps.remote, {
            command,
            cwd,
            timeoutSec,
          });
          return {
            result: toolTextResult(output),
            hostName: host.name,
            summary: command.slice(0, 120),
            command: commandText,
            resultPreview: formatResultPreview(output),
            ok: true,
          };
        }

        case "list_files": {
          if (!config.allowFileRead) {
            throw new Error("File reading is disabled in HyperShell AI CLI Bridge settings.");
          }
          const hostQuery = requireNonEmptyString(rawArgs, "host", 256);
          const remotePath = optionalString(rawArgs, "path", 4096) ?? "/";
          const host = resolveAuthorizedHost(hosts, hostQuery, config);
          const entries = await listRemoteDirectory(host, deps.remote, remotePath);
          return {
            result: toolTextResult({ path: remotePath, entries }),
            hostName: host.name,
            summary: `list ${remotePath}`,
            command: commandText,
            resultPreview: `${entries.length} entries in ${remotePath}`,
            ok: true,
          };
        }

        case "read_remote_file": {
          if (!config.allowFileRead) {
            throw new Error("File reading is disabled in HyperShell AI CLI Bridge settings.");
          }
          const hostQuery = requireNonEmptyString(rawArgs, "host", 256);
          const remotePath = requireNonEmptyString(rawArgs, "path", 4096);
          const maxBytes = optionalBoundedInt(rawArgs, "maxBytes", 1024, 2 * 1024 * 1024);
          const host = resolveAuthorizedHost(hosts, hostQuery, config);
          const file = await readRemoteTextFile(host, deps.remote, remotePath, maxBytes);
          return {
            result: toolTextResult(file),
            hostName: host.name,
            summary: `read ${remotePath}`,
            command: commandText,
            resultPreview: `${file.bytes}B${file.truncated ? " (truncated)" : ""}`,
            ok: true,
          };
        }

        case "write_remote_file": {
          if (!config.allowFileWrite) {
            throw new Error("File writing/uploading is disabled in HyperShell AI CLI Bridge settings.");
          }
          const hostQuery = requireNonEmptyString(rawArgs, "host", 256);
          const remotePath = requireNonEmptyString(rawArgs, "path", 4096);
          if (typeof rawArgs.content !== "string") {
            throw new Error('Parameter "content" must be a string.');
          }
          const host = resolveAuthorizedHost(hosts, hostQuery, config);
          const written = await writeRemoteTextFile(host, deps.remote, remotePath, rawArgs.content);
          return {
            result: toolTextResult({ ok: true, path: remotePath, ...written }),
            hostName: host.name,
            summary: `write ${remotePath} (${written.bytes}B)`,
            command: commandText,
            resultPreview: `wrote ${written.bytes}B to ${remotePath}`,
            ok: true,
          };
        }

        case "upload_file": {
          if (!config.allowFileWrite) {
            throw new Error("File writing/uploading is disabled in HyperShell AI CLI Bridge settings.");
          }
          const hostQuery = requireNonEmptyString(rawArgs, "host", 256);
          const localPath = requireNonEmptyString(rawArgs, "localPath", 4096);
          const remotePath = requireNonEmptyString(rawArgs, "remotePath", 4096);
          const host = resolveAuthorizedHost(hosts, hostQuery, config);
          const transferred = await uploadLocalFile(host, deps.remote, localPath, remotePath);
          return {
            result: toolTextResult({ ok: true, ...transferred }),
            hostName: host.name,
            summary: `upload -> ${remotePath}`,
            command: commandText,
            resultPreview: formatResultPreview(transferred),
            ok: true,
          };
        }

        case "download_file": {
          if (!config.allowFileRead) {
            throw new Error("File reading/downloading is disabled in HyperShell AI CLI Bridge settings.");
          }
          const hostQuery = requireNonEmptyString(rawArgs, "host", 256);
          const remotePath = requireNonEmptyString(rawArgs, "remotePath", 4096);
          const localPath = requireNonEmptyString(rawArgs, "localPath", 4096);
          const host = resolveAuthorizedHost(hosts, hostQuery, config);
          const transferred = await downloadRemoteFile(host, deps.remote, remotePath, localPath);
          return {
            result: toolTextResult({ ok: true, ...transferred }),
            hostName: host.name,
            summary: `download ${remotePath}`,
            command: commandText,
            resultPreview: formatResultPreview(transferred),
            ok: true,
          };
        }

        case "list_local_shells": {
          if (!config.allowLocalExec) {
            throw new Error("Local terminal execution is disabled in HyperShell MCP settings.");
          }
          const info = listLocalShells();
          return {
            result: toolTextResult(info),
            hostName: "local",
            summary: `Listed ${info.shells.filter((s) => s.available).length} local shell(s)`,
            command: commandText,
            resultPreview: `platform=${info.platform}, default=${info.defaultShell}, shells=${info.shells.filter((s) => s.available).map((s) => s.id).join(",")}`,
            ok: true,
          };
        }

        case "exec_local_command": {
          if (!config.allowLocalExec) {
            throw new Error("Local terminal execution is disabled in HyperShell MCP settings.");
          }
          const command = requireNonEmptyString(rawArgs, "command", 32_768);
          const shell = optionalLocalShell(rawArgs, "shell");
          const cwd = optionalString(rawArgs, "cwd", 4096);
          const requestedTimeout = optionalBoundedInt(rawArgs, "timeoutSec", 1, 600);
          const env = optionalEnvMap(rawArgs, "env");
          const timeoutSec = Math.min(requestedTimeout ?? config.maxCommandTimeoutSec, config.maxCommandTimeoutSec);
          const output = await execLocalCommand({
            command,
            shell,
            cwd,
            timeoutSec,
            env,
          });
          return {
            result: toolTextResult(output),
            hostName: `local:${output.shell}`,
            summary: command.slice(0, 120),
            command: commandText,
            resultPreview: formatResultPreview(output),
            ok: true,
          };
        }

        default:
          throw new Error(`Unknown tool: ${name}`);
      }
    } catch (error) {
      const message = error instanceof Error ? error.message : String(error);
      const requestedHost = typeof rawArgs.host === "string" ? rawArgs.host : null;
      return {
        result: toolTextResult(message, true),
        hostName: requestedHost,
        summary: `${name} failed`,
        command: commandText,
        resultPreview: truncateText(message, MAX_AUDIT_RESULT_CHARS),
        ok: false,
        error: message,
      };
    }
  }

  async function handleRpcRequest(req: IncomingMessage, res: ServerResponse): Promise<void> {
    const config = deps.getConfig();
    if (!verifyBearerToken(req.headers.authorization, config.token)) {
      sendJson(res, 401, {
        jsonrpc: "2.0",
        id: null,
        error: { code: -32001, message: "Unauthorized: invalid or missing Bearer token" },
      });
      return;
    }

    let parsed: JsonRpcRequest;
    try {
      const rawBody = await readJsonBody(req);
      parsed = JSON.parse(rawBody) as JsonRpcRequest;
    } catch (error) {
      sendJson(res, 400, {
        jsonrpc: "2.0",
        id: null,
        error: { code: -32700, message: error instanceof Error ? error.message : "Invalid JSON" },
      });
      return;
    }

    const id = parsed.id ?? null;
    const method = parsed.method;

    // Notifications (no id) require HTTP 202 with empty body per MCP Streamable HTTP spec.
    if (parsed.id === undefined && typeof method === "string" && method.startsWith("notifications/")) {
      res.writeHead(202);
      res.end();
      return;
    }

    if (method === "initialize") {
      const clientInfo = parsed.params?.clientInfo;
      if (clientInfo && typeof clientInfo === "object" && !Array.isArray(clientInfo)) {
        const info = clientInfo as Record<string, unknown>;
        const name = typeof info.name === "string" ? info.name.trim() : "";
        const version = typeof info.version === "string" ? info.version.trim() : "";
        if (name) {
          const formatted = version ? `${name}/${version}` : name;
          lastClientName = formatted;
          const remoteIp = normalizeRemoteAddress(req.socket?.remoteAddress);
          ipClients.set(remoteIp, formatted);
          const sessionId = typeof req.headers["mcp-session-id"] === "string" ? req.headers["mcp-session-id"].trim() : "";
          if (sessionId) sessionClients.set(sessionId, formatted);
        }
      }
      sendJson(res, 200, {
        jsonrpc: "2.0",
        id,
        result: {
          protocolVersion: MCP_PROTOCOL_VERSION,
          capabilities: { tools: {} },
          serverInfo: {
            name: "hypershell-agent-bridge",
            version: "1.0.0",
          },
        },
      });
      return;
    }

    if (method === "ping") {
      sendJson(res, 200, { jsonrpc: "2.0", id, result: {} });
      return;
    }

    if (method === "tools/list") {
      sendJson(res, 200, {
        jsonrpc: "2.0",
        id,
        result: { tools: MCP_TOOLS },
      });
      return;
    }

    if (method === "tools/call") {
      const toolName = typeof parsed.params?.name === "string" ? parsed.params.name : "";
      const rawArgs =
        parsed.params?.arguments && typeof parsed.params.arguments === "object" && !Array.isArray(parsed.params.arguments)
          ? (parsed.params.arguments as Record<string, unknown>)
          : {};

      const startedAt = Date.now();
      const caller = resolveCallerLabel(req);
      const outcome = await executeToolCall(toolName, rawArgs);
      deps.onAudit({
        id: randomUUID(),
        timestamp: startedAt,
        tool: toolName || "unknown",
        caller,
        hostName: outcome.hostName,
        summary: outcome.summary,
        ...(outcome.command ? { command: outcome.command } : {}),
        ...(outcome.resultPreview ? { resultPreview: outcome.resultPreview } : {}),
        ok: outcome.ok,
        durationMs: Date.now() - startedAt,
        ...(outcome.error ? { error: outcome.error } : {}),
      });

      sendJson(res, 200, {
        jsonrpc: "2.0",
        id,
        result: outcome.result,
      });
      return;
    }

    sendJson(res, 200, {
      jsonrpc: "2.0",
      id,
      error: { code: -32601, message: `Method not found: ${String(method)}` },
    });
  }

  return {
    async start(port: number, host: "127.0.0.1" | "0.0.0.0" = "127.0.0.1"): Promise<void> {
      await this.stop();
      const nextServer = createServer((req, res) => {
        const urlPath = (req.url ?? "/").split("?")[0];
        if (req.method === "GET" && urlPath === "/health") {
          sendJson(res, 200, { ok: true, service: "hypershell-agent-bridge" });
          return;
        }
        if (req.method === "POST" && (urlPath === "/mcp" || urlPath === "/")) {
          void handleRpcRequest(req, res).catch((error) => {
            sendJson(res, 500, {
              jsonrpc: "2.0",
              id: null,
              error: { code: -32603, message: error instanceof Error ? error.message : "Internal error" },
            });
          });
          return;
        }
        sendJson(res, 404, { error: "Not found" });
      });

      await new Promise<void>((resolve, reject) => {
        nextServer.once("error", reject);
        nextServer.listen(port, host, () => {
          nextServer.removeListener("error", reject);
          resolve();
        });
      });

      server = nextServer;
      const address = nextServer.address();
      boundPort = typeof address === "object" && address ? address.port : port;
    },

    async stop(): Promise<void> {
      const current = server;
      server = null;
      boundPort = null;
      if (!current) return;
      await new Promise<void>((resolve) => {
        current.close(() => resolve());
      });
    },

    isRunning(): boolean {
      return server !== null && server.listening;
    },

    getPort(): number | null {
      return boundPort;
    },
  };
}
