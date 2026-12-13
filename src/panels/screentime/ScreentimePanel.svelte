<script lang="ts">
  import { onMount } from "svelte";
  import {
    notchRequestFocus,
    screentimeDeleteLimit,
    screentimeList,
    screentimeSetLimit,
    type AppUsage,
  } from "../../lib/types";

  let items = $state<AppUsage[]>([]);
  let limitApp = $state<string>("");
  let limitMins = $state<number>(60);
  let loading = $state<boolean>(true);
  let errorMsg = $state<string>("");

  function fmtSecs(secs: number): string {
    const h = Math.floor(secs / 3600);
    const m = Math.floor((secs % 3600) / 60);
    return h > 0 ? `${h}h ${m}m` : `${m}m`;
  }

  async function refresh() {
    errorMsg = "";
    try {
      items = await screentimeList();
    } catch (err) {
      errorMsg = err instanceof Error ? err.message : String(err);
    } finally {
      loading = false;
    }
  }

  async function saveLimit() {
    if (!limitApp.trim()) return;
    await screentimeSetLimit(limitApp, limitMins);
    limitApp = "";
    await refresh();
  }

  onMount(() => {
    void refresh();
  });
</script>

<div class="panel">
  <div class="toolbar">
    <input
      type="text"
      placeholder="App (e.g. chrome.exe)"
      bind:value={limitApp}
      onfocus={() => void notchRequestFocus()}
      aria-label="App executable name"
    />
    <input
      type="number"
      min="1"
      max="720"
      class="mins"
      bind:value={limitMins}
      onfocus={() => void notchRequestFocus()}
      aria-label="Daily limit minutes"
    />
    <button type="button" onclick={() => void saveLimit()}>Set limit</button>
    <button type="button" onclick={() => void refresh()}>Refresh</button>
  </div>

  {#if errorMsg}
    <div class="state error" role="alert">{errorMsg}</div>
  {:else if loading}
    <div class="state">Loading screen time...</div>
  {:else if items.length === 0}
    <div class="state">No activity recorded yet today.</div>
  {:else}
    <ul class="list">
      {#each items as row (row.app)}
        <li class="row" class:over={row.over_limit}>
          <div class="left">
            <strong>{row.app}</strong>
            {#if row.over_limit}
              <span class="nudge">Limit reached</span>
            {/if}
          </div>
          <div class="right tabular">
            <span>{fmtSecs(row.seconds)}</span>
            {#if row.limit_seconds !== null}
              <span class="muted">/ {fmtSecs(row.limit_seconds)}</span>
              <button
                type="button"
                onclick={() => void screentimeDeleteLimit(row.app).then(refresh)}
              >
                Clear
              </button>
            {/if}
          </div>
        </li>
      {/each}
    </ul>
  {/if}
</div>

<style>
  .panel {
    display: flex;
    flex-direction: column;
    gap: var(--space-2);
    height: 100%;
    min-height: 0;
  }

  .toolbar {
    display: flex;
    gap: var(--space-1);
  }

  input,
  button {
    min-height: 28px;
    padding: 0 var(--space-2);
    border-radius: var(--radius-sm);
    border: 1px solid var(--border);
    background: var(--surface);
    color: var(--text);
    font-family: inherit;
    font-size: var(--text-xs);
  }

  input {
    flex: 1;
  }

  input.mins {
    flex: 0 0 64px;
  }

  button {
    color: var(--text-muted);
    cursor: pointer;
  }

  .list {
    list-style: none;
    overflow-y: auto;
    display: flex;
    flex-direction: column;
    gap: var(--space-1);
    flex: 1;
  }

  .row {
    padding: var(--space-2);
    border-radius: var(--radius-sm);
    background: var(--surface);
    border: 1px solid var(--border);
    display: flex;
    justify-content: space-between;
    align-items: center;
    font-size: var(--text-xs);
  }

  .row.over {
    border-color: var(--warning);
  }

  .left,
  .right {
    display: flex;
    align-items: center;
    gap: var(--space-2);
  }

  .nudge {
    color: var(--warning);
    font-weight: 600;
  }

  .muted {
    color: var(--text-muted);
  }

  .state {
    color: var(--text-muted);
    font-size: var(--text-xs);
    padding: var(--space-4);
    text-align: center;
  }

  .error {
    color: var(--danger);
  }
</style>
