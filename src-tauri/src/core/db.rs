use rusqlite::Connection;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::{SystemTime, UNIX_EPOCH};

const MIGRATIONS: &[(i64, &str)] = &[
    (
        1,
        r#"
    CREATE TABLE IF NOT EXISTS clips (
        id INTEGER PRIMARY KEY AUTOINCREMENT,
        kind TEXT NOT NULL,
        content TEXT,
        file_path TEXT,
        source_app TEXT NOT NULL DEFAULT '',
        created_at INTEGER NOT NULL,
        pinned INTEGER NOT NULL DEFAULT 0
    );
    CREATE INDEX IF NOT EXISTS idx_clips_created_at ON clips(created_at DESC);

    CREATE TABLE IF NOT EXISTS notes (
        id INTEGER PRIMARY KEY AUTOINCREMENT,
        title TEXT NOT NULL DEFAULT '',
        body TEXT NOT NULL DEFAULT '',
        updated_at INTEGER NOT NULL
    );

    CREATE TABLE IF NOT EXISTS checklist_items (
        id INTEGER PRIMARY KEY AUTOINCREMENT,
        note_id INTEGER NOT NULL REFERENCES notes(id) ON DELETE CASCADE,
        text TEXT NOT NULL DEFAULT '',
        done INTEGER NOT NULL DEFAULT 0,
        position INTEGER NOT NULL DEFAULT 0
    );
    CREATE INDEX IF NOT EXISTS idx_checklist_note_pos ON checklist_items(note_id, position);

    CREATE TABLE IF NOT EXISTS links (
        id INTEGER PRIMARY KEY AUTOINCREMENT,
        title TEXT NOT NULL,
        url TEXT NOT NULL,
        tags TEXT NOT NULL DEFAULT ''
    );
    "#,
    ),
    (
        2,
        r#"
    CREATE TABLE IF NOT EXISTS cache (
        key TEXT PRIMARY KEY,
        value TEXT NOT NULL,
        fetched_at INTEGER NOT NULL
    );

    CREATE TABLE IF NOT EXISTS screen_time (
        date TEXT NOT NULL,
        app TEXT NOT NULL,
        seconds INTEGER NOT NULL DEFAULT 0,
        PRIMARY KEY (date, app)
    );

    CREATE TABLE IF NOT EXISTS limits (
        app TEXT PRIMARY KEY,
        daily_seconds INTEGER NOT NULL
    );

    CREATE TABLE IF NOT EXISTS events (
        id INTEGER PRIMARY KEY AUTOINCREMENT,
        title TEXT NOT NULL,
        starts_at TEXT NOT NULL,
        source TEXT NOT NULL DEFAULT 'local'
    );
    "#,
    ),
    (
        3,
        r#"
    CREATE TABLE IF NOT EXISTS shelves (
        id INTEGER PRIMARY KEY AUTOINCREMENT,
        name TEXT NOT NULL
    );

    CREATE TABLE IF NOT EXISTS shelf_items (
        id INTEGER PRIMARY KEY AUTOINCREMENT,
        shelf_id INTEGER NOT NULL REFERENCES shelves(id) ON DELETE CASCADE,
        path TEXT NOT NULL,
        position INTEGER NOT NULL DEFAULT 0
    );
    CREATE INDEX IF NOT EXISTS idx_shelf_items_pos ON shelf_items(shelf_id, position);
    "#,
    ),
    (
        4,
        r#"
    CREATE TABLE IF NOT EXISTS ai_usage_daily (
        date TEXT NOT NULL,
        tool TEXT NOT NULL,
        model TEXT NOT NULL,
        input INTEGER NOT NULL DEFAULT 0,
        output INTEGER NOT NULL DEFAULT 0,
        cache_read INTEGER NOT NULL DEFAULT 0,
        cache_write INTEGER NOT NULL DEFAULT 0,
        PRIMARY KEY (date, tool, model)
    );

    CREATE TABLE IF NOT EXISTS ai_log_offsets (
        file_path TEXT PRIMARY KEY,
        bytes_read INTEGER NOT NULL DEFAULT 0,
        last_input INTEGER NOT NULL DEFAULT 0,
        last_output INTEGER NOT NULL DEFAULT 0,
        last_cache_read INTEGER NOT NULL DEFAULT 0
    );

    CREATE TABLE IF NOT EXISTS ai_seen_ids (
        id TEXT PRIMARY KEY
    );
    "#,
    ),
];

/// Shared SQLite database handle with numbered schema migrations.
#[derive(Clone)]
pub struct Db {
    conn: Arc<Mutex<Connection>>,
    data_dir: PathBuf,
}

impl Db {
    /// Opens `%LOCALAPPDATA%\Gexi\gexi.db` and runs pending migrations.
    pub fn open_default() -> anyhow::Result<Self> {
        let base = std::env::var_os("LOCALAPPDATA")
            .map(PathBuf::from)
            .ok_or_else(|| anyhow::anyhow!("LOCALAPPDATA environment variable is not set"))?;
        Self::open_at(base.join("Gexi").join("gexi.db"))
    }

    pub fn open_at(db_path: PathBuf) -> anyhow::Result<Self> {
        let data_dir = db_path
            .parent()
            .map(Path::to_path_buf)
            .unwrap_or_else(|| PathBuf::from("."));
        fs::create_dir_all(&data_dir)?;

        let conn = Connection::open(&db_path)?;
        conn.execute_batch(
            "PRAGMA journal_mode = WAL;
             PRAGMA foreign_keys = ON;
             PRAGMA synchronous = NORMAL;",
        )?;
        Self::migrate(&conn)?;

        Ok(Self {
            conn: Arc::new(Mutex::new(conn)),
            data_dir,
        })
    }

    pub fn clips_dir(&self) -> PathBuf {
        self.data_dir.join("clips")
    }

    pub fn with_conn<F, T>(&self, f: F) -> anyhow::Result<T>
    where
        F: FnOnce(&Connection) -> anyhow::Result<T>,
    {
        let guard = match self.conn.lock() {
            Ok(g) => g,
            Err(poisoned) => poisoned.into_inner(),
        };
        f(&guard)
    }

    fn migrate(conn: &Connection) -> anyhow::Result<()> {
        conn.execute_batch(
            "CREATE TABLE IF NOT EXISTS schema_migrations (
                version INTEGER PRIMARY KEY,
                applied_at INTEGER NOT NULL
            );",
        )?;

        let now = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_secs() as i64)
            .unwrap_or(0);

        for &(version, sql) in MIGRATIONS {
            let applied: bool = conn.query_row(
                "SELECT EXISTS(SELECT 1 FROM schema_migrations WHERE version = ?1)",
                [version],
                |row| row.get(0),
            )?;
            if !applied {
                conn.execute_batch(sql)?;
                conn.execute(
                    "INSERT INTO schema_migrations (version, applied_at) VALUES (?1, ?2)",
                    [version, now],
                )?;
            }
        }
        Ok(())
    }

    /// Exports user tables to a JSON file under `exports/` and returns its path.
    pub fn export_json(&self, settings_json: &str) -> anyhow::Result<PathBuf> {
        let exports_dir = self.data_dir.join("exports");
        fs::create_dir_all(&exports_dir)?;
        let ts = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_secs())
            .unwrap_or(0);
        let out_path = exports_dir.join(format!("gexi-export-{ts}.json"));

        let payload = self.with_conn(|conn| {
            let notes: Vec<(i64, String, String, i64)> = conn
                .prepare("SELECT id, title, body, updated_at FROM notes")?
                .query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)))?
                .filter_map(Result::ok)
                .collect();
            let links: Vec<(i64, String, String, String)> = conn
                .prepare("SELECT id, title, url, tags FROM links")?
                .query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)))?
                .filter_map(Result::ok)
                .collect();
            let events: Vec<(i64, String, String, String)> = conn
                .prepare("SELECT id, title, starts_at, source FROM events")?
                .query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)))?
                .filter_map(Result::ok)
                .collect();
            let ai_daily: Vec<(String, String, String, i64, i64)> = conn
                .prepare("SELECT date, tool, model, input, output FROM ai_usage_daily")?
                .query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?)))?
                .filter_map(Result::ok)
                .collect();

            Ok(serde_json::json!({
                "exported_at": ts,
                "settings": serde_json::from_str::<serde_json::Value>(settings_json).unwrap_or(serde_json::Value::Null),
                "notes": notes,
                "links": links,
                "events": events,
                "ai_usage_daily": ai_daily,
            }))
        })?;

        fs::write(&out_path, serde_json::to_string_pretty(&payload)?)?;
        Ok(out_path)
    }

    /// Deletes all user data from SQLite and removes saved clipboard images.
    pub fn clear_all_data(&self) -> anyhow::Result<()> {
        let clips = self.clips_dir();
        if clips.exists() {
            let _ = fs::remove_dir_all(&clips);
        }
        self.with_conn(|conn| {
            conn.execute_batch(
                "DELETE FROM checklist_items;
                 DELETE FROM notes;
                 DELETE FROM clips;
                 DELETE FROM links;
                 DELETE FROM cache;
                 DELETE FROM screen_time;
                 DELETE FROM limits;
                 DELETE FROM events;
                 DELETE FROM shelf_items;
                 DELETE FROM shelves;
                 DELETE FROM ai_usage_daily;
                 DELETE FROM ai_log_offsets;
                 DELETE FROM ai_seen_ids;",
            )?;
            Ok(())
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn migrations_are_idempotent_and_create_tables() {
        let dir = std::env::temp_dir().join(format!("gexi_db_test_{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        let db_path = dir.join("gexi.db");

        let db = Db::open_at(db_path.clone()).expect("first open should succeed");
        let tables: Vec<String> = db
            .with_conn(|conn| {
                let mut stmt = conn
                    .prepare("SELECT name FROM sqlite_master WHERE type='table' ORDER BY name")?;
                let rows = stmt.query_map([], |row| row.get(0))?;
                let mut out = Vec::new();
                for r in rows {
                    out.push(r?);
                }
                Ok(out)
            })
            .expect("query tables");

        assert!(tables.contains(&"clips".to_string()));
        assert!(tables.contains(&"notes".to_string()));
        assert!(tables.contains(&"checklist_items".to_string()));
        assert!(tables.contains(&"links".to_string()));
        assert!(tables.contains(&"schema_migrations".to_string()));

        // Re-opening must be idempotent.
        let _db2 = Db::open_at(db_path).expect("second open should succeed");
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn export_and_clear_all_data_work() {
        let dir = std::env::temp_dir().join(format!("gexi_db_exp_{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        let db = Db::open_at(dir.join("gexi.db")).expect("open");
        db.with_conn(|conn| {
            conn.execute(
                "INSERT INTO links (title, url, tags) VALUES ('A', 'https://a.com', '')",
                [],
            )?;
            Ok(())
        })
        .expect("insert");

        let exported = db.export_json("{}").expect("export");
        assert!(exported.is_file());
        let txt = fs::read_to_string(&exported).expect("read");
        assert!(txt.contains("https://a.com"));

        db.clear_all_data().expect("clear");
        let count: i64 = db
            .with_conn(|conn| Ok(conn.query_row("SELECT COUNT(*) FROM links", [], |r| r.get(0))?))
            .expect("count");
        assert_eq!(count, 0);

        let _ = fs::remove_dir_all(&dir);
    }
}
