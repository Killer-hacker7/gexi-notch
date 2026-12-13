use serde::Serialize;
use std::time::Duration;

use crate::core::db::Db;
use crate::core::module::{Module, ModuleCtx, ModuleHandle};
use crate::platform;

const IDLE_THRESHOLD_SECS: u64 = 60;
const TICK_SECS: i64 = 5;

#[derive(Debug, Clone, Serialize)]
pub struct AppUsage {
    pub app: String,
    pub seconds: i64,
    pub limit_seconds: Option<i64>,
    pub over_limit: bool,
}

pub fn record_tick(db: &Db, date: &str, app: &str, seconds: i64) -> anyhow::Result<()> {
    db.with_conn(|conn| {
        conn.execute(
            "INSERT INTO screen_time (date, app, seconds) VALUES (?1, ?2, ?3)
             ON CONFLICT(date, app) DO UPDATE SET seconds = seconds + excluded.seconds",
            rusqlite::params![date, app, seconds],
        )?;
        Ok(())
    })
}

pub fn list_today(db: &Db, date: &str) -> anyhow::Result<Vec<AppUsage>> {
    db.with_conn(|conn| {
        let mut stmt = conn.prepare(
            "SELECT s.app, s.seconds, l.daily_seconds
             FROM screen_time s
             LEFT JOIN limits l ON l.app = s.app
             WHERE s.date = ?1
             ORDER BY s.seconds DESC",
        )?;
        let rows = stmt.query_map([date], |row| {
            let seconds: i64 = row.get(1)?;
            let limit_seconds: Option<i64> = row.get(2)?;
            let over_limit = limit_seconds.is_some_and(|lim| seconds >= lim);
            Ok(AppUsage {
                app: row.get(0)?,
                seconds,
                limit_seconds,
                over_limit,
            })
        })?;
        let mut out = Vec::new();
        for r in rows {
            out.push(r?);
        }
        Ok(out)
    })
}

pub fn set_limit(db: &Db, app: &str, daily_minutes: i64) -> anyhow::Result<()> {
    let clean_app = app.trim();
    if clean_app.is_empty() {
        anyhow::bail!("App name cannot be empty");
    }
    let daily_secs = daily_minutes.max(1) * 60;
    db.with_conn(|conn| {
        conn.execute(
            "INSERT INTO limits (app, daily_seconds) VALUES (?1, ?2)
             ON CONFLICT(app) DO UPDATE SET daily_seconds = excluded.daily_seconds",
            rusqlite::params![clean_app, daily_secs],
        )?;
        Ok(())
    })
}

pub fn delete_limit(db: &Db, app: &str) -> anyhow::Result<()> {
    db.with_conn(|conn| {
        conn.execute("DELETE FROM limits WHERE app = ?1", [app])?;
        Ok(())
    })
}

pub struct ScreentimeModule;

impl Module for ScreentimeModule {
    fn id(&self) -> &'static str {
        "screentime"
    }

    fn name(&self) -> &'static str {
        "Screen Time"
    }

    fn description(&self) -> &'static str {
        "Per-app usage and daily limit nudges (pauses when idle)"
    }

    fn start(&self, ctx: ModuleCtx) -> anyhow::Result<ModuleHandle> {
        let db = ctx.db.clone();
        let job =
            ctx.scheduler
                .schedule_interval(Duration::from_secs(TICK_SECS as u64), move || {
                    if platform::user_idle_seconds() >= IDLE_THRESHOLD_SECS {
                        return;
                    }
                    if let Some(app) = platform::foreground_app_name() {
                        let today = platform::local_date_ymd();
                        let _ = record_tick(&db, &today, &app, TICK_SECS);
                    }
                });

        let mut handle = ModuleHandle::new();
        handle.push_job(job);
        Ok(handle)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn screentime_records_usage_and_checks_limit() {
        let dir = std::env::temp_dir().join(format!("gexi_st_test_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let db = Db::open_at(dir.join("gexi.db")).expect("db open");

        record_tick(&db, "2026-12-13", "code.exe", 120).expect("record 1");
        record_tick(&db, "2026-12-13", "code.exe", 60).expect("record 2");
        set_limit(&db, "code.exe", 2).expect("set_limit 2m");

        let rows = list_today(&db, "2026-12-13").expect("list_today");
        assert_eq!(rows.len(), 1);
        assert_eq!(rows[0].seconds, 180);
        assert!(rows[0].over_limit);

        let _ = std::fs::remove_dir_all(&dir);
    }
}
