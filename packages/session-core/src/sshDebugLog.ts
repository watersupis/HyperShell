import { tmpdir } from "node:os";
import path from "node:path";

export function sshDebugLogPath(sessionId: string): string {
  return path.join(tmpdir(), "hypershell-ssh-debug", `${sessionId}.log`);
}
