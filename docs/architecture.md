# Gexi: Architecture

## 1. Stack
| Layer | Choice |
| --- | --- |
| Shell | Tauri 2 |
| Core | Rust, `windows` crate for OS APIs, `tokio` for async |
| UI | TypeScript + Svelte, built with Vite |
| Storage | SQLite (`rusqlite`) and `settings.json` |
| Secrets | Windows Credential Manager |

WebView2 uses memory even when idle. Measure in phase 1. If the budget in `prd.md` cannot be met, decide then whether to move the collapsed notch to a native Rust UI.

## 2. Processes and windows
| Window | Created | Destroyed |
| --- | --- | --- |
| Notch | At launch | On quit |
| Settings | When opened | On close |
| Edge Light | When a timer or music starts | When neither is active |
| Status banner | When shown | When dismissed |

The notch window is borderless, always on top, absent from the taskbar, and does not take focus on hover (`WS_EX_NOACTIVATE`). It takes focus only when the user types in it.

## 3. Folder layout
```text
gexi/
  AGENTS.md              (copy of rules.md)
  docs/                  prd, architecture, design, task, memory
  src/                   UI
    shell/               notch, styles, settings
    panels/<module>/     one lazy-loaded panel per module
    lib/                 IPC types, stores, design tokens
  src-tauri/src/
    core/                registry, bus, scheduler, settings, db, secrets
    platform/            all unsafe Windows code
    modules/<module>/    one folder per module
  src-tauri/tests/fixtures/
  scripts/measure-idle.ps1
```

## 4. Module contract
```rust
pub trait Module: Send + Sync {
    fn id(&self) -> &'static str;
    fn start(&self, ctx: ModuleCtx) -> anyhow::Result<ModuleHandle>;
}
// ModuleHandle owns every task, hook, window and socket the module creates.
// Dropping it releases all of them.
```

`ModuleCtx` gives access to the event bus, scheduler, database and settings. A module never calls another module directly.

## 5. Core services
- **Registry:** starts enabled modules and drops handles when they are switched off. One module failing to start must not stop the others.
- **Event bus:** typed events, for example `ClipboardAdded`, `TimerTick`, `MediaChanged`.
- **Scheduler:** one task that sleeps until the next due job. Reschedules after sleep and clock changes.
- **Visibility:** publishes `PanelShown`, `PanelHidden` and `FullscreenChanged` so modules can pause.

## 6. UI and core communication
- UI to core: Tauri commands named `<module>_<action>`, for example `notes_save`.
- Core to UI: events named `<module>://<event>`.
- The UI never reads files, the database or the network directly.

## 7. Modules
| Module id | Source | Active when |
| --- | --- | --- |
| `clipboard` | `AddClipboardFormatListener` on a hidden message window | Enabled |
| `notes` | SQLite | In use |
| `links` | SQLite, default browser | In use |
| `convert_units` | Local table, Frankfurter rates | Panel open |
| `weather` | Open-Meteo, 30-minute cache | Panel open |
| `shelf` | OLE drag and drop | In use |
| `transfer` | `axum` HTTP server | Share sheet open |
| `sysmon` | `sysinfo` at 1 Hz, power and volume callbacks | Panel open |
| `screentime` | Foreground-window event hook, idle time | Enabled |
| `timers` | Shared scheduler | Timer or reminder set |
| `calendar` | Local events, cached holidays, `.ics` | Panel open |
| `banner` | Separate window | Shown |
| `media` | Windows media session API | Enabled |
| `aitracker` | Folder watcher on local JSONL logs | Enabled |
| `analytics` | Plausible or DataFast API, every 60 s | Widget visible |
| `edgelight`, `eyes`, `pet` | UI effects; cursor position up to 30 Hz | Visible |

## 8. Data
Location: `%LOCALAPPDATA%\Gexi\` (`gexi.db`, `settings.json`, `clips\` for images).

| Table | Main columns |
| --- | --- |
| `clips` | id, kind, content or file_path, source_app, created_at, pinned |
| `notes` | id, title, body, updated_at |
| `checklist_items` | id, note_id, text, done, position |
| `links` | id, title, url, tags |
| `shelves`, `shelf_items` | shelf id and name; item path and position |
| `screen_time` | date, app, seconds |
| `limits` | app, daily_seconds |
| `events` | id, title, starts_at, source |
| `ai_usage_daily` | date, tool, model, input, output, cache_read, cache_write |
| `ai_log_offsets` | file_path, bytes_read |
| `cache` | key, value, fetched_at |

Schema changes use numbered migrations.

## 9. AI coding tracker
- Sources: `~/.claude/projects/**/*.jsonl` and `~/.codex/sessions/**/*.jsonl`. Read only.
- Read only the bytes added since the last offset. Skip unreadable lines and count them.
- Codex totals are cumulative, so store differences. Claude Code entries need de-duplication.
- Claude Code removes old transcripts (30 days by default), so keep daily totals in SQLite.
- Cost comes from an editable local price table and is labelled an estimate.
- These log formats are not guaranteed. Keep sample files in `tests/fixtures`.

## 10. Security
- Transfer server: starts on demand, random token in the URL, optional PIN with attempt limit, size limit, sanitised filenames, stops after 10 minutes.
- Transfers use plain HTTP, so show a warning to use trusted Wi-Fi only.
- Outbound requests are limited to an allowlist per module.
- Offer DPAPI encryption and auto-expiry for clipboard history.
- Never write clipboard text, notes or keys to logs.
