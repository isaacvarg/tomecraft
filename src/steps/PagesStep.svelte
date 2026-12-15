<script lang="ts">
  import { onMount, tick } from "svelte";
  import { flip } from "svelte/animate";
  import Panel from "../lib/Panel.svelte";
  import { MAX_SPLIT, MIDDLE, MIN_SPLIT, thumbUrl } from "../lib/core";
  import { reducedMotion, snip, TURN_MS } from "../lib/motion";
  import { session, type PageEntry } from "../lib/session.svelte";

  let { onimport }: { onimport: () => void } = $props();

  // Thumbnails are drawn 120 px tall; ask for 2x so they're crisp on HiDPI screens.
  const THUMB_HEIGHT = 120;
  const dpr = typeof window === "undefined" ? 1 : Math.min(window.devicePixelRatio || 1, 3);

  const label = (e: PageEntry) =>
    e.pageCount === 2 ? `p. ${e.firstPage} · ${e.firstPage + 1}` : `p. ${e.firstPage}`;
  const note = (e: PageEntry) =>
    !e.spread ? `pdf page ${e.index + 1}` : e.split ? `pdf page ${e.index + 1} · split` : `pdf page ${e.index + 1} · whole`;
  const percent = (at: number) => `${Math.round(at * 1000) / 10}%`;

  // Building every card of a long book at once would freeze the page turn that
  // brings this step in. Start with enough to fill the window, then add the rest
  // a few per frame once the page has turned.
  let shown = $state(Math.ceil(window.innerWidth / 190) * Math.ceil(window.innerHeight / 240));
  onMount(() => {
    let frame = 0;
    const more = () => {
      if (shown >= session.entries.length) {
        shown = Infinity;
        return;
      }
      shown += 12;
      frame = requestAnimationFrame(more);
    };
    const timer = setTimeout(more, reducedMotion() ? 0 : TURN_MS + 50);
    return () => {
      clearTimeout(timer);
      cancelAnimationFrame(frame);
    };
  });

  /** Read out after a page moves, for screen readers. */
  let announcement = $state("");

  // ---- Reordering: drag a card by its grip, or use the arrow buttons. ----
  // Pointer events rather than HTML drag-and-drop: Tauri's native file drop
  // (used to open PDFs) takes over HTML drag events in the webview.
  type Drag = { from: number; over: number; after: boolean };
  let drag = $state<Drag | null>(null);

  /** Where the dragged page would land if dropped now. */
  function dropTarget(d: Drag) {
    const slot = d.over + (d.after ? 1 : 0); // insertion point among the current positions
    return slot > d.from ? slot - 1 : slot;
  }

  function startDrag(ev: PointerEvent, position: number) {
    if (ev.button !== 0) return;
    ev.preventDefault();
    (ev.currentTarget as HTMLElement).setPointerCapture(ev.pointerId);
    drag = { from: position, over: position, after: false };
  }

  function dragMove(ev: PointerEvent) {
    if (!drag) return;
    const card = document.elementFromPoint(ev.clientX, ev.clientY)?.closest<HTMLElement>("[data-position]");
    if (card) {
      const r = card.getBoundingClientRect();
      drag = { ...drag, over: Number(card.dataset.position), after: ev.clientX > r.left + r.width / 2 };
    }
    // Scroll when dragging near the top or bottom of the window.
    const edge = 70;
    if (ev.clientY < edge) window.scrollBy(0, -16);
    else if (ev.clientY > window.innerHeight - edge) window.scrollBy(0, 16);
  }

  function endDrag() {
    if (!drag) return;
    const { from } = drag;
    const to = dropTarget(drag);
    const index = session.order[from];
    drag = null;
    if (to !== from) {
      session.move(from, to);
      announce(index);
    }
  }

  function announce(index: number) {
    const e = session.entries.find((x) => x.index === index);
    if (e) announcement = `pdf page ${index + 1} is now ${label(e).replace("p.", "book page")}, position ${e.position + 1} of ${session.entries.length}`;
  }

  async function step(e: PageEntry, by: -1 | 1) {
    session.move(e.position, e.position + by);
    announce(e.index);
    // Keyed cards are moved in the DOM, which can drop focus: put it back on
    // the same button, or its neighbour if the page reached the end.
    await tick();
    const buttons = document.querySelectorAll<HTMLButtonElement>(`[data-move-index="${e.index}"]`);
    const same = [...buttons].find((b) => b.dataset.dir === String(by) && !b.disabled);
    (same ?? [...buttons].find((b) => !b.disabled))?.focus();
  }

  // ---- Split point: drag the cut line on the thumbnail, or use the slider. ----
  let cutting = $state<number | null>(null); // PDF page index whose cut is being dragged

  function startCut(ev: PointerEvent, index: number) {
    if (ev.button !== 0) return;
    ev.preventDefault();
    (ev.currentTarget as HTMLElement).setPointerCapture(ev.pointerId);
    cutting = index;
  }

  function cutMove(ev: PointerEvent, index: number) {
    if (cutting !== index) return;
    const thumb = (ev.currentTarget as HTMLElement).closest(".thumb");
    if (!thumb) return;
    const r = thumb.getBoundingClientRect();
    // Snap to half a percent, like the slider.
    session.setSplitAt(index, Math.round(((ev.clientX - r.left) / r.width) * 200) / 200);
  }
</script>

<svelte:window onkeydown={(ev) => ev.key === "Escape" && (drag = null)} />

<Panel tag="main" class="canvas">
  {#if session.book}
    {@const book = session.book}
    <div class="title-row">
      <h1 class="grow">pages &amp; spreads</h1>
      {#if session.reordered}
        <button class="pill" onclick={() => session.resetOrder()}>↺ pdf order</button>
      {/if}
      <button class="pill" onclick={() => session.setAllSpreads(true)}>✂ split every spread</button>
      <button class="pill" onclick={() => session.setAllSpreads(false)}>keep all whole</button>
    </div>
    <p class="soft">
      {session.spreadCount} of {book.pages.length} pdf pages look like two-page spreads. Click a spread to keep it
      whole or split it, and drag the scissors to move the cut. Drag a page by its <span aria-hidden="true">⠿</span> handle,
      or use the arrows, to change the order.
    </p>

    <div class="grid" class:reordering={drag !== null}>
      {#each session.entries.slice(0, shown) as e (e.index)}
        {@const page = book.pages[e.index]}
        {@const w = (THUMB_HEIGHT * page.width) / page.height}
        {@const n = session.entries.length}
        <div
          class="card"
          class:whole={e.spread && !e.split}
          class:single={!e.spread}
          class:lifted={drag?.from === e.position}
          class:drop-before={drag && drag.over === e.position && !drag.after && dropTarget(drag) !== drag.from}
          class:drop-after={drag && drag.over === e.position && drag.after && dropTarget(drag) !== drag.from}
          data-position={e.position}
          animate:flip={{ duration: reducedMotion() || drag ? 0 : 200 }}
        >
          <div class="order">
            <button
              class="nudge"
              aria-label="Move pdf page {e.index + 1} earlier"
              data-move-index={e.index}
              data-dir="-1"
              disabled={e.position === 0}
              onclick={() => step(e, -1)}>‹</button
            >
            <span
              class="grip"
              aria-hidden="true"
              title="drag to reorder"
              onpointerdown={(ev) => startDrag(ev, e.position)}
              onpointermove={dragMove}
              onpointerup={endDrag}
              onpointercancel={() => (drag = null)}>⠿</span
            >
            <button
              class="nudge"
              aria-label="Move pdf page {e.index + 1} later"
              data-move-index={e.index}
              data-dir="1"
              disabled={e.position === n - 1}
              onclick={() => step(e, 1)}>›</button
            >
          </div>

          <div class="thumb" style:width="{w}px">
            {#if e.spread}
              <button
                class="face"
                aria-pressed={e.split}
                aria-label="Split pdf page {e.index + 1} into two pages"
                onclick={() => session.toggle(e.index)}
              >
                <img src={thumbUrl(book.docId, e.index, THUMB_HEIGHT * dpr)} alt="" loading="lazy" />
              </button>
              {#if e.split}
                <span
                  class="cut"
                  class:active={cutting === e.index}
                  style:left="{e.splitAt * 100}%"
                  aria-hidden="true"
                  title="drag to move the cut"
                  in:snip
                  onpointerdown={(ev) => startCut(ev, e.index)}
                  onpointermove={(ev) => cutMove(ev, e.index)}
                  onpointerup={() => (cutting = null)}
                  onpointercancel={() => (cutting = null)}
                >
                  <span class="snip">✂</span>
                </span>
              {/if}
            {:else}
              <img src={thumbUrl(book.docId, e.index, THUMB_HEIGHT * dpr)} alt="" loading="lazy" />
            {/if}
          </div>

          <span class="hand label">{label(e)}</span>
          <span class="soft small">{note(e)}</span>

          {#if e.split}
            <div class="cut-at">
              <label class="small" for="cut-{e.index}">cut at <b>{percent(e.splitAt)}</b></label>
              <input
                id="cut-{e.index}"
                type="range"
                min={MIN_SPLIT * 100}
                max={MAX_SPLIT * 100}
                step="0.5"
                value={e.splitAt * 100}
                aria-valuetext="{percent(e.splitAt)} of the width"
                oninput={(ev) => session.setSplitAt(e.index, Number(ev.currentTarget.value) / 100)}
              />
              {#if e.splitAt !== MIDDLE}
                <button class="link small" onclick={() => session.setSplitAt(e.index, MIDDLE)}>middle</button>
              {/if}
            </div>
          {/if}
        </div>
      {/each}
    </div>
    <p class="sr-only" aria-live="polite">{announcement}</p>
  {:else}
    <h1>pages &amp; spreads</h1>
    <p class="soft">No book open yet.</p>
    <div><button class="pill primary" onclick={onimport}>open a pdf</button></div>
  {/if}
</Panel>

<Panel tag="aside" label="Page summary" class="settings">
  <span class="panel-title">the book</span>
  {#if session.book}
    <div class="facts">
      <div><span>pdf pages</span><b>{session.book.pages.length}</b></div>
      <div><span>spreads split</span><b>{session.splits.filter(Boolean).length} of {session.spreadCount}</b></div>
      <div><span>cuts moved off the middle</span><b>{session.movedCuts}</b></div>
      <div><span>order</span><b>{session.reordered ? "rearranged" : "as in the pdf"}</b></div>
      <div><span>book pages</span><b>{session.pageCount}</b></div>
    </div>
    <div class="note">
      Splitting crops each part of the page, so text and art stay sharp. Pages wider than they are tall are treated
      as spreads. Move a cut when the gutter isn't in the middle; the export crops at the same place.
    </div>
  {:else}
    <p class="soft">Open a PDF to see its pages here.</p>
  {/if}
</Panel>

<style>
  .grow { flex: 1 1 auto; }
  .grid {
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(180px, 1fr));
    gap: 14px;
  }
  .grid.reordering { cursor: grabbing; user-select: none; }
  .card {
    position: relative;
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: 8px;
    padding: 8px 8px 10px;
    border-radius: 16px;
    border: 2px solid var(--line);
    background: var(--panel);
  }
  .card.whole { background: var(--chip); border-color: var(--soft); }
  .card.single { border-color: transparent; }
  .card.lifted { opacity: 0.45; }
  /* Where a dragged page will land: a pink bar in the gap beside the card. */
  .card.drop-before::before,
  .card.drop-after::after {
    content: "";
    position: absolute;
    top: 6px;
    bottom: 6px;
    width: 4px;
    border-radius: 2px;
    background: var(--pink);
  }
  .card.drop-before::before { left: -9px; }
  .card.drop-after::after { right: -9px; }

  .order { display: flex; align-items: center; justify-content: space-between; align-self: stretch; }
  .nudge {
    width: 32px;
    height: 32px;
    border-radius: 50%;
    border: 2px solid var(--line);
    background: var(--chip);
    font-size: 20px;
    font-weight: 800;
    line-height: 1;
  }
  .nudge:disabled { opacity: 0.3; cursor: default; }
  .grip {
    flex: 1;
    align-self: stretch;
    display: grid;
    place-items: center;
    color: var(--soft);
    font-size: 18px;
    cursor: grab;
    touch-action: none;
  }
  .reordering .grip { cursor: grabbing; }

  .thumb {
    position: relative;
    height: 120px;
    margin-top: 8px;
    max-width: 100%;
    border: 2px solid #2e1f3d;
    border-radius: 6px;
    background: var(--paper);
  }
  .thumb img { display: block; width: 100%; height: 100%; object-fit: contain; border-radius: 4px; }
  .face { display: block; width: 100%; height: 100%; padding: 0; border: 0; background: none; border-radius: 4px; }
  /* The cut: a wide invisible grab area with a dashed line down its middle. */
  .cut {
    position: absolute;
    top: -8px;
    bottom: -8px;
    width: 18px;
    transform: translateX(-50%);
    cursor: ew-resize;
    touch-action: none;
  }
  .cut::before { content: ""; position: absolute; left: calc(50% - 1px); top: 0; bottom: 0; border-left: 2.5px dashed var(--pink); }
  .snip {
    position: absolute;
    left: calc(50% - 13px);
    top: -6px;
    width: 26px;
    height: 26px;
    border-radius: 50%;
    background: var(--pink);
    border: 2px solid #2e1f3d;
    display: grid;
    place-items: center;
    font-size: 13px;
    color: #2e1f3d;
  }
  .cut.active .snip, .cut:hover .snip { transform: scale(1.12); }
  .label { font-size: 20px; }

  .cut-at { display: flex; flex-wrap: wrap; align-items: center; justify-content: center; gap: 2px 8px; width: 100%; }
  .cut-at input { flex: 1 1 100%; min-width: 0; }
  .link { padding: 0; border: 0; background: none; color: var(--soft); text-decoration: underline; font-weight: 700; }

  .sr-only {
    position: absolute;
    width: 1px;
    height: 1px;
    margin: -1px;
    overflow: hidden;
    clip: rect(0 0 0 0);
    white-space: nowrap;
  }
</style>
