<script lang="ts">
  // A cream "sticker" card with a hand-drawn outline and a hard drop shadow.
  import type { Snippet } from "svelte";

  let { tag = "section", label, children, class: cls = "" }: {
    tag?: "section" | "nav" | "main" | "aside";
    label?: string;
    children: Snippet;
    class?: string;
  } = $props();
</script>

<svelte:element this={tag} class="panel {cls}" aria-label={label}>
  <div class="outline" aria-hidden="true"></div>
  {@render children()}
</svelte:element>

<style>
  .panel {
    position: relative;
    background: var(--panel);
    border-radius: var(--radius);
    box-shadow: 0 6px 0 var(--shadow);
    padding: 20px 22px 24px;
    display: flex;
    flex-direction: column;
    gap: 16px;
  }
  /* Uneven corners read as hand-drawn. (An SVG displacement filter looked
     nicer in browsers but breaks the line into dashes in WebKitGTK.) */
  .panel,
  .outline {
    border-radius: 24px 20px 26px 21px / 21px 26px 20px 24px;
  }
  .outline {
    position: absolute;
    inset: 0;
    border: 2.5px solid var(--line);
    pointer-events: none;
  }
</style>
