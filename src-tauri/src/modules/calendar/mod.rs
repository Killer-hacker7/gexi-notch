use serde::{Deserialize, Serialize};
use std::time::{SystemTime, UNIX_EPOCH};

use crate::core::db::Db;
use crate::core::module::{Module, ModuleCtx, ModuleHandle};

#[derive(Debug, Clone, Serialize)]
pub struct CalendarEvent {
    pub id: i64,
    pub title: String,
    pub starts_at: String,
    pub source: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PublicHoliday {
    pub date: String,
    #[serde(rename = "localName")]
    pub local_name: String,
    pub name: String,
}

pub fn list_events(db: &Db) -> anyhow::Result<Vec<CalendarEvent>> {
    db.with_conn(|conn| {
        let mut stmt =
            conn.prepare("SELECT id, title, starts_at, source FROM events ORDER BY starts_at ASC")?;
        let rows = stmt.query_map([], |row| {
            Ok(CalendarEvent {
                id: row.get(0)?,
                title: row.get(1)?,
                starts_at: row.get(2)?,
                source: row.get(3)?,
            })
        })?;
        let mut out = Vec::new();
        for r in rows {
            out.push(r?);
        }
        Ok(out)
    })
}

pub fn add_event(db: &Db, title: &str, starts_at: &str, source: &str) -> anyhow::Result<()> {
    let t = title.trim();
    let s = starts_at.trim();
    if t.is_empty() || s.is_empty() {
        anyhow::bail!("Title and start time are required");
    }
    db.with_conn(|conn| {
        conn.execute(
            "INSERT INTO events (title, starts_at, source) VALUES (?1, ?2, ?3)",
            rusqlite::params![t, s, source],
        )?;
        Ok(())
    })
}

pub fn delete_event(db: &Db, id: i64) -> anyhow::Result<()> {
    db.with_conn(|conn| {
        conn.execute("DELETE FROM events WHERE id = ?1", [id])?;
        Ok(())
    })
}

pub fn import_ics(db: &Db, ics_text: &str) -> anyhow::Result<usize> {
    let mut in_event = false;
    let mut summary = String::new();
    let mut dtstart = String::new();
    let mut imported = 0usize;

    for raw_line in ics_text.lines() {
        let line = raw_line.trim();
        if line == "BEGIN:VEVENT" {
            in_event = true;
            summary.clear();
            dtstart.clear();
        } else if line == "END:VEVENT" {
            if in_event && !summary.is_empty() && !dtstart.is_empty() {
                add_event(db, &summary, &dtstart, "ics")?;
                imported += 1;
            }
            in_event = false;
        } else if in_event {
            if let Some(val) = line.strip_prefix("SUMMARY:") {
                summary = val.trim().to_string();
            } else if let Some((k, val)) = line.split_once(':') {
                if k == "DTSTART" || k.starts_with("DTSTART;") {
                    dtstart = val.trim().to_string();
                }
            }
        }
    }
    Ok(imported)
}

pub async fn get_holidays(
    db: &Db,
    country_code: &str,
    year: u32,
    online_allowed: bool,
) -> anyhow::Result<Vec<PublicHoliday>> {
    let code = country_code.trim().to_ascii_uppercase();
    if code.len() != 2 || !code.chars().all(|c| c.is_ascii_alphabetic()) {
        anyhow::bail!("Country code must be 2 letters (e.g. US, IN, GB)");
    }
    let cache_key = format!("holidays_{code}_{year}");

    let cached: Option<Vec<PublicHoliday>> = db.with_conn(|conn| {
        let json: Option<String> = conn
            .query_row(
                "SELECT value FROM cache WHERE key = ?1",
                [&cache_key],
                |r| r.get(0),
            )
            .ok();
        match json {
            Some(s) => Ok(Some(serde_json::from_str(&s)?)),
            None => Ok(None),
        }
    })?;

    if let Some(list) = cached {
        return Ok(list);
    }

    if !online_allowed {
        anyhow::bail!("Online tools are turned off and no cached holidays exist for {code} {year}");
    }

    let url = format!("https://date.nager.at/api/v3/PublicHolidays/{year}/{code}");
    let client = reqwest::Client::builder()
        .timeout(std::time::Duration::from_secs(10))
        .build()?;
    let list: Vec<PublicHoliday> = client
        .get(&url)
        .send()
        .await?
        .error_for_status()?
        .json()
        .await?;

    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0);
    let serialized = serde_json::to_string(&list)?;
    db.with_conn(|conn| {
        conn.execute(
            "INSERT INTO cache (key, value, fetched_at) VALUES (?1, ?2, ?3)
             ON CONFLICT(key) DO UPDATE SET value = excluded.value, fetched_at = excluded.fetched_at",
            rusqlite::params![cache_key, serialized, now],
        )?;
        Ok(())
    })?;

    Ok(list)
}

pub struct CalendarModule;

impl Module for CalendarModule {
    fn id(&self) -> &'static str {
        "calendar"
    }

    fn name(&self) -> &'static str {
        "Calendar"
    }

    fn description(&self) -> &'static str {
        "Events, .ics import, public holidays, and world clock"
    }

    fn start(&self, _ctx: ModuleCtx) -> anyhow::Result<ModuleHandle> {
        Ok(ModuleHandle::new())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ics_import_and_events_work() {
        let dir = std::env::temp_dir().join(format!("gexi_cal_test_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let db = Db::open_at(dir.join("gexi.db")).expect("db open");

        let ics = "BEGIN:VCALENDAR\nBEGIN:VEVENT\nSUMMARY:Standup\nDTSTART:20261214T093000Z\nEND:VEVENT\nEND:VCALENDAR";
        let count = import_ics(&db, ics).expect("import_ics");
        assert_eq!(count, 1);

        let evs = list_events(&db).expect("list_events");
        assert_eq!(evs.len(), 1);
        assert_eq!(evs[0].title, "Standup");
        assert_eq!(evs[0].source, "ics");

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[tokio::test]
    async fn holidays_offline_mode_blocks_network_and_uses_cache() {
        let dir = std::env::temp_dir().join(format!("gexi_hol_test_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let db = Db::open_at(dir.join("gexi.db")).expect("db open");

        assert!(get_holidays(&db, "US", 2026, false).await.is_err());

        let sample = vec![PublicHoliday {
            date: "2026-01-01".to_string(),
            local_name: "New Year's Day".to_string(),
            name: "New Year's Day".to_string(),
        }];
        let json = serde_json::to_string(&sample).expect("serialize");
        db.with_conn(|conn| {
            conn.execute(
                "INSERT INTO cache (key, value, fetched_at) VALUES ('holidays_US_2026', ?1, 100)",
                [json],
            )?;
            Ok(())
        })
        .expect("insert");

        let loaded = get_holidays(&db, "US", 2026, false)
            .await
            .expect("cached holidays");
        assert_eq!(loaded.len(), 1);

        let _ = std::fs::remove_dir_all(&dir);
    }
}
