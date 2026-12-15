<script lang="ts">
  // Little pen strokes that pop out where a control is clicked, plus the
  // control's own wobble. One listener covers every button and checkbox.
  import { reducedMotion, wobble } from "./motion";

  type Burst = { id: number; x: number; y: number; tilt: number };
  let bursts = $state<Burst[]>([]);
  let nextId = 0;

  const STROKES = 7;

  function onclick(e: MouseEvent) {
    const el = (e.target as Element | null)?.closest<HTMLElement>("button, input[type='checkbox']");
    if (!el || reducedMotion()) return;
    wobble(el);
    // Keyboard presses have no pointer position, so they spark from the middle.
    const r = el.getBoundingClientRect();
    const byPointer = e.detail > 0;
    bursts.push({
      id: nextId++,
      x: byPointer ? e.clientX : r.left + r.width / 2,
      y: byPointer ? e.clientY : r.top + r.height / 2,
      tilt: Math.random() * 360,
    });
  }

  // As a popover each burst sits above everything, open dialogs included.
  const raise = (el: HTMLElement) => el.showPopover?.();
  const done = (id: number) => (bursts = bursts.filter((b) => b.id !== id));
</script>

<!-- Capturing, because the click may remove the control it landed on. -->
<svelte:window onclickcapture={onclick} />

{#each bursts as b (b.id)}
  <div class="burst" popover="manual" aria-hidden="true" style:left="{b.x}px" style:top="{b.y}px" {@attach raise}>
    <svg viewBox="-40 -40 80 80" width="80" height="80" style:rotate="{b.tilt}deg">
      {#each { length: STROKES } as _, i}
        <g transform="rotate({(360 / STROKES) * i})">
          <path
            class:pink={i % 2 === 0}
            d={i % 2 ? "M0 -21 Q1.5 -26 0 -31" : "M0 -20 Q-2 -28 0.5 -37"}
            pathLength="1"
            onanimationend={i === 0 ? () => done(b.id) : undefined}
          />
        </g>
      {/each}
    </svg>
  </div>
{/each}

<style>
  .burst {
    position: fixed;
    inset: auto;
    z-index: 10;
    width: 80px;
    height: 80px;
    margin: -40px 0 0 -40px;
    padding: 0;
    border: 0;
    background: none;
    overflow: visible;
    pointer-events: none;
  }
  svg { display: block; overflow: visible; }
  path {
    fill: none;
    stroke: var(--line);
    stroke-width: 2.4;
    stroke-linecap: round;
    stroke-dasharray: 1 2;
    animation: fling 420ms ease-out both;
  }
  .pink { stroke: var(--pink); stroke-width: 3.2; }
  /* Each stroke is drawn outwards, then its tail catches up. */
  @keyframes fling {
    0% { stroke-dashoffset: 1; opacity: 1; }
    45% { stroke-dashoffset: 0; opacity: 1; }
    90% { opacity: 1; }
    100% { stroke-dashoffset: -1; opacity: 0; }
  }
</style>
