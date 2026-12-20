use anyhow::{Context, Result};
use chrono::Local;
use hypershell_core::{
    AppSettings, SshHostEntry, SystemLogEntry, TunnelProfile, db_path, load_settings,
    load_ssh_hosts,
};
use parking_lot::Mutex;
use rusqlite::{Connection, OpenFlags, params};
use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use uuid::Uuid;

#[derive(Debug, Clone)]
pub struct ConnectionHistoryEntry {
    pub id: i64,
    pub host_id: Option<String>,
    pub host_name: String,
    pub target: String,
    pub kind: String,
    pub connected_at: String,
}

#[derive(Clone)]
pub struct Storage {
    conn: Arc<Mutex<Connection>>,
}

impl Storage {
    pub fn open_default() -> Result<Self> {
        let path = db_path();
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent)
                .with_context(|| format!("Failed to create config dir {:?}", parent))?;
        }
        Self::open_at(&path)
    }

    pub fn open_at(path: &Path) -> Result<Self> {
        let conn = Connection::open(path)
            .with_context(|| format!("Failed to open SQLite database at {:?}", path))?;
        conn.execute_batch(
            "PRAGMA journal_mode = WAL;
             PRAGMA synchronous = NORMAL;
             PRAGMA foreign_keys = ON;
             PRAGMA busy_timeout = 5000;",
        )?;

        conn.execute_batch(
            "CREATE TABLE IF NOT EXISTS hosts (
                id TEXT PRIMARY KEY,
                name TEXT NOT NULL,
                hostname TEXT NOT NULL,
                port INTEGER NOT NULL DEFAULT 22,
                username TEXT NOT NULL,
                group_name TEXT NOT NULL DEFAULT 'UNGROUPED',
                color TEXT NOT NULL DEFAULT '#059669',
                password TEXT,
                identity_file TEXT,
                passphrase TEXT,
                created_at TEXT NOT NULL,
                updated_at TEXT NOT NULL
            );
            CREATE TABLE IF NOT EXISTS settings (
                key TEXT PRIMARY KEY,
                value TEXT NOT NULL
            );
            CREATE TABLE IF NOT EXISTS tunnels (
                id TEXT PRIMARY KEY,
                host_id TEXT NOT NULL,
                name TEXT NOT NULL,
                local_host TEXT NOT NULL DEFAULT '127.0.0.1',
                local_port INTEGER NOT NULL,
                remote_host TEXT NOT NULL DEFAULT '127.0.0.1',
                remote_port INTEGER NOT NULL,
                created_at TEXT NOT NULL
            );
            CREATE TABLE IF NOT EXISTS system_logs (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                timestamp TEXT NOT NULL,
                level TEXT NOT NULL,
                source TEXT NOT NULL,
                message TEXT NOT NULL,
                detail TEXT
            );
            CREATE TABLE IF NOT EXISTS connection_history (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                host_id TEXT,
                host_name TEXT NOT NULL,
                target TEXT NOT NULL,
                kind TEXT NOT NULL,
                connected_at TEXT NOT NULL
            );
            CREATE TABLE IF NOT EXISTS host_properties (
                host_id TEXT PRIMARY KEY,
                json_data TEXT NOT NULL,
                updated_at TEXT NOT NULL
            );",
        )?;

        let storage = Self {
            conn: Arc::new(Mutex::new(conn)),
        };
        storage.migrate_legacy_files_if_needed()?;
        Ok(storage)
    }

    pub fn electron_hypershell_db_path() -> Option<PathBuf> {
        let base = dirs::config_dir()?;
        let candidates = [
            base.join("HyperShell").join("hypershell.db"),
            base.join("@hypershell").join("desktop").join("hypershell.db"),
        ];
        candidates.into_iter().find(|p| p.exists())
    }

    fn map_electron_color(raw: Option<&str>) -> String {
        match raw.unwrap_or("").trim().to_ascii_lowercase().as_str() {
            "red" => "#ef4444",
            "orange" => "#f97316",
            "yellow" => "#d97706",
            "green" => "#059669",
            "blue" => "#2563eb",
            "cyan" => "#0891b2",
            "purple" => "#7c3aed",
            "pink" => "#db2777",
            hex if hex.starts_with('#') => return hex.to_string(),
            _ => "#059669",
        }
        .to_string()
    }

    pub fn import_from_electron_hypershell(&self) -> Result<usize> {
        let Some(src_path) = Self::electron_hypershell_db_path() else {
            return Ok(0);
        };
        let src = Connection::open_with_flags(
            &src_path,
            OpenFlags::SQLITE_OPEN_READ_ONLY | OpenFlags::SQLITE_OPEN_NO_MUTEX,
        )
        .with_context(|| format!("Failed to open Electron HyperShell DB at {:?}", src_path))?;

        let mut group_names: HashMap<String, String> = HashMap::new();
        if let Ok(mut gstmt) = src.prepare("SELECT id, name FROM host_groups") {
            if let Ok(rows) = gstmt.query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?))) {
                for row in rows.flatten() {
                    group_names.insert(row.0, row.1);
                }
            }
        }

        let mut stmt = src.prepare(
            "SELECT id, name, hostname, port, username, identity_file, color, group_id FROM hosts",
        )?;
        let rows = stmt.query_map([], |r| {
            let group_id: Option<String> = r.get(7)?;
            let group_name = group_id
                .as_deref()
                .and_then(|gid| group_names.get(gid))
                .cloned()
                .unwrap_or_else(|| "UNGROUPED".to_string());
            let color: Option<String> = r.get(6)?;
            Ok(SshHostEntry {
                id: r.get(0)?,
                name: r.get(1)?,
                hostname: r.get(2)?,
                port: r.get::<_, Option<i64>>(3)?.unwrap_or(22) as u16,
                username: r.get::<_, Option<String>>(4)?.unwrap_or_else(|| "root".to_string()),
                group_name,
                color: Self::map_electron_color(color.as_deref()),
                password: None,
                identity_file: r.get(5)?,
                passphrase: None,
            })
        })?;

        let mut imported = 0usize;
        for row in rows.flatten() {
            if self.upsert_host(&row).is_ok() {
                imported += 1;
            }
        }

        if imported > 0 {
            let _ = self.conn.lock().execute(
                "DELETE FROM hosts WHERE hostname = '127.0.0.1' AND name LIKE 'example-server%'",
                [],
            );
            let _ = self.append_log(
                "INFO",
                "app",
                &format!("Imported {imported} host(s) from Electron HyperShell DB"),
                Some(&src_path.display().to_string()),
            );
        }
        Ok(imported)
    }

    fn migrate_legacy_files_if_needed(&self) -> Result<()> {
        let _ = self.import_from_electron_hypershell();

        let count: i64 = self
            .conn
            .lock()
            .query_row("SELECT COUNT(*) FROM hosts", [], |r| r.get(0))?;
        if count == 0 {
            let legacy = load_ssh_hosts();
            for mut h in legacy {
                if h.id.is_empty() {
                    h.id = Uuid::new_v4().to_string();
                }
                let _ = self.upsert_host(&h);
            }
        }

        let has_settings: i64 = self.conn.lock().query_row(
            "SELECT COUNT(*) FROM settings WHERE key = 'app_settings'",
            [],
            |r| r.get(0),
        )?;
        if has_settings == 0 {
            let legacy_settings = load_settings();
            let _ = self.save_settings(&legacy_settings);
        }
        Ok(())
    }

    pub fn load_settings(&self) -> AppSettings {
        let guard = self.conn.lock();
        let raw: Option<String> = guard
            .query_row(
                "SELECT value FROM settings WHERE key = 'app_settings'",
                [],
                |r| r.get(0),
            )
            .ok();
        raw.and_then(|s| serde_json::from_str::<AppSettings>(&s).ok())
            .unwrap_or_default()
    }

    pub fn save_settings(&self, settings: &AppSettings) -> Result<()> {
        let json = serde_json::to_string(settings)?;
        self.conn.lock().execute(
            "INSERT INTO settings (key, value) VALUES ('app_settings', ?1)
             ON CONFLICT(key) DO UPDATE SET value = excluded.value",
            params![json],
        )?;
        Ok(())
    }

    pub fn list_hosts(&self) -> Result<Vec<SshHostEntry>> {
        let guard = self.conn.lock();
        let mut stmt = guard.prepare(
            "SELECT id, name, hostname, port, username, group_name, color, password, identity_file, passphrase
             FROM hosts ORDER BY group_name ASC, name ASC",
        )?;
        let rows = stmt.query_map([], |row| {
            Ok(SshHostEntry {
                id: row.get(0)?,
                name: row.get(1)?,
                hostname: row.get(2)?,
                port: row.get::<_, i64>(3)? as u16,
                username: row.get(4)?,
                group_name: row.get(5)?,
                color: row.get(6)?,
                password: row.get(7)?,
                identity_file: row.get(8)?,
                passphrase: row.get(9)?,
            })
        })?;
        let mut hosts = Vec::new();
        for h in rows {
            hosts.push(h?);
        }
        Ok(hosts)
    }

    pub fn get_host(&self, id: &str) -> Result<Option<SshHostEntry>> {
        let guard = self.conn.lock();
        let mut stmt = guard.prepare(
            "SELECT id, name, hostname, port, username, group_name, color, password, identity_file, passphrase
             FROM hosts WHERE id = ?1",
        )?;
        let mut rows = stmt.query_map(params![id], |row| {
            Ok(SshHostEntry {
                id: row.get(0)?,
                name: row.get(1)?,
                hostname: row.get(2)?,
                port: row.get::<_, i64>(3)? as u16,
                username: row.get(4)?,
                group_name: row.get(5)?,
                color: row.get(6)?,
                password: row.get(7)?,
                identity_file: row.get(8)?,
                passphrase: row.get(9)?,
            })
        })?;
        match rows.next() {
            Some(row) => Ok(Some(row?)),
            None => Ok(None),
        }
    }

    pub fn upsert_host(&self, host: &SshHostEntry) -> Result<String> {
        let id = if host.id.trim().is_empty() {
            Uuid::new_v4().to_string()
        } else {
            host.id.clone()
        };
        let now = Local::now().format("%Y-%m-%d %H:%M:%S").to_string();
        let group = if host.group_name.trim().is_empty() {
            "UNGROUPED"
        } else {
            host.group_name.trim()
        };
        let color = if host.color.trim().is_empty() {
            "#059669"
        } else {
            host.color.trim()
        };
        self.conn.lock().execute(
            "INSERT INTO hosts (id, name, hostname, port, username, group_name, color, password, identity_file, passphrase, created_at, updated_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?11)
             ON CONFLICT(id) DO UPDATE SET
                name = excluded.name,
                hostname = excluded.hostname,
                port = excluded.port,
                username = excluded.username,
                group_name = excluded.group_name,
                color = excluded.color,
                password = excluded.password,
                identity_file = excluded.identity_file,
                passphrase = excluded.passphrase,
                updated_at = excluded.updated_at",
            params![
                id,
                host.name,
                host.hostname,
                host.port as i64,
                host.username,
                group,
                color,
                host.password,
                host.identity_file,
                host.passphrase,
                now
            ],
        )?;
        Ok(id)
    }

    pub fn delete_host(&self, id: &str) -> Result<()> {
        self.conn
            .lock()
            .execute("DELETE FROM hosts WHERE id = ?1", params![id])?;
        Ok(())
    }

    pub fn list_tunnels(&self) -> Result<Vec<TunnelProfile>> {
        let guard = self.conn.lock();
        let mut stmt = guard.prepare(
            "SELECT id, host_id, name, local_host, local_port, remote_host, remote_port
             FROM tunnels ORDER BY created_at DESC",
        )?;
        let rows = stmt.query_map([], |row| {
            Ok(TunnelProfile {
                id: row.get(0)?,
                host_id: row.get(1)?,
                name: row.get(2)?,
                local_host: row.get(3)?,
                local_port: row.get::<_, i64>(4)? as u16,
                remote_host: row.get(5)?,
                remote_port: row.get::<_, i64>(6)? as u16,
            })
        })?;
        let mut list = Vec::new();
        for item in rows {
            list.push(item?);
        }
        Ok(list)
    }

    pub fn upsert_tunnel(&self, tunnel: &TunnelProfile) -> Result<String> {
        let id = if tunnel.id.trim().is_empty() {
            Uuid::new_v4().to_string()
        } else {
            tunnel.id.clone()
        };
        let now = Local::now().format("%Y-%m-%d %H:%M:%S").to_string();
        self.conn.lock().execute(
            "INSERT INTO tunnels (id, host_id, name, local_host, local_port, remote_host, remote_port, created_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)
             ON CONFLICT(id) DO UPDATE SET
                host_id = excluded.host_id,
                name = excluded.name,
                local_host = excluded.local_host,
                local_port = excluded.local_port,
                remote_host = excluded.remote_host,
                remote_port = excluded.remote_port",
            params![
                id,
                tunnel.host_id,
                tunnel.name,
                tunnel.local_host,
                tunnel.local_port as i64,
                tunnel.remote_host,
                tunnel.remote_port as i64,
                now
            ],
        )?;
        Ok(id)
    }

    pub fn delete_tunnel(&self, id: &str) -> Result<()> {
        self.conn
            .lock()
            .execute("DELETE FROM tunnels WHERE id = ?1", params![id])?;
        Ok(())
    }

    pub fn append_log(
        &self,
        level: &str,
        source: &str,
        message: &str,
        detail: Option<&str>,
    ) -> Result<()> {
        let now = Local::now().format("%Y-%m-%d %H:%M:%S").to_string();
        self.conn.lock().execute(
            "INSERT INTO system_logs (timestamp, level, source, message, detail)
             VALUES (?1, ?2, ?3, ?4, ?5)",
            params![now, level, source, message, detail],
        )?;
        Ok(())
    }

    pub fn list_logs(&self, limit: usize) -> Result<Vec<SystemLogEntry>> {
        let guard = self.conn.lock();
        let mut stmt = guard.prepare(
            "SELECT id, timestamp, level, source, message, detail
             FROM system_logs ORDER BY id DESC LIMIT ?1",
        )?;
        let rows = stmt.query_map(params![limit as i64], |row| {
            Ok(SystemLogEntry {
                id: row.get(0)?,
                timestamp: row.get(1)?,
                level: row.get(2)?,
                source: row.get(3)?,
                message: row.get(4)?,
                detail: row.get(5)?,
            })
        })?;
        let mut list = Vec::new();
        for item in rows {
            list.push(item?);
        }
        Ok(list)
    }

    pub fn clear_logs(&self) -> Result<()> {
        self.conn.lock().execute("DELETE FROM system_logs", [])?;
        Ok(())
    }

    pub fn record_connection(
        &self,
        host_id: Option<&str>,
        host_name: &str,
        target: &str,
        kind: &str,
    ) -> Result<()> {
        let now = Local::now().format("%Y-%m-%d %H:%M:%S").to_string();
        self.conn.lock().execute(
            "INSERT INTO connection_history (host_id, host_name, target, kind, connected_at)
             VALUES (?1, ?2, ?3, ?4, ?5)",
            params![host_id, host_name, target, kind, now],
        )?;
        Ok(())
    }

    pub fn list_connection_history(
        &self,
        host_id: Option<&str>,
        limit: usize,
    ) -> Result<Vec<ConnectionHistoryEntry>> {
        let guard = self.conn.lock();
        let mut list = Vec::new();
        if let Some(hid) = host_id {
            let mut stmt = guard.prepare(
                "SELECT id, host_id, host_name, target, kind, connected_at
                 FROM connection_history WHERE host_id = ?1 ORDER BY id DESC LIMIT ?2",
            )?;
            let rows = stmt.query_map(params![hid, limit as i64], |row| {
                Ok(ConnectionHistoryEntry {
                    id: row.get(0)?,
                    host_id: row.get(1)?,
                    host_name: row.get(2)?,
                    target: row.get(3)?,
                    kind: row.get(4)?,
                    connected_at: row.get(5)?,
                })
            })?;
            for item in rows {
                list.push(item?);
            }
        } else {
            let mut stmt = guard.prepare(
                "SELECT id, host_id, host_name, target, kind, connected_at
                 FROM connection_history ORDER BY id DESC LIMIT ?1",
            )?;
            let rows = stmt.query_map(params![limit as i64], |row| {
                Ok(ConnectionHistoryEntry {
                    id: row.get(0)?,
                    host_id: row.get(1)?,
                    host_name: row.get(2)?,
                    target: row.get(3)?,
                    kind: row.get(4)?,
                    connected_at: row.get(5)?,
                })
            })?;
            for item in rows {
                list.push(item?);
            }
        }
        Ok(list)
    }

    pub fn clear_connection_history(&self, host_id: Option<&str>) -> Result<()> {
        let guard = self.conn.lock();
        if let Some(hid) = host_id {
            guard.execute("DELETE FROM connection_history WHERE host_id = ?1", params![hid])?;
        } else {
            guard.execute("DELETE FROM connection_history", [])?;
        }
        Ok(())
    }

    pub fn save_host_properties(&self, host_id: &str, json_data: &str) -> Result<()> {
        let now = Local::now().format("%Y-%m-%d %H:%M:%S").to_string();
        self.conn.lock().execute(
            "INSERT INTO host_properties (host_id, json_data, updated_at)
             VALUES (?1, ?2, ?3)
             ON CONFLICT(host_id) DO UPDATE SET
                json_data = excluded.json_data,
                updated_at = excluded.updated_at",
            params![host_id, json_data, now],
        )?;
        Ok(())
    }

    pub fn load_host_properties(&self, host_id: &str) -> Result<Option<String>> {
        let guard = self.conn.lock();
        let mut stmt = guard.prepare("SELECT json_data FROM host_properties WHERE host_id = ?1")?;
        let mut rows = stmt.query_map(params![host_id], |row| row.get::<_, String>(0))?;
        match rows.next() {
            Some(row) => Ok(Some(row?)),
            None => Ok(None),
        }
    }
}
