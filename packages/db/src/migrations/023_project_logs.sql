CREATE TABLE IF NOT EXISTS project_logs (
  id TEXT PRIMARY KEY,
  timestamp INTEGER NOT NULL,
  level TEXT NOT NULL,
  source TEXT NOT NULL,
  message TEXT NOT NULL
);

CREATE INDEX IF NOT EXISTS idx_project_logs_timestamp
  ON project_logs(timestamp DESC);

CREATE TABLE IF NOT EXISTS project_log_state (
  id INTEGER PRIMARY KEY CHECK (id = 1),
  cleared_at INTEGER NOT NULL DEFAULT 0
);
INSERT OR IGNORE INTO project_log_state (id, cleared_at) VALUES (1, 0);
