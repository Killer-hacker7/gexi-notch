<script lang="ts">
  interface Props {
    name: string;
    size?: number;
  }

  let { name, size = 18 }: Props = $props();
</script>

<svg
  width={size}
  height={size}
  viewBox="0 0 24 24"
  fill="none"
  stroke="currentColor"
  stroke-width="1.8"
  stroke-linecap="round"
  stroke-linejoin="round"
  aria-hidden="true"
>
  {#if name === "home"}
    <path d="M3 10.5L12 3l9 7.5" />
    <path d="M5 9.5V20h5v-5h4v5h5V9.5" />
  {:else if name === "clipboard"}
    <rect x="6" y="4" width="12" height="17" rx="2" />
    <path d="M9 4V2.5h6V4" />
    <path d="M9 10h6M9 14h4" />
  {:else if name === "notes"}
    <path d="M5 4h14v13l-3 3H5z" />
    <path d="M8 9h8M8 13h5" />
  {:else if name === "links"}
    <path d="M10 14a4 4 0 0 0 5.6 0l3-3a4 4 0 0 0-5.6-5.6l-1.5 1.5" />
    <path d="M14 10a4 4 0 0 0-5.6 0l-3 3a4 4 0 0 0 5.6 5.6l1.5-1.5" />
  {:else if name === "convert_units"}
    <path d="M4 8h13l-3-3M20 16H7l3 3" />
  {:else if name === "weather"}
    <circle cx="10" cy="9" r="3.5" />
    <path d="M7 18h10a3 3 0 0 0 .5-5.95A4.5 4.5 0 0 0 9 11.5" />
  {:else if name === "sysmon"}
    <path d="M3 13h4l2.5-6 4 10 2.5-4H21" />
  {:else if name === "screentime"}
    <rect x="3" y="4" width="18" height="12" rx="2" />
    <path d="M8 20h8M12 16v4" />
  {:else if name === "calendar"}
    <rect x="3" y="5" width="18" height="16" rx="2" />
    <path d="M3 10h18M8 3v4M16 3v4" />
  {:else if name === "banner"}
    <rect x="3" y="7" width="18" height="7" rx="3.5" />
    <circle cx="7.5" cy="10.5" r="1" fill="currentColor" />
  {:else if name === "shelf"}
    <path d="M4 15v3a2 2 0 0 0 2 2h12a2 2 0 0 0 2-2v-3" />
    <path d="M12 4v10M8 10l4 4 4-4" />
  {:else if name === "transfer"}
    <rect x="4" y="4" width="6" height="6" rx="1" />
    <rect x="14" y="4" width="6" height="6" rx="1" />
    <rect x="4" y="14" width="6" height="6" rx="1" />
    <path d="M14 14h2v2h-2zM18 14h2v6h-6v-2" />
  {:else if name === "media"}
    <circle cx="12" cy="12" r="9" />
    <polygon points="10,8.5 16,12 10,15.5" fill="currentColor" stroke="none" />
  {:else if name === "aitracker"}
    <path d="M12 3l2.2 5.2L19.5 10l-5.3 1.8L12 17l-2.2-5.2L4.5 10l5.3-1.8z" />
  {:else if name === "analytics"}
    <path d="M5 20V13M10 20V8M15 20v-6M20 20V5" />
  {:else if name === "timers"}
    <circle cx="12" cy="13" r="8" />
    <path d="M12 9v4l2.5 2.5M9.5 3h5" />
  {:else if name === "edgelight"}
    <rect x="4" y="4" width="16" height="16" rx="4" />
    <rect x="7" y="7" width="10" height="10" rx="2" stroke-dasharray="2 2" />
  {:else if name === "eyes"}
    <ellipse cx="8.5" cy="12" rx="3.5" ry="4.5" />
    <ellipse cx="15.5" cy="12" rx="3.5" ry="4.5" />
    <circle cx="8.5" cy="12" r="1.2" fill="currentColor" />
    <circle cx="15.5" cy="12" r="1.2" fill="currentColor" />
  {:else if name === "pet"}
    <path d="M7 10l2-4 3 2 3-2 2 4v6a3 3 0 0 1-3 3h-4a3 3 0 0 1-3-3z" />
    <circle cx="10" cy="13" r="0.8" fill="currentColor" />
    <circle cx="14" cy="13" r="0.8" fill="currentColor" />
  {:else if name === "settings"}
    <circle cx="12" cy="12" r="3" />
    <path d="M12 2v3M12 19v3M4.9 4.9l2.1 2.1M17 17l2.1 2.1M2 12h3M19 12h3M4.9 19.1L7 17M17 7l2.1-2.1" />
  {:else if name === "close"}
    <path d="M6 6l12 12M18 6L6 18" />
  {:else if name === "plus"}
    <path d="M12 5v14M5 12h14" />
  {:else if name === "battery"}
    <rect x="2" y="7" width="17" height="10" rx="2" />
    <path d="M21 10v4" />
  {:else}
    <circle cx="12" cy="12" r="7" />
  {/if}
</svg>
