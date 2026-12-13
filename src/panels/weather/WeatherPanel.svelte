<script lang="ts">
  import { onMount } from "svelte";
  import {
    notchRequestFocus,
    weatherAutoDetect,
    weatherGet,
    type WeatherForecast,
  } from "../../lib/types";

  let cityInput = $state<string>("");
  let forecast = $state<WeatherForecast | null>(null);
  let loading = $state<boolean>(true);
  let errorMsg = $state<string>("");

  function codeLabel(code: number): string {
    if (code === 0) return "Clear";
    if (code <= 3) return "Cloudy";
    if (code <= 48) return "Fog";
    if (code <= 67) return "Rain";
    if (code <= 77) return "Snow";
    if (code <= 82) return "Showers";
    return "Storm";
  }

  async function load(city: string | null, force: boolean) {
    loading = true;
    errorMsg = "";
    try {
      forecast = await weatherGet(city, force);
    } catch (err) {
      errorMsg = err instanceof Error ? err.message : String(err);
    } finally {
      loading = false;
    }
  }

  async function handleAutoDetect() {
    loading = true;
    errorMsg = "";
    cityInput = "";
    try {
      forecast = await weatherAutoDetect();
    } catch (err) {
      errorMsg = err instanceof Error ? err.message : String(err);
    } finally {
      loading = false;
    }
  }

  onMount(() => {
    void load(null, false);
  });
</script>

<div class="panel">
  <div class="toolbar">
    <input
      type="search"
      placeholder="City name (e.g. New Delhi, London)..."
      bind:value={cityInput}
      onpointerdown={() => void notchRequestFocus()}
      onfocus={() => void notchRequestFocus()}
      onkeydown={(e) => {
        if (e.key === "Enter" && cityInput.trim()) void load(cityInput, true);
      }}
      aria-label="City name"
    />
    <button
      type="button"
      class="primary"
      disabled={!cityInput.trim()}
      onclick={() => void load(cityInput.trim(), true)}
    >
      Set
    </button>
    <button type="button" onclick={() => void handleAutoDetect()} title="Auto-detect from desktop">
      Auto
    </button>
    <button type="button" onclick={() => void load(cityInput.trim() || null, true)}>Refresh</button>
  </div>

  {#if loading}
    <div class="state">Loading weather...</div>
  {:else if errorMsg}
    <div class="state error" role="alert">{errorMsg}</div>
  {:else if forecast}
    <div class="current-card">
      <div>
        <div class="city">{forecast.city}</div>
        <div class="cond">{codeLabel(forecast.weather_code)} · Wind {forecast.wind_kmh} km/h</div>
      </div>
      <div class="temp tabular">{Math.round(forecast.current_temp_c)}°C</div>
    </div>

    <div class="hourly">
      {#each forecast.hourly as h (h.time)}
        <div class="hour-cell">
          <span>{h.time.slice(11, 16)}</span>
          <strong class="tabular">{Math.round(h.temp_c)}°</strong>
        </div>
      {/each}
    </div>

    <div class="daily">
      {#each forecast.daily as d (d.date)}
        <div class="day-row">
          <span>{d.date}</span>
          <span>{codeLabel(d.code)}</span>
          <span class="tabular">{Math.round(d.min_c)}° / {Math.round(d.max_c)}°</span>
        </div>
      {/each}
    </div>

    <div class="footer">
      <span>
        Updated {new Date(forecast.fetched_at * 1000).toLocaleTimeString([], { hour: "2-digit", minute: "2-digit" })}
        {forecast.from_cache ? "(cached)" : ""}
      </span>
      <span>{forecast.attribution}</span>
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
  }

  .toolbar {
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
    color: var(--text-muted);
  }

  button.primary {
    background: var(--accent);
    border-color: var(--accent);
    color: #fff;
  }

  button:disabled {
    opacity: 0.45;
    cursor: default;
  }

  .current-card {
    padding: var(--space-2) var(--space-3);
    border-radius: var(--radius-md);
    background: var(--surface);
    border: 1px solid var(--border);
    display: flex;
    align-items: center;
    justify-content: space-between;
  }

  .city {
    font-size: var(--text-base);
    font-weight: 600;
  }

  .cond {
    font-size: var(--text-xs);
    color: var(--text-muted);
  }

  .temp {
    font-size: var(--text-xl);
    font-weight: 600;
    color: var(--accent);
  }

  .hourly {
    display: grid;
    grid-template-columns: repeat(8, 1fr);
    gap: var(--space-1);
  }

  .hour-cell {
    padding: var(--space-1);
    border-radius: var(--radius-sm);
    background: var(--surface);
    border: 1px solid var(--border);
    display: flex;
    flex-direction: column;
    align-items: center;
    font-size: 11px;
  }

  .daily {
    display: flex;
    flex-direction: column;
    gap: 2px;
    overflow-y: auto;
    flex: 1;
  }

  .day-row {
    display: flex;
    justify-content: space-between;
    font-size: var(--text-xs);
    padding: 2px var(--space-2);
  }

  .footer {
    display: flex;
    justify-content: space-between;
    font-size: 11px;
    color: var(--text-muted);
  }

  .state {
    color: var(--text-muted);
    font-size: var(--text-xs);
    padding: var(--space-4);
    text-align: center;
  }

  .error {
    color: var(--danger);
  }
</style>
