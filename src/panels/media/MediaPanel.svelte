<script lang="ts">
  import { onDestroy, onMount } from "svelte";
  import { listen, type UnlistenFn } from "@tauri-apps/api/event";
  import { mediaControl, mediaGet, type MediaTrackInfo } from "../../lib/types";

  let info = $state<MediaTrackInfo | null>(null);
  let unlisten: UnlistenFn | null = null;

  function fmtTime(secs: number | null | undefined): string {
    if (secs === null || secs === undefined || !Number.isFinite(secs)) return "0:00";
    const s = Math.max(0, Math.floor(secs));
    const m = Math.floor(s / 60);
    const r = s % 60;
    return `${m}:${String(r).padStart(2, "0")}`;
  }

  async function send(action: string) {
    try {
      info = await mediaControl(action);
    } catch {
      info = await mediaGet();
    }
  }

  function handleSeek(event: Event) {
    const val = Number((event.currentTarget as HTMLInputElement).value);
    void send(`seek:${Math.round(val)}`);
  }

  function handleVolume(event: Event) {
    const val = Number((event.currentTarget as HTMLInputElement).value);
    void send(`volume:${Math.round(val)}`);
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

      {#if info.duration_secs !== null && info.duration_secs > 0}
        <div class="seek-row tabular">
          <span class="time">{fmtTime(info.position_secs)}</span>
          <input
            type="range"
            min="0"
            max={info.duration_secs}
            value={info.position_secs ?? 0}
            onchange={handleSeek}
            aria-label="Seek position"
          />
          <span class="time">{fmtTime(info.duration_secs)}</span>
        </div>
      {/if}
    </div>

    <div class="controls">
      <button type="button" onclick={() => void send("previous")}>Previous</button>
      <button type="button" class="primary" onclick={() => void send("play_pause")}>
        {info.playing ? "Pause" : "Play"}
      </button>
      <button type="button" onclick={() => void send("next")}>Next</button>
    </div>
  {/if}

  {#if info && info.volume_percent !== null}
    <div class="vol-row tabular">
      <span class="time">Vol</span>
      <input
        type="range"
        min="0"
        max="100"
        value={info.volume_percent}
        oninput={handleVolume}
        aria-label="System volume"
      />
      <span class="time">{info.volume_percent}%</span>
    </div>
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
    justify-content: center;
  }

  .track-card {
    padding: var(--space-3);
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
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }

  .artist {
    font-size: var(--text-xs);
    color: var(--text-muted);
  }

  .seek-row,
  .vol-row {
    display: flex;
    align-items: center;
    gap: var(--space-2);
    margin-top: var(--space-1);
  }

  .seek-row input,
  .vol-row input {
    flex: 1;
    accent-color: var(--accent);
    cursor: pointer;
  }

  .time {
    font-size: 11px;
    color: var(--text-muted);
    min-width: 32px;
    text-align: center;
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
    font-size: var(--text-xs);
    color: var(--text-muted);
    text-align: center;
    padding: var(--space-4);
  }
</style>
