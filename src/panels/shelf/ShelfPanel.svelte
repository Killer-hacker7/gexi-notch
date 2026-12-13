<script lang="ts">
  import { onDestroy, onMount } from "svelte";
  import { listen, type UnlistenFn } from "@tauri-apps/api/event";
  import {
    notchRequestFocus,
    shelfAddFiles,
    shelfConvertImage,
    shelfCreate,
    shelfDelete,
    shelfList,
    shelfRemoveItem,
    type Shelf,
  } from "../../lib/types";

  const IMG_EXTS = new Set(["png", "jpg", "jpeg", "webp", "bmp", "gif"]);
  const TARGET_FORMATS = ["png", "jpg", "webp", "bmp", "gif"];

  let shelves = $state<Shelf[]>([]);
  let selectedId = $state<number | null>(null);
  let newShelfName = $state<string>("");
  let manualPath = $state<string>("");
  let statusMsg = $state<string>("");
  let errorMsg = $state<string>("");
  let unlisten: UnlistenFn | null = null;

  function isImageFile(name: string): boolean {
    const ext = name.split(".").pop()?.toLowerCase() ?? "";
    return IMG_EXTS.has(ext);
  }

  async function refresh(preferId?: number | null) {
    errorMsg = "";
    try {
      shelves = await shelfList();
      const target = preferId ?? selectedId;
      selectedId = shelves.some((s) => s.id === target) ? target : (shelves[0]?.id ?? null);
    } catch (err) {
      errorMsg = err instanceof Error ? err.message : String(err);
    }
  }

  async function addShelf() {
    if (!newShelfName.trim()) return;
    const id = await shelfCreate(newShelfName);
    newShelfName = "";
    await refresh(id);
  }

  async function addManualPath() {
    if (selectedId === null || !manualPath.trim()) return;
    await shelfAddFiles(selectedId, [manualPath.trim()]);
    manualPath = "";
    await refresh(selectedId);
  }

  async function convertItem(path: string, ext: string) {
    errorMsg = "";
    statusMsg = "";
    try {
      const out = await shelfConvertImage(path, ext);
      statusMsg = `Saved ${out.split("\\").pop() ?? out}`;
      if (selectedId !== null) {
        await shelfAddFiles(selectedId, [out]);
        await refresh(selectedId);
      }
    } catch (err) {
      errorMsg = err instanceof Error ? err.message : String(err);
    }
  }

  onMount(async () => {
    await refresh();
    unlisten = await listen<string[]>("shelf://dropped", async (event) => {
      if (selectedId !== null && event.payload.length > 0) {
        await shelfAddFiles(selectedId, event.payload);
        await refresh(selectedId);
      }
    });
  });

  onDestroy(() => {
    if (unlisten) {
      unlisten();
      unlisten = null;
    }
  });

  let activeShelf = $derived(shelves.find((s) => s.id === selectedId));
</script>

<div class="panel">
  <div class="top-row">
    <div class="tabs">
      {#each shelves as s (s.id)}
        <button
          type="button"
          class:active={s.id === selectedId}
          onclick={() => (selectedId = s.id)}
        >
          {s.name}
        </button>
      {/each}
    </div>
    <input
      type="text"
      class="new-input"
      placeholder="New shelf..."
      bind:value={newShelfName}
      onfocus={() => void notchRequestFocus()}
      onkeydown={(e) => {
        if (e.key === "Enter") void addShelf();
      }}
      aria-label="New shelf name"
    />
    <button type="button" onclick={() => void addShelf()}>Add</button>
    {#if shelves.length > 1 && selectedId !== null}
      <button type="button" onclick={() => void shelfDelete(selectedId!).then(() => refresh(null))}>
        Delete shelf
      </button>
    {/if}
  </div>

  <div class="drop-row">
    <input
      type="text"
      placeholder="Drop files onto the notch or paste file path..."
      bind:value={manualPath}
      onfocus={() => void notchRequestFocus()}
      onkeydown={(e) => {
        if (e.key === "Enter") void addManualPath();
      }}
      aria-label="File path"
    />
    <button type="button" onclick={() => void addManualPath()}>Pin file</button>
  </div>

  {#if errorMsg}
    <div class="msg error" role="alert">{errorMsg}</div>
  {:else if statusMsg}
    <div class="msg ok">{statusMsg}</div>
  {/if}

  {#if activeShelf}
    {#if activeShelf.items.length === 0}
      <div class="empty">Drop files anywhere on the expanded notch to add them to {activeShelf.name}.</div>
    {:else}
      <ul class="list">
        {#each activeShelf.items as item (item.id)}
          <li class="row">
            <div class="info">
              <strong>{item.name}</strong>
              <span class="path">{item.path}</span>
            </div>
            <div class="actions">
              {#if isImageFile(item.name)}
                <select
                  aria-label={`Convert ${item.name}`}
                  onchange={(e) => {
                    const ext = (e.currentTarget as HTMLSelectElement).value;
                    if (ext) void convertItem(item.path, ext);
                    e.currentTarget.value = "";
                  }}
                >
                  <option value="">Convert…</option>
                  {#each TARGET_FORMATS as fmt (fmt)}
                    <option value={fmt}>{fmt.toUpperCase()}</option>
                  {/each}
                </select>
              {/if}
              <button
                type="button"
                onclick={() => void shelfRemoveItem(item.id).then(() => refresh(selectedId))}
              >
                Remove
              </button>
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
  }

  .top-row,
  .drop-row,
  .tabs,
  .actions {
    display: flex;
    gap: var(--space-1);
    align-items: center;
  }

  .tabs {
    overflow-x: auto;
  }

  input,
  button,
  select {
    min-height: 28px;
    padding: 0 var(--space-2);
    border-radius: var(--radius-sm);
    border: 1px solid var(--border);
    background: var(--surface);
    color: var(--text);
    font-family: inherit;
    font-size: var(--text-xs);
  }

  .new-input {
    width: 100px;
  }

  .drop-row input {
    flex: 1;
  }

  button {
    color: var(--text-muted);
    cursor: pointer;
    white-space: nowrap;
  }

  button.active {
    border-color: var(--accent);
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
    justify-content: space-between;
    align-items: center;
    gap: var(--space-2);
  }

  .info {
    display: flex;
    flex-direction: column;
    min-width: 0;
    font-size: var(--text-xs);
  }

  .path {
    font-size: 11px;
    color: var(--text-muted);
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }

  .empty,
  .msg {
    font-size: var(--text-xs);
    color: var(--text-muted);
  }

  .empty {
    padding: var(--space-4);
    text-align: center;
  }

  .ok {
    color: var(--accent);
  }

  .error {
    color: var(--danger);
  }
</style>
