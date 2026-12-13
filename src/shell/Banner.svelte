<script lang="ts">
  import { onDestroy, onMount } from "svelte";
  import { listen, type UnlistenFn } from "@tauri-apps/api/event";
  import { bannerDismiss, bannerGet } from "../lib/types";

  let text = $state<string>("");
  let unlisten: UnlistenFn | null = null;

  onMount(async () => {
    text = await bannerGet();
    unlisten = await listen<string>("banner://updated", (event) => {
      text = event.payload;
    });
  });

  onDestroy(() => {
    if (unlisten) {
      unlisten();
      unlisten = null;
    }
  });
</script>

<div class="banner-bar" role="status">
  <span class="dot"></span>
  <span class="msg">{text}</span>
  <button type="button" onclick={() => void bannerDismiss()} aria-label="Dismiss banner">
    Dismiss
  </button>
</div>

<style>
  .banner-bar {
    width: 100%;
    height: 100%;
    background: var(--bg);
    border: 1px solid var(--warning);
    border-radius: 999px;
    padding: 0 var(--space-3);
    display: flex;
    align-items: center;
    gap: var(--space-2);
  }

  .dot {
    width: 8px;
    height: 8px;
    border-radius: 999px;
    background: var(--warning);
    flex-shrink: 0;
  }

  .msg {
    flex: 1;
    font-size: var(--text-xs);
    font-weight: 600;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }

  button {
    min-height: 24px;
    padding: 0 var(--space-2);
    border-radius: 999px;
    border: 1px solid var(--border);
    background: var(--surface);
    color: var(--text);
    font-size: 11px;
    cursor: pointer;
  }
</style>
