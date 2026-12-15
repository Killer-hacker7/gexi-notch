<script lang="ts">
  import { onDestroy, onMount } from "svelte";
  import { listen, type UnlistenFn } from "@tauri-apps/api/event";
  import {
    notchRequestFocus,
    timersDrinkHydration,
    timersPauseResume,
    timersReset,
    timersSetHydration,
    timersSnoozeHydration,
    timersStartCountdown,
    timersStartPomodoro,
    timersStartStopwatch,
    timersState,
    type TimerSnapshot,
  } from "../../lib/types";

  let snap = $state<TimerSnapshot | null>(null);
  let customMins = $state<number>(10);
  let hydrationMins = $state<number>(45);
  let unlisten: UnlistenFn | null = null;

  function formatDuration(totalSecs: number): string {
    const s = Math.max(0, Math.floor(totalSecs));
    const hrs = Math.floor(s / 3600);
    const mins = Math.floor((s % 3600) / 60);
    const secs = s % 60;
    const mm = String(mins).padStart(2, "0");
    const ss = String(secs).padStart(2, "0");
    return hrs > 0 ? `${hrs}:${mm}:${ss}` : `${mm}:${ss}`;
  }

  onMount(async () => {
    snap = await timersState();
    hydrationMins = snap.hydration_interval_mins;
    unlisten = await listen<TimerSnapshot>("timers://tick", (event) => {
      snap = event.payload;
    });
  });

  onDestroy(() => {
    if (unlisten) {
      unlisten();
      unlisten = null;
    }
  });
</script>

<div class="panel">
  {#if snap}
    <div class="clock-card">
      <div class="clock-meta">
        <span class="kind">{snap.kind}</span>
        {#if snap.finished}
          <span class="done-badge">Done</span>
        {/if}
      </div>
      <div class="big-time tabular">{formatDuration(snap.seconds)}</div>
      <div class="controls">
        <button type="button" onclick={() => void timersStartPomodoro(25).then((s) => (snap = s))}>
          Focus 25m
        </button>
        <button type="button" onclick={() => void timersStartPomodoro(5).then((s) => (snap = s))}>
          Break 5m
        </button>
        <button type="button" onclick={() => void timersStartStopwatch().then((s) => (snap = s))}>
          Stopwatch
        </button>
        {#if snap.kind !== "idle"}
          <button type="button" onclick={() => void timersPauseResume().then((s) => (snap = s))}>
            {snap.running ? "Pause" : "Resume"}
          </button>
          <button type="button" onclick={() => void timersReset().then((s) => (snap = s))}>
            Reset
          </button>
        {/if}
      </div>
      <div class="custom-row">
        <input
          type="number"
          min="1"
          max="240"
          bind:value={customMins}
          onfocus={() => void notchRequestFocus()}
          aria-label="Countdown minutes"
        />
        <button
          type="button"
          onclick={() => void timersStartCountdown(customMins).then((s) => (snap = s))}
        >
          Start countdown
        </button>
      </div>
    </div>

    <div class="hydration-card">
      <div class="hyd-head">
        <div>
          <div class="hyd-title">Hydration reminder</div>
          <div class="hyd-sub tabular">
            {#if !snap.hydration_enabled}
              Off
            {:else if snap.hydration_due_now}
              Time to drink water
            {:else if snap.hydration_due_in_secs !== null}
              Next in {formatDuration(snap.hydration_due_in_secs)}
            {/if}
          </div>
        </div>
        <button
          type="button"
          class:active={snap.hydration_enabled}
          onclick={() =>
            void timersSetHydration(!snap?.hydration_enabled, hydrationMins).then((s) => (snap = s))}
        >
          {snap.hydration_enabled ? "Turn off" : "Turn on"}
        </button>
      </div>

      <div class="hyd-actions">
        <label class="interval-label">
          <span>Every (min)</span>
          <input
            type="number"
            min="5"
            max="240"
            bind:value={hydrationMins}
            onfocus={() => void notchRequestFocus()}
            onchange={() => {
              if (snap?.hydration_enabled) {
                void timersSetHydration(true, hydrationMins).then((s) => (snap = s));
              }
            }}
          />
        </label>
        {#if snap.hydration_due_now}
          <button type="button" onclick={() => void timersDrinkHydration().then((s) => (snap = s))}>
            Drank
          </button>
          <button type="button" onclick={() => void timersSnoozeHydration(10).then((s) => (snap = s))}>
            Snooze 10m
          </button>
        {/if}
      </div>
    </div>
  {/if}
</div>

<style>
  .panel {
    display: grid;
    grid-template-columns: repeat(2, 1fr);
    gap: var(--space-3);
    height: 100%;
    min-height: 0;
    overflow-y: auto;
  }

  .clock-card,
  .hydration-card {
    padding: var(--space-3);
    border-radius: var(--radius-md);
    background: var(--surface);
    border: 1px solid var(--border);
    box-shadow: var(--highlight-top);
    display: flex;
    flex-direction: column;
    gap: var(--space-2);
  }

  .clock-meta {
    display: flex;
    justify-content: space-between;
    font-size: 11px;
    text-transform: uppercase;
    color: var(--text-muted);
  }

  .done-badge {
    color: var(--warning);
    font-weight: 600;
  }

  .big-time {
    font-size: var(--text-xl);
    font-weight: 600;
  }

  .controls,
  .custom-row,
  .hyd-actions {
    display: flex;
    gap: var(--space-1);
    flex-wrap: wrap;
    align-items: center;
  }

  .hyd-head {
    display: flex;
    align-items: center;
    justify-content: space-between;
  }

  .hyd-title {
    font-size: var(--text-sm);
    font-weight: 600;
  }

  .hyd-sub {
    font-size: var(--text-xs);
    color: var(--text-muted);
  }

  .interval-label {
    display: flex;
    align-items: center;
    gap: var(--space-1);
    font-size: var(--text-xs);
    color: var(--text-muted);
  }

  input {
    width: 68px;
    min-height: 28px;
    padding: 0 var(--space-2);
    border-radius: var(--radius-sm);
    border: 1px solid var(--border);
    background: var(--bg);
    color: var(--text);
    font-family: inherit;
    font-size: var(--text-xs);
  }

  button {
    min-height: 28px;
    padding: 0 var(--space-3);
    border-radius: var(--radius-pill);
    border: 1px solid var(--border);
    background: var(--surface);
    color: var(--text-muted);
    font-size: var(--text-xs);
    cursor: pointer;
  }

  button:hover,
  button.active {
    border-color: var(--accent);
    color: var(--text);
  }
</style>
