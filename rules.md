# Gexi: Agent Rules

## Read first
Before any task, read `docs/memory.md` and `docs/task.md`. Read `docs/prd.md`, `docs/architecture.md` or `docs/design.md` when the task touches them.

## Work method
- Do one task from `docs/task.md` at a time. Plan before editing.
- Do not add features that are not in `docs/prd.md`. Ask first.
- Ask before adding any crate or npm package. State its purpose and size.
- When a task passes its checks, tick it in `docs/task.md`.
- Record decisions and pitfalls in `docs/memory.md`.
- Do not commit or push unless asked.

## Stack
Tauri 2, Rust, TypeScript, Svelte. Target Windows 10 1809+ and Windows 11.

## Modules
- One folder per module in `src-tauri/src/modules` and `src/panels`.
- A disabled module has no threads, timers, hooks, sockets, windows or loaded UI.
- Every resource is released when its `ModuleHandle` is dropped.
- Modules talk through the event bus, never directly.
- Use Windows events where they exist. No polling while hidden.
- Timers and repeating jobs go through the shared scheduler.

## Code
- `unsafe` only in `src-tauri/src/platform`, with a comment saying why it is safe.
- No `unwrap()` or `expect()` outside tests.
- Strict TypeScript. No `any`.
- Colours, spacing and motion come from the tokens in `docs/design.md`.

## Privacy and security
- No telemetry, accounts or cloud sync.
- Only weather, currency, holidays, calendar links and analytics may call out.
- Never log clipboard contents, notes, tokens or API keys.
- API keys live in Windows Credential Manager.
- Never weaken clipboard exclusion, PIN or path checks.

## Done means
- `cargo fmt --check`, `cargo clippy -- -D warnings`, `cargo test` and `npm run check` pass.
- Toggling the module 20 times returns thread and handle counts to baseline.
- Idle CPU and private memory, including WebView2 processes, are reported.
- Tests are never weakened to make them pass.
- Say clearly what was not tested.
