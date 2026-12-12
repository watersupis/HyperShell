import { existsSync, mkdirSync, readFileSync } from "node:fs";
import { homedir } from "node:os";
import path from "node:path";
import type { HostRecord } from "@hypershell/db";
import type { PooledConnection, ResolvedAuth, Ssh2ConnectionPool } from "@hypershell/session-core";
import type { AgentBridgeConfig, AgentBridgeHostSummary } from "../types";

interface SshExecStreamLike {
  on(event: "data", listener: (chunk: Buffer | string) => void): this;
  on(event: "error", listener: (error: Error) => void): this;
  on(event: "close", listener: (code: number | null, signal: string | null) => void): this;
  stderr: {
    on(event: "data", listener: (chunk: Buffer | string) => void): unknown;
  };
  close(): void;
}

interface SftpReadStreamLike {
  on(event: "data", listener: (chunk: Buffer | string) => void): this;
  on(event: "error", listener: (error: Error) => void): this;
  on(event: "close" | "end", listener: () => void): this;
  destroy(): void;
}

interface SftpWriteStreamLike {
  on(event: "error", listener: (error: Error) => void): this;
  on(event: "close", listener: () => void): this;
  end(data: Buffer): void;
}

interface SftpDirEntryLike {
  filename: string;
  attrs: { mode: number; size: number; mtime: number };
}

interface SftpWrapperLike {
  readdir(path: string, callback: (error: Error | undefined, list: SftpDirEntryLike[]) => void): void;
  createReadStream(path: string): SftpReadStreamLike;
  createWriteStream(path: string): SftpWriteStreamLike;
  fastPut(localPath: string, remotePath: string, callback: (error?: Error | null) => void): void;
  fastGet(remotePath: string, localPath: string, callback: (error?: Error | null) => void): void;
  end(): void;
}

interface SshClientLike {
  exec(command: string, callback: (error: Error | undefined, stream: SshExecStreamLike) => void): void;
  sftp(callback: (error: Error | undefined, sftp: SftpWrapperLike) => void): void;
}

const MAX_EXEC_OUTPUT_BYTES = 256 * 1024;
const DEFAULT_READ_MAX_BYTES = 512 * 1024;
const MAX_READ_WRITE_BYTES = 2 * 1024 * 1024;

export interface AgentBridgeRemoteServices {
  listHosts(): HostRecord[];
  resolvePassword(
    profileId: string,
    options: {
      transport: "ssh" | "sftp";
      cacheLookup?: { hostname: string; port: number; username: string };
    },
  ): Promise<string | undefined>;
  normalizeUsername(username: string | undefined): string | undefined;
  connectionPool: Ssh2ConnectionPool;
}

export interface ExecCommandResult {
  exitCode: number | null;
  signal: string | null;
  stdout: string;
  stderr: string;
  truncated: boolean;
}

export interface RemoteFileEntry {
  name: string;
  path: string;
  isDirectory: boolean;
  size: number;
  modifiedAt: string;
}

export function listVisibleHosts(
  hosts: HostRecord[],
  config: AgentBridgeConfig,
): AgentBridgeHostSummary[] {
  const allowed = new Set(config.allowedHostIds);
  return hosts
    .filter((host) => config.allowAllHosts || allowed.has(host.id))
    .map((host) => ({
      id: host.id,
      name: host.name,
      notes: host.notes ?? null,
    }));
}

export function resolveAuthorizedHost(
  hosts: HostRecord[],
  query: string,
  config: AgentBridgeConfig,
): HostRecord {
  const trimmed = query.trim();
  if (!trimmed) {
    throw new Error("Host identifier is required (use a host name or id from list_hosts).");
  }

  const lower = trimmed.toLowerCase();
  const exactId = hosts.find((item) => item.id === trimmed);
  const exactName = exactId ?? hosts.find((item) => item.name.toLowerCase() === lower);
  const host = exactName;

  if (!host) {
    throw new Error(`Unknown host "${trimmed}". Call list_hosts to see available host aliases.`);
  }

  if (!config.allowAllHosts && !config.allowedHostIds.includes(host.id)) {
    throw new Error(`Access to host "${host.name}" is disabled in HyperShell AI CLI Bridge settings.`);
  }

  return host;
}

function expandHomePath(filePath: string): string {
  if (filePath.startsWith("~/") || filePath.startsWith("~\\")) {
    return path.join(homedir(), filePath.slice(2));
  }
  return filePath;
}

function defaultSshAgentSocket(): string | undefined {
  if (process.env.SSH_AUTH_SOCK) return process.env.SSH_AUTH_SOCK;
  if (process.platform === "win32") return "\\\\.\\pipe\\openssh-ssh-agent";
  return undefined;
}

function tryReadFirstPrivateKey(identityFile?: string | null): Buffer | undefined {
  const candidates: string[] = [];
  if (identityFile?.trim()) {
    candidates.push(expandHomePath(identityFile.trim()));
  }
  const sshDir = path.join(homedir(), ".ssh");
  for (const name of ["id_ed25519", "id_ecdsa", "id_rsa"]) {
    candidates.push(path.join(sshDir, name));
  }
  for (const candidate of candidates) {
    try {
      if (existsSync(candidate)) {
        return readFileSync(candidate);
      }
    } catch {
      // Try next candidate key.
    }
  }
  return undefined;
}

async function resolveHostAuth(
  host: HostRecord,
  services: AgentBridgeRemoteServices,
): Promise<ResolvedAuth> {
  const username = host.username?.trim() || "root";
  const cacheUsername = services.normalizeUsername(username);
  const password = await services.resolvePassword(host.id, {
    transport: "ssh",
    ...(cacheUsername
      ? { cacheLookup: { hostname: host.hostname, port: host.port, username: cacheUsername } }
      : {}),
  });

  if (host.authMethod === "password" && password) {
    return { type: "password", password };
  }

  if (host.authMethod === "agent") {
    const agent = defaultSshAgentSocket();
    if (agent) return { type: "agent", agent };
  }

  const privateKey = tryReadFirstPrivateKey(host.identityFile);
  if (privateKey) {
    return { type: "key", privateKey, ...(password ? { passphrase: password } : {}) };
  }

  if (password) {
    return { type: "password", password };
  }

  const agent = defaultSshAgentSocket();
  if (agent) {
    return { type: "agent", agent };
  }

  throw new Error(
    `No usable credentials found for host "${host.name}". Configure authentication in HyperShell first.`,
  );
}

async function withPooledClient<T>(
  host: HostRecord,
  services: AgentBridgeRemoteServices,
  run: (client: SshClientLike) => Promise<T>,
): Promise<T> {
  const auth = await resolveHostAuth(host, services);
  const pooled: PooledConnection = await services.connectionPool.acquire({
    hostname: host.hostname,
    port: host.port || 22,
    username: host.username?.trim() || "root",
    auth,
    keepAliveSeconds: host.keepAliveInterval ?? 30,
  });

  try {
    return await run(pooled.client as unknown as SshClientLike);
  } finally {
    services.connectionPool.release(pooled.connectionId, pooled.consumerId);
  }
}

function openSftp(client: SshClientLike): Promise<SftpWrapperLike> {
  return new Promise((resolve, reject) => {
    client.sftp((error, sftp) => {
      if (error || !sftp) reject(error ?? new Error("Failed to open SFTP subsystem"));
      else resolve(sftp);
    });
  });
}

function shellQuote(value: string): string {
  return `'${value.replace(/'/g, "'\\''")}'`;
}

export async function execRemoteCommand(
  host: HostRecord,
  services: AgentBridgeRemoteServices,
  params: { command: string; cwd?: string; timeoutSec: number },
): Promise<ExecCommandResult> {
  const fullCommand = params.cwd?.trim()
    ? `cd -- ${shellQuote(params.cwd.trim())} && ${params.command}`
    : params.command;

  return withPooledClient(host, services, (client) => new Promise<ExecCommandResult>((resolve, reject) => {
    client.exec(fullCommand, (err, stream) => {
      if (err || !stream) {
        reject(err ?? new Error("Failed to start remote command"));
        return;
      }

      const stdoutChunks: Buffer[] = [];
      const stderrChunks: Buffer[] = [];
      let stdoutBytes = 0;
      let stderrBytes = 0;
      let truncated = false;
      let settled = false;

      const finish = (fn: () => void) => {
        if (settled) return;
        settled = true;
        clearTimeout(timer);
        fn();
      };

      const timer = setTimeout(() => {
        try {
          stream.close();
        } catch {
          // Ignore close errors after timeout.
        }
        finish(() => {
          reject(new Error(`Command timed out after ${params.timeoutSec}s on host "${host.name}"`));
        });
      }, params.timeoutSec * 1000);

      stream.on("data", (chunk: Buffer | string) => {
        const buf = Buffer.isBuffer(chunk) ? chunk : Buffer.from(chunk);
        if (stdoutBytes < MAX_EXEC_OUTPUT_BYTES) {
          const remaining = MAX_EXEC_OUTPUT_BYTES - stdoutBytes;
          stdoutChunks.push(buf.length > remaining ? buf.subarray(0, remaining) : buf);
          stdoutBytes += Math.min(buf.length, remaining);
          if (buf.length > remaining) truncated = true;
        } else {
          truncated = true;
        }
      });

      stream.stderr.on("data", (chunk: Buffer | string) => {
        const buf = Buffer.isBuffer(chunk) ? chunk : Buffer.from(chunk);
        if (stderrBytes < MAX_EXEC_OUTPUT_BYTES) {
          const remaining = MAX_EXEC_OUTPUT_BYTES - stderrBytes;
          stderrChunks.push(buf.length > remaining ? buf.subarray(0, remaining) : buf);
          stderrBytes += Math.min(buf.length, remaining);
          if (buf.length > remaining) truncated = true;
        } else {
          truncated = true;
        }
      });

      stream.on("error", (streamErr: Error) => {
        finish(() => reject(streamErr));
      });

      stream.on("close", (code: number | null, signal: string | null) => {
        finish(() => {
          resolve({
            exitCode: typeof code === "number" ? code : null,
            signal: typeof signal === "string" ? signal : null,
            stdout: Buffer.concat(stdoutChunks).toString("utf8"),
            stderr: Buffer.concat(stderrChunks).toString("utf8"),
            truncated,
          });
        });
      });
    });
  }));
}

export async function listRemoteDirectory(
  host: HostRecord,
  services: AgentBridgeRemoteServices,
  remotePath: string,
): Promise<RemoteFileEntry[]> {
  const normalizedBase = remotePath.trim() || "/";
  return withPooledClient(host, services, async (client) => {
    const sftp = await openSftp(client);
    try {
      const entries = await new Promise<Array<{ filename: string; attrs: { mode: number; size: number; mtime: number } }>>(
        (resolve, reject) => {
          sftp.readdir(normalizedBase, (error, list) => {
            if (error) reject(error);
            else resolve(list);
          });
        },
      );
      return entries
        .map((entry) => {
          const isDirectory = (entry.attrs.mode & 0o170000) === 0o040000;
          const fullPath = normalizedBase === "/"
            ? `/${entry.filename}`
            : `${normalizedBase.replace(/\/+$/, "")}/${entry.filename}`;
          return {
            name: entry.filename,
            path: fullPath,
            isDirectory,
            size: entry.attrs.size,
            modifiedAt: new Date(entry.attrs.mtime * 1000).toISOString(),
          };
        })
        .sort((a, b) => Number(b.isDirectory) - Number(a.isDirectory) || a.name.localeCompare(b.name));
    } finally {
      sftp.end();
    }
  });
}

export async function readRemoteTextFile(
  host: HostRecord,
  services: AgentBridgeRemoteServices,
  remotePath: string,
  maxBytes = DEFAULT_READ_MAX_BYTES,
): Promise<{ content: string; bytes: number; truncated: boolean }> {
  const limit = Math.max(1024, Math.min(MAX_READ_WRITE_BYTES, maxBytes));
  return withPooledClient(host, services, async (client) => {
    const sftp = await openSftp(client);
    try {
      const chunks: Buffer[] = [];
      let total = 0;
      let truncated = false;

      await new Promise<void>((resolve, reject) => {
        const stream = sftp.createReadStream(remotePath);
        stream.on("data", (chunk: Buffer | string) => {
          const buf = Buffer.isBuffer(chunk) ? chunk : Buffer.from(chunk);
          if (total < limit) {
            const remaining = limit - total;
            chunks.push(buf.length > remaining ? buf.subarray(0, remaining) : buf);
            total += Math.min(buf.length, remaining);
            if (buf.length > remaining) {
              truncated = true;
              stream.destroy();
            }
          } else {
            truncated = true;
            stream.destroy();
          }
        });
        stream.on("error", (error: Error) => {
          if (truncated) resolve();
          else reject(error);
        });
        stream.on("close", () => resolve());
        stream.on("end", () => resolve());
      });

      const content = Buffer.concat(chunks).toString("utf8");
      return { content, bytes: total, truncated };
    } finally {
      sftp.end();
    }
  });
}

export async function writeRemoteTextFile(
  host: HostRecord,
  services: AgentBridgeRemoteServices,
  remotePath: string,
  content: string,
): Promise<{ bytes: number }> {
  const buffer = Buffer.from(content, "utf8");
  if (buffer.length > MAX_READ_WRITE_BYTES) {
    throw new Error(`Content exceeds maximum allowed size (${MAX_READ_WRITE_BYTES} bytes). Use upload_file for larger files.`);
  }
  return withPooledClient(host, services, async (client) => {
    const sftp = await openSftp(client);
    try {
      await new Promise<void>((resolve, reject) => {
        const stream = sftp.createWriteStream(remotePath);
        stream.on("error", reject);
        stream.on("close", () => resolve());
        stream.end(buffer);
      });
      return { bytes: buffer.length };
    } finally {
      sftp.end();
    }
  });
}

export async function uploadLocalFile(
  host: HostRecord,
  services: AgentBridgeRemoteServices,
  localPath: string,
  remotePath: string,
): Promise<{ localPath: string; remotePath: string }> {
  const resolvedLocal = path.resolve(expandHomePath(localPath));
  if (!existsSync(resolvedLocal)) {
    throw new Error(`Local file not found: ${resolvedLocal}`);
  }
  return withPooledClient(host, services, async (client) => {
    const sftp = await openSftp(client);
    try {
      await new Promise<void>((resolve, reject) => {
        sftp.fastPut(resolvedLocal, remotePath, (error) => {
          if (error) reject(error);
          else resolve();
        });
      });
      return { localPath: resolvedLocal, remotePath };
    } finally {
      sftp.end();
    }
  });
}

export async function downloadRemoteFile(
  host: HostRecord,
  services: AgentBridgeRemoteServices,
  remotePath: string,
  localPath: string,
): Promise<{ remotePath: string; localPath: string }> {
  const resolvedLocal = path.resolve(expandHomePath(localPath));
  mkdirSync(path.dirname(resolvedLocal), { recursive: true });
  return withPooledClient(host, services, async (client) => {
    const sftp = await openSftp(client);
    try {
      await new Promise<void>((resolve, reject) => {
        sftp.fastGet(remotePath, resolvedLocal, (error) => {
          if (error) reject(error);
          else resolve();
        });
      });
      return { remotePath, localPath: resolvedLocal };
    } finally {
      sftp.end();
    }
  });
}
