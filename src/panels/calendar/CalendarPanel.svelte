<script lang="ts">
  import { onMount } from "svelte";
  import {
    calendarAddEvent,
    calendarDeleteEvent,
    calendarHolidays,
    calendarImportIcs,
    calendarListEvents,
    notchRequestFocus,
    type CalendarEvent,
    type PublicHoliday,
  } from "../../lib/types";

  const ZONES = [
    { label: "UTC", tz: "UTC" },
    { label: "New York", tz: "America/New_York" },
    { label: "London", tz: "Europe/London" },
    { label: "Tokyo", tz: "Asia/Tokyo" },
  ];

  let tab = $state<"events" | "holidays" | "clock">("events");
  let events = $state<CalendarEvent[]>([]);
  let holidays = $state<PublicHoliday[]>([]);
  let title = $state<string>("");
  let startsAt = $state<string>("");
  let country = $state<string>("US");
  let errorMsg = $state<string>("");

  function timeInZone(tz: string): string {
    return new Date().toLocaleTimeString([], { timeZone: tz, hour: "2-digit", minute: "2-digit" });
  }

  async function loadEvents() {
    events = await calendarListEvents();
  }

  async function saveEvent() {
    errorMsg = "";
    try {
      await calendarAddEvent(title, startsAt);
      title = "";
      startsAt = "";
      await loadEvents();
    } catch (err) {
      errorMsg = err instanceof Error ? err.message : String(err);
    }
  }

  async function handleIcsUpload(event: Event) {
    const input = event.currentTarget as HTMLInputElement;
    const file = input.files?.[0];
    if (!file) return;
    const text = await file.text();
    await calendarImportIcs(text);
    await loadEvents();
  }

  async function loadHolidays() {
    errorMsg = "";
    try {
      holidays = await calendarHolidays(country, new Date().getFullYear());
    } catch (err) {
      errorMsg = err instanceof Error ? err.message : String(err);
    }
  }

  onMount(() => {
    void loadEvents();
  });
</script>

<div class="panel">
  <div class="tabs">
    <button type="button" class:active={tab === "events"} onclick={() => (tab = "events")}>
      Events
    </button>
    <button
      type="button"
      class:active={tab === "holidays"}
      onclick={() => {
        tab = "holidays";
        if (holidays.length === 0) void loadHolidays();
      }}
    >
      Holidays
    </button>
    <button type="button" class:active={tab === "clock"} onclick={() => (tab = "clock")}>
      World Clock
    </button>
  </div>

  {#if errorMsg}
    <div class="error" role="alert">{errorMsg}</div>
  {/if}

  {#if tab === "events"}
    <div class="row">
      <input
        type="text"
        placeholder="Event title"
        bind:value={title}
        onfocus={() => void notchRequestFocus()}
      />
      <input
        type="text"
        placeholder="YYYY-MM-DD HH:MM"
        bind:value={startsAt}
        onfocus={() => void notchRequestFocus()}
      />
      <button type="button" onclick={() => void saveEvent()}>Add</button>
      <label class="file-btn">
        Import .ics
        <input type="file" accept=".ics,text/calendar" onchange={handleIcsUpload} hidden />
      </label>
    </div>
    <ul class="list">
      {#each events as ev (ev.id)}
        <li class="item">
          <div>
            <strong>{ev.title}</strong>
            <span class="muted">{ev.starts_at}</span>
          </div>
          <button type="button" onclick={() => void calendarDeleteEvent(ev.id).then(loadEvents)}>
            Delete
          </button>
        </li>
      {/each}
    </ul>
  {:else if tab === "holidays"}
    <div class="row">
      <input
        type="text"
        maxlength="2"
        class="cc"
        bind:value={country}
        onfocus={() => void notchRequestFocus()}
        aria-label="Country code"
      />
      <button type="button" onclick={() => void loadHolidays()}>Load holidays</button>
    </div>
    <ul class="list">
      {#each holidays as h (h.date + h.name)}
        <li class="item">
          <span>{h.localName}</span>
          <span class="muted tabular">{h.date}</span>
        </li>
      {/each}
    </ul>
  {:else}
    <div class="clocks">
      {#each ZONES as z (z.tz)}
        <div class="clock-card">
          <span class="muted">{z.label}</span>
          <strong class="tabular">{timeInZone(z.tz)}</strong>
        </div>
      {/each}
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

  .tabs {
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
    align-items: center;
  }

  input,
  button,
  .file-btn {
    min-height: 28px;
    padding: 0 var(--space-3);
    border-radius: var(--radius-pill);
    border: 1px solid var(--border);
    background: var(--surface);
    color: var(--text);
    font-family: inherit;
    font-size: var(--text-xs);
  }

  .tabs button {
    border-color: transparent;
    background: transparent;
    min-height: 24px;
  }

  input {
    flex: 1;
  }

  input.cc {
    flex: 0 0 56px;
    text-transform: uppercase;
  }

  button,
  .file-btn {
    color: var(--text-muted);
    cursor: pointer;
    display: inline-flex;
    align-items: center;
  }

  button.active {
    border-color: var(--accent);
    color: var(--text);
  }

  .list {
    list-style: none;
    overflow-y: auto;
    display: flex;
    flex-direction: column;
    gap: var(--space-1);
    flex: 1;
  }

  .item {
    padding: var(--space-2);
    border-radius: var(--radius-sm);
    background: var(--surface);
    border: 1px solid var(--border);
    display: flex;
    justify-content: space-between;
    align-items: center;
    font-size: var(--text-xs);
  }

  .clocks {
    display: grid;
    grid-template-columns: repeat(2, 1fr);
    gap: var(--space-2);
  }

  .clock-card {
    padding: var(--space-3);
    border-radius: var(--radius-md);
    background: var(--surface);
    border: 1px solid var(--border);
    display: flex;
    justify-content: space-between;
    font-size: var(--text-sm);
  }

  .muted {
    color: var(--text-muted);
    margin-left: var(--space-2);
  }

  .error {
    color: var(--danger);
    font-size: var(--text-xs);
  }
</style>
