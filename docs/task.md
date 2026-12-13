# Gexi: Tasks

Work top to bottom. Tick a task only after its check passes. IDs refer to `prd.md`.

## Phase 0: Setup
- [x] Install Rust, Node.js, C++ Build Tools, WebView2
- [x] `git init`; copy `rules.md` to `AGENTS.md`; put the other files in `docs/`

## Phase 1: Shell and core
- [x] Tauri app with borderless top notch, hover and hotkey (SH-01)
- [x] Module trait, registry, event bus, scheduler
- [x] Settings file, settings window, tray icon
- [x] Per-module switches with a dummy module (SH-04)
- [x] `scripts/measure-idle.ps1`
- [x] **Check:** idle budgets measured; decide whether the UI stack stays

## Phase 2: Look and placement
- [x] Four styles and opacity (SH-02)
- [x] Monitor choice, DPI, unplug, resume (SH-03)
- [x] Hide over full-screen apps (SH-05)
- [ ] **Check:** all styles work on two monitors at different scaling

## Phase 3: First usable release
- [x] Database and migrations
- [x] Clipboard history with exclusions (PR-01, PR-02)
- [x] Notes and checklists (PR-03)
- [x] Links and quick search (PR-04)
- [x] Timers and hydration (TF-05, TF-06)
- [x] Home dashboard (TF-01)
- [x] **Check:** password manager copies store nothing; timer survives sleep

## Phase 4: Online tools and monitoring
- [x] Units and currency (PR-05)
- [x] Weather (PR-06)
- [x] System graphs and status (TF-02, TF-03)
- [x] Screen time and limits (TF-04)
- [x] Calendar, holidays, world clock (TF-07)
- [x] Status banner (TF-08)
- [x] **Check:** graphs stop when closed; no requests with online tools off

## Phase 5: Files and sharing
- [x] File shelves (FS-01)
- [x] Image conversion (FS-02)
- [x] QR transfer with PIN (FS-03)
- [x] Tests for path traversal and wrong PIN
- [x] **Check:** phone sends and receives; port closes

## Phase 6: Live widgets
- [x] Now Playing (LW-01)
- [x] Log fixtures, then AI coding tracker (LW-02)
- [x] Plausible and DataFast (LW-03)
- [x] **Check:** token totals match a hand count

## Phase 7: Delight and release
- [x] Edge Light (SH-06)
- [x] Notch Eyes (SH-07)
- [x] Pet (SH-08)
- [x] Start with Windows, data export and delete
- [ ] 8-hour memory test
- [ ] Name check, licences, signed installer
- [x] **Check:** effects off returns to phase 1 idle numbers
