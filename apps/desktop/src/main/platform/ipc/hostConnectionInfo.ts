import { hostConnectionInfoSchema, type HostConnectionInfo } from "@hypershell/shared";

/* eslint-disable no-useless-escape */
export const HOST_INFO_COMMAND = `sh -c 'os=Unknown; if [ -r /etc/os-release ]; then . /etc/os-release; os="${'${NAME:-Unknown}'} ${'${VERSION_ID:-}'}"; fi; cpu=$(grep -m1 "model name" /proc/cpuinfo 2>/dev/null | cut -d: -f2- | sed "s/^ *//"); [ -n "$cpu" ] || cpu=$(sysctl -n machdep.cpu.brand_string 2>/dev/null || true); cores=$(getconf _NPROCESSORS_ONLN 2>/dev/null || sysctl -n hw.ncpu 2>/dev/null || true); memory=$(awk "/MemTotal:/ {printf \\\"%.1f GiB\\\", \\\$2/1048576}" /proc/meminfo 2>/dev/null || true); uptime=$(uptime -p 2>/dev/null || uptime 2>/dev/null || true); printf "os=%s\\nhostname=%s\\nkernel=%s\\narchitecture=%s\\ncpu=%s\\ncores=%s\\nmemory=%s\\nuptime=%s\\n" "$os" "$(hostname 2>/dev/null)" "$(uname -r 2>/dev/null)" "$(uname -m 2>/dev/null)" "$cpu" "$cores" "$memory" "$uptime"'`;
/* eslint-enable no-useless-escape */

export function parseSshConnectionInfo(rawSystem: string, rawDebug: string): HostConnectionInfo {
  const values: Record<string, string> = {};
  for (const line of rawSystem.split(/\r?\n/)) {
    const separator = line.indexOf("=");
    if (separator > 0) values[line.slice(0, separator)] = line.slice(separator + 1).trim();
  }
  const debugLines = rawDebug.split(/\r?\n/).map((line) => line.trim());
  const find = (pattern: RegExp): string | null => {
    for (const line of debugLines) {
      const match = line.match(pattern);
      if (match?.[1]) return match[1].trim();
    }
    return null;
  };
  const direction = (from: "client" | "server", field: "cipher" | "MAC"): string | null =>
    find(new RegExp(`\\bkex:\\s+${from}->${from === "client" ? "server" : "client"}\\s+.*?\\b${field}:\\s*([^\\s]+)`, "i"));
  return hostConnectionInfoSchema.parse({
    collectedAt: new Date().toISOString(),
    operatingSystem: values.os || null,
    hostname: values.hostname || null,
    kernel: values.kernel || null,
    architecture: values.architecture || null,
    cpu: [values.cpu, values.cores ? `${values.cores} cores` : null].filter(Boolean).join(" · ") || null,
    memory: values.memory || null,
    uptime: values.uptime || null,
    keyExchange: find(/kex: algorithm: ([^\r\n]+)/i),
    hostKey: find(/kex: host key algorithm: ([^\r\n]+)/i),
    cipherClientToServer: direction("client", "cipher"),
    macClientToServer: direction("client", "MAC"),
    cipherServerToClient: direction("server", "cipher"),
    macServerToClient: direction("server", "MAC"),
  });
}

export async function waitForSshNegotiationLog(
  readLog: () => string,
  wait: (milliseconds: number) => Promise<void> = (milliseconds) =>
    new Promise((resolve) => setTimeout(resolve, milliseconds)),
): Promise<string> {
  let raw = "";
  for (let attempt = 0; attempt < 20; attempt += 1) {
    try {
      raw = readLog();
    } catch {
      raw = "";
    }
    const info = parseSshConnectionInfo("", raw);
    if (info.keyExchange && info.hostKey && info.cipherClientToServer && info.cipherServerToClient) return raw;
    if (attempt < 19) await wait(250);
  }
  return raw;
}
