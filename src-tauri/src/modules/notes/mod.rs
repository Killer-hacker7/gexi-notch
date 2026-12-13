use serde::Serialize;
use std::time::{SystemTime, UNIX_EPOCH};

use crate::core::db::Db;
use crate::core::module::{Module, ModuleCtx, ModuleHandle};

#[derive(Debug, Clone, Serialize)]
pub struct ChecklistItem {
    pub id: i64,
    pub note_id: i64,
    pub text: String,
    pub done: bool,
    pub position: i64,
}

#[derive(Debug, Clone, Serialize)]
pub struct NoteItem {
    pub id: i64,
    pub title: String,
    pub body: String,
    pub updated_at: i64,
    pub items: Vec<ChecklistItem>,
}

fn now_secs() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0)
}

pub fn list_notes(db: &Db) -> anyhow::Result<Vec<NoteItem>> {
    db.with_conn(|conn| {
        let mut stmt = conn.prepare(
            "SELECT id, title, body, updated_at FROM notes ORDER BY updated_at DESC, id DESC",
        )?;
        let notes_raw: Vec<(i64, String, String, i64)> = stmt
            .query_map([], |row| {
                Ok((row.get(0)?, row.get(1)?, row.get(2)?, row.get(3)?))
            })?
            .filter_map(Result::ok)
            .collect();

        let mut item_stmt = conn.prepare(
            "SELECT id, note_id, text, done, position
             FROM checklist_items
             WHERE note_id = ?1
             ORDER BY position ASC, id ASC",
        )?;

        let mut out = Vec::with_capacity(notes_raw.len());
        for (id, title, body, updated_at) in notes_raw {
            let items: Vec<ChecklistItem> = item_stmt
                .query_map([id], |row| {
                    Ok(ChecklistItem {
                        id: row.get(0)?,
                        note_id: row.get(1)?,
                        text: row.get(2)?,
                        done: row.get::<_, i64>(3)? != 0,
                        position: row.get(4)?,
                    })
                })?
                .filter_map(Result::ok)
                .collect();

            out.push(NoteItem {
                id,
                title,
                body,
                updated_at,
                items,
            });
        }
        Ok(out)
    })
}

pub fn create_note(db: &Db, title: &str) -> anyhow::Result<i64> {
    let now = now_secs();
    db.with_conn(|conn| {
        conn.execute(
            "INSERT INTO notes (title, body, updated_at) VALUES (?1, '', ?2)",
            rusqlite::params![title, now],
        )?;
        Ok(conn.last_insert_rowid())
    })
}

pub fn save_note(db: &Db, id: i64, title: &str, body: &str) -> anyhow::Result<()> {
    let now = now_secs();
    db.with_conn(|conn| {
        conn.execute(
            "UPDATE notes SET title = ?1, body = ?2, updated_at = ?3 WHERE id = ?4",
            rusqlite::params![title, body, now, id],
        )?;
        Ok(())
    })
}

pub fn delete_note(db: &Db, id: i64) -> anyhow::Result<()> {
    db.with_conn(|conn| {
        conn.execute("DELETE FROM notes WHERE id = ?1", [id])?;
        Ok(())
    })
}

pub fn add_checklist_item(db: &Db, note_id: i64, text: &str) -> anyhow::Result<()> {
    let trimmed = text.trim();
    if trimmed.is_empty() {
        return Ok(());
    }
    let now = now_secs();
    db.with_conn(|conn| {
        let next_pos: i64 = conn.query_row(
            "SELECT COALESCE(MAX(position), -1) + 1 FROM checklist_items WHERE note_id = ?1",
            [note_id],
            |row| row.get(0),
        )?;
        conn.execute(
            "INSERT INTO checklist_items (note_id, text, done, position) VALUES (?1, ?2, 0, ?3)",
            rusqlite::params![note_id, trimmed, next_pos],
        )?;
        conn.execute(
            "UPDATE notes SET updated_at = ?1 WHERE id = ?2",
            [now, note_id],
        )?;
        Ok(())
    })
}

pub fn toggle_checklist_item(db: &Db, item_id: i64) -> anyhow::Result<()> {
    db.with_conn(|conn| {
        conn.execute(
            "UPDATE checklist_items SET done = CASE WHEN done = 0 THEN 1 ELSE 0 END WHERE id = ?1",
            [item_id],
        )?;
        Ok(())
    })
}

pub fn delete_checklist_item(db: &Db, item_id: i64) -> anyhow::Result<()> {
    db.with_conn(|conn| {
        conn.execute("DELETE FROM checklist_items WHERE id = ?1", [item_id])?;
        Ok(())
    })
}

pub struct NotesModule;

impl Module for NotesModule {
    fn id(&self) -> &'static str {
        "notes"
    }

    fn name(&self) -> &'static str {
        "Notes"
    }

    fn description(&self) -> &'static str {
        "Auto-saving notes and checklists"
    }

    fn start(&self, _ctx: ModuleCtx) -> anyhow::Result<ModuleHandle> {
        Ok(ModuleHandle::new())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn notes_and_checklists_persist() {
        let dir = std::env::temp_dir().join(format!("gexi_notes_test_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let db = Db::open_at(dir.join("gexi.db")).expect("db open");

        let id = create_note(&db, "Todo").expect("create_note");
        save_note(&db, id, "Daily", "Buy milk").expect("save_note");
        add_checklist_item(&db, id, "Call Alice").expect("add_checklist_item");

        let notes = list_notes(&db).expect("list_notes");
        assert_eq!(notes.len(), 1);
        assert_eq!(notes[0].title, "Daily");
        assert_eq!(notes[0].body, "Buy milk");
        assert_eq!(notes[0].items.len(), 1);
        assert!(!notes[0].items[0].done);

        toggle_checklist_item(&db, notes[0].items[0].id).expect("toggle");
        let notes2 = list_notes(&db).expect("list_notes 2");
        assert!(notes2[0].items[0].done);

        let _ = std::fs::remove_dir_all(&dir);
    }
}
