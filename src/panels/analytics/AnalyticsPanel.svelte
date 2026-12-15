<script lang="ts">
  import { onDestroy, onMount } from "svelte";
  import {
    analyticsFetch,
    analyticsGetConfig,
    analyticsSaveConfig,
    notchRequestFocus,
    type AnalyticsStats,
  } from "../../lib/types";

  let provider = $state<string>("plausible");
  let siteId = $state<string>("");
  let apiKey = $state<string>("");
  let hasKey = $state<boolean>(false);
  let stats = $state<AnalyticsStats | null>(null);
  let errorMsg = $state<string>("");
  let pollTimer: ReturnType<typeof setInterval> | null = null;

  async function refreshStats() {
    errorMsg = "";
    try {
      stats = await analyticsFetch();
    } catch (err) {
      errorMsg = err instanceof Error ? err.message : String(err);
    }
  }

  async function save() {
    errorMsg = "";
    try {
      const cfg = await analyticsSaveConfig(
        provider,
        siteId,
        apiKey.trim() ? apiKey : null
      );
      hasKey = cfg.has_api_key;
      apiKey = "";
      await refreshStats();
    } catch (err) {
      errorMsg = err instanceof Error ? err.message : String(err);
    }
  }

  onMount(async () => {
    const cfg = await analyticsGetConfig();
    provider = cfg.provider;
    siteId = cfg.site_id;
    hasKey = cfg.has_api_key;
    if (siteId && hasKey) {
      await refreshStats();
    }
    pollTimer = setInterval(() => {
      if (siteId && hasKey) void refreshStats();
    }, 60_000);
  });

  onDestroy(() => {
    if (pollTimer !== null) {
      clearInterval(pollTimer);
      pollTimer = null;
    }
  });
</script>

<div class="panel">
  <div class="config-row">
    <select bind:value={provider} aria-label="Analytics provider">
      <option value="plausible">Plausible</option>
      <option value="datafast">DataFast</option>
    </select>
    <input
      type="text"
      placeholder="Site domain / ID"
      bind:value={siteId}
      onfocus={() => void notchRequestFocus()}
      aria-label="Site domain or ID"
    />
    <input
      type="password"
      placeholder={hasKey ? "API key saved (Credential Manager)" : "API key"}
      bind:value={apiKey}
      onfocus={() => void notchRequestFocus()}
      aria-label="API key"
    />
    <button type="button" onclick={() => void save()}>Save</button>
    <button type="button" onclick={() => void refreshStats()}>Refresh</button>
  </div>

  {#if errorMsg}
    <div class="error" role="alert">{errorMsg}</div>
  {:else if stats}
    <div class="cards">
      <div class="stat-card">
        <span class="muted">Live visitors</span>
        <strong class="tabular">{stats.live_visitors ?? "—"}</strong>
      </div>
      <div class="stat-card">
        <span class="muted">Today visitors</span>
        <strong class="tabular">{stats.daily_visitors ?? "—"}</strong>
      </div>
      <div class="stat-card">
        <span class="muted">Today pageviews</span>
        <strong class="tabular">{stats.daily_pageviews ?? "—"}</strong>
      </div>
    </div>
  {:else}
    <div class="muted">Enter your site ID and API key (saved in Windows Credential Manager).</div>
  {/if}
</div>

<style>
  .panel {
    display: flex;
    flex-direction: column;
    gap: var(--space-3);
    height: 100%;
    min-height: 0;
    overflow-y: auto;
  }

  .config-row {
    display: flex;
    gap: var(--space-1);
    flex-wrap: wrap;
  }

  select,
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
    min-width: 110px;
  }

  button {
    color: var(--text-muted);
    cursor: pointer;
  }

  .cards {
    display: grid;
    grid-template-columns: repeat(3, 1fr);
    gap: var(--space-2);
  }

  .stat-card {
    padding: var(--space-3);
    border-radius: var(--radius-md);
    background: var(--surface);
    border: 1px solid var(--border);
    display: flex;
    flex-direction: column;
    gap: var(--space-1);
  }

  .stat-card strong {
    font-size: var(--text-xl);
    color: var(--accent);
  }

  .muted {
    font-size: var(--text-xs);
    color: var(--text-muted);
  }

  .error {
    color: var(--danger);
    font-size: var(--text-xs);
  }
</style>
