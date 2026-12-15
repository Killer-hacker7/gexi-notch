<script lang="ts">
  import { onDestroy, onMount } from "svelte";
  import { listen, type UnlistenFn } from "@tauri-apps/api/event";
  import {
    notchRequestFocus,
    shelfList,
    transferInfo,
    transferOpenReceiveDir,
    transferSelectUrl,
    transferStart,
    transferStop,
    transferTestConnection,
    type TransferInfo,
  } from "../../lib/types";

  let pin = $state<string>("");
  let info = $state<TransferInfo | null>(null);
  let copied = $state<boolean>(false);
  let testMsg = $state<string>("");
  let errorMsg = $state<string>("");
  let unlistenReceived: UnlistenFn | null = null;
  let unlistenLocked: UnlistenFn | null = null;

  async function start() {
    errorMsg = "";
    try {
      const shelves = await shelfList();
      const sharePaths = shelves.flatMap((s) => s.items.map((i) => i.path));
      info = await transferStart(pin.trim() || null, sharePaths);
    } catch (err) {
      errorMsg = err instanceof Error ? err.message : String(err);
    }
  }

  async function stop() {
    await transferStop();
    info = null;
  }

  async function selectUrl(url: string) {
    errorMsg = "";
    try {
      info = await transferSelectUrl(url);
    } catch (err) {
      errorMsg = err instanceof Error ? err.message : String(err);
    }
  }

  async function copyUrl() {
    if (!info?.url) return;
    try {
      await navigator.clipboard.writeText(info.url);
      copied = true;
      setTimeout(() => {
        copied = false;
      }, 1600);
    } catch {
      errorMsg = "Could not copy URL";
    }
  }

  async function openFolder() {
    errorMsg = "";
    try {
      await transferOpenReceiveDir();
    } catch (err) {
      errorMsg = err instanceof Error ? err.message : String(err);
    }
  }

  async function testConnection() {
    errorMsg = "";
    testMsg = "Checking...";
    try {
      testMsg = await transferTestConnection();
    } catch (err) {
      testMsg = "";
      errorMsg = err instanceof Error ? err.message : String(err);
    }
  }

  onMount(async () => {
    info = await transferInfo();
    unlistenReceived = await listen<string>("transfer://received", async () => {
      info = await transferInfo();
    });
    unlistenLocked = await listen("transfer://locked", async () => {
      info = await transferInfo();
    });
  });

  onDestroy(() => {
    if (unlistenReceived) {
      unlistenReceived();
      unlistenReceived = null;
    }
    if (unlistenLocked) {
      unlistenLocked();
      unlistenLocked = null;
    }
  });
</script>

<div class="panel">
  <div class="controls">
    <input
      type="password"
      placeholder="Optional PIN (e.g. 4242)"
      bind:value={pin}
      onpointerdown={() => void notchRequestFocus()}
      onfocus={() => void notchRequestFocus()}
      aria-label="Transfer PIN"
    />
    {#if info?.active}
      <button type="button" onclick={() => void stop()}>Stop sharing</button>
    {:else}
      <button type="button" class="primary" onclick={() => void start()}>Start QR transfer</button>
    {/if}
    <button type="button" onclick={() => void openFolder()} title="Open received folder">
      Open folder
    </button>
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
        <div class="url-row">
          <span class="url">{info.url}</span>
          <button type="button" class="mini" onclick={() => void copyUrl()}>
            {copied ? "Copied" : "Copy"}
          </button>
          <button type="button" class="mini" onclick={() => void testConnection()}>
            Test
          </button>
          {#if info.locked}
            <span class="locked-badge">Locked</span>
          {/if}
        </div>
        {#if testMsg}
          <div class="muted">{testMsg}</div>
        {/if}
        {#if info.alternate_urls.length > 1}
          <div class="alt-row">
            <span class="muted">Adapter IP:</span>
            {#each info.alternate_urls as alt (alt)}
              <button
                type="button"
                class="mini"
                class:selected={alt === info.url}
                onclick={() => void selectUrl(alt)}
              >
                {alt.replace(/^https?:\/\//, "").split(":")[0]}
              </button>
            {/each}
          </div>
        {/if}
        <div class="muted">
          Sharing {info.share_count} file(s) from Shelves · PIN: {info.pin_required ? "Required" : "None"}
        </div>
        {#if info.received_files.length > 0}
          <div class="received">
            Received ({info.received_files.length}): {info.received_files.slice(-3).join(", ")}
          </div>
        {:else}
          <div class="muted">
            Saves to {info.receive_dir}. Phone can't connect? Allow Gexi in Windows Firewall on Private networks or pick another Adapter IP.
          </div>
        {/if}
      </div>
    </div>
  {:else}
    <div class="muted">
      Start a temporary local Wi-Fi server to send and receive files with your phone. Files on your Shelves are shared automatically, and the port closes after 10 minutes or when you click Stop.
    </div>
  {/if}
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
    flex-shrink: 0;
  }

  button.primary {
    border-color: var(--accent);
    background: color-mix(in srgb, var(--accent) 20%, transparent);
  }

  button.mini {
    min-height: 22px;
    padding: 0 6px;
    font-size: 11px;
  }

  button.mini.selected {
    border-color: var(--accent);
    color: var(--accent);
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
    gap: 6px;
    min-width: 0;
    font-size: var(--text-xs);
  }

  .warn {
    color: var(--warning);
    font-weight: 600;
  }

  .url-row,
  .alt-row {
    display: flex;
    align-items: center;
    flex-wrap: wrap;
    gap: 6px;
  }

  .url {
    font-family: monospace;
    word-break: break-all;
    color: var(--accent);
  }

  .received {
    font-size: var(--text-xs);
    color: var(--accent);
    font-weight: 600;
  }

  .muted {
    font-size: var(--text-xs);
    color: var(--text-muted);
  }

  .error {
    color: var(--danger);
    font-size: var(--text-xs);
  }

  .locked-badge {
    padding: 1px 6px;
    border-radius: var(--radius-pill);
    background: color-mix(in srgb, var(--danger) 20%, transparent);
    color: var(--danger);
    font-size: 11px;
    font-weight: 600;
  }
</style>
