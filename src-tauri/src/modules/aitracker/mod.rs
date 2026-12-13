use serde::{Deserialize, Serialize};
use std::fs::{self, File};
use std::io::{BufRead, BufReader, Seek, SeekFrom};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;
use std::time::Duration;

use crate::core::db::Db;
use crate::core::module::{Module, ModuleCtx, ModuleHandle};
use crate::core::settings::AiSourcesConfig;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum AiSourceKind {
    Claude,
    Codex,
    Antigravity,
}

#[derive(Debug, Clone, Serialize)]
pub struct AiToolConnection {
    pub id: String,
    pub name: String,
    pub enabled: bool,
    pub path: String,
    pub default_path: String,
    pub detected: bool,
    pub file_count: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AiDailySummary {
    pub date: String,
    pub tool: String,
    pub model: String,
    pub input: i64,
    pub output: i64,
    pub cache_read: i64,
    pub cache_write: i64,
    pub estimated_usd: f64,
}

#[derive(Debug, Clone, Serialize)]
pub struct AiTrackerReport {
    pub rows: Vec<AiDailySummary>,
    pub skipped_lines: u64,
    pub total_estimated_usd: f64,
}

fn estimate_cost_usd(
    model: &str,
    input: i64,
    output: i64,
    cache_read: i64,
    cache_write: i64,
) -> f64 {
    let m = model.to_ascii_lowercase();
    let (in_per_m, out_per_m) = if m.contains("opus") {
        (15.0, 75.0)
    } else if m.contains("haiku") {
        (0.8, 4.0)
    } else if m.contains("gemini") {
        (1.25, 5.0)
    } else if m.contains("codex") || m.contains("gpt") {
        (2.5, 10.0)
    } else {
        // Default Claude Sonnet estimate ($3 / $15 per 1M tokens)
        (3.0, 15.0)
    };
    let cr_per_m = in_per_m * 0.1;
    let cw_per_m = in_per_m * 1.25;
    (input as f64 * in_per_m
        + output as f64 * out_per_m
        + cache_read as f64 * cr_per_m
        + cache_write as f64 * cw_per_m)
        / 1_000_000.0
}

fn collect_jsonl_files(root: &Path, out: &mut Vec<PathBuf>) {
    let Ok(entries) = fs::read_dir(root) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            collect_jsonl_files(&path, out);
        } else if path.extension().and_then(|e| e.to_str()) == Some("jsonl") {
            out.push(path);
        }
    }
}

pub fn ingest_claude_file(db: &Db, path: &Path) -> anyhow::Result<u64> {
    ingest_file(db, path, AiSourceKind::Claude)
}

pub fn ingest_codex_file(db: &Db, path: &Path) -> anyhow::Result<u64> {
    ingest_file(db, path, AiSourceKind::Codex)
}

pub fn ingest_antigravity_file(db: &Db, path: &Path) -> anyhow::Result<u64> {
    ingest_file(db, path, AiSourceKind::Antigravity)
}

fn ingest_file(db: &Db, path: &Path, kind: AiSourceKind) -> anyhow::Result<u64> {
    let path_str = path.to_string_lossy().to_string();
    let (mut offset, mut last_in, mut last_out, mut last_cr): (u64, i64, i64, i64) = db.with_conn(
        |conn| {
            let row: Option<(i64, i64, i64, i64)> = conn
                .query_row(
                    "SELECT bytes_read, last_input, last_output, last_cache_read FROM ai_log_offsets WHERE file_path = ?1",
                    [&path_str],
                    |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)),
                )
                .ok();
            Ok(match row {
                Some((b, i, o, c)) => (b.max(0) as u64, i, o, c),
                None => (0, 0, 0, 0),
            })
        },
    )?;

    let mut file = File::open(path)?;
    let len = file.metadata()?.len();
    if len <= offset {
        return Ok(0);
    }
    file.seek(SeekFrom::Start(offset))?;
    let mut reader = BufReader::new(file);
    let mut line = String::new();
    let mut skipped = 0u64;

    loop {
        line.clear();
        let read_bytes = reader.read_line(&mut line)?;
        if read_bytes == 0 {
            break;
        }
        offset += read_bytes as u64;
        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }
        let Ok(val) = serde_json::from_str::<serde_json::Value>(trimmed) else {
            skipped += 1;
            continue;
        };

        match kind {
            AiSourceKind::Codex => {
                let Some(usage) = val.pointer("/payload/info/total_token_usage") else {
                    continue;
                };
                let cum_in = usage
                    .get("input_tokens")
                    .and_then(|v| v.as_i64())
                    .unwrap_or(0);
                let cum_out = usage
                    .get("output_tokens")
                    .and_then(|v| v.as_i64())
                    .unwrap_or(0);
                let cum_cr = usage
                    .get("cached_input_tokens")
                    .and_then(|v| v.as_i64())
                    .unwrap_or(0);

                let d_in = (cum_in - last_in).max(0);
                let d_out = (cum_out - last_out).max(0);
                let d_cr = (cum_cr - last_cr).max(0);
                last_in = cum_in;
                last_out = cum_out;
                last_cr = cum_cr;

                if d_in == 0 && d_out == 0 && d_cr == 0 {
                    continue;
                }
                let date = extract_date(&val);
                let model = val
                    .get("model")
                    .and_then(|v| v.as_str())
                    .unwrap_or("codex")
                    .to_string();

                db.with_conn(|conn| {
                    upsert_daily(conn, &date, "codex", &model, d_in, d_out, d_cr, 0)
                })?;
            }
            AiSourceKind::Antigravity => {
                let d_in = val
                    .get("input_tokens")
                    .and_then(|v| v.as_i64())
                    .unwrap_or(0);
                let d_out = val
                    .get("output_tokens")
                    .and_then(|v| v.as_i64())
                    .unwrap_or(0);
                let d_cr = val
                    .get("cache_read_tokens")
                    .and_then(|v| v.as_i64())
                    .unwrap_or(0);
                if d_in == 0 && d_out == 0 && d_cr == 0 {
                    continue;
                }
                let step = val.get("step_index").and_then(|v| v.as_i64()).unwrap_or(-1);
                let entry_id = format!("agy:{path_str}:{step}");
                let seen: bool = db.with_conn(|conn| {
                    conn.query_row(
                        "SELECT EXISTS(SELECT 1 FROM ai_seen_ids WHERE id = ?1)",
                        [&entry_id],
                        |r| r.get(0),
                    )
                    .map_err(Into::into)
                })?;
                if seen {
                    continue;
                }
                let date = val
                    .get("created_at")
                    .and_then(|v| v.as_str())
                    .and_then(|s| s.get(0..10))
                    .map(str::to_string)
                    .unwrap_or_else(crate::platform::local_date_ymd);
                let model = val
                    .get("model")
                    .and_then(|v| v.as_str())
                    .unwrap_or("gemini")
                    .to_string();

                db.with_conn(|conn| {
                    conn.execute(
                        "INSERT OR IGNORE INTO ai_seen_ids (id) VALUES (?1)",
                        [&entry_id],
                    )?;
                    upsert_daily(conn, &date, "antigravity", &model, d_in, d_out, d_cr, 0)
                })?;
            }
            AiSourceKind::Claude => {
                let Some(usage) = val.pointer("/message/usage") else {
                    continue;
                };
                let entry_id = val
                    .get("uuid")
                    .or_else(|| val.get("requestId"))
                    .and_then(|v| v.as_str())
                    .map(|s| format!("claude:{s}"));

                if let Some(ref id) = entry_id {
                    let seen: bool = db.with_conn(|conn| {
                        conn.query_row(
                            "SELECT EXISTS(SELECT 1 FROM ai_seen_ids WHERE id = ?1)",
                            [id],
                            |r| r.get(0),
                        )
                        .map_err(Into::into)
                    })?;
                    if seen {
                        continue;
                    }
                }

                let d_in = usage
                    .get("input_tokens")
                    .and_then(|v| v.as_i64())
                    .unwrap_or(0);
                let d_out = usage
                    .get("output_tokens")
                    .and_then(|v| v.as_i64())
                    .unwrap_or(0);
                let d_cr = usage
                    .get("cache_read_input_tokens")
                    .and_then(|v| v.as_i64())
                    .unwrap_or(0);
                let d_cw = usage
                    .get("cache_creation_input_tokens")
                    .and_then(|v| v.as_i64())
                    .unwrap_or(0);

                let date = extract_date(&val);
                let model = val
                    .pointer("/message/model")
                    .and_then(|v| v.as_str())
                    .unwrap_or("claude")
                    .to_string();

                db.with_conn(|conn| {
                    if let Some(ref id) = entry_id {
                        conn.execute("INSERT OR IGNORE INTO ai_seen_ids (id) VALUES (?1)", [id])?;
                    }
                    upsert_daily(conn, &date, "claude", &model, d_in, d_out, d_cr, d_cw)
                })?;
            }
        }
    }

    db.with_conn(|conn| {
        conn.execute(
            "INSERT INTO ai_log_offsets (file_path, bytes_read, last_input, last_output, last_cache_read)
             VALUES (?1, ?2, ?3, ?4, ?5)
             ON CONFLICT(file_path) DO UPDATE SET
               bytes_read = excluded.bytes_read,
               last_input = excluded.last_input,
               last_output = excluded.last_output,
               last_cache_read = excluded.last_cache_read",
            rusqlite::params![path_str, offset as i64, last_in, last_out, last_cr],
        )?;
        Ok(())
    })?;

    Ok(skipped)
}

fn extract_date(val: &serde_json::Value) -> String {
    val.get("timestamp")
        .and_then(|v| v.as_str())
        .and_then(|s| s.get(0..10))
        .map(str::to_string)
        .unwrap_or_else(crate::platform::local_date_ymd)
}

#[allow(clippy::too_many_arguments)]
fn upsert_daily(
    conn: &rusqlite::Connection,
    date: &str,
    tool: &str,
    model: &str,
    d_in: i64,
    d_out: i64,
    d_cr: i64,
    d_cw: i64,
) -> anyhow::Result<()> {
    conn.execute(
        "INSERT INTO ai_usage_daily (date, tool, model, input, output, cache_read, cache_write)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)
         ON CONFLICT(date, tool, model) DO UPDATE SET
           input = input + excluded.input,
           output = output + excluded.output,
           cache_read = cache_read + excluded.cache_read,
           cache_write = cache_write + excluded.cache_write",
        rusqlite::params![date, tool, model, d_in, d_out, d_cr, d_cw],
    )?;
    Ok(())
}

fn default_tool_dir(kind: AiSourceKind) -> Option<PathBuf> {
    let home = std::env::var_os("USERPROFILE").map(PathBuf::from)?;
    Some(match kind {
        AiSourceKind::Claude => home.join(".claude").join("projects"),
        AiSourceKind::Codex => home.join(".codex").join("sessions"),
        AiSourceKind::Antigravity => home.join(".gemini").join("antigravity").join("brain"),
    })
}

fn collect_antigravity_transcripts(root: &Path, out: &mut Vec<PathBuf>) {
    let mut all = Vec::new();
    collect_jsonl_files(root, &mut all);
    for p in all {
        if p.file_name().and_then(|n| n.to_str()) == Some("transcript.jsonl") {
            out.push(p);
        }
    }
}

fn resolve_dir(custom: &Option<String>, kind: AiSourceKind) -> (String, String) {
    let def = default_tool_dir(kind)
        .map(|p| p.to_string_lossy().to_string())
        .unwrap_or_default();
    let active = custom
        .as_ref()
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| def.clone());
    (active, def)
}

pub fn list_connections(cfg: &AiSourcesConfig) -> Vec<AiToolConnection> {
    let specs = [
        (
            "claude",
            "Claude Code",
            cfg.claude_enabled,
            &cfg.claude_path,
            AiSourceKind::Claude,
        ),
        (
            "codex",
            "Codex",
            cfg.codex_enabled,
            &cfg.codex_path,
            AiSourceKind::Codex,
        ),
        (
            "antigravity",
            "Antigravity",
            cfg.antigravity_enabled,
            &cfg.antigravity_path,
            AiSourceKind::Antigravity,
        ),
    ];

    specs
        .into_iter()
        .map(|(id, name, enabled, custom, kind)| {
            let (path, default_path) = resolve_dir(custom, kind);
            let p = PathBuf::from(&path);
            let detected = !path.is_empty() && p.exists();
            let file_count = if detected {
                let mut files = Vec::new();
                if kind == AiSourceKind::Antigravity {
                    collect_antigravity_transcripts(&p, &mut files);
                } else {
                    collect_jsonl_files(&p, &mut files);
                }
                files.len()
            } else {
                0
            };
            AiToolConnection {
                id: id.to_string(),
                name: name.to_string(),
                enabled,
                path,
                default_path,
                detected,
                file_count,
            }
        })
        .collect()
}

pub fn scan_with_config(db: &Db, cfg: &AiSourcesConfig) -> u64 {
    let mut skipped = 0u64;
    if cfg.claude_enabled {
        let (path, _) = resolve_dir(&cfg.claude_path, AiSourceKind::Claude);
        if !path.is_empty() {
            let mut files = Vec::new();
            collect_jsonl_files(Path::new(&path), &mut files);
            for f in files {
                if let Ok(s) = ingest_claude_file(db, &f) {
                    skipped += s;
                }
            }
        }
    }
    if cfg.codex_enabled {
        let (path, _) = resolve_dir(&cfg.codex_path, AiSourceKind::Codex);
        if !path.is_empty() {
            let mut files = Vec::new();
            collect_jsonl_files(Path::new(&path), &mut files);
            for f in files {
                if let Ok(s) = ingest_codex_file(db, &f) {
                    skipped += s;
                }
            }
        }
    }
    if cfg.antigravity_enabled {
        let (path, _) = resolve_dir(&cfg.antigravity_path, AiSourceKind::Antigravity);
        if !path.is_empty() {
            let mut files = Vec::new();
            collect_antigravity_transcripts(Path::new(&path), &mut files);
            for f in files {
                if let Ok(s) = ingest_antigravity_file(db, &f) {
                    skipped += s;
                }
            }
        }
    }
    skipped
}

pub fn scan_default_logs(db: &Db) -> u64 {
    scan_with_config(db, &AiSourcesConfig::default())
}

pub fn get_report(db: &Db, skipped_lines: u64) -> anyhow::Result<AiTrackerReport> {
    db.with_conn(|conn| {
        let mut stmt = conn.prepare(
            "SELECT date, tool, model, input, output, cache_read, cache_write
             FROM ai_usage_daily
             ORDER BY date DESC, tool ASC",
        )?;
        let rows: Vec<AiDailySummary> = stmt
            .query_map([], |r| {
                let date: String = r.get(0)?;
                let tool: String = r.get(1)?;
                let model: String = r.get(2)?;
                let input: i64 = r.get(3)?;
                let output: i64 = r.get(4)?;
                let cache_read: i64 = r.get(5)?;
                let cache_write: i64 = r.get(6)?;
                let estimated_usd =
                    estimate_cost_usd(&model, input, output, cache_read, cache_write);
                Ok(AiDailySummary {
                    date,
                    tool,
                    model,
                    input,
                    output,
                    cache_read,
                    cache_write,
                    estimated_usd,
                })
            })?
            .filter_map(Result::ok)
            .collect();

        let total_estimated_usd = rows.iter().map(|r| r.estimated_usd).sum();
        Ok(AiTrackerReport {
            rows,
            skipped_lines,
            total_estimated_usd,
        })
    })
}

pub struct AitrackerModule {
    pub skipped_counter: Arc<AtomicU64>,
}

impl Module for AitrackerModule {
    fn id(&self) -> &'static str {
        "aitracker"
    }

    fn name(&self) -> &'static str {
        "AI Usage"
    }

    fn description(&self) -> &'static str {
        "Local Claude Code and Codex token & estimated spend tracker"
    }

    fn start(&self, ctx: ModuleCtx) -> anyhow::Result<ModuleHandle> {
        let skipped = scan_default_logs(&ctx.db);
        self.skipped_counter.fetch_add(skipped, Ordering::Relaxed);

        let db = ctx.db.clone();
        let counter = Arc::clone(&self.skipped_counter);
        let job = ctx
            .scheduler
            .schedule_interval(Duration::from_secs(30), move || {
                let s = scan_default_logs(&db);
                if s > 0 {
                    counter.fetch_add(s, Ordering::Relaxed);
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
    fn fixture_token_totals_match_hand_count() {
        let dir = std::env::temp_dir().join(format!("gexi_ai_test_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let db = Db::open_at(dir.join("gexi.db")).expect("db open");

        let manifest = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
        let claude_fx = manifest.join("tests/fixtures/claude_sample.jsonl");
        let codex_fx = manifest.join("tests/fixtures/codex_sample.jsonl");

        let s1 = ingest_claude_file(&db, &claude_fx).expect("claude ingest");
        let s2 = ingest_codex_file(&db, &codex_fx).expect("codex ingest");
        assert_eq!(s1 + s2, 2, "expected 2 malformed lines skipped");

        // Re-ingesting unchanged files must read 0 new bytes and not double-count.
        assert_eq!(ingest_claude_file(&db, &claude_fx).expect("re-ingest c"), 0);
        assert_eq!(ingest_codex_file(&db, &codex_fx).expect("re-ingest x"), 0);

        let report = get_report(&db, s1 + s2).expect("report");
        assert_eq!(report.rows.len(), 2);

        let claude = report
            .rows
            .iter()
            .find(|r| r.tool == "claude")
            .expect("claude row");
        // Hand count: c1 (1000 in, 250 out, 500 cr, 100 cw) deduplicated + c2 (500 in, 150 out)
        assert_eq!(claude.input, 1500);
        assert_eq!(claude.output, 400);
        assert_eq!(claude.cache_read, 500);
        assert_eq!(claude.cache_write, 100);

        let codex = report
            .rows
            .iter()
            .find(|r| r.tool == "codex")
            .expect("codex row");
        // Hand count: cumulative 400->1000 in, 100->300 out, 50->150 cr
        assert_eq!(codex.input, 1000);
        assert_eq!(codex.output, 300);
        assert_eq!(codex.cache_read, 150);

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn antigravity_transcript_tokens_are_parsed_and_deduplicated() {
        let dir = std::env::temp_dir().join(format!("gexi_agy_test_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("mkdir");
        let db = Db::open_at(dir.join("gexi.db")).expect("db open");

        let transcript = dir.join("transcript.jsonl");
        std::fs::write(
            &transcript,
            concat!(
                "{\"step_index\":0,\"type\":\"USER_INPUT\",\"created_at\":\"2026-12-13T08:00:00Z\"}\n",
                "{\"step_index\":1,\"type\":\"PLANNER_RESPONSE\",\"created_at\":\"2026-12-13T08:00:05Z\",\"model\":\"gemini-4-hydrogen-medium\",\"input_tokens\":1000,\"cache_read_tokens\":200,\"output_tokens\":150}\n"
            ),
        )
        .expect("write transcript");

        assert_eq!(
            ingest_antigravity_file(&db, &transcript).expect("ingest"),
            0
        );
        assert_eq!(
            ingest_antigravity_file(&db, &transcript).expect("re-ingest"),
            0
        );

        let report = get_report(&db, 0).expect("report");
        let agy = report
            .rows
            .iter()
            .find(|r| r.tool == "antigravity")
            .expect("antigravity row");
        assert_eq!(agy.input, 1000);
        assert_eq!(agy.output, 150);
        assert_eq!(agy.cache_read, 200);

        let _ = std::fs::remove_dir_all(&dir);
    }
}
