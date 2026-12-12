import { spawn, spawnSync } from "node:child_process";
import { existsSync, statSync } from "node:fs";
import { homedir } from "node:os";

const MAX_OUTPUT_BYTES = 256 * 1024;

export type LocalShellKind = "powershell" | "pwsh" | "cmd" | "bash" | "zsh" | "sh";

export interface LocalShellInfo {
  id: LocalShellKind;
  name: string;
  executable: string;
  available: boolean;
  isDefault: boolean;
}

export interface LocalShellListResult {
  platform: NodeJS.Platform;
  arch: string;
  homedir: string;
  defaultShell: LocalShellKind;
  shells: LocalShellInfo[];
}

export interface LocalCommandResult {
  stdout: string;
  stderr: string;
  exitCode: number | null;
  timedOut: boolean;
  truncated: boolean;
  shell: LocalShellKind;
  cwd: string;
}

function commandExists(executable: string): boolean {
  const probe = process.platform === "win32" ? "where" : "which";
  const result = spawnSync(probe, [executable], {
    stdio: "ignore",
    windowsHide: true,
    timeout: 3000,
  });
  return result.status === 0;
}

export function listLocalShells(): LocalShellListResult {
  if (process.platform === "win32") {
    const pwshAvailable = commandExists("pwsh.exe");
    const powershellAvailable = commandExists("powershell.exe");
    const cmdAvailable = commandExists("cmd.exe");
    const defaultShell: LocalShellKind = pwshAvailable
      ? "pwsh"
      : powershellAvailable
        ? "powershell"
        : "cmd";

    return {
      platform: process.platform,
      arch: process.arch,
      homedir: homedir(),
      defaultShell,
      shells: [
        {
          id: "pwsh",
          name: "PowerShell 7 (pwsh)",
          executable: "pwsh.exe",
          available: pwshAvailable,
          isDefault: defaultShell === "pwsh",
        },
        {
          id: "powershell",
          name: "Windows PowerShell",
          executable: "powershell.exe",
          available: powershellAvailable,
          isDefault: defaultShell === "powershell",
        },
        {
          id: "cmd",
          name: "Command Prompt (CMD)",
          executable: "cmd.exe",
          available: cmdAvailable,
          isDefault: defaultShell === "cmd",
        },
      ],
    };
  }

  const bashAvailable = commandExists("bash");
  const zshAvailable = commandExists("zsh");
  const shAvailable = commandExists("sh");
  const envShell = (process.env.SHELL ?? "").toLowerCase();
  const defaultShell: LocalShellKind =
    envShell.includes("zsh") && zshAvailable
      ? "zsh"
      : bashAvailable
        ? "bash"
        : "sh";

  return {
    platform: process.platform,
    arch: process.arch,
    homedir: homedir(),
    defaultShell,
    shells: [
      {
        id: "bash",
        name: "Bash",
        executable: "bash",
        available: bashAvailable,
        isDefault: defaultShell === "bash",
      },
      {
        id: "zsh",
        name: "Zsh",
        executable: "zsh",
        available: zshAvailable,
        isDefault: defaultShell === "zsh",
      },
      {
        id: "sh",
        name: "POSIX sh",
        executable: "sh",
        available: shAvailable,
        isDefault: defaultShell === "sh",
      },
    ],
  };
}

function resolveShellInvocation(
  requestedShell: LocalShellKind | undefined,
  command: string,
): { shell: LocalShellKind; executable: string; args: string[] } {
  const isWin = process.platform === "win32";
  const shell: LocalShellKind =
    requestedShell ?? (isWin ? (commandExists("pwsh.exe") ? "pwsh" : "powershell") : "bash");

  if (shell === "pwsh") {
    return {
      shell,
      executable: isWin ? "pwsh.exe" : "pwsh",
      args: [
        "-NoLogo",
        "-NoProfile",
        "-NonInteractive",
        "-Command",
        `[Console]::OutputEncoding = [System.Text.Encoding]::UTF8; ${command}`,
      ],
    };
  }

  if (shell === "powershell") {
    return {
      shell,
      executable: "powershell.exe",
      args: [
        "-NoLogo",
        "-NoProfile",
        "-NonInteractive",
        "-ExecutionPolicy",
        "Bypass",
        "-Command",
        `[Console]::OutputEncoding = [System.Text.Encoding]::UTF8; ${command}`,
      ],
    };
  }

  if (shell === "cmd") {
    return {
      shell,
      executable: "cmd.exe",
      args: ["/d", "/s", "/c", command],
    };
  }

  if (shell === "zsh") {
    return { shell, executable: "zsh", args: ["-c", command] };
  }

  if (shell === "sh") {
    return { shell, executable: "sh", args: ["-c", command] };
  }

  return { shell: "bash", executable: "bash", args: ["-c", command] };
}

function killProcessTree(pid: number | undefined): void {
  if (!pid) return;
  if (process.platform === "win32") {
    spawnSync("taskkill", ["/pid", String(pid), "/T", "/F"], {
      stdio: "ignore",
      windowsHide: true,
      timeout: 3000,
    });
    return;
  }
  try {
    process.kill(pid, "SIGKILL");
  } catch {
    // Process may already have exited.
  }
}

export function execLocalCommand(options: {
  command: string;
  shell?: LocalShellKind;
  cwd?: string;
  timeoutSec: number;
  env?: Record<string, string>;
}): Promise<LocalCommandResult> {
  const cwd = options.cwd?.trim() ? options.cwd.trim() : homedir();
  if (!existsSync(cwd) || !statSync(cwd).isDirectory()) {
    return Promise.reject(new Error(`Working directory does not exist: ${cwd}`));
  }

  const invocation = resolveShellInvocation(options.shell, options.command);

  return new Promise((resolve, reject) => {
    const child = spawn(invocation.executable, invocation.args, {
      cwd,
      env: options.env ? { ...process.env, ...options.env } : process.env,
      windowsHide: true,
      stdio: ["ignore", "pipe", "pipe"],
    });

    const stdoutChunks: Buffer[] = [];
    const stderrChunks: Buffer[] = [];
    let stdoutBytes = 0;
    let stderrBytes = 0;
    let truncated = false;
    let timedOut = false;
    let settled = false;

    const timer = setTimeout(() => {
      timedOut = true;
      killProcessTree(child.pid);
    }, options.timeoutSec * 1000);

    child.stdout?.on("data", (chunk: Buffer) => {
      if (stdoutBytes >= MAX_OUTPUT_BYTES) {
        truncated = true;
        return;
      }
      const remaining = MAX_OUTPUT_BYTES - stdoutBytes;
      if (chunk.length > remaining) {
        stdoutChunks.push(chunk.subarray(0, remaining));
        stdoutBytes += remaining;
        truncated = true;
      } else {
        stdoutChunks.push(chunk);
        stdoutBytes += chunk.length;
      }
    });

    child.stderr?.on("data", (chunk: Buffer) => {
      if (stderrBytes >= MAX_OUTPUT_BYTES) {
        truncated = true;
        return;
      }
      const remaining = MAX_OUTPUT_BYTES - stderrBytes;
      if (chunk.length > remaining) {
        stderrChunks.push(chunk.subarray(0, remaining));
        stderrBytes += remaining;
        truncated = true;
      } else {
        stderrChunks.push(chunk);
        stderrBytes += chunk.length;
      }
    });

    child.once("error", (error) => {
      if (settled) return;
      settled = true;
      clearTimeout(timer);
      reject(error);
    });

    child.once("close", (code) => {
      if (settled) return;
      settled = true;
      clearTimeout(timer);
      resolve({
        stdout: Buffer.concat(stdoutChunks).toString("utf8"),
        stderr: Buffer.concat(stderrChunks).toString("utf8"),
        exitCode: code,
        timedOut,
        truncated,
        shell: invocation.shell,
        cwd,
      });
    });
  });
}
