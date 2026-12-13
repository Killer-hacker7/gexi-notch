<script lang="ts">
  import { onMount } from "svelte";
  import {
    linksAdd,
    linksDelete,
    linksList,
    linksOpen,
    linksSearch,
    notchRequestFocus,
    type LinkItem,
  } from "../../lib/types";

  const ENGINES = [
    { id: "google", label: "Google" },
    { id: "youtube", label: "YouTube" },
    { id: "github", label: "GitHub" },
    { id: "stackoverflow", label: "Stack Overflow" },
  ];

  let query = $state<string>("");
  let title = $state<string>("");
  let url = $state<string>("");
  let links = $state<LinkItem[]>([]);
  let loading = $state<boolean>(true);
  let errorMsg = $state<string>("");

  async function refresh() {
    errorMsg = "";
    try {
      links = await linksList();
    } catch (err) {
      errorMsg = err instanceof Error ? err.message : String(err);
    } finally {
      loading = false;
    }
  }

  async function runSearch(engine: string) {
    errorMsg = "";
    try {
      await linksSearch(engine, query);
    } catch (err) {
      errorMsg = err instanceof Error ? err.message : String(err);
    }
  }

  async function saveLink() {
    errorMsg = "";
    try {
      await linksAdd(title, url, "");
      title = "";
      url = "";
      await refresh();
    } catch (err) {
      errorMsg = err instanceof Error ? err.message : String(err);
    }
  }

  onMount(() => {
    void refresh();
  });
</script>

<div class="panel">
  <div class="search-box">
    <input
      type="search"
      placeholder="Quick search..."
      bind:value={query}
      onfocus={() => void notchRequestFocus()}
      onkeydown={(e) => {
        if (e.key === "Enter" && query.trim()) void runSearch("google");
      }}
      aria-label="Quick search query"
    />
    <div class="engines">
      {#each ENGINES as eng (eng.id)}
        <button type="button" onclick={() => void runSearch(eng.id)}>{eng.label}</button>
      {/each}
    </div>
  </div>

  <div class="add-row">
    <input
      type="text"
      placeholder="Title"
      bind:value={title}
      onfocus={() => void notchRequestFocus()}
      aria-label="Link title"
    />
    <input
      type="url"
      placeholder="https://..."
      bind:value={url}
      onfocus={() => void notchRequestFocus()}
      aria-label="Link URL"
    />
    <button type="button" onclick={() => void saveLink()}>Save link</button>
  </div>

  {#if errorMsg}
    <div class="state error" role="alert">{errorMsg}</div>
  {:else if loading}
    <div class="state">Loading links...</div>
  {:else if links.length === 0}
    <div class="state">No saved links yet.</div>
  {:else}
    <ul class="list">
      {#each links as link (link.id)}
        <li class="row">
          <div class="info">
            <span class="title">{link.title}</span>
            <span class="url">{link.url}</span>
          </div>
          <div class="actions">
            <button type="button" onclick={() => void linksOpen(link.url)}>Open</button>
            <button type="button" onclick={() => void linksDelete(link.id).then(refresh)}>Delete</button>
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

  .search-box,
  .add-row {
    display: flex;
    flex-direction: column;
    gap: var(--space-1);
  }

  .add-row {
    flex-direction: row;
  }

  .engines {
    display: flex;
    gap: var(--space-1);
    flex-wrap: wrap;
  }

  input {
    flex: 1;
    min-height: 30px;
    padding: 0 var(--space-2);
    border-radius: var(--radius-sm);
    border: 1px solid var(--border);
    background: var(--surface);
    color: var(--text);
    font-family: inherit;
    font-size: var(--text-xs);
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

  button:hover {
    color: var(--text);
    border-color: var(--accent);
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
    align-items: center;
    justify-content: space-between;
    gap: var(--space-2);
  }

  .info {
    display: flex;
    flex-direction: column;
    min-width: 0;
  }

  .title {
    font-size: var(--text-xs);
    font-weight: 600;
  }

  .url {
    font-size: 11px;
    color: var(--text-muted);
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }

  .actions {
    display: flex;
    gap: var(--space-1);
    flex-shrink: 0;
  }

  .state {
    color: var(--text-muted);
    font-size: var(--text-xs);
    padding: var(--space-3);
    text-align: center;
  }

  .error {
    color: var(--danger);
  }
</style>
