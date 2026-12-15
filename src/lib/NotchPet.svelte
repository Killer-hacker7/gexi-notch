<script lang="ts">
  interface Props {
    size?: number;
  }
  let { size = 20 }: Props = $props();
</script>

<svg
  class="notch-pet"
  width={size}
  height={size}
  viewBox="0 0 24 24"
  fill="none"
  aria-hidden="true"
>
  <path
    d="M6 10.5L5 5.5L9.5 8.5C10.3 8.2 11.1 8 12 8C12.9 8 13.7 8.2 14.5 8.5L19 5.5L18 10.5C19 11.7 19.5 13.2 19.5 14.8C19.5 18.2 16.2 20.5 12 20.5C7.8 20.5 4.5 18.2 4.5 14.8C4.5 13.2 5 11.7 6 10.5Z"
    fill="var(--accent)"
    fill-opacity="0.22"
    stroke="var(--accent)"
    stroke-width="1.6"
    stroke-linejoin="round"
  />
  <circle class="pet-eye" cx="9.5" cy="14" r="1.25" fill="var(--text)" />
  <circle class="pet-eye" cx="14.5" cy="14" r="1.25" fill="var(--text)" />
  <path
    d="M11 16.5Q12 17.4 13 16.5"
    stroke="var(--accent)"
    stroke-width="1.4"
    stroke-linecap="round"
  />
</svg>

<style>
  .notch-pet {
    display: inline-block;
    flex-shrink: 0;
    animation: pet-hop 2.6s ease-in-out infinite;
    transform-origin: center bottom;
  }

  .pet-eye {
    animation: pet-blink 4.2s ease-in-out infinite;
    transform-origin: center;
  }

  @keyframes pet-hop {
    0%,
    100% {
      transform: translateY(0);
    }
    50% {
      transform: translateY(-2px);
    }
  }

  @keyframes pet-blink {
    0%,
    92%,
    100% {
      transform: scaleY(1);
    }
    96% {
      transform: scaleY(0.15);
    }
  }

  @media (prefers-reduced-motion: reduce) {
    .notch-pet,
    .pet-eye {
      animation: none;
    }
  }
</style>

