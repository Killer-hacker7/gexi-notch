# Gexi

**Gexi** is a low-CPU, local-first, modular Windows 10/11 desktop notch utility built with **Tauri 2**, **Rust**, **Svelte**, and **SQLite**.

- **Zero background bloat:** Disabled modules run zero threads, timers, hooks, or sockets.
- **Local-first privacy:** No telemetry, accounts, or cloud sync. All personal data stays in `%LOCALAPPDATA%\Gexi`.
- **Customizable shell:** Notch, Island, Line, and Minimal shapes; Liquid Glass, Glass, and Solid finishes; Auto/Dark/Light theme; custom accent colours; Notch Eyes; and running-ray Edge Light.

---

## Features

| Category | Modules |
| --- | --- |
| **Productivity** | Clipboard History (password-manager exclusions + image previews), Quick Notes & Checklists, Saved Links & Search, Pomodoro / Countdown / Stopwatch & Hydration Reminders, Calendar & `.ics` Import + Public Holidays |
| **Utilities** | Unit & Cached Currency Converter, Weather (auto-detects desktop location + custom city), System Monitor (CPU, RAM, Disk, Battery, Wi-Fi, Volume), Screen Time & App Limits, File Shelf & Image Converter, Local Wi-Fi File Transfer (QR code + PIN protection) |
| **Developer & Media** | Media Controls (Windows Media Session), AI Coding Usage (connects local **Claude Code**, **Codex**, and **Antigravity** logs), Plausible / DataFast Analytics (API keys stored in Windows Credential Manager) |
| **Effects** | Notch Eyes (cursor-tracking SVG styles), Edge Light (running ray, dot, dual line, or music spectrum along the notch edges), Pet Companion |

---

## Install & Desktop Setup (End Users)

1. Download the latest Windows installer from the releases folder or build output:
   - **NSIS Setup (`.exe`):** `Gexi_0.1.0_x64-setup.exe` *(recommended)*
   - **MSI Installer (`.msi`):** `Gexi_0.1.0_x64_en-US.msi`
2. Run the installer and follow the setup wizard. Windows 10 (1809+) and Windows 11 include Microsoft Edge WebView2 Runtime (or the installer will prompt if missing).
3. Launch **Gexi** from the Start Menu.
4. On first launch:
   - Hover over the top-center notch (or press `Ctrl+Shift+Space`) to expand it.
   - Click the **+** icon in the bottom dock (or the tray icon -> **Settings**) to:
     - Enable only the tools you want.
     - Pick your notch **Shape**, **Surface**, **Theme** (`Auto` adapts to your wallpaper/active app), and **Theme colour**.
     - Toggle **Start with Windows** if you want Gexi to launch automatically on sign-in.
   - Open **Weather** -> click **Auto** (or type your city and click **Set**) to lock in your local forecast.
   - Open **AI Usage** -> click **Connect** to verify or customize local log folders for **Claude Code** (`~/.claude/projects`), **Codex** (`~/.codex/sessions`), and **Antigravity** (`~/.gemini/antigravity/brain`).

---

## Build from Source (Developers)

### Prerequisites
- **Node.js** 18+ and `npm`
- **Rust** (`rustup` stable MSVC toolchain)
- **Visual Studio Build Tools 2022** (Desktop development with C++ + Windows 10/11 SDK)

### Commands
```powershell
# 1. Install frontend dependencies
npm install

# 2. Run in development mode
npm run tauri dev

# 3. Run type checks, Rust lints, and unit tests
npm run check
cd src-tauri
cargo fmt --check
cargo clippy -- -D warnings
cargo test

# 4. Build Windows installers (.exe and .msi)
cd ..
npm run tauri build
```

Built installers are written to:
- `src-tauri/target/release/bundle/nsis/Gexi_0.1.0_x64-setup.exe`
- `src-tauri/target/release/bundle/msi/Gexi_0.1.0_x64_en-US.msi`

---

## Privacy & Security

- Only **Weather**, **Currency**, **Public Holidays**, **Saved Links**, and **Analytics** make outbound network requests (and can be blocked globally via **Settings -> Online tools**).
- Clipboard history automatically excludes password managers (`1Password`, `Bitwarden`, `KeePass`, etc.) and `ExcludeClipboardContentFromMonitorProcessing` formats.
- Analytics API keys are stored in **Windows Credential Manager**, never in plain-text config files.
