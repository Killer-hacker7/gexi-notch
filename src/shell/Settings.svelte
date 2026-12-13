<script lang="ts">
  import { onMount } from "svelte";
  import NotchEyes from "../lib/NotchEyes.svelte";
  import ToolIcon from "../lib/ToolIcon.svelte";
  import {
    dataDelete,
    dataExport,
    settingsGet,
    settingsGetAutostart,
    settingsListModules,
    settingsListMonitors,
    settingsSetAutostart,
    settingsToggleModule,
    settingsUpdateAccentColor,
    settingsUpdateEdgelightStyle,
    settingsUpdateEyesStyle,
    settingsUpdateMonitor,
    settingsUpdateOnlineTools,
    settingsUpdateOpacity,
    settingsUpdateStyle,
    settingsUpdateSurfaceStyle,
    settingsUpdateThemeMode,
    type EdgeLightStyle,
    type EyesStyle,
    type ModuleStatus,
    type MonitorInfo,
    type NotchStyle,
    type SurfaceStyle,
    type ThemeMode,
  } from "../lib/types";

  const STYLES: { id: NotchStyle; label: string }[] = [
    { id: "notch", label: "Notch" },
    { id: "island", label: "Island" },
    { id: "line", label: "Line" },
    { id: "minimal", label: "Minimal" },
  ];

  const SURFACES: { id: SurfaceStyle; label: string }[] = [
    { id: "liquid", label: "Liquid Glass" },
    { id: "glass", label: "Glass" },
    { id: "solid", label: "Solid" },
  ];

  const THEMES: { id: ThemeMode; label: string }[] = [
    { id: "auto", label: "Auto" },
    { id: "dark", label: "Dark" },
    { id: "light", label: "Light" },
  ];

  const EYE_STYLES: { id: EyesStyle; label: string }[] = [
    { id: "cartoon", label: "Glow" },
    { id: "pill", label: "Pill" },
    { id: "iris", label: "Iris" },
    { id: "cat", label: "Cat" },
  ];

  const EDGELIGHT_STYLES: { id: EdgeLightStyle; label: string }[] = [
    { id: "glow", label: "Ray" },
    { id: "pulse", label: "Dot" },
    { id: "wave", label: "Line" },
    { id: "spectrum", label: "Music" },
  ];

  const ACCENT_PRESETS = [
    { id: "#FF6B4A", name: "Coral" },
    { id: "#3B82F6", name: "Ocean" },
    { id: "#10B981", name: "Emerald" },
    { id: "#8B5CF6", name: "Violet" },
    { id: "#F59E0B", name: "Amber" },
    { id: "#EC4899", name: "Rose" },
  ];

  let style = $state<NotchStyle>("notch");
  let surfaceStyle = $state<SurfaceStyle>("liquid");
  let themeMode = $state<ThemeMode>("auto");
  let eyesStyle = $state<EyesStyle>("cartoon");
  let edgelightStyle = $state<EdgeLightStyle>("glow");
  let accentColor = $state<string>("#FF6B4A");
  let opacity = $state<number>(95);
  let hotkey = $state<string>("Ctrl+Shift+Space");
  let monitorId = $state<string | null>(null);
  let onlineTools = $state<boolean>(true);
  let autostart = $state<boolean>(false);
  let dataMsg = $state<string>("");
  let confirmDelete = $state<boolean>(false);
  let monitors = $state<MonitorInfo[]>([]);
  let modules = $state<ModuleStatus[]>([]);
  let errorMsg = $state<string>("");

  const edgeEnabled = $derived(
    modules.find((m) => m.id === "edgelight")?.enabled ?? false
  );

  onMount(async () => {
    const s = await settingsGet();
    style = s.style;
    surfaceStyle = s.surface_style;
    themeMode = s.theme_mode;
    eyesStyle = s.eyes_style;
    edgelightStyle = s.edgelight_style;
    accentColor = s.accent_color;
    opacity = s.opacity;
    hotkey = s.hotkey;
    monitorId = s.monitor_id;
    onlineTools = s.online_tools;
    autostart = await settingsGetAutostart();
    monitors = await settingsListMonitors();
    modules = await settingsListModules();
  });

  async function handleToggle(mod: ModuleStatus) {
    errorMsg = "";
    try {
      modules = await settingsToggleModule(mod.id, !mod.enabled);
    } catch (err) {
      errorMsg = err instanceof Error ? err.message : String(err);
    }
  }

  async function handleOpacityChange(event: Event) {
    const target = event.currentTarget as HTMLInputElement;
    const value = Number(target.value);
    opacity = value;
    try {
      const updated = await settingsUpdateOpacity(value);
      opacity = updated.opacity;
    } catch (err) {
      errorMsg = err instanceof Error ? err.message : String(err);
    }
  }

  async function handleStyleChange(next: NotchStyle) {
    style = next;
    try {
      const updated = await settingsUpdateStyle(next);
      style = updated.style;
    } catch (err) {
      errorMsg = err instanceof Error ? err.message : String(err);
    }
  }

  async function handleEyesStyleChange(next: EyesStyle) {
    eyesStyle = next;
    try {
      const updated = await settingsUpdateEyesStyle(next);
      eyesStyle = updated.eyes_style;
    } catch (err) {
      errorMsg = err instanceof Error ? err.message : String(err);
    }
  }

  async function handleEdgelightStyleChange(next: EdgeLightStyle) {
    edgelightStyle = next;
    try {
      const updated = await settingsUpdateEdgelightStyle(next);
      edgelightStyle = updated.edgelight_style;
    } catch (err) {
      errorMsg = err instanceof Error ? err.message : String(err);
    }
  }

  async function handleEdgelightToggle() {
    errorMsg = "";
    try {
      modules = await settingsToggleModule("edgelight", !edgeEnabled);
    } catch (err) {
      errorMsg = err instanceof Error ? err.message : String(err);
    }
  }

  async function handleSurfaceChange(next: SurfaceStyle) {
    surfaceStyle = next;
    try {
      const updated = await settingsUpdateSurfaceStyle(next);
      surfaceStyle = updated.surface_style;
    } catch (err) {
      errorMsg = err instanceof Error ? err.message : String(err);
    }
  }

  async function handleThemeChange(next: ThemeMode) {
    themeMode = next;
    try {
      const updated = await settingsUpdateThemeMode(next);
      themeMode = updated.theme_mode;
    } catch (err) {
      errorMsg = err instanceof Error ? err.message : String(err);
    }
  }

  async function handleAccentChange(next: string) {
    accentColor = next;
    try {
      const updated = await settingsUpdateAccentColor(next);
      accentColor = updated.accent_color;
    } catch (err) {
      errorMsg = err instanceof Error ? err.message : String(err);
    }
  }

  async function handleMonitorChange(event: Event) {
    const target = event.currentTarget as HTMLSelectElement;
    const next = target.value === "" ? null : target.value;
    monitorId = next;
    try {
      const updated = await settingsUpdateMonitor(next);
      monitorId = updated.monitor_id;
    } catch (err) {
      errorMsg = err instanceof Error ? err.message : String(err);
    }
  }

  async function handleOnlineToggle() {
    try {
      const updated = await settingsUpdateOnlineTools(!onlineTools);
      onlineTools = updated.online_tools;
    } catch (err) {
      errorMsg = err instanceof Error ? err.message : String(err);
    }
  }

  async function handleAutostartToggle() {
    try {
      autostart = await settingsSetAutostart(!autostart);
    } catch (err) {
      errorMsg = err instanceof Error ? err.message : String(err);
    }
  }

  async function handleExport() {
    dataMsg = "";
    try {
      const path = await dataExport();
      dataMsg = `Exported to ${path}`;
    } catch (err) {
      errorMsg = err instanceof Error ? err.message : String(err);
    }
  }

  async function handleDeleteAll() {
    if (!confirmDelete) {
      confirmDelete = true;
      return;
    }
    try {
      await dataDelete();
      confirmDelete = false;
      dataMsg = "All local data deleted and settings reset.";
      const s = await settingsGet();
      style = s.style;
      surfaceStyle = s.surface_style;
      themeMode = s.theme_mode;
      eyesStyle = s.eyes_style;
      edgelightStyle = s.edgelight_style;
      accentColor = s.accent_color;
      opacity = s.opacity;
      onlineTools = s.online_tools;
      modules = await settingsListModules();
    } catch (err) {
      errorMsg = err instanceof Error ? err.message : String(err);
    }
  }
</script>

<div
  class="settings-page"
  data-theme={themeMode === "light" ? "light" : "dark"}
  style="--accent: {accentColor};"
>
  <header class="page-header">
    <div>
      <h1>Gexi Settings</h1>
      <p class="subtitle">Disabled tools use zero background threads, timers, hooks, or sockets.</p>
    </div>
    <kbd class="kbd">{hotkey}</kbd>
  </header>

  {#if errorMsg}
    <div class="error" role="alert">{errorMsg}</div>
  {/if}

  <section class="card">
    <h2>Appearance</h2>

    <div class="row">
      <div>
        <div class="label">Shape</div>
        <div class="muted">Switch without restart</div>
      </div>
      <div class="style-group" role="radiogroup" aria-label="Notch style">
        {#each STYLES as item (item.id)}
          <button
            type="button"
            role="radio"
            aria-checked={style === item.id}
            class="style-btn"
            class:selected={style === item.id}
            onclick={() => void handleStyleChange(item.id)}
          >
            {item.label}
          </button>
        {/each}
      </div>
    </div>

    <div class="row">
      <div>
        <div class="label">Surface</div>
        <div class="muted">Glass finish</div>
      </div>
      <div class="style-group" role="radiogroup" aria-label="Surface style">
        {#each SURFACES as item (item.id)}
          <button
            type="button"
            role="radio"
            aria-checked={surfaceStyle === item.id}
            class="style-btn"
            class:selected={surfaceStyle === item.id}
            onclick={() => void handleSurfaceChange(item.id)}
          >
            {item.label}
          </button>
        {/each}
      </div>
    </div>

    <div class="row">
      <div>
        <div class="label">Theme</div>
        <div class="muted">Auto matches desktop or active app</div>
      </div>
      <div class="style-group" role="radiogroup" aria-label="Theme mode">
        {#each THEMES as item (item.id)}
          <button
            type="button"
            role="radio"
            aria-checked={themeMode === item.id}
            class="style-btn"
            class:selected={themeMode === item.id}
            onclick={() => void handleThemeChange(item.id)}
          >
            {item.label}
          </button>
        {/each}
      </div>
    </div>

    <div class="row">
      <div>
        <div class="label">Theme colour</div>
        <div class="muted">Accent across notch, graphs, and controls</div>
      </div>
      <div class="color-row">
        {#each ACCENT_PRESETS as preset (preset.id)}
          <button
            type="button"
            class="swatch"
            class:selected={accentColor.toLowerCase() === preset.id.toLowerCase()}
            style="background: {preset.id};"
            aria-label={`Select ${preset.name} accent`}
            title={preset.name}
            onclick={() => void handleAccentChange(preset.id)}
          ></button>
        {/each}
        <input
          type="color"
          class="color-picker"
          value={accentColor}
          oninput={(e) => void handleAccentChange((e.currentTarget as HTMLInputElement).value)}
          aria-label="Custom theme colour"
          title="Custom colour"
        />
      </div>
    </div>

    <div class="row">
      <div>
        <div class="label">Closed notch opacity</div>
        <div class="muted tabular">{opacity}%</div>
      </div>
      <input
        type="range"
        min="40"
        max="100"
        value={opacity}
        oninput={handleOpacityChange}
        aria-label="Closed notch opacity"
      />
    </div>
  </section>

  <section class="card">
    <h2>Effects</h2>

    <div class="row">
      <div>
        <div class="label">Notch Eyes</div>
        <div class="muted">Four original styles</div>
      </div>
      <div class="eyes-picker" role="radiogroup" aria-label="Notch Eyes style">
        {#each EYE_STYLES as item (item.id)}
          <button
            type="button"
            role="radio"
            aria-checked={eyesStyle === item.id}
            class="eye-preview-btn"
            class:selected={eyesStyle === item.id}
            onclick={() => void handleEyesStyleChange(item.id)}
          >
            <NotchEyes style={item.id} dx={0.25} dy={0.1} size={32} />
            <span>{item.label}</span>
          </button>
        {/each}
      </div>
    </div>

    <div class="row">
      <div>
        <div class="label">Edge Light</div>
        <div class="muted">Running light ray along the notch edges</div>
      </div>
      <button
        type="button"
        role="switch"
        aria-checked={edgeEnabled}
        aria-label="Toggle Edge Light"
        class="switch"
        class:on={edgeEnabled}
        onclick={() => void handleEdgelightToggle()}
      >
        <span class="thumb"></span>
      </button>
    </div>

    <div class="row">
      <div>
        <div class="label">Edge Light style</div>
        <div class="muted">Ray, dot, dual line, or music spectrum</div>
      </div>
      <div
        class="style-group"
        class:dimmed={!edgeEnabled}
        role="radiogroup"
        aria-label="Edge Light style"
      >
        {#each EDGELIGHT_STYLES as item (item.id)}
          <button
            type="button"
            role="radio"
            aria-checked={edgelightStyle === item.id}
            class="style-btn"
            class:selected={edgelightStyle === item.id}
            onclick={() => void handleEdgelightStyleChange(item.id)}
          >
            {item.label}
          </button>
        {/each}
      </div>
    </div>
  </section>

  <section class="card">
    <h2>System &amp; Privacy</h2>

    <div class="row">
      <div>
        <div class="label">Monitor</div>
        <div class="muted">Falls back to primary if unplugged</div>
      </div>
      <select
        class="select"
        value={monitorId ?? ""}
        onchange={handleMonitorChange}
        aria-label="Monitor"
      >
        <option value="">Primary monitor</option>
        {#each monitors as mon (mon.id)}
          <option value={mon.id}>{mon.name}</option>
        {/each}
      </select>
    </div>

    <div class="row">
      <div>
        <div class="label">Online tools</div>
        <div class="muted">Off blocks weather, currency, and holiday calls</div>
      </div>
      <button
        type="button"
        role="switch"
        aria-checked={onlineTools}
        aria-label="Toggle online tools"
        class="switch"
        class:on={onlineTools}
        onclick={() => void handleOnlineToggle()}
      >
        <span class="thumb"></span>
      </button>
    </div>

    <div class="row">
      <div>
        <div class="label">Start with Windows</div>
        <div class="muted">Launch automatically on sign-in</div>
      </div>
      <button
        type="button"
        role="switch"
        aria-checked={autostart}
        aria-label="Toggle start with Windows"
        class="switch"
        class:on={autostart}
        onclick={() => void handleAutostartToggle()}
      >
        <span class="thumb"></span>
      </button>
    </div>
  </section>

  <section class="card">
    <h2>Tools</h2>
    <div class="modules-grid">
      {#each modules as mod (mod.id)}
        <div class="mod-tile">
          <div class="mod-info">
            <span class="mod-icon">
              <ToolIcon name={mod.id} size={15} />
            </span>
            <div>
              <div class="label">{mod.name}</div>
              <div class="muted desc-clamp">{mod.description}</div>
            </div>
          </div>
          <button
            type="button"
            role="switch"
            aria-checked={mod.enabled}
            aria-label={`Toggle ${mod.name}`}
            class="switch"
            class:on={mod.enabled}
            onclick={() => void handleToggle(mod)}
          >
            <span class="thumb"></span>
          </button>
        </div>
      {/each}
    </div>
  </section>

  <section class="card">
    <h2>Data</h2>
    {#if dataMsg}
      <div class="muted ok">{dataMsg}</div>
    {/if}
    <div class="row">
      <div>
        <div class="label">Export or delete local data</div>
        <div class="muted">All personal data stays on this PC</div>
      </div>
      <div class="data-btns">
        <button type="button" class="action-btn" onclick={() => void handleExport()}>
          Export JSON
        </button>
        <button type="button" class="action-btn danger" onclick={() => void handleDeleteAll()}>
          {confirmDelete ? "Confirm delete" : "Delete all"}
        </button>
      </div>
    </div>
  </section>
</div>

<style>
  .settings-page {
    width: 100%;
    height: 100%;
    background: var(--bg-solid);
    color: var(--text);
    padding: var(--space-4);
    display: flex;
    flex-direction: column;
    gap: var(--space-3);
    overflow-y: auto;
  }

  .page-header {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: var(--space-3);
  }

  h1 {
    font-size: var(--text-lg);
    font-weight: 600;
  }

  h2 {
    font-size: 11px;
    font-weight: 700;
    color: var(--accent);
    text-transform: uppercase;
    letter-spacing: 0.06em;
  }

  .subtitle {
    font-size: var(--text-xs);
    color: var(--text-muted);
    margin-top: 2px;
  }

  .error {
    padding: var(--space-2) var(--space-3);
    border-radius: var(--radius-sm);
    background: color-mix(in srgb, var(--danger) 18%, transparent);
    color: var(--danger);
    font-size: var(--text-xs);
  }

  .card {
    background: var(--surface);
    border: 1px solid var(--border);
    box-shadow: var(--highlight-top);
    border-radius: var(--radius-md);
    padding: var(--space-3);
    display: flex;
    flex-direction: column;
    gap: var(--space-3);
  }

  .row {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: var(--space-3);
  }

  .modules-grid {
    display: grid;
    grid-template-columns: repeat(2, 1fr);
    gap: var(--space-2);
  }

  .mod-tile {
    padding: var(--space-2);
    border-radius: var(--radius-sm);
    background: color-mix(in srgb, var(--bg-solid) 60%, transparent);
    border: 1px solid var(--border);
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: var(--space-2);
  }

  .mod-info {
    display: flex;
    align-items: center;
    gap: var(--space-2);
    min-width: 0;
  }

  .mod-icon {
    width: 28px;
    height: 28px;
    border-radius: var(--radius-sm);
    background: var(--surface);
    color: var(--accent);
    display: grid;
    place-items: center;
    flex-shrink: 0;
  }

  .desc-clamp {
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
    max-width: 140px;
  }

  .label {
    font-size: var(--text-sm);
    font-weight: 600;
  }

  .muted {
    font-size: var(--text-xs);
    color: var(--text-muted);
  }

  .kbd {
    padding: 4px 10px;
    border-radius: var(--radius-pill);
    background: var(--surface);
    border: 1px solid var(--border);
    font-size: var(--text-xs);
    font-family: inherit;
    white-space: nowrap;
  }

  .style-group.dimmed {
    opacity: 0.45;
    transition: opacity 160ms ease;
  }

  .color-row {
    display: flex;
    align-items: center;
    gap: 6px;
  }

  .swatch {
    width: 22px;
    height: 22px;
    border-radius: 50%;
    border: 2px solid transparent;
    cursor: pointer;
    transition: transform 140ms ease, border-color 140ms ease;
  }

  .swatch:hover {
    transform: scale(1.1);
  }

  .swatch.selected {
    border-color: var(--text);
    transform: scale(1.12);
  }

  .color-picker {
    width: 26px;
    height: 24px;
    padding: 0;
    border: 1px solid var(--border);
    border-radius: var(--radius-sm);
    background: transparent;
    cursor: pointer;
  }

  .switch {
    width: 42px;
    height: 24px;
    border-radius: var(--radius-pill);
    border: 1px solid var(--border);
    background: var(--bg-solid);
    padding: 2px;
    cursor: pointer;
    display: flex;
    align-items: center;
    flex-shrink: 0;
    transition: background 180ms ease, border-color 180ms ease;
  }

  .switch.on {
    background: var(--accent);
    border-color: var(--accent);
  }

  .thumb {
    width: 18px;
    height: 18px;
    border-radius: var(--radius-pill);
    background: var(--text);
    transition: transform 180ms cubic-bezier(0.16, 1, 0.3, 1);
  }

  .switch.on .thumb {
    transform: translateX(18px);
  }

  .style-group {
    display: flex;
    gap: 2px;
    padding: 3px;
    border-radius: var(--radius-pill);
    background: var(--bg-solid);
    border: 1px solid var(--border);
  }

  .style-btn,
  .action-btn {
    padding: 4px var(--space-3);
    border-radius: var(--radius-pill);
    border: 1px solid transparent;
    background: transparent;
    color: var(--text-muted);
    font-size: var(--text-xs);
    font-weight: 600;
    cursor: pointer;
    min-height: 28px;
    transition: transform 120ms ease, background 150ms ease, color 150ms ease;
  }

  .style-btn:active,
  .action-btn:active,
  .eye-preview-btn:active {
    transform: scale(0.95);
  }

  .style-btn.selected {
    border-color: var(--accent);
    color: var(--text);
    background: color-mix(in srgb, var(--accent) 22%, transparent);
  }

  .action-btn {
    border-color: var(--border);
    background: var(--bg-solid);
    color: var(--text);
  }

  .action-btn.danger {
    border-color: var(--danger);
    color: var(--danger);
  }

  .eyes-picker {
    display: flex;
    gap: var(--space-1);
  }

  .eye-preview-btn {
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: 3px;
    padding: 6px 8px;
    border-radius: var(--radius-sm);
    border: 1px solid var(--border);
    background: var(--bg-solid);
    color: var(--text-muted);
    font-size: 11px;
    font-weight: 600;
    cursor: pointer;
    transition: transform 120ms ease, border-color 150ms ease, background 150ms ease;
  }

  .eye-preview-btn.selected {
    border-color: var(--accent);
    color: var(--text);
    background: color-mix(in srgb, var(--accent) 18%, transparent);
  }

  .select {
    min-height: 32px;
    padding: 0 var(--space-2);
    border-radius: var(--radius-sm);
    border: 1px solid var(--border);
    background: var(--bg-solid);
    color: var(--text);
    font-family: inherit;
    font-size: var(--text-xs);
    max-width: 220px;
  }

  .data-btns {
    display: flex;
    gap: var(--space-1);
  }

  .ok {
    color: var(--accent);
  }
</style>
