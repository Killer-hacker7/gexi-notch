# Gexi: Design

## 1. Direction
Quiet, compact and fast. Translucent Liquid Glass or Glass that feels like part of the screen edge until it is needed, with optional **Auto (Background)** theme that adapts to the desktop wallpaper or active app behind the notch. Use original icons, eyes, pet and artwork; do not copy another product's look.

## 2. Forms
Sizes are logical pixels at 100% scaling and are starting values.

| Style | Collapsed | Shape |
| --- | --- | --- |
| Notch | 200 x 32 | Flush with the top, rounded bottom corners |
| Island | 180 x 34 | Floating 8 px below the top, fully rounded |
| Line | 160 x 4 | Thin bar; expands on hover |
| Minimal | 96 x 24 | Small tab with one status item |

Expanded: 640 x 320, radius 22. It must fit on a 1280 px wide screen.

## 3. Tokens
| Token | Dark | Light |
| --- | --- | --- |
| `--bg` | rgba(14, 14, 18, 0.84) | rgba(247, 247, 250, 0.88) |
| `--surface` | rgba(255, 255, 255, 0.06) | rgba(255, 255, 255, 0.72) |
| `--surface-hover` | rgba(255, 255, 255, 0.11) | rgba(0, 0, 0, 0.06) |
| `--border` | rgba(255, 255, 255, 0.12) | rgba(0, 0, 0, 0.10) |
| `--highlight-top` | inset 0 1px 0 rgba(255, 255, 255, 0.12) | inset 0 1px 0 rgba(255, 255, 255, 0.65) |
| `--text` | #F5F5F7 | #18181B |
| `--text-muted` | #A8A8B3 | #52525B |
| `--accent` | #FF6B4A | #D94426 |
| `--warning` | #F5B642 | #9A6200 |
| `--danger` | #FF6B6B | #C62828 |

- Font: Segoe UI Variable, then Segoe UI. Tabular numbers for timers and graphs.
- Type sizes: 12, 13, 15, 20, 28.
- Spacing: 4, 8, 12, 16, 24. Radius: 8, 12, 22, pill (999).
- Opacity of the closed notch is adjustable from 40% to 100%.

## 4. Layout
- **Header:** active tool icon, tool name and short subtitle on the left; battery status, Settings and Close on the right.
- **Content:** two-column card grids, pill-shaped segmented buttons, rounded toggle switches, single coral-orange accent.
- **Bottom Icon Dock:** horizontal dock at the bottom with icons only (no text labels) for enabled tools only. Mouse wheel scrolls sideways with no visible scrollbar. Selected icon sits in a light circle; hover shows a tooltip with name and shortcut; a `+` button at the end opens Settings.
- **Home:** shows enabled tools, active timer/hydration status, and quick actions.
- Each panel has a loading, empty, error and offline state.

## 5. Collapsed priority
Show one item, or two if they fit, in this order:
1. Running timer or hydration reminder
2. Short notification (copied, device connected), 2 seconds
3. Now Playing
4. Volume or battery change
5. Clock

## 6. Motion
- Expand: 180 ms ease-out. Collapse: 140 ms. Hover delay: 120 ms.
- Animate transform and opacity only.
- When Windows animations are off, switch without movement and stop the pet.

## 7. Delight
- **Edge Light:** soft glow in the accent colour; amber in a timer's last minute. Clicks pass through.
- **Notch Eyes:** four original SVG styles (`pill`, `cartoon`, `iris`, `cat`), off by default. Pupils follow the cursor, widen when near, and stop updating when hidden or still.
- **Pet:** off by default; never covers controls or text.

## 8. Accessibility
- Full keyboard use: global hotkey to open, Tab to move, Esc to close.
- Text contrast of at least 4.5:1.
- Controls at least 32 x 32 px with accessible names.
- Never rely on colour alone.

## 9. Wording
Short and plain. Buttons start with a verb: "Copy", "Clear history". Errors say what happened and what to do.