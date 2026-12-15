<script lang="ts">
  import { bannerDismiss, bannerShow, notchRequestFocus } from "../../lib/types";

  let text = $state<string>("Screen sharing — Do not disturb");
  let errorMsg = $state<string>("");

  async function show() {
    errorMsg = "";
    try {
      await bannerShow(text);
    } catch (err) {
      errorMsg = err instanceof Error ? err.message : String(err);
    }
  }
</script>

<div class="panel">
  <h2>Status Banner</h2>
  <p class="muted">
    Shows a floating pill at the top of your screen during calls or screen sharing until dismissed.
  </p>

  <input
    type="text"
    bind:value={text}
    onfocus={() => void notchRequestFocus()}
    aria-label="Banner message"
  />

  {#if errorMsg}
    <div class="error" role="alert">{errorMsg}</div>
  {/if}

  <div class="actions">
    <button type="button" class="primary" onclick={() => void show()}>Show banner</button>
    <button type="button" onclick={() => void bannerDismiss()}>Dismiss banner</button>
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

  h2 {
    font-size: var(--text-lg);
    font-weight: 600;
  }

  .muted {
    font-size: var(--text-xs);
    color: var(--text-muted);
  }

  input {
    min-height: 32px;
    padding: 0 var(--space-2);
    border-radius: var(--radius-sm);
    border: 1px solid var(--border);
    background: var(--surface);
    color: var(--text);
    font-family: inherit;
    font-size: var(--text-sm);
  }

  .actions {
    display: flex;
    gap: var(--space-2);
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

  .error {
    color: var(--danger);
    font-size: var(--text-xs);
  }
</style>
