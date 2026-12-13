<script module lang="ts">
  // Hand-drawn style line icons. Decorative: always paired with a text label.
  export type DoodleName = "book" | "import" | "scissors" | "stack" | "printer" | "sun" | "moon" | "info";
</script>

<script lang="ts">
  let { name, size = 28 }: { name: DoodleName; size?: number } = $props();
</script>

<svg
  width={size}
  height={size}
  viewBox="0 0 28 28"
  fill="none"
  stroke="currentColor"
  stroke-width="2.2"
  stroke-linecap="round"
  stroke-linejoin="round"
  aria-hidden="true"
>
  {#if name === "book"}
    <path d="M4 6c4-1.5 7-1 10 2 3-3 6-3.5 10-2v16c-4-1.5-7-1-10 2-3-3-6-3.5-10-2z" />
    <path d="M14 8v16" />
    <path d="M22 1l.8 2.2L25 4l-2.2.8L22 7l-.8-2.2L19 4l2.2-.8z" fill="var(--pink)" />
  {:else if name === "import"}
    <path d="M7 3h10l5 5v17H7z" /><path d="M17 3v5h5" /><path d="M14.5 12v8M11 16.5l3.5 3.5 3.5-3.5" />
  {:else if name === "scissors"}
    <circle cx="7" cy="20" r="3.5" /><circle cx="7" cy="8" r="3.5" /><path d="M10 10l14 9M10 18L24 9" />
  {:else if name === "stack"}
    <path d="M4 9l10-5 10 5-10 5z" /><path d="M4 14l10 5 10-5" /><path d="M4 19l10 5 10-5" />
  {:else if name === "printer"}
    <path d="M8 10V4h12v6" /><rect x="4" y="10" width="20" height="9" rx="2" /><path d="M8 16h12v8H8z" />
  {:else if name === "sun"}
    <circle cx="14" cy="14" r="4.5" /><path d="M14 3v3M14 22v3M3 14h3M22 14h3M6 6l2 2M20 20l2 2M6 22l2-2M20 8l2-2" />
  {:else if name === "moon"}
    <path d="M23 17A9 9 0 0 1 11 5a9 9 0 1 0 12 12z" />
  {:else if name === "info"}
    <path d="M14 3.5c6 0 10.5 4.4 10.5 10.3S20.2 24.5 14 24.5 3.5 20 3.5 14 8 3.5 14 3.5z" /><path d="M14 13v6.5" /><path d="M14 8.6v.4" />
  {/if}
</svg>
