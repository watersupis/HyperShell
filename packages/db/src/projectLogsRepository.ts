import type { SqliteDatabase } from "./index";

export type ProjectLogLevel = "debug" | "info" | "warn" | "error";
export interface ProjectLogRecord {
  id: string;
  timestamp: number;
  level: ProjectLogLevel;
  source: string;
  message: string;
}

export function createProjectLogsRepository(db: SqliteDatabase) {
  const insert = db.prepare(`
    INSERT OR REPLACE INTO project_logs (id, timestamp, level, source, message)
    VALUES (@id, @timestamp, @level, @source, @message)
  `);
  const list = db.prepare(`
    SELECT id, timestamp, level, source, message FROM project_logs
    WHERE (@level IS NULL OR level = @level)
    ORDER BY timestamp DESC LIMIT @limit
  `);
  const clear = db.prepare("DELETE FROM project_logs");
  const getClearedAt = db.prepare("SELECT cleared_at FROM project_log_state WHERE id = 1");
  const markCleared = db.prepare("UPDATE project_log_state SET cleared_at = ? WHERE id = 1");
  const prune = db.prepare(`
    DELETE FROM project_logs WHERE id IN (
      SELECT id FROM project_logs ORDER BY timestamp DESC LIMIT -1 OFFSET 5000
    )
  `);
  return {
    append(record: ProjectLogRecord): boolean {
      const state = getClearedAt.get() as { cleared_at: number } | undefined;
      if (state && record.timestamp < state.cleared_at) return false;
      insert.run(record);
      prune.run();
      return true;
    },
    list(options: { limit?: number; level?: ProjectLogLevel } = {}): ProjectLogRecord[] {
      return list.all({ limit: options.limit ?? 1000, level: options.level ?? null }) as ProjectLogRecord[];
    },
    clear(): void {
      db.transaction(() => {
        clear.run();
        markCleared.run(Date.now());
      })();
    }
  };
}
