use serde::Serialize;
use std::fs;
use std::path::PathBuf;
use std::time::{SystemTime, UNIX_EPOCH};

use crate::core::bus::AppEvent;
use crate::core::db::Db;
use crate::core::module::{Module, ModuleCtx, ModuleHandle};
use crate::platform::{self, ClipboardCapture, ClipboardPayload, ClipboardWatcher};

const DENYLISTED_EXES: &[&str] = &[
    "1password.exe",
    "bitwarden.exe",
    "dashlane.exe",
    "enpass.exe",
    "keepass.exe",
    "keepassxc.exe",
    "lastpass.exe",
    "protonpass.exe",
    "roboform.exe",
];

const EXCLUDED_FORMATS: &[&str] = &[
    "ExcludeClipboardContentFromMonitorProcessing",
    "Clipboard Viewer Ignore",
];

const MAX_UNPINNED_CLIPS: i64 = 200;

#[derive(Debug, Clone, Serialize)]
pub struct ClipItem {
    pub id: i64,
    pub kind: String,
    pub content: Option<String>,
    pub file_path: Option<String>,
    pub source_app: String,
    pub created_at: i64,
    pub pinned: bool,
}

/// Returns `true` when the clipboard update must be skipped (PR-02).
pub fn should_exclude(
    source_exe: &str,
    format_names: &[String],
    can_include_in_history: Option<u32>,
) -> bool {
    if can_include_in_history == Some(0) {
        return true;
    }

    let exe_lower = source_exe.trim().to_ascii_lowercase();
    if DENYLISTED_EXES.iter().any(|&d| exe_lower == d) {
        return true;
    }

    format_names.iter().any(|fmt| {
        EXCLUDED_FORMATS
            .iter()
            .any(|excl| fmt.eq_ignore_ascii_case(excl))
    })
}

fn classify_text(text: &str) -> &'static str {
    let trimmed = text.trim();
    if trimmed.starts_with("http://") || trimmed.starts_with("https://") {
        "link"
    } else {
        "text"
    }
}

fn store_capture(db: &Db, capture: ClipboardCapture) -> anyhow::Result<bool> {
    if should_exclude(
        &capture.source_exe,
        &capture.format_names,
        capture.can_include_in_history,
    ) {
        return Ok(false);
    }

    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0);

    match capture.payload {
        ClipboardPayload::Text(text) => {
            let kind = classify_text(&text);
            db.with_conn(|conn| {
                // Skip exact duplicate of the most recent clip.
                let last: Option<String> = conn
                    .query_row(
                        "SELECT content FROM clips ORDER BY id DESC LIMIT 1",
                        [],
                        |row| row.get(0),
                    )
                    .ok()
                    .flatten();
                if last.as_deref() == Some(text.as_str()) {
                    return Ok(false);
                }

                conn.execute(
                    "INSERT INTO clips (kind, content, file_path, source_app, created_at, pinned)
                     VALUES (?1, ?2, NULL, ?3, ?4, 0)",
                    rusqlite::params![kind, text, capture.source_exe, now],
                )?;
                trim_unpinned(conn)?;
                Ok(true)
            })
        }
        ClipboardPayload::PngImage(bytes) => {
            let clips_dir = db.clips_dir();
            fs::create_dir_all(&clips_dir)?;
            let millis = SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .map(|d| d.as_millis())
                .unwrap_or(0);
            let file_path = clips_dir.join(format!("clip_{millis}.png"));
            fs::write(&file_path, bytes)?;
            let path_str = file_path.to_string_lossy().to_string();

            db.with_conn(|conn| {
                conn.execute(
                    "INSERT INTO clips (kind, content, file_path, source_app, created_at, pinned)
                     VALUES ('image', NULL, ?1, ?2, ?3, 0)",
                    rusqlite::params![path_str, capture.source_exe, now],
                )?;
                trim_unpinned(conn)?;
                Ok(true)
            })
        }
    }
}

fn trim_unpinned(conn: &rusqlite::Connection) -> anyhow::Result<()> {
    let mut stmt = conn.prepare(
        "SELECT id, file_path FROM clips
         WHERE pinned = 0
         ORDER BY created_at DESC, id DESC
         LIMIT -1 OFFSET ?1",
    )?;
    let stale: Vec<(i64, Option<String>)> = stmt
        .query_map([MAX_UNPINNED_CLIPS], |row| Ok((row.get(0)?, row.get(1)?)))?
        .filter_map(Result::ok)
        .collect();

    for (id, file_path) in stale {
        if let Some(p) = file_path {
            let _ = fs::remove_file(PathBuf::from(p));
        }
        conn.execute("DELETE FROM clips WHERE id = ?1", [id])?;
    }
    Ok(())
}

pub fn list_clips(db: &Db, query: &str, kind: Option<&str>) -> anyhow::Result<Vec<ClipItem>> {
    db.with_conn(|conn| {
        let like = format!("%{}%", query.trim());
        let kind_filter = kind.unwrap_or("").trim();
        let mut stmt = conn.prepare(
            "SELECT id, kind, content, file_path, source_app, created_at, pinned
             FROM clips
             WHERE (?1 = '' OR kind = ?1)
               AND (?2 = '%%' OR COALESCE(content, '') LIKE ?2 OR source_app LIKE ?2)
             ORDER BY pinned DESC, created_at DESC, id DESC
             LIMIT 100",
        )?;

        let rows = stmt.query_map(rusqlite::params![kind_filter, like], |row| {
            Ok(ClipItem {
                id: row.get(0)?,
                kind: row.get(1)?,
                content: row.get(2)?,
                file_path: row.get(3)?,
                source_app: row.get(4)?,
                created_at: row.get(5)?,
                pinned: row.get::<_, i64>(6)? != 0,
            })
        })?;

        let mut items = Vec::new();
        for r in rows {
            items.push(r?);
        }
        Ok(items)
    })
}

pub fn copy_clip(db: &Db, id: i64) -> anyhow::Result<()> {
    let content: Option<String> = db.with_conn(|conn| {
        conn.query_row("SELECT content FROM clips WHERE id = ?1", [id], |row| {
            row.get(0)
        })
        .map_err(Into::into)
    })?;

    if let Some(text) = content {
        platform::write_clipboard_text(&text)?;
    }
    Ok(())
}

pub fn toggle_pin(db: &Db, id: i64) -> anyhow::Result<()> {
    db.with_conn(|conn| {
        conn.execute(
            "UPDATE clips SET pinned = CASE WHEN pinned = 0 THEN 1 ELSE 0 END WHERE id = ?1",
            [id],
        )?;
        Ok(())
    })
}

pub fn delete_clip(db: &Db, id: i64) -> anyhow::Result<()> {
    db.with_conn(|conn| {
        let file_path: Option<String> = conn
            .query_row("SELECT file_path FROM clips WHERE id = ?1", [id], |row| {
                row.get(0)
            })
            .ok()
            .flatten();
        if let Some(p) = file_path {
            let _ = fs::remove_file(PathBuf::from(p));
        }
        conn.execute("DELETE FROM clips WHERE id = ?1", [id])?;
        Ok(())
    })
}

pub fn clear_unpinned(db: &Db) -> anyhow::Result<()> {
    db.with_conn(|conn| {
        let mut stmt =
            conn.prepare("SELECT file_path FROM clips WHERE pinned = 0 AND file_path IS NOT NULL")?;
        let paths: Vec<String> = stmt
            .query_map([], |row| row.get(0))?
            .filter_map(Result::ok)
            .collect();
        for p in paths {
            let _ = fs::remove_file(PathBuf::from(p));
        }
        conn.execute("DELETE FROM clips WHERE pinned = 0", [])?;
        Ok(())
    })
}

pub struct ClipboardModule;

impl Module for ClipboardModule {
    fn id(&self) -> &'static str {
        "clipboard"
    }

    fn name(&self) -> &'static str {
        "Clipboard"
    }

    fn description(&self) -> &'static str {
        "Searchable clipboard history with password manager exclusions"
    }

    fn start(&self, ctx: ModuleCtx) -> anyhow::Result<ModuleHandle> {
        let db = ctx.db.clone();
        let bus = ctx.bus.clone();
        let watcher = ClipboardWatcher::start(move |capture| {
            if let Ok(true) = store_capture(&db, capture) {
                bus.publish(AppEvent::ClipboardAdded);
            }
        });

        let mut handle = ModuleHandle::new();
        handle.push_resource(watcher);
        Ok(handle)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn excludes_password_managers_and_exclusion_formats() {
        assert!(should_exclude("Bitwarden.exe", &[], None));
        assert!(should_exclude("1Password.exe", &[], None));
        assert!(should_exclude("KeePassXC.exe", &[], None));
        assert!(should_exclude(
            "notepad.exe",
            &["ExcludeClipboardContentFromMonitorProcessing".to_string()],
            None
        ));
        assert!(should_exclude(
            "notepad.exe",
            &["Clipboard Viewer Ignore".to_string()],
            None
        ));
        assert!(should_exclude("notepad.exe", &[], Some(0)));

        assert!(!should_exclude("notepad.exe", &[], Some(1)));
        assert!(!should_exclude(
            "code.exe",
            &["HTML Format".to_string()],
            None
        ));
    }

    #[test]
    fn excluded_capture_stores_nothing_in_db() {
        let dir = std::env::temp_dir().join(format!("gexi_clip_test_{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        let db = Db::open_at(dir.join("gexi.db")).expect("db open");

        let blocked = ClipboardCapture {
            source_exe: "Bitwarden.exe".to_string(),
            format_names: vec![],
            can_include_in_history: None,
            payload: ClipboardPayload::Text("super-secret-password".to_string()),
        };
        assert!(!store_capture(&db, blocked).expect("store_capture"));

        let allowed = ClipboardCapture {
            source_exe: "notepad.exe".to_string(),
            format_names: vec![],
            can_include_in_history: Some(1),
            payload: ClipboardPayload::Text("https://example.com".to_string()),
        };
        assert!(store_capture(&db, allowed).expect("store_capture"));

        let clips = list_clips(&db, "", None).expect("list_clips");
        assert_eq!(clips.len(), 1);
        assert_eq!(clips[0].kind, "link");
        assert_eq!(clips[0].content.as_deref(), Some("https://example.com"));

        let _ = fs::remove_dir_all(&dir);
    }
}
