<script lang="ts">
  import { onDestroy, onMount } from "svelte";
  import { listen, type UnlistenFn } from "@tauri-apps/api/event";

  const initialMode =
    (window as { __GEXI_EDGELIGHT_MODE__?: string }).__GEXI_EDGELIGHT_MODE__ ?? "accent";
  let mode = $state<string>(initialMode);
  let unlisten: UnlistenFn | null = null;

  onMount(async () => {
    unlisten = await listen<string>("edgelight://mode", (event) => {
      mode = event.payload;
    });
  });

  onDestroy(() => {
    if (unlisten) {
      unlisten();
      unlisten = null;
    }
  });
</script>

<div class="edge-glow" class:amber={mode === "amber"} aria-hidden="true"></div>

<style>
  .edge-glow {
    width: 100%;
    height: 100%;
    pointer-events: none;
    box-shadow: inset 0 0 28px 6px color-mix(in srgb, var(--accent) 55%, transparent);
    border-radius: 0;
  }

  .edge-glow.amber {
    box-shadow: inset 0 0 32px 8px color-mix(in srgb, var(--warning) 70%, transparent);
  }
</style>
