<script lang="ts">
  import type { EyesStyle } from "./types";

  interface Props {
    style: EyesStyle;
    dx?: number;
    dy?: number;
    near?: boolean;
    size?: number;
  }

  let { style, dx = 0, dy = 0, near = false, size = 40 }: Props = $props();

  let ox = $derived((dx * 2.8).toFixed(2));
  let oy = $derived((dy * 1.9).toFixed(2));
  let tilt = $derived((dx * 4).toFixed(1));
  let pupilScale = $derived(near ? 1.24 : 1);
</script>

<svg
  class="eyes-svg"
  width={size}
  height={Math.round(size * 0.48)}
  viewBox="0 0 48 22"
  fill="none"
  aria-hidden="true"
>
  <defs>
    <radialGradient id="gexi-glow-sclera" cx="50%" cy="45%" r="60%">
      <stop offset="0%" stop-color="#ff7a5c" />
      <stop offset="75%" stop-color="#ff4b3e" />
      <stop offset="100%" stop-color="#d62828" />
    </radialGradient>
    <radialGradient id="gexi-gloss-iris" cx="40%" cy="35%" r="65%">
      <stop offset="0%" stop-color="#3a1010" />
      <stop offset="55%" stop-color="#140708" />
      <stop offset="100%" stop-color="#050203" />
    </radialGradient>
  </defs>

  {#if style === "pill"}
    <rect x="3" y="3" width="17" height="16" rx="8" fill="#181920" stroke="rgba(255,255,255,0.2)" />
    <rect x="28" y="3" width="17" height="16" rx="8" fill="#181920" stroke="rgba(255,255,255,0.2)" />
    <g class="pupil-group" style="transform: translate({ox}px, {oy}px)">
      <rect
        x={11.5 - 2.3 * pupilScale}
        y={11 - 4.2 * pupilScale}
        width={4.6 * pupilScale}
        height={8.4 * pupilScale}
        rx="2.3"
        fill="var(--accent)"
      />
      <rect
        x={36.5 - 2.3 * pupilScale}
        y={11 - 4.2 * pupilScale}
        width={4.6 * pupilScale}
        height={8.4 * pupilScale}
        rx="2.3"
        fill="var(--accent)"
      />
    </g>
  {:else if style === "cartoon"}
    <!-- Expressive glowing coral-crimson eyes inspired by the reference video -->
    <g class="blink-group">
      <g class="glow-eye" style="transform: rotate({tilt}deg); transform-origin: 11.5px 11px">
        <rect x="3" y="3" width="17" height="16" rx="7.5" fill="url(#gexi-glow-sclera)" />
        <g class="pupil-group" style="transform: translate({ox}px, {oy}px)">
          <circle cx="11.5" cy="11.5" r={4.6 * pupilScale} fill="url(#gexi-gloss-iris)" />
          <circle cx="9.8" cy="9.4" r="1.7" fill="#ffffff" opacity="0.95" />
          <circle cx="13.4" cy="13.2" r="0.8" fill="#ffb4a2" opacity="0.8" />
        </g>
      </g>
      <g class="glow-eye" style="transform: rotate({tilt}deg); transform-origin: 36.5px 11px">
        <rect x="28" y="3" width="17" height="16" rx="7.5" fill="url(#gexi-glow-sclera)" />
        <g class="pupil-group" style="transform: translate({ox}px, {oy}px)">
          <circle cx="36.5" cy="11.5" r={4.6 * pupilScale} fill="url(#gexi-gloss-iris)" />
          <circle cx="34.8" cy="9.4" r="1.7" fill="#ffffff" opacity="0.95" />
          <circle cx="38.4" cy="13.2" r="0.8" fill="#ffb4a2" opacity="0.8" />
        </g>
      </g>
    </g>
  {:else if style === "iris"}
    <circle cx="11.5" cy="11" r="8" fill="#181920" stroke="rgba(255,255,255,0.22)" />
    <circle cx="36.5" cy="11" r="8" fill="#181920" stroke="rgba(255,255,255,0.22)" />
    <g class="pupil-group" style="transform: translate({ox}px, {oy}px)">
      <circle cx="11.5" cy="11" r={4.8 * pupilScale} fill="var(--accent)" opacity="0.9" />
      <circle cx="36.5" cy="11" r={4.8 * pupilScale} fill="var(--accent)" opacity="0.9" />
      <circle cx="11.5" cy="11" r={2.3 * pupilScale} fill="#0e0e12" />
      <circle cx="36.5" cy="11" r={2.3 * pupilScale} fill="#0e0e12" />
      <circle cx="9.8" cy="9.2" r="1.1" fill="#ffffff" />
      <circle cx="34.8" cy="9.2" r="1.1" fill="#ffffff" />
    </g>
  {:else}
    <path d="M3 11 Q11.5 2 20 11 Q11.5 20 3 11 Z" fill="#2a1e17" stroke="var(--warning)" stroke-width="1" />
    <path d="M28 11 Q36.5 2 45 11 Q36.5 20 28 11 Z" fill="#2a1e17" stroke="var(--warning)" stroke-width="1" />
    <g class="pupil-group" style="transform: translate({ox}px, {oy}px)">
      <ellipse cx="11.5" cy="11" rx={1.6 * (near ? 1.85 : 1)} ry="4.8" fill="var(--accent)" />
      <ellipse cx="36.5" cy="11" rx={1.6 * (near ? 1.85 : 1)} ry="4.8" fill="var(--accent)" />
    </g>
  {/if}
</svg>

<style>
  .eyes-svg {
    overflow: visible;
  }

  .pupil-group {
    transition: transform 90ms ease-out;
  }

  .glow-eye {
    filter: drop-shadow(0 0 3px rgba(255, 85, 65, 0.55));
    transition: transform 120ms ease-out;
  }

  .blink-group {
    transform-origin: 24px 11px;
    animation: eye-blink 5.5s ease-in-out infinite;
  }

  @keyframes eye-blink {
    0%, 94%, 100% {
      transform: scaleY(1);
    }
    97% {
      transform: scaleY(0.12);
    }
  }

  @media (prefers-reduced-motion: reduce) {
    .blink-group {
      animation: none;
    }
    .pupil-group,
    .glow-eye {
      transition: none;
    }
  }
</style>
