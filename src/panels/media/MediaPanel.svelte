<script lang="ts">
  import { onDestroy, onMount } from "svelte";
  import { listen, type UnlistenFn } from "@tauri-apps/api/event";
  import { mediaControl, mediaGet, type MediaTrackInfo } from "../../lib/types";

  let info = $state<MediaTrackInfo | null>(null);
  let unlisten: UnlistenFn | null = null;

  async function send(action: "play_pause" | "next" | "previous") {
    try {
      info = await mediaControl(action);
    } catch {
      info = await mediaGet();
    }
  }

  onMount(async () => {
    info = await mediaGet();
    unlisten = await listen<MediaTrackInfo>("media://changed", (event) => {
      info = event.payload;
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
  {#if !info || !info.has_session}
    <div class="empty">
      No active Windows media session. Play music or video in a supported app to control it here.
    </div>
  {:else}
    <div class="track-card">
      <div class="title">{info.title || "Untitled"}</div>
      <div class="artist">{info.artist || "Unknown artist"}</div>
    </div>
    <div class="controls">
      <button type="button" onclick={() => void send("previous")}>Previous</button>
      <button type="button" class="primary" onclick={() => void send("play_pause")}>
        {info.playing ? "Pause" : "Play"}
      </button>
      <button type="button" onclick={() => void send("next")}>Next</button>
    </div>
  {/if}
</div>

<style>
  .panel {
    display: flex;
    flex-direction: column;
    gap: var(--space-3);
    height: 100%;
    justify-content: center;
  }

  .track-card {
    padding: var(--space-4);
    border-radius: var(--radius-md);
    background: var(--surface);
    border: 1px solid var(--border);
    display: flex;
    flex-direction: column;
    gap: var(--space-1);
  }

  .title {
    font-size: var(--text-base);
    font-weight: 600;
  }

  .artist {
    font-size: var(--text-xs);
    color: var(--text-muted);
  }

  .controls {
    display: flex;
    gap: var(--space-2);
    justify-content: center;
  }

  button {
    min-height: 32px;
    padding: 0 var(--space-3);
    border-radius: var(--radius-sm);
    border: 1px solid var(--border);
    background: var(--surface);
    color: var(--text);
    font-size: var(--text-xs);
    font-weight: 600;
    cursor: pointer;
  }

  button.primary {
    border-color: var(--accent);
    background: color-mix(in srgb, var(--accent) 20%, transparent);
  }

  .empty {
    color: var(--text-muted);
    font-size: var(--text-xs);
    text-align: center;
    padding: var(--space-4);
  }
</style>
