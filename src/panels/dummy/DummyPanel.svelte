<script lang="ts">
  import { onDestroy, onMount } from "svelte";
  import { listen, type UnlistenFn } from "@tauri-apps/api/event";

  let tickCount = $state<number>(0);
  let unlisten: UnlistenFn | null = null;

  onMount(async () => {
    unlisten = await listen<{ count: number }>("dummy://tick", (event) => {
      tickCount = event.payload.count;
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
  <div class="header">
    <h2>Dummy Pulse</h2>
    <span class="badge">Active</span>
  </div>
  <p class="desc">
    Emits a 1-second pulse from the shared scheduler while enabled. Disabling it in Settings drops its handle immediately.
  </p>
  <div class="counter tabular">
    <span class="label">Pulse count</span>
    <span class="value">{tickCount}</span>
  </div>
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

  .header {
    display: flex;
    align-items: center;
    justify-content: space-between;
  }

  h2 {
    font-size: var(--text-lg);
    font-weight: 600;
  }

  .badge {
    font-size: var(--text-xs);
    padding: 2px var(--space-2);
    border-radius: var(--radius-sm);
    background: color-mix(in srgb, var(--accent) 20%, transparent);
    color: var(--accent);
    font-weight: 600;
  }

  .desc {
    color: var(--text-muted);
    font-size: var(--text-sm);
  }

  .counter {
    margin-top: auto;
    padding: var(--space-4);
    border-radius: var(--radius-md);
    background: var(--surface);
    border: 1px solid var(--border);
    display: flex;
    align-items: baseline;
    justify-content: space-between;
  }

  .label {
    color: var(--text-muted);
    font-size: var(--text-sm);
  }

  .value {
    font-size: var(--text-xl);
    font-weight: 600;
    color: var(--accent);
  }
</style>
