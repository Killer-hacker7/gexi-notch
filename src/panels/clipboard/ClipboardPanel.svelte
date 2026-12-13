<script lang="ts">
  import { onDestroy, onMount } from "svelte";
  import { listen, type UnlistenFn } from "@tauri-apps/api/event";
  import {
    clipboardClear,
    clipboardCopy,
    clipboardDelete,
    clipboardList,
    clipboardTogglePin,
    notchRequestFocus,
    type ClipItem,
  } from "../../lib/types";

  let query = $state<string>("");
  let kindFilter = $state<string | null>(null);
  let items = $state<ClipItem[]>([]);
  let loading = $state<boolean>(true);
  let errorMsg = $state<string>("");
  let unlisten: UnlistenFn | null = null;

  async function refresh() {
    errorMsg = "";
    try {
      items = await clipboardList(query, kindFilter);
    } catch (err) {
      errorMsg = err instanceof Error ? err.message : String(err);
    } finally {
      loading = false;
    }
  }

  onMount(async () => {
    await refresh();
    unlisten = await listen("clipboard://added", () => {
      void refresh();
    });
  });

  onDestroy(() => {
    if (unlisten) {
      unlisten();
      unlisten = null;
    }
  });

  function setFilter(next: string | null) {
    kindFilter = next;
    void refresh();
  }
</script>

<div class="panel">
  <div class="toolbar">
    <input
      type="search"
      placeholder="Search clipboard..."
      bind:value={query}
      onfocus={() => void notchRequestFocus()}
      oninput={() => void refresh()}
      aria-label="Search clipboard"
    />
    <button
      type="button"
      class="clear-btn"
      onclick={() => void clipboardClear().then(refresh)}
    >
      Clear history
    </button>
  </div>

  <div class="filters" role="group" aria-label="Filter clipboard">
    <button type="button" class:active={kindFilter === null} onclick={() => setFilter(null)}>All</button>
    <button type="button" class:active={kindFilter === "text"} onclick={() => setFilter("text")}>Text</button>
    <button type="button" class:active={kindFilter === "link"} onclick={() => setFilter("link")}>Links</button>
    <button type="button" class:active={kindFilter === "image"} onclick={() => setFilter("image")}>Images</button>
  </div>

  {#if errorMsg}
    <div class="state error" role="alert">{errorMsg}</div>
  {:else if loading}
    <div class="state">Loading clipboard...</div>
  {:else if items.length === 0}
    <div class="state">No clips yet. Copy text, a link, or a screenshot.</div>
  {:else}
    <ul class="list">
      {#each items as item (item.id)}
        <li class="row">
          <div class="meta">
            <span class="kind">{item.kind}</span>
            {#if item.source_app}
              <span class="src">{item.source_app}</span>
            {/if}
          </div>
          <div class="preview">
            {#if item.kind === "image"}
              <span>Screenshot ({item.file_path?.split("\\").pop() ?? "image"})</span>
            {:else}
              <span>{item.content ?? ""}</span>
            {/if}
          </div>
          <div class="actions">
            {#if item.content}
              <button type="button" onclick={() => void clipboardCopy(item.id)}>Copy</button>
            {/if}
            <button type="button" onclick={() => void clipboardTogglePin(item.id).then(refresh)}>
              {item.pinned ? "Unpin" : "Pin"}
            </button>
            <button type="button" onclick={() => void clipboardDelete(item.id).then(refresh)}>
              Delete
            </button>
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
    gap: var(--space-2);
  }

  input {
    flex: 1;
    min-height: 32px;
    padding: 0 var(--space-2);
    border-radius: var(--radius-sm);
    border: 1px solid var(--border);
    background: var(--surface);
    color: var(--text);
    font-family: inherit;
    font-size: var(--text-xs);
  }

  .filters {
    display: inline-flex;
    gap: 2px;
    padding: 3px;
    border-radius: var(--radius-pill);
    background: var(--surface);
    border: 1px solid var(--border);
    align-self: flex-start;
  }

  button {
    min-height: 28px;
    padding: 0 var(--space-3);
    border-radius: var(--radius-pill);
    border: 1px solid transparent;
    background: var(--surface);
    color: var(--text-muted);
    font-size: var(--text-xs);
    cursor: pointer;
  }

  .filters button {
    background: transparent;
    min-height: 24px;
  }

  button.active {
    border-color: var(--accent);
    background: color-mix(in srgb, var(--accent) 20%, transparent);
    color: var(--text);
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
    flex-direction: column;
    gap: var(--space-1);
  }

  .meta {
    display: flex;
    gap: var(--space-2);
    font-size: 11px;
    color: var(--text-muted);
  }

  .kind {
    text-transform: uppercase;
    color: var(--accent);
    font-weight: 600;
  }

  .preview {
    font-size: var(--text-xs);
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }

  .actions {
    display: flex;
    gap: var(--space-1);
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
