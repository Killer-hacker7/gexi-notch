# Gexi: Project Memory

The agent reads this before each task and updates it after. Keep it short. Remove anything out of date.

## Product
- Name: Gexi.
- Low-CPU, local-first, modular Windows notch app, built with Google Antigravity.

## Current state
- Phase: 7 (delight and release) code complete; remaining manual release tasks: 8-hour memory test, name/trademark check, licences, and signed installer.
- Next task: Manual release checks (`8-hour memory test`, `Name check, licences, signed installer`) in `task.md`.

## Decisions
| Date | Decision | Status |
| --- | --- | --- |
| 2026-12-13 | Only enabled modules run | Fixed requirement |
| 2026-12-13 | Personal data stays offline; no account or sync | Fixed requirement |
| 2026-12-13 | Tauri 2, Rust, Svelte, SQLite | Confirmed after Phase 1 idle measurements (0.039% CPU, 158.35 MB private memory); keep panels lazy-loaded to stay under 200 MB |

## Open questions
- Personal use or for sale?
- Is the name "Gexi" clear of trademarks and existing apps?

## Pitfalls to remember
- Open-Meteo's free tier is for non-commercial use only (**blocker for selling the app**; isolated behind `WeatherProvider` trait in `modules/weather/mod.rs` so it can be swapped).
- AI log formats can change; keep fixtures.
- Claude Code removes old transcripts, so save daily totals.
- `Get-CimInstance` can fail in restricted environments; `scripts/measure-idle.ps1` uses `CreateToolhelp32Snapshot` via P/Invoke instead.
- `Scheduler::new()` returns `(Scheduler, driver)` so the caller spawns the driver on `tauri::async_runtime` in `setup()` (where no Tokio runtime is entered yet).
- `Scheduler::fire_due_jobs` dispatches jobs via `spawn_blocking` with a per-job non-overlap guard so blocking WinRT/disk calls never stall other jobs.
- `npm.ps1` can be blocked by PowerShell execution policy; use `npm.cmd`. Rust builds require MSVC `vcvars64.bat` in `PATH`.

## Measurements
| Date | Build | Idle CPU | Private memory | Notes |
| --- | --- | --- | --- | --- |
| 2026-12-13 | Phase 1 release (`--no-bundle`) | 0.039% | 158.35 MB | 7 processes (`gexi.exe` 4.95 MB + 6 `msedgewebview2.exe` 153.40 MB), 10s idle window |
| 2026-12-13 | Phase 2 release (`--no-bundle`) | 0.156% | 194.58 MB | 7 processes (`gexi.exe` 5.17 MB + 6 `msedgewebview2.exe` 189.41 MB), 10s idle window |
| 2026-12-13 | Phase 3 release (`--no-bundle`) | 0.638% | 186.12 MB | 12s warmup, 10s sample; 7 processes (`gexi.exe` 5.08 MB + 6 `msedgewebview2.exe` 181.04 MB) |
| 2026-12-13 | Phase 6/4 release (`--no-bundle`) | 0.156% | 9.25 MB | 12s warmup, 10s sample; 3 processes (`gexi.exe` 3.78 MB + 2 `msedgewebview2.exe` 5.47 MB) |
| 2026-12-13 | Phase 7 release (`--no-bundle`) | 0.195% | 16.29 MB | Effects off; 12s warmup, 10s sample; 3 processes (`gexi.exe` 3.88 MB + 2 `msedgewebview2.exe` 12.41 MB) |
| 2026-12-13 | UI redesign release (`--no-bundle`) | 0.104% | 4.52 MB | Glass + Acrylic + bottom icon dock; 12s warmup, 10s sample; 2 processes (`gexi.exe` 3.82 MB + `msedgewebview2.exe` 0.70 MB) |
| 2026-12-13 | UI polish release (`--no-bundle`) | 0.871% | 51.21 MB | Liquid Glass (no Acrylic) + Auto theme + Glow eyes; 12s warmup, 10s sample; 6 processes (`gexi.exe` 3.83 MB + 5 `msedgewebview2.exe` 47.38 MB) |
| 2026-12-13 | UI legibility & island edge-light (`--no-bundle`) | 0.208% | 13.59 MB | Expanded `--bg-expanded` + solid sysmon area graphs + notch-edge lighting (`Glow`/`Pulse`/`Wave`/`Spectrum`) + Settings redesign; 12s warmup, 10s sample; 3 processes (`gexi.exe` 3.83 MB + 2 `msedgewebview2.exe` 9.76 MB) |
| 2026-12-13 | Edge Light switch & running-ray (`--no-bundle`) | 0.52% | 27.05 MB | Added Edge Light on/off switch in Settings Effects + CSS `conic-gradient` running-ray/dot/line/music edge animation (`edge-runner`); 12s warmup, 10s sample; 5 processes (`gexi.exe` 3.81 MB + 4 `msedgewebview2.exe` 23.24 MB) |
| 2026-12-13 | Release v0.1.0 installer build | 0.273% | 17.91 MB | Weather auto-detect + input focus fix, AI Usage Connect (Claude Code/Codex/Antigravity), Theme colour picker, `.msi` + `.exe` NSIS installers; 12s warmup, 10s sample; 3 processes (`gexi.exe` 3.82 MB + 2 `msedgewebview2.exe` 14.08 MB) |

## Session log
- 2026-12-13: Completed Phase 1 (Tauri 2 + Svelte notch shell with `WS_EX_NOACTIVATE`/`WS_EX_TOOLWINDOW`, `Module`/`ModuleRegistry`/`EventBus`/`Scheduler`, `%LOCALAPPDATA%\Gexi\settings.json`, on-demand Settings window, tray icon, `dummy` module, `scripts/measure-idle.ps1`). All checks (`cargo fmt --check`, `cargo clippy -- -D warnings`, `cargo test`, `npm run check`, release build, idle measurement) passed. Next: Phase 2.
- 2026-12-13: Fixed Settings window deadlock (`async fn settings_open_window` + `initialization_script`), notch collapse on Settings/blur, and default hotkey (`Ctrl+Shift+Space`). Implemented Phase 2: 4 styles (`Notch`, `Island`, `Line`, `Minimal`) with live switching, monitor selection + per-monitor DPI physical positioning + `WM_DISPLAYCHANGE`/`WM_POWERBROADCAST` resume watcher, and full-screen app hiding via `SHQueryUserNotificationState` + `SetWinEventHook`. All automated checks pass; idle CPU 0.156%, private memory 194.58 MB.
- 2026-12-13: Completed Phase 3: SQLite `gexi.db` + numbered migrations (`db.rs`), `clipboard` (`AddClipboardFormatListener`, password manager & format exclusions, PNG screenshots), `notes` (auto-saving notes + checklists), `links` (saved links + Google/YouTube/GitHub/Stack Overflow quick search), `timers` (wall-clock Pomodoro/countdown/stopwatch + hydration reminders), and Home dashboard (`TF-01`). All 11 `cargo test` unit tests, `clippy`, `fmt`, and `svelte-check` pass.
- 2026-12-13: Completed Phase 4: `online_tools` global switch, `convert_units` (units + Frankfurter cached currency), `weather` (Open-Meteo 30m cache), `sysmon` (`sysinfo` 1 Hz graphs paused when closed + Win32 battery/Wi-Fi/volume), `screentime` (idle-aware per-app tracking + limits), `calendar` (events, `.ics` import, Nager.Date cached holidays, world clock), and `banner` (separate on-demand floating window). All 18 `cargo test` unit tests, `clippy`, `fmt`, `svelte-check`, and release build pass.
- 2026-12-13: Fixed module-toggle crash (`tokio::spawn` in `sysmon` replaced with `bus.try_recv()` in scheduler job + `async fn settings_toggle_module`) and made expanded notch tool bar horizontal. Completed Phase 5: `shelf` (multi-shelf drag-and-drop + PNG/JPG/WebP/BMP/GIF conversion) and `transfer` (ephemeral `axum` Wi-Fi server with offline QR SVG, 5-attempt PIN lockout, path-traversal sanitisation, 10m auto-stop). All 22 `cargo test` unit tests, `clippy`, `fmt`, `svelte-check`, and release build pass.
- 2026-12-13: Completed Phase 6: `media` (Windows Media Session controls), `aitracker` (incremental Claude Code & Codex JSONL log parser + fixtures), and `analytics` (Plausible & DataFast with Windows Credential Manager API key storage). All 24 `cargo test` unit tests, `clippy`, `fmt`, and `svelte-check` pass.
- 2026-12-13: Completed Phase 7 features: `edgelight` (click-through `WS_EX_TRANSPARENT` screen-edge glow on active timer/music, amber in final 60s), `eyes` (30 Hz cursor-tracking eyes, off by default), `pet` (reduced-motion-aware companion), Start with Windows (`HKCU\...\Run`), JSON data export, and full data delete. All 25 `cargo test` unit tests, `clippy`, `fmt`, `svelte-check`, and release build pass; idle CPU 0.195%, private memory 16.29 MB.
- 2026-12-13: Redesigned Gexi UI in `docs/design.md` and code: dark glass tokens with coral-orange accent (`#FF6B4A`/`#D94426`), Windows Acrylic effect (`EffectsBuilder`), header (icon/title/subtitle + battery/settings/close), horizontal bottom icon dock (wheel scroll, hidden scrollbar, light circle selection, hover tooltip, `+` Settings button), 2-column/pill-segmented panel styling, and 4 original SVG Notch Eyes (`pill`, `cartoon`, `iris`, `cat`) with near-cursor pupil widening and Settings preview picker. All 25 `cargo test` unit tests, `clippy`, `fmt`, `svelte-check`, and release build pass; idle CPU 0.104%, private memory 4.52 MB.
- 2026-12-13: Polished expanded legibility (`--bg-expanded`), solid area-filled `SysmonPanel` graphs with immediate initial sample, smooth click/tab transitions, island-edge lighting (`Glow`/`Pulse`/`Wave`/`Spectrum` in `Notch.svelte`, removing the full-screen `edgelight` overlay window), redesigned `Settings.svelte` on solid dark background (`--bg-solid`), and fixed `TransferPanel` tab-switch stop. All checks pass; idle CPU 0.208%, private memory 13.59 MB.
- 2026-12-15: Hardened `transfer` (adapter-ranked LAN IP, narrow port range, `tokio::fs` async upload, Windows-safe `sanitize_filename`, `getrandom` 128-bit token, HTML escaping, `HttpOnly` cookie + `x-gexi-pin` auth, per-IP lockout, `XMLHttpRequest` progress), fixed panel scrolling across `Notch.svelte` and `src/panels/*`, refactored `aitracker` into `AiProvider` trait with multi-path detection + `antigravity_sample.jsonl` fixture, updated `Scheduler` to `spawn_blocking` with non-overlap guard, gated `Media`/`Eyes`/`AiTracker` polling on visibility, added `NotchPet` SVG, cleaned up `edgelight` dead window & debug-only `DummyModule`, added media timeline/seek/volume, isolated `WeatherProvider`, and added `.github/workflows/ci.yml`.
