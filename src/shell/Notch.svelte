<script lang="ts">
  import { onDestroy, onMount } from "svelte";
  import { listen, type UnlistenFn } from "@tauri-apps/api/event";
  import NotchEyes from "../lib/NotchEyes.svelte";
  import NotchPet from "../lib/NotchPet.svelte";
  import ToolIcon from "../lib/ToolIcon.svelte";
  import {
    hardwareBattery,
    notchRequestFocus,
    notchSetExpanded,
    settingsGet,
    settingsListModules,
    settingsOpenWindow,
    themeDetectBackdrop,
    timersState,
    type EdgeLightStyle,
    type EyesStyle,
    type HardwareStatus,
    type ModuleStatus,
    type NotchStyle,
    type SurfaceStyle,
    type ThemeMode,
    type TimerSnapshot,
  } from "../lib/types";

  const HOVER_DELAY_MS = 120;
  const LEAVE_DELAY_MS = 180;

  let expanded = $state<boolean>(false);
  let activeTab = $state<string>("home");
  let style = $state<NotchStyle>("notch");
  let surfaceStyle = $state<SurfaceStyle>("liquid");
  let themeMode = $state<ThemeMode>("auto");
  let backdropLight = $state<boolean>(false);
  let eyesStyle = $state<EyesStyle>("cartoon");
  let edgeActive = $state<boolean>(false);
  let edgeMode = $state<"accent" | "amber">("accent");
  let edgeStyle = $state<EdgeLightStyle>("glow");
  let edgeMusic = $state<boolean>(false);
  let accentColor = $state<string>("#FF6B4A");
  let opacity = $state<number>(95);
  let hotkey = $state<string>("Ctrl+Shift+Space");
  let modules = $state<ModuleStatus[]>([]);
  let timerSnap = $state<TimerSnapshot | null>(null);
  let hw = $state<HardwareStatus | null>(null);
  let timeText = $state<string>(formatTime());
  let pointerInside = $state<boolean>(false);
  let eyeDx = $state<number>(0);
  let eyeDy = $state<number>(0);
  let eyeNear = $state<boolean>(false);
  let hoveredTip = $state<string>("");

  let hoverTimer: ReturnType<typeof setTimeout> | null = null;
  let leaveTimer: ReturnType<typeof setTimeout> | null = null;
  let clockTimer: ReturnType<typeof setInterval> | null = null;
  const unlisteners: UnlistenFn[] = [];

  function formatTime(): string {
    return new Date().toLocaleTimeString([], { hour: "2-digit", minute: "2-digit" });
  }

  function clearTimers() {
    if (hoverTimer !== null) {
      clearTimeout(hoverTimer);
      hoverTimer = null;
    }
    if (leaveTimer !== null) {
      clearTimeout(leaveTimer);
      leaveTimer = null;
    }
  }

  async function setExpandedState(next: boolean, focus: boolean) {
    clearTimers();
    if (expanded === next) return;
    expanded = next;
    await notchSetExpanded(next, focus);
    if (next) {
      hw = await hardwareBattery();
    }
  }

  function handleMouseEnter() {
    pointerInside = true;
    if (leaveTimer !== null) {
      clearTimeout(leaveTimer);
      leaveTimer = null;
    }
    if (!expanded && hoverTimer === null) {
      hoverTimer = setTimeout(() => {
        hoverTimer = null;
        void setExpandedState(true, false);
      }, HOVER_DELAY_MS);
    }
  }

  function handleMouseLeave() {
    pointerInside = false;
    if (hoverTimer !== null) {
      clearTimeout(hoverTimer);
      hoverTimer = null;
    }
    if (expanded && leaveTimer === null) {
      leaveTimer = setTimeout(() => {
        leaveTimer = null;
        void setExpandedState(false, false);
      }, LEAVE_DELAY_MS);
    }
  }

  function handleWindowBlur() {
    if (expanded && !pointerInside) {
      void setExpandedState(false, false);
    }
  }

  async function openSettings() {
    await setExpandedState(false, false);
    void settingsOpenWindow();
  }

  function handleKeyDown(event: KeyboardEvent) {
    if (event.key === "Escape" && expanded) {
      void setExpandedState(false, false);
    }
  }

  async function refreshModules() {
    modules = await settingsListModules();
    if (activeTab !== "home" && !modules.some((m) => m.id === activeTab && m.enabled)) {
      activeTab = "home";
    }
    if (modules.some((m) => m.id === "timers" && m.enabled)) {
      timerSnap = await timersState();
    } else {
      timerSnap = null;
    }
  }

  function formatTimerShort(totalSecs: number): string {
    const s = Math.max(0, Math.floor(totalSecs));
    const mins = Math.floor(s / 60);
    const secs = s % 60;
    return `${String(mins).padStart(2, "0")}:${String(secs).padStart(2, "0")}`;
  }

  function selectTab(tab: string) {
    activeTab = tab;
    void notchRequestFocus();
  }

  function handleDockWheel(event: WheelEvent) {
    event.preventDefault();
    const el = event.currentTarget as HTMLElement;
    el.scrollLeft += event.deltaY !== 0 ? event.deltaY : event.deltaX;
  }

  onMount(async () => {
    const s = await settingsGet();
    style = s.style;
    surfaceStyle = s.surface_style;
    themeMode = s.theme_mode;
    eyesStyle = s.eyes_style;
    edgeStyle = s.edgelight_style;
    accentColor = s.accent_color;
    opacity = s.opacity;
    hotkey = s.hotkey;
    if (themeMode === "auto") {
      backdropLight = await themeDetectBackdrop();
    }
    await refreshModules();

    clockTimer = setInterval(() => {
      timeText = formatTime();
    }, 30_000);

    unlisteners.push(
      await listen("shell://toggle-notch", () => {
        void setExpandedState(!expanded, !expanded);
      }),
      await listen("settings://module-toggled", () => {
        void refreshModules();
      }),
      await listen<{
        opacity: number;
        style: NotchStyle;
        surface_style: SurfaceStyle;
        theme_mode: ThemeMode;
        eyes_style: EyesStyle;
        edgelight_style: EdgeLightStyle;
        accent_color: string;
      }>("settings://updated", (event) => {
        opacity = event.payload.opacity;
        style = event.payload.style;
        surfaceStyle = event.payload.surface_style;
        themeMode = event.payload.theme_mode;
        eyesStyle = event.payload.eyes_style;
        edgeStyle = event.payload.edgelight_style;
        accentColor = event.payload.accent_color;
      }),
      await listen<{ active: boolean; mode: "accent" | "amber"; style: EdgeLightStyle; music: boolean }>(
        "edgelight://state",
        (event) => {
          edgeActive = event.payload.active;
          edgeMode = event.payload.mode;
          edgeStyle = event.payload.style;
          edgeMusic = event.payload.music;
        }
      ),
      await listen<{ is_light: boolean }>("theme://detected", (event) => {
        backdropLight = event.payload.is_light;
      }),
      await listen<TimerSnapshot>("timers://tick", (event) => {
        timerSnap = event.payload;
      }),
      await listen<{ dx: number; dy: number; near: boolean }>("eyes://moved", (event) => {
        eyeDx = event.payload.dx;
        eyeDy = event.payload.dy;
        eyeNear = event.payload.near;
      })
    );
  });

  onDestroy(() => {
    clearTimers();
    if (clockTimer !== null) {
      clearInterval(clockTimer);
    }
    for (const unlisten of unlisteners) {
      unlisten();
    }
  });

  let enabledModules = $derived(modules.filter((m) => m.enabled));
  let eyesEnabled = $derived(enabledModules.some((m) => m.id === "eyes"));
  let petEnabled = $derived(enabledModules.some((m) => m.id === "pet"));
  let effectiveTheme = $derived<"dark" | "light">(
    themeMode === "auto" ? (backdropLight ? "light" : "dark") : themeMode
  );
  let activeModule = $derived(enabledModules.find((m) => m.id === activeTab));
  let headerTitle = $derived(activeTab === "home" ? "Gexi" : (activeModule?.name ?? "Gexi"));
  let headerSubtitle = $derived(
    activeTab === "home"
      ? `${enabledModules.length} tool${enabledModules.length === 1 ? "" : "s"} active`
      : (activeModule?.description ?? "")
  );
</script>

<svelte:window onkeydown={handleKeyDown} onblur={handleWindowBlur} />

<!-- svelte-ignore a11y_no_static_element_interactions -->
<div
  class="notch-root style-{style} surface-{surfaceStyle} {edgeActive ? `edge-active edge-${edgeStyle}` : ''}"
  class:expanded
  class:edge-amber={edgeActive && edgeMode === "amber"}
  class:edge-music={edgeActive && edgeMusic}
  data-theme={effectiveTheme}
  style="--closed-opacity: {opacity / 100}; --accent: {accentColor};"
  onmouseenter={handleMouseEnter}
  onmouseleave={handleMouseLeave}
>
  {#if edgeActive}
    <div class="edge-runner" aria-hidden="true"></div>
  {/if}
  {#if !expanded}
    {#if style === "line"}
      <div class="collapsed-line" role="status" aria-label="Gexi line">
        <span class="line-indicator" class:active={enabledModules.length > 0}></span>
      </div>
    {:else}
      <div
        class="collapsed-bar"
        class:minimal={style === "minimal"}
        role="status"
        aria-label="Gexi status bar"
      >
        {#if timerSnap?.hydration_due_now}
          <span class="dot warn"></span>
          <span class="clock">Water</span>
        {:else if timerSnap && (timerSnap.running || timerSnap.finished)}
          <span class="dot active"></span>
          <span class="clock tabular">
            {timerSnap.finished ? "Done" : formatTimerShort(timerSnap.seconds)}
          </span>
        {:else}
          <span class="dot" class:active={enabledModules.length > 0}></span>
          <span class="clock tabular">{timeText}</span>
        {/if}
        {#if eyesEnabled && style !== "minimal"}
          <NotchEyes style={eyesStyle} dx={eyeDx} dy={eyeDy} near={eyeNear} size={32} />
        {/if}
      </div>
    {/if}
  {:else}
    <div class="expanded-shell">
      <header class="shell-header">
        <div class="header-left">
          <span class="header-icon">
            <ToolIcon name={activeTab} size={17} />
          </span>
          <div class="header-titles">
            <span class="header-name">{headerTitle}</span>
            <span class="header-sub">{headerSubtitle}</span>
          </div>
        </div>

        <div class="header-right">
          {#if petEnabled}
            <span class="pet" title="Gexi companion">
              <NotchPet size={20} />
            </span>
          {/if}
          {#if hw}
            <span class="battery-pill tabular" title="Battery status">
              <ToolIcon name="battery" size={14} />
              {#if hw.battery_percent !== null}
                <span>{hw.battery_percent}%{hw.charging ? "⚡" : ""}</span>
              {:else}
                <span>AC</span>
              {/if}
            </span>
          {/if}
          <button
            type="button"
            class="icon-btn"
            onclick={() => void openSettings()}
            aria-label="Open Settings"
            title="Settings"
          >
            <ToolIcon name="settings" size={15} />
          </button>
          <button
            type="button"
            class="icon-btn"
            onclick={() => void setExpandedState(false, false)}
            aria-label="Close notch"
            title="Close (Esc)"
          >
            <ToolIcon name="close" size={15} />
          </button>
        </div>
      </header>

      <main class="content">
        {#key activeTab}
          <div class="tab-view">
            {#if activeTab === "home"}
          <div class="home-grid">
            <div class="glass-card">
              <div class="card-head">
                <span class="card-title">Enabled tools</span>
                <span class="home-time tabular">{timeText}</span>
              </div>
              {#if enabledModules.length === 0}
                <p class="muted">No tools enabled. Click + below to turn tools on.</p>
              {:else}
                <div class="mod-grid">
                  {#each enabledModules as mod (mod.id)}
                    <button
                      type="button"
                      class="pill-chip"
                      onclick={() => selectTab(mod.id)}
                    >
                      <ToolIcon name={mod.id} size={13} />
                      <span>{mod.name}</span>
                    </button>
                  {/each}
                </div>
              {/if}
            </div>

            <div class="glass-card">
              <span class="card-title">Status &amp; Shortcut</span>
              <p class="muted tabular">
                {#if timerSnap?.hydration_due_now}
                  Hydration due now
                {:else if timerSnap?.running}
                  {timerSnap.kind}: {formatTimerShort(timerSnap.seconds)}
                {:else if timerSnap?.finished}
                  Timer finished
                {:else if timerSnap?.hydration_due_in_secs !== null && timerSnap?.hydration_due_in_secs !== undefined}
                  Next hydration in {Math.ceil(timerSnap.hydration_due_in_secs / 60)} min
                {:else}
                  All quiet · {hotkey} to toggle
                {/if}
              </p>
            </div>
          </div>
        {:else if activeTab === "clipboard"}
          {#await import("../panels/clipboard/ClipboardPanel.svelte")}
            <div class="muted">Loading…</div>
          {:then mod}
            {@const ClipboardPanel = mod.default}
            <ClipboardPanel />
          {/await}
        {:else if activeTab === "notes"}
          {#await import("../panels/notes/NotesPanel.svelte")}
            <div class="muted">Loading…</div>
          {:then mod}
            {@const NotesPanel = mod.default}
            <NotesPanel />
          {/await}
        {:else if activeTab === "links"}
          {#await import("../panels/links/LinksPanel.svelte")}
            <div class="muted">Loading…</div>
          {:then mod}
            {@const LinksPanel = mod.default}
            <LinksPanel />
          {/await}
        {:else if activeTab === "convert_units"}
          {#await import("../panels/convert_units/ConvertPanel.svelte")}
            <div class="muted">Loading…</div>
          {:then mod}
            {@const ConvertPanel = mod.default}
            <ConvertPanel />
          {/await}
        {:else if activeTab === "weather"}
          {#await import("../panels/weather/WeatherPanel.svelte")}
            <div class="muted">Loading…</div>
          {:then mod}
            {@const WeatherPanel = mod.default}
            <WeatherPanel />
          {/await}
        {:else if activeTab === "sysmon"}
          {#await import("../panels/sysmon/SysmonPanel.svelte")}
            <div class="muted">Loading…</div>
          {:then mod}
            {@const SysmonPanel = mod.default}
            <SysmonPanel />
          {/await}
        {:else if activeTab === "screentime"}
          {#await import("../panels/screentime/ScreentimePanel.svelte")}
            <div class="muted">Loading…</div>
          {:then mod}
            {@const ScreentimePanel = mod.default}
            <ScreentimePanel />
          {/await}
        {:else if activeTab === "calendar"}
          {#await import("../panels/calendar/CalendarPanel.svelte")}
            <div class="muted">Loading…</div>
          {:then mod}
            {@const CalendarPanel = mod.default}
            <CalendarPanel />
          {/await}
        {:else if activeTab === "banner"}
          {#await import("../panels/banner/BannerPanel.svelte")}
            <div class="muted">Loading…</div>
          {:then mod}
            {@const BannerPanel = mod.default}
            <BannerPanel />
          {/await}
        {:else if activeTab === "shelf"}
          {#await import("../panels/shelf/ShelfPanel.svelte")}
            <div class="muted">Loading…</div>
          {:then mod}
            {@const ShelfPanel = mod.default}
            <ShelfPanel />
          {/await}
        {:else if activeTab === "transfer"}
          {#await import("../panels/transfer/TransferPanel.svelte")}
            <div class="muted">Loading…</div>
          {:then mod}
            {@const TransferPanel = mod.default}
            <TransferPanel />
          {/await}
        {:else if activeTab === "media"}
          {#await import("../panels/media/MediaPanel.svelte")}
            <div class="muted">Loading…</div>
          {:then mod}
            {@const MediaPanel = mod.default}
            <MediaPanel />
          {/await}
        {:else if activeTab === "aitracker"}
          {#await import("../panels/aitracker/AiTrackerPanel.svelte")}
            <div class="muted">Loading…</div>
          {:then mod}
            {@const AiTrackerPanel = mod.default}
            <AiTrackerPanel />
          {/await}
        {:else if activeTab === "analytics"}
          {#await import("../panels/analytics/AnalyticsPanel.svelte")}
            <div class="muted">Loading…</div>
          {:then mod}
            {@const AnalyticsPanel = mod.default}
            <AnalyticsPanel />
          {/await}
        {:else if activeTab === "timers"}
          {#await import("../panels/timers/TimersPanel.svelte")}
            <div class="muted">Loading…</div>
          {:then mod}
            {@const TimersPanel = mod.default}
            <TimersPanel />
          {/await}
        {:else if activeTab === "dummy"}
          {#await import("../panels/dummy/DummyPanel.svelte")}
            <div class="muted">Loading…</div>
          {:then mod}
            {@const DummyPanel = mod.default}
            <DummyPanel />
          {/await}
        {/if}
          </div>
        {/key}
      </main>

      <footer class="dock-wrap">
        {#if hoveredTip}
          <div class="dock-tooltip" role="tooltip">{hoveredTip}</div>
        {/if}
        <nav class="dock" aria-label="Enabled tools dock" onwheel={handleDockWheel}>
          <button
            type="button"
            class="dock-btn"
            class:selected={activeTab === "home"}
            onclick={() => selectTab("home")}
            onmouseenter={() => (hoveredTip = `Home · ${hotkey}`)}
            onmouseleave={() => (hoveredTip = "")}
            aria-label="Home"
          >
            <ToolIcon name="home" size={16} />
          </button>

          {#each enabledModules as mod (mod.id)}
            <button
              type="button"
              class="dock-btn"
              class:selected={activeTab === mod.id}
              onclick={() => selectTab(mod.id)}
              onmouseenter={() => (hoveredTip = mod.name)}
              onmouseleave={() => (hoveredTip = "")}
              aria-label={mod.name}
            >
              <ToolIcon name={mod.id} size={16} />
            </button>
          {/each}

          <button
            type="button"
            class="dock-btn add-btn"
            onclick={() => void openSettings()}
            onmouseenter={() => (hoveredTip = "Settings · Manage tools")}
            onmouseleave={() => (hoveredTip = "")}
            aria-label="Open Settings"
          >
            <ToolIcon name="plus" size={16} />
          </button>
        </nav>
      </footer>
    </div>
  {/if}
</div>

<style>
  @property --edge-angle {
    syntax: "<angle>";
    initial-value: 0deg;
    inherits: false;
  }

  .notch-root {
    position: relative;
    width: 100%;
    height: 100%;
    color: var(--text);
    background: color-mix(in srgb, var(--bg) calc(var(--closed-opacity) * 100%), transparent);
    border-radius: 0 0 var(--radius-md) var(--radius-md);
    border: 1px solid var(--border);
    border-top: none;
    box-shadow: var(--highlight-top);
    transition:
      background 240ms ease,
      color 240ms ease,
      border-color 240ms ease,
      opacity var(--motion-collapse),
      transform var(--motion-collapse);
    display: flex;
    align-items: stretch;
  }

  .notch-root.surface-liquid {
    background-image: var(--liquid-sheen);
    box-shadow:
      var(--highlight-top),
      inset 0 -1px 0 rgba(255, 255, 255, 0.06);
  }

  .notch-root.surface-solid {
    background: var(--bg-solid);
    background-image: none;
  }

  .notch-root.style-island {
    border-radius: var(--radius-pill);
    border-top: 1px solid var(--border);
  }

  .notch-root.style-line {
    border-radius: var(--radius-pill);
    border: none;
  }

  .notch-root.style-minimal {
    border-radius: 0 0 var(--radius-sm) var(--radius-sm);
  }

  .notch-root.expanded {
    background: var(--bg-expanded);
    border-radius: 0 0 var(--radius-lg) var(--radius-lg);
    border: 1px solid var(--border);
    border-top: none;
    box-shadow: var(--highlight-top);
    transition:
      background 240ms ease,
      color 240ms ease,
      border-color 240ms ease,
      box-shadow 240ms ease,
      opacity var(--motion-expand),
      transform var(--motion-expand);
  }

  .notch-root.edge-active {
    --edge-color: var(--accent);
    box-shadow:
      var(--highlight-top),
      0 0 10px color-mix(in srgb, var(--edge-color) 28%, transparent);
  }

  .notch-root.edge-active.edge-amber {
    --edge-color: var(--warning);
  }

  .edge-runner {
    position: absolute;
    inset: 0;
    border-radius: inherit;
    padding: 2px;
    pointer-events: none;
    z-index: 20;
    --edge-angle: 0deg;
    background: conic-gradient(
      from var(--edge-angle),
      transparent 0deg,
      transparent 275deg,
      color-mix(in srgb, var(--edge-color) 35%, transparent) 315deg,
      var(--edge-color) 346deg,
      rgba(255, 255, 255, 0.92) 355deg,
      transparent 360deg
    );
    -webkit-mask:
      linear-gradient(#fff 0 0) content-box,
      linear-gradient(#fff 0 0);
    -webkit-mask-composite: xor;
    mask:
      linear-gradient(#fff 0 0) content-box,
      linear-gradient(#fff 0 0);
    mask-composite: exclude;
    animation: edge-orbit 2.8s linear infinite;
  }

  .notch-root.edge-pulse .edge-runner {
    background: conic-gradient(
      from var(--edge-angle),
      transparent 0deg,
      transparent 332deg,
      color-mix(in srgb, var(--edge-color) 65%, transparent) 344deg,
      rgba(255, 255, 255, 0.98) 352deg,
      var(--edge-color) 357deg,
      transparent 360deg
    );
    animation: edge-orbit 2.1s linear infinite;
  }

  .notch-root.edge-wave .edge-runner {
    background: conic-gradient(
      from var(--edge-angle),
      transparent 0deg,
      var(--edge-color) 24deg,
      rgba(255, 255, 255, 0.9) 34deg,
      transparent 56deg,
      transparent 180deg,
      var(--edge-color) 204deg,
      rgba(255, 255, 255, 0.9) 214deg,
      transparent 236deg,
      transparent 360deg
    );
    animation: edge-orbit 3.2s linear infinite;
  }

  .notch-root.edge-spectrum .edge-runner {
    background: conic-gradient(
      from var(--edge-angle),
      transparent 0deg,
      transparent 210deg,
      var(--accent) 260deg,
      var(--warning) 305deg,
      #68b5ff 338deg,
      rgba(255, 255, 255, 0.95) 352deg,
      transparent 360deg
    );
    animation: edge-orbit 2.4s linear infinite;
  }

  .notch-root.edge-music .edge-runner {
    animation-duration: 1.35s;
  }

  @keyframes edge-orbit {
    from {
      --edge-angle: 0deg;
    }
    to {
      --edge-angle: 360deg;
    }
  }

  @media (prefers-reduced-motion: reduce) {
    .edge-runner {
      animation: none;
      background: linear-gradient(
        90deg,
        color-mix(in srgb, var(--edge-color) 75%, transparent),
        color-mix(in srgb, var(--warning) 60%, transparent)
      );
    }
  }

  .notch-root.expanded.surface-liquid {
    background-image: var(--liquid-sheen);
  }

  .notch-root.expanded.surface-solid {
    background: var(--bg-solid);
    background-image: none;
  }

  .tab-view {
    height: 100%;
    min-height: 0;
    display: flex;
    flex-direction: column;
    animation: tab-in 160ms cubic-bezier(0.16, 1, 0.3, 1);
  }

  @keyframes tab-in {
    from {
      opacity: 0;
      transform: translateY(4px);
    }
    to {
      opacity: 1;
      transform: translateY(0);
    }
  }

  @media (prefers-reduced-motion: reduce) {
    .tab-view {
      animation: none;
    }
  }

  .notch-root.expanded.style-island {
    border-radius: var(--radius-lg);
    border-top: 1px solid var(--border);
  }

  .collapsed-bar {
    width: 100%;
    height: 100%;
    display: flex;
    align-items: center;
    justify-content: center;
    gap: var(--space-2);
    padding: 0 var(--space-3);
  }

  .collapsed-bar.minimal {
    padding: 0 var(--space-2);
    gap: var(--space-1);
  }

  .collapsed-line {
    width: 100%;
    height: 100%;
    display: flex;
    align-items: center;
    justify-content: center;
    background: color-mix(in srgb, var(--bg) calc(var(--closed-opacity) * 100%), transparent);
    border-radius: var(--radius-pill);
  }

  .line-indicator {
    width: 48px;
    height: 2px;
    border-radius: var(--radius-pill);
    background: var(--text-muted);
  }

  .line-indicator.active {
    background: var(--accent);
  }

  .dot {
    width: 7px;
    height: 7px;
    border-radius: var(--radius-pill);
    background: var(--text-muted);
  }

  .dot.active {
    background: var(--accent);
  }

  .dot.warn {
    background: var(--warning);
  }

  .clock {
    font-size: var(--text-xs);
    font-weight: 600;
    color: var(--text);
  }

  .expanded-shell {
    width: 100%;
    height: 100%;
    display: flex;
    flex-direction: column;
    padding: var(--space-3) var(--space-4);
    gap: var(--space-2);
    min-height: 0;
  }

  .shell-header {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: var(--space-2);
    padding-bottom: var(--space-2);
    border-bottom: 1px solid var(--border);
  }

  .header-left {
    display: flex;
    align-items: center;
    gap: var(--space-2);
    min-width: 0;
  }

  .header-icon {
    width: 30px;
    height: 30px;
    border-radius: var(--radius-sm);
    background: var(--surface);
    border: 1px solid var(--border);
    color: var(--accent);
    display: grid;
    place-items: center;
    flex-shrink: 0;
  }

  .header-titles {
    display: flex;
    flex-direction: column;
    min-width: 0;
  }

  .header-name {
    font-size: var(--text-sm);
    font-weight: 600;
    line-height: 1.2;
  }

  .header-sub {
    font-size: 11px;
    color: var(--text-muted);
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }

  .header-right {
    display: flex;
    align-items: center;
    gap: var(--space-1);
    flex-shrink: 0;
  }

  .battery-pill {
    display: inline-flex;
    align-items: center;
    gap: 4px;
    padding: 0 var(--space-2);
    height: 28px;
    border-radius: var(--radius-pill);
    background: var(--surface);
    border: 1px solid var(--border);
    font-size: 11px;
    color: var(--text-muted);
  }

  .icon-btn {
    width: 32px;
    height: 32px;
    border-radius: var(--radius-pill);
    border: 1px solid transparent;
    background: transparent;
    color: var(--text-muted);
    display: grid;
    place-items: center;
    cursor: pointer;
    transition: transform 120ms ease, background 150ms ease, color 150ms ease;
  }

  .icon-btn:active,
  .dock-btn:active,
  .pill-chip:active {
    transform: scale(0.92);
  }

  .icon-btn:hover {
    background: var(--surface-hover);
    color: var(--text);
  }

  .icon-btn:focus-visible {
    outline: 2px solid var(--accent);
    outline-offset: 2px;
  }

  .content {
    flex: 1;
    min-width: 0;
    min-height: 0;
    display: flex;
    flex-direction: column;
  }

  .home-grid {
    display: grid;
    grid-template-columns: repeat(2, 1fr);
    gap: var(--space-3);
    height: 100%;
  }

  .glass-card {
    padding: var(--space-3);
    border-radius: var(--radius-md);
    background: var(--surface);
    border: 1px solid var(--border);
    box-shadow: var(--highlight-top);
    display: flex;
    flex-direction: column;
    gap: var(--space-2);
    min-height: 0;
  }

  .card-head {
    display: flex;
    align-items: baseline;
    justify-content: space-between;
  }

  .home-time {
    font-size: var(--text-lg);
    font-weight: 600;
    color: var(--accent);
  }

  .card-title {
    font-size: var(--text-sm);
    font-weight: 600;
  }

  .muted {
    color: var(--text-muted);
    font-size: var(--text-xs);
  }

  .mod-grid {
    display: flex;
    flex-wrap: wrap;
    gap: var(--space-1);
    overflow-y: auto;
  }

  .pill-chip {
    display: inline-flex;
    align-items: center;
    gap: 5px;
    min-height: 28px;
    padding: 0 var(--space-2);
    border-radius: var(--radius-pill);
    border: 1px solid var(--border);
    background: var(--surface);
    color: var(--text);
    font-size: 11px;
    font-weight: 600;
    cursor: pointer;
  }

  .pill-chip:hover {
    background: var(--surface-hover);
    border-color: var(--accent);
  }

  .dock-wrap {
    position: relative;
    display: flex;
    justify-content: center;
    padding-top: var(--space-1);
  }

  .dock-tooltip {
    position: absolute;
    bottom: 44px;
    padding: 4px 10px;
    border-radius: var(--radius-pill);
    background: var(--bg);
    border: 1px solid var(--border);
    color: var(--text);
    font-size: 11px;
    font-weight: 600;
    pointer-events: none;
    white-space: nowrap;
  }

  .dock {
    display: flex;
    align-items: center;
    gap: var(--space-1);
    max-width: 100%;
    padding: 3px 6px;
    border-radius: var(--radius-pill);
    background: var(--surface);
    border: 1px solid var(--border);
    overflow-x: auto;
    scrollbar-width: none;
  }

  .dock::-webkit-scrollbar {
    display: none;
  }

  .dock-btn {
    width: 32px;
    height: 32px;
    border-radius: var(--radius-pill);
    border: 1px solid transparent;
    background: transparent;
    color: var(--text-muted);
    display: grid;
    place-items: center;
    cursor: pointer;
    flex-shrink: 0;
  }

  .dock-btn:hover {
    background: var(--surface-hover);
    color: var(--text);
  }

  .dock-btn.selected {
    background: rgba(255, 255, 255, 0.14);
    color: var(--accent);
  }

  .dock-btn.add-btn {
    color: var(--accent);
  }

  .dock-btn:focus-visible {
    outline: 2px solid var(--accent);
    outline-offset: 2px;
  }

  .pet {
    display: inline-block;
    margin-right: var(--space-1);
    color: var(--accent);
    animation: pet-bob 2.4s ease-in-out infinite;
  }

  @keyframes pet-bob {
    0%, 100% { transform: translateY(0); }
    50% { transform: translateY(-2px); }
  }

  @media (prefers-reduced-motion: reduce) {
    .pet {
      animation: none;
    }
  }
</style>
