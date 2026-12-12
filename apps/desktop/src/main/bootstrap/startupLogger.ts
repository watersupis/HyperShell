import * as electron from "electron";
import { appendFileSync, mkdirSync } from "node:fs";
import path from "node:path";
import { performance } from "node:perf_hooks";

const startupStartedAt = performance.now();

export function logStartupStage(stage: string, durationMs?: number): void {
  const elapsedMs = performance.now() - startupStartedAt;
  const duration = durationMs === undefined ? "" : ` duration=${durationMs.toFixed(1)}ms`;
  const line = `[startup] pid=${process.pid} elapsed=${elapsedMs.toFixed(1)}ms stage=${stage}${duration}`;

  console.info(line);

  try {
    const userData = typeof electron.app?.getPath === "function" ? electron.app.getPath("userData") : "";
    if (!userData) return;
    const logDirectory = path.join(userData, "logs");
    mkdirSync(logDirectory, { recursive: true });
    appendFileSync(path.join(logDirectory, "startup.log"), `${new Date().toISOString()} ${line}\n`);
  } catch (error) {
    if (!process.env.VITEST) {
      console.warn("[startup] Failed to write startup.log:", error);
    }
  }
}
