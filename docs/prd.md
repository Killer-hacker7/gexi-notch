# Gexi: Product Requirements

Version 0.1 · 13 December 2026 · Status: draft

## 1. Summary
Gexi is a low-CPU, local-first Windows app that lives at the top of the screen. It puts everyday tools one hover away. Only the tools a user enables will run.

## 2. Users
- **Everyday user:** clipboard, notes, timers, files, weather.
- **Developer or creator:** music controls, AI coding usage, website analytics.

## 3. Principles
1. A disabled tool uses no background resources.
2. Personal data stays on the PC. No account, telemetry or cloud sync.
3. Network access happens only for features that need it, and can be switched off.
4. Gexi never interrupts full-screen apps.

## 4. Platform
Windows 10 (1809 or later) and Windows 11, 64-bit.

## 5. Requirements
Priority: P0 = first usable release, P1 = next, P2 = later.

### Shell
| ID | Requirement | Done when | Priority |
| --- | --- | --- | --- |
| SH-01 | Top-of-screen surface that expands on hover or hotkey | Expands and collapses without stealing focus on hover | P0 |
| SH-02 | Styles: Notch, Island, Line, Minimal | User switches style without restart | P0 |
| SH-03 | Monitor choice and mixed DPI | Correct on two monitors at different scaling; recovers on unplug | P0 |
| SH-04 | Per-tool on/off switches | Off means no thread, timer, hook or socket | P0 |
| SH-05 | Hide over full-screen apps | Hidden in full-screen video and games | P0 |
| SH-06 | Edge Light for timers and music | Glows only while one is active; clicks pass through | P2 |
| SH-07 | Notch Eyes that follow the cursor | Stops updating when hidden or cursor is still | P2 |
| SH-08 | Notch pet | Separate toggle; respects reduced motion | P2 |

### Productivity
| ID | Requirement | Done when | Priority |
| --- | --- | --- | --- |
| PR-01 | Searchable clipboard history: text, links, screenshots | Item appears on copy and is found by search | P0 |
| PR-02 | Skip password managers | Excluded clipboard formats and denylisted apps store nothing | P0 |
| PR-03 | Auto-saving notes and checklists | No Save button; survives restart | P0 |
| PR-04 | Saved links; search Google, YouTube, GitHub, Stack Overflow | Query opens in the default browser | P0 |
| PR-05 | Unit and currency converter | Shows the rate date; works from cache offline | P1 |
| PR-06 | Detailed weather forecast | Current, hourly and daily, with fetch time and attribution | P1 |

### Files and sharing
| ID | Requirement | Done when | Priority |
| --- | --- | --- | --- |
| FS-01 | Multiple drag-and-drop file shelves | Files can be dropped in and dragged out | P1 |
| FS-02 | Quick format conversion (images first) | Writes a new file; original unchanged | P1 |
| FS-03 | Local Wi-Fi transfer by QR code, optional PIN | Phone sends and receives; port closes afterwards | P1 |

### Time, focus and system
| ID | Requirement | Done when | Priority |
| --- | --- | --- | --- |
| TF-01 | Home dashboard | Shows enabled tools only | P0 |
| TF-02 | 60-second CPU, RAM and disk graphs | Sampling stops when the panel closes | P1 |
| TF-03 | Wi-Fi, battery and volume status | Updates within 2 seconds of a change | P1 |
| TF-04 | Per-app screen time and limit nudges | Pauses when idle, locked or asleep | P1 |
| TF-05 | Pomodoro, countdown, stopwatch | Visible when collapsed; correct after sleep | P0 |
| TF-06 | Hydration reminders | Visible when collapsed; can be snoozed | P0 |
| TF-07 | Calendar, public holidays, world clock | Holidays cached; manual `.ics` import available | P1 |
| TF-08 | Status banner for screen sharing | Custom text shown at the top until dismissed | P1 |

### Live widgets
| ID | Requirement | Done when | Priority |
| --- | --- | --- | --- |
| LW-01 | Now Playing controls | Play, pause, next, previous for Windows media sessions | P1 |
| LW-02 | AI coding tracker: Claude Code and Codex | Tokens, estimated spend and streaks from local logs, no API key | P1 |
| LW-03 | Plausible and DataFast analytics | User adds a site key and sees live figures | P2 |

## 6. Quality targets
These are targets to confirm by measurement.

| Measure | Target |
| --- | --- |
| Idle CPU, collapsed, core tools only | under 0.5% |
| Private memory, all app processes | under 200 MB |
| CPU with graphs or eyes visible | under 3% |
| Hover to expanded | under 100 ms |
| Network requests with online tools off | 0 |

## 7. Out of scope
macOS and Linux, accounts, cloud sync, mobile app, third-party plugins.

## 8. Known limits
- Password manager detection is not complete. A browser extension or an app that sets no exclusion flag may be missed.
- Currency rates are daily reference values, not live market prices.
- AI spend is an estimate from a local price table, not a bill.
- Apps without a Windows media session will not appear in Now Playing.

## 9. Open questions
- Is Gexi for personal use or for sale? This affects the weather provider, licensing, signing and support.
- Is the name "Gexi" free to use? Check trademarks, domains and the Microsoft Store before release.
