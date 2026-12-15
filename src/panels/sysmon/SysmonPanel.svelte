<script lang="ts">
  import { onDestroy, onMount } from "svelte";
  import { listen, type UnlistenFn } from "@tauri-apps/api/event";
  import { sysmonSetPanelOpen, type SysmonSnapshot } from "../../lib/types";

  let snap = $state<SysmonSnapshot | null>(null);
  let unlisten: UnlistenFn | null = null;

  function sparklinePoints(values: number[], maxVal: number): string {
    if (values.length === 0) return "";
    const w = 160;
    const h = 44;
    const step = values.length > 1 ? w / (values.length - 1) : w;
    return values
      .map((v, i) => {
        const x = (i * step).toFixed(1);
        const clamped = Math.min(1, Math.max(0, v / (maxVal || 1)));
        const y = (h - clamped * (h - 6) - 3).toFixed(1);
        return `${x},${y}`;
      })
      .join(" ");
  }

  function areaPoints(values: number[], maxVal: number): string {
    const line = sparklinePoints(values, maxVal);
    if (!line) return "";
    const w = 160;
    const h = 44;
    const lastX = values.length > 1 ? w.toFixed(1) : "0";
    return `0,${h} ${line} ${lastX},${h}`;
  }

  onMount(async () => {
    snap = await sysmonSetPanelOpen(true);
    unlisten = await listen<SysmonSnapshot>("sysmon://updated", (event) => {
      snap = event.payload;
    });
  });

  onDestroy(() => {
    if (unlisten) {
      unlisten();
      unlisten = null;
    }
    void sysmonSetPanelOpen(false);
  });

  let latest = $derived(snap?.samples.at(-1) ?? null);
  let cpuVals = $derived(snap?.samples.map((s) => s.cpu_percent) ?? []);
  let ramVals = $derived(
    snap?.samples.map((s) =>
      s.ram_total_gb > 0 ? (s.ram_used_gb / s.ram_total_gb) * 100 : 0
    ) ?? []
  );
  let diskVals = $derived(snap?.samples.map((s) => s.disk_used_percent) ?? []);
  let cpuPts = $derived(sparklinePoints(cpuVals, 100));
  let cpuArea = $derived(areaPoints(cpuVals, 100));
  let ramPts = $derived(sparklinePoints(ramVals, 100));
  let ramArea = $derived(areaPoints(ramVals, 100));
  let diskPts = $derived(sparklinePoints(diskVals, 100));
  let diskArea = $derived(areaPoints(diskVals, 100));
</script>

<div class="panel">
  {#if snap}
    <div class="hw-row">
      <div class="hw-pill">
        <span>Wi-Fi</span>
        <strong>{snap.hardware.wifi_connected ? "Connected" : "Offline"}</strong>
      </div>
      <div class="hw-pill tabular">
        <span>Battery</span>
        <strong>
          {#if snap.hardware.battery_percent !== null}
            {snap.hardware.battery_percent}% {snap.hardware.charging ? "⚡" : ""}
          {:else}
            AC
          {/if}
        </strong>
      </div>
      <div class="hw-pill tabular">
        <span>Volume</span>
        <strong>
          {#if snap.hardware.volume_percent !== null}
            {snap.hardware.muted ? "Muted" : `${snap.hardware.volume_percent}%`}
          {:else}
            —
          {/if}
        </strong>
      </div>
    </div>

    <div class="graphs">
      <div class="graph-card">
        <div class="g-head">
          <span>CPU</span>
          <strong class="tabular">{latest ? `${latest.cpu_percent.toFixed(1)}%` : "…"}</strong>
        </div>
        <svg viewBox="0 0 160 44" preserveAspectRatio="none">
          <defs>
            <linearGradient id="sys-area-grad" x1="0" y1="0" x2="0" y2="1">
              <stop offset="0%" stop-color="var(--accent)" stop-opacity="0.48" />
              <stop offset="100%" stop-color="var(--accent)" stop-opacity="0.06" />
            </linearGradient>
          </defs>
          <polygon fill="url(#sys-area-grad)" points={cpuArea} />
          <polyline fill="none" stroke="var(--accent)" stroke-width="2" points={cpuPts} />
        </svg>
      </div>

      <div class="graph-card">
        <div class="g-head">
          <span>RAM</span>
          <strong class="tabular">
            {latest ? `${latest.ram_used_gb.toFixed(1)} / ${latest.ram_total_gb.toFixed(0)} GB` : "…"}
          </strong>
        </div>
        <svg viewBox="0 0 160 44" preserveAspectRatio="none">
          <polygon fill="url(#sys-area-grad)" points={ramArea} />
          <polyline fill="none" stroke="var(--accent)" stroke-width="2" points={ramPts} />
        </svg>
      </div>

      <div class="graph-card">
        <div class="g-head">
          <span>Disk</span>
          <strong class="tabular">{latest ? `${latest.disk_used_percent.toFixed(0)}%` : "…"}</strong>
        </div>
        <svg viewBox="0 0 160 44" preserveAspectRatio="none">
          <polygon fill="url(#sys-area-grad)" points={diskArea} />
          <polyline fill="none" stroke="var(--accent)" stroke-width="2" points={diskPts} />
        </svg>
      </div>
    </div>
  {/if}
</div>

<style>
  .panel {
    display: flex;
    flex-direction: column;
    gap: var(--space-2);
    height: 100%;
    min-height: 0;
    overflow-y: auto;
  }

  .hw-row {
    display: grid;
    grid-template-columns: repeat(3, 1fr);
    gap: var(--space-2);
  }

  .hw-pill {
    padding: var(--space-2);
    border-radius: var(--radius-sm);
    background: var(--surface);
    border: 1px solid var(--border);
    display: flex;
    justify-content: space-between;
    font-size: var(--text-xs);
  }

  .hw-pill span {
    color: var(--text-muted);
  }

  .graphs {
    display: grid;
    grid-template-columns: repeat(3, 1fr);
    gap: var(--space-2);
    flex: 1;
  }

  .graph-card {
    padding: var(--space-2);
    border-radius: var(--radius-md);
    background: var(--surface);
    border: 1px solid var(--border);
    display: flex;
    flex-direction: column;
    gap: var(--space-2);
  }

  .g-head {
    display: flex;
    justify-content: space-between;
    font-size: var(--text-xs);
  }

  svg {
    width: 100%;
    height: 64px;
    background: var(--bg);
    border-radius: var(--radius-sm);
  }
</style>
