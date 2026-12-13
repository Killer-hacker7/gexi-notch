<script lang="ts">
  import { onMount } from "svelte";
  import {
    notchRequestFocus,
    shelfList,
    transferInfo,
    transferStart,
    transferStop,
    type TransferInfo,
  } from "../../lib/types";

  let pin = $state<string>("");
  let info = $state<TransferInfo | null>(null);
  let sharePaths = $state<string[]>([]);
  let errorMsg = $state<string>("");

  async function start() {
    errorMsg = "";
    try {
      const shelves = await shelfList();
      sharePaths = shelves.flatMap((s) => s.items.map((i) => i.path));
      info = await transferStart(pin.trim() || null, sharePaths);
    } catch (err) {
      errorMsg = err instanceof Error ? err.message : String(err);
    }
  }

  async function stop() {
    await transferStop();
    info = null;
  }

  onMount(async () => {
    info = await transferInfo();
  });
</script>

<div class="panel">
  <div class="controls">
    <input
      type="password"
      placeholder="Optional PIN (e.g. 4242)"
      bind:value={pin}
      onfocus={() => void notchRequestFocus()}
      aria-label="Transfer PIN"
    />
    {#if info?.active}
      <button type="button" onclick={() => void stop()}>Stop sharing</button>
    {:else}
      <button type="button" class="primary" onclick={() => void start()}>Start QR transfer</button>
    {/if}
  </div>

  {#if errorMsg}
    <div class="error" role="alert">{errorMsg}</div>
  {/if}

  {#if info?.active}
    <div class="active-box">
      <div class="qr" aria-label="Transfer QR code">
        {@html info.qr_svg}
      </div>
      <div class="details">
        <div class="warn">{info.warning}</div>
        <div class="url">{info.url}</div>
        <div class="muted">
          Received files save to: {info.receive_dir}
        </div>
        <div class="muted">
          Sharing {sharePaths.length} file(s) from your Shelves · PIN: {info.pin_required ? "Required" : "None"}
        </div>
      </div>
    </div>
  {:else}
    <div class="muted">
      Start a temporary local Wi-Fi server to send and receive files with your phone. Files on your Shelves are shared automatically, and the port closes when you stop or leave this panel.
    </div>
  {/if}
</div>

<style>
  .panel {
    display: flex;
    flex-direction: column;
    gap: var(--space-3);
    height: 100%;
  }

  .controls {
    display: flex;
    gap: var(--space-2);
  }

  input,
  button {
    min-height: 30px;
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
  }

  button {
    cursor: pointer;
    font-weight: 600;
  }

  button.primary {
    border-color: var(--accent);
    background: color-mix(in srgb, var(--accent) 20%, transparent);
  }

  .active-box {
    display: flex;
    gap: var(--space-3);
    align-items: center;
  }

  .qr {
    width: 148px;
    height: 148px;
    flex-shrink: 0;
    border-radius: var(--radius-sm);
    overflow: hidden;
    border: 1px solid var(--border);
  }

  .qr :global(svg) {
    width: 100%;
    height: 100%;
    display: block;
  }

  .details {
    display: flex;
    flex-direction: column;
    gap: var(--space-2);
    min-width: 0;
    font-size: var(--text-xs);
  }

  .warn {
    color: var(--warning);
    font-weight: 600;
  }

  .url {
    font-family: monospace;
    word-break: break-all;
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
