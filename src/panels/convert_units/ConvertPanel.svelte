<script lang="ts">
  import { onMount } from "svelte";
  import {
    convertUnitsCalc,
    convertUnitsCurrency,
    notchRequestFocus,
    type CurrencyRates,
  } from "../../lib/types";

  const CATEGORIES: Record<string, string[]> = {
    length: ["m", "km", "cm", "mm", "mi", "yd", "ft", "in"],
    weight: ["kg", "g", "lb", "oz"],
    temperature: ["C", "F", "K"],
    data: ["B", "KB", "MB", "GB", "TB"],
    speed: ["m/s", "km/h", "mph"],
  };

  let mode = $state<"units" | "currency">("units");
  let category = $state<string>("length");
  let value = $state<number>(1);
  let fromUnit = $state<string>("mi");
  let toUnit = $state<string>("km");
  let unitResult = $state<number | null>(null);

  let ratesData = $state<CurrencyRates | null>(null);
  let fromCur = $state<string>("USD");
  let toCur = $state<string>("EUR");
  let curError = $state<string>("");
  let loadingCur = $state<boolean>(false);

  async function calcUnits() {
    try {
      unitResult = await convertUnitsCalc(category, Number(value) || 0, fromUnit, toUnit);
    } catch {
      unitResult = null;
    }
  }

  function changeCategory(next: string) {
    category = next;
    const list = CATEGORIES[next] ?? ["m", "km"];
    fromUnit = list[0];
    toUnit = list[1] ?? list[0];
    void calcUnits();
  }

  async function loadRates(force: boolean) {
    loadingCur = true;
    curError = "";
    try {
      ratesData = await convertUnitsCurrency(force);
    } catch (err) {
      curError = err instanceof Error ? err.message : String(err);
    } finally {
      loadingCur = false;
    }
  }

  function switchMode(next: "units" | "currency") {
    mode = next;
    if (next === "currency" && !ratesData) {
      void loadRates(false);
    }
  }

  onMount(() => {
    void calcUnits();
  });

  let currencyResult = $derived.by(() => {
    if (!ratesData) return null;
    const rFrom = ratesData.rates[fromCur];
    const rTo = ratesData.rates[toCur];
    if (!rFrom || !rTo) return null;
    return ((Number(value) || 0) / rFrom) * rTo;
  });

  let currencyKeys = $derived(ratesData ? Object.keys(ratesData.rates).sort() : ["USD", "EUR"]);
</script>

<div class="panel">
  <div class="tabs">
    <button type="button" class:active={mode === "units"} onclick={() => switchMode("units")}>
      Units
    </button>
    <button type="button" class:active={mode === "currency"} onclick={() => switchMode("currency")}>
      Currency
    </button>
  </div>

  {#if mode === "units"}
    <div class="card">
      <div class="cats">
        {#each Object.keys(CATEGORIES) as cat (cat)}
          <button
            type="button"
            class:active={category === cat}
            onclick={() => changeCategory(cat)}
          >
            {cat}
          </button>
        {/each}
      </div>

      <div class="row">
        <input
          type="number"
          bind:value
          onfocus={() => void notchRequestFocus()}
          oninput={() => void calcUnits()}
          aria-label="Value to convert"
        />
        <select bind:value={fromUnit} onchange={() => void calcUnits()} aria-label="From unit">
          {#each CATEGORIES[category] ?? [] as u (u)}
            <option value={u}>{u}</option>
          {/each}
        </select>
        <span>→</span>
        <select bind:value={toUnit} onchange={() => void calcUnits()} aria-label="To unit">
          {#each CATEGORIES[category] ?? [] as u (u)}
            <option value={u}>{u}</option>
          {/each}
        </select>
      </div>

      <div class="result tabular">
        {unitResult !== null ? unitResult.toFixed(4).replace(/\.?0+$/, "") : "—"} {toUnit}
      </div>
    </div>
  {:else}
    <div class="card">
      <div class="row">
        <input
          type="number"
          bind:value
          onfocus={() => void notchRequestFocus()}
          aria-label="Currency amount"
        />
        <select bind:value={fromCur} aria-label="From currency">
          {#each currencyKeys as k (k)}
            <option value={k}>{k}</option>
          {/each}
        </select>
        <span>→</span>
        <select bind:value={toCur} aria-label="To currency">
          {#each currencyKeys as k (k)}
            <option value={k}>{k}</option>
          {/each}
        </select>
        <button type="button" onclick={() => void loadRates(true)}>Refresh</button>
      </div>

      {#if loadingCur}
        <div class="muted">Loading rates...</div>
      {:else if curError}
        <div class="error">{curError}</div>
      {:else if ratesData}
        <div class="result tabular">
          {currencyResult !== null ? currencyResult.toFixed(2) : "—"} {toCur}
        </div>
        <div class="muted">
          Rate date: {ratesData.date} {ratesData.from_cache ? "(cached)" : "(live)"}
        </div>
      {/if}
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
  }

  .tabs,
  .cats {
    display: inline-flex;
    gap: 2px;
    padding: 3px;
    border-radius: var(--radius-pill);
    background: var(--surface);
    border: 1px solid var(--border);
    align-self: flex-start;
  }

  .row {
    display: flex;
    gap: var(--space-1);
    flex-wrap: wrap;
    align-items: center;
  }

  .card {
    padding: var(--space-3);
    border-radius: var(--radius-md);
    background: var(--surface);
    border: 1px solid var(--border);
    box-shadow: var(--highlight-top);
    display: flex;
    flex-direction: column;
    gap: var(--space-3);
  }

  input,
  select,
  button {
    min-height: 30px;
    padding: 0 var(--space-3);
    border-radius: var(--radius-pill);
    border: 1px solid var(--border);
    background: var(--surface);
    color: var(--text);
    font-family: inherit;
    font-size: var(--text-xs);
  }

  .tabs button,
  .cats button {
    border-color: transparent;
    background: transparent;
    min-height: 26px;
  }

  button.active {
    border-color: var(--accent);
    background: color-mix(in srgb, var(--accent) 20%, transparent);
    color: var(--text);
  }

  .result {
    font-size: var(--text-xl);
    font-weight: 600;
    color: var(--accent);
  }

  .muted {
    font-size: var(--text-xs);
    color: var(--text-muted);
  }

  .error {
    font-size: var(--text-xs);
    color: var(--danger);
  }
</style>
