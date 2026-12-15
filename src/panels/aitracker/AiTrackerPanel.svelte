<script lang="ts">
  import { onMount } from "svelte";
  import {
    aitrackerConnections,
    aitrackerReport,
    aitrackerSetConnection,
    notchRequestFocus,
    type AiToolConnection,
    type AiTrackerReport,
  } from "../../lib/types";

  let report = $state<AiTrackerReport | null>(null);
  let connections = $state<AiToolConnection[]>([]);
  let pathDrafts = $state<Record<string, string>>({});
  let showConnect = $state<boolean>(false);
  let loading = $state<boolean>(true);
  let errorMsg = $state<string>("");

  function syncDrafts(list: AiToolConnection[]) {
    const next: Record<string, string> = {};
    for (const c of list) {
      next[c.id] = c.path;
    }
    pathDrafts = next;
  }

  async function refresh() {
    loading = true;
    errorMsg = "";
    try {
      const [rep, conns] = await Promise.all([aitrackerReport(), aitrackerConnections()]);
      report = rep;
      connections = conns;
      syncDrafts(conns);
    } catch (err) {
      errorMsg = err instanceof Error ? err.message : String(err);
    } finally {
      loading = false;
    }
  }

  async function toggleConnection(conn: AiToolConnection) {
    errorMsg = "";
    try {
      const next = await aitrackerSetConnection(conn.id, !conn.enabled, pathDrafts[conn.id] ?? conn.path);
      connections = next;
      syncDrafts(next);
      report = await aitrackerReport();
    } catch (err) {
      errorMsg = err instanceof Error ? err.message : String(err);
    }
  }

  async function savePath(conn: AiToolConnection, clearCustom = false) {
    errorMsg = "";
    try {
      const draft = clearCustom ? "" : (pathDrafts[conn.id] ?? "").trim();
      const next = await aitrackerSetConnection(conn.id, conn.enabled, draft || null);
      connections = next;
      syncDrafts(next);
      report = await aitrackerReport();
    } catch (err) {
      errorMsg = err instanceof Error ? err.message : String(err);
    }
  }

  onMount(() => {
    void refresh();
  });
</script>

<div class="panel">
  <div class="header">
    <div>
      <h2>AI Coding Usage</h2>
      <div class="muted">Claude Code, Codex &amp; Antigravity local logs (spend is an estimate)</div>
    </div>
    <div class="actions">
      <button type="button" onclick={() => (showConnect = !showConnect)}>
        {showConnect ? "Hide Connect" : "Connect"}
      </button>
      <button type="button" onclick={() => void refresh()}>Refresh</button>
    </div>
  </div>

  {#if showConnect}
    <div class="connect-list">
      {#each connections as conn (conn.id)}
        <div class="connect-card">
          <div class="connect-top">
            <div>
              <strong>{conn.name}</strong>
              <span class="badge" class:ok={conn.detected && conn.supports_tokens}>
                {#if conn.detected && conn.supports_tokens}
                  Connected · {conn.file_count} files
                {:else if conn.detected}
                  No token logs
                {:else}
                  Not found
                {/if}
              </span>
            </div>
            <button
              type="button"
              role="switch"
              aria-checked={conn.enabled}
              class="mini-toggle"
              class:on={conn.enabled}
              onclick={() => void toggleConnection(conn)}
            >
              {conn.enabled ? "On" : "Off"}
            </button>
          </div>
          <div class="muted">{conn.status_note}</div>
          <div class="connect-path">
            <input
              type="text"
              value={pathDrafts[conn.id] ?? conn.path}
              oninput={(e) => {
                pathDrafts[conn.id] = (e.currentTarget as HTMLInputElement).value;
              }}
              onpointerdown={() => void notchRequestFocus()}
              onfocus={() => void notchRequestFocus()}
              placeholder={conn.default_path || "Paste local AI log folder path..."}
              aria-label={`${conn.name} log path`}
            />
            <button type="button" onclick={() => void savePath(conn)}>Scan</button>
            {#if conn.default_path}
              <button type="button" onclick={() => void savePath(conn, true)} title="Auto-detect default paths">
                Auto
              </button>
            {/if}
          </div>
        </div>
      {/each}
    </div>
  {/if}

  {#if loading}
    <div class="state">Scanning local logs...</div>
  {:else if errorMsg}
    <div class="state error" role="alert">{errorMsg}</div>
  {:else if report}
    <div class="summary tabular">
      <span>Estimated total: <strong>${report.total_estimated_usd.toFixed(4)}</strong></span>
      <span class="muted">Skipped malformed lines: {report.skipped_lines}</span>
    </div>

    {#if report.rows.length === 0}
      <div class="state">No Claude Code, Codex, or Antigravity logs found yet. Click Connect to check paths.</div>
    {:else}
      <ul class="list">
        {#each report.rows as r (`${r.date}-${r.tool}-${r.model}`)}
          <li class="row">
            <div>
              <strong>{r.tool}</strong> · <span class="muted">{r.model}</span>
              <div class="muted">{r.date}</div>
            </div>
            <div class="right tabular">
              <div>{r.input.toLocaleString()} in / {r.output.toLocaleString()} out</div>
              <div class="cost">${r.estimated_usd.toFixed(4)}</div>
            </div>
          </li>
        {/each}
      </ul>
    {/if}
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
    padding-right: 4px;
    scrollbar-width: thin;
  }

  .header,
  .summary {
    display: flex;
    justify-content: space-between;
    align-items: center;
  }

  h2 {
    font-size: var(--text-base);
    font-weight: 600;
  }

  button {
    min-height: 28px;
    padding: 0 var(--space-2);
    border-radius: var(--radius-sm);
    border: 1px solid var(--border);
    background: var(--surface);
    color: var(--text-muted);
    font-size: var(--text-xs);
    cursor: pointer;
  }

  .summary {
    padding: var(--space-2);
    border-radius: var(--radius-sm);
    background: var(--surface);
    border: 1px solid var(--border);
    font-size: var(--text-xs);
  }

  .list {
    list-style: none;
    overflow-y: auto;
    display: flex;
    flex-direction: column;
    gap: var(--space-1);
    flex: 1;
    min-height: 72px;
  }

  .row {
    padding: var(--space-2);
    border-radius: var(--radius-sm);
    background: var(--surface);
    border: 1px solid var(--border);
    display: flex;
    justify-content: space-between;
    font-size: var(--text-xs);
  }

  .right {
    text-align: right;
  }

  .cost {
    color: var(--accent);
    font-weight: 600;
  }

  .muted {
    font-size: 11px;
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

  .actions {
    display: flex;
    gap: 6px;
  }

  .connect-list {
    display: flex;
    flex-direction: column;
    gap: 6px;
  }

  .connect-card {
    padding: 6px 8px;
    border-radius: var(--radius-sm);
    background: var(--surface);
    border: 1px solid var(--border);
    display: flex;
    flex-direction: column;
    gap: 6px;
    font-size: var(--text-xs);
  }

  .connect-top,
  .connect-path {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 6px;
  }

  .connect-path input {
    flex: 1;
    min-height: 26px;
    padding: 0 6px;
    border-radius: var(--radius-sm);
    border: 1px solid var(--border);
    background: var(--bg-solid);
    color: var(--text);
    font-size: 11px;
    font-family: inherit;
  }

  .badge {
    margin-left: 6px;
    font-size: 10px;
    padding: 1px 6px;
    border-radius: var(--radius-pill);
    background: var(--surface-strong);
    color: var(--text-muted);
  }

  .badge.ok {
    color: var(--accent);
  }

  .mini-toggle.on {
    background: var(--accent);
    border-color: var(--accent);
    color: #fff;
  }
</style>
