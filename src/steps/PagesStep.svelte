<script lang="ts">
  import Panel from "../lib/Panel.svelte";
  import { thumbUrl } from "../lib/core";
  import { session, type PageEntry } from "../lib/session.svelte";

  let { onimport }: { onimport: () => void } = $props();

  // Thumbnails are drawn 120 px tall; ask for 2x so they're crisp on HiDPI screens.
  const THUMB_HEIGHT = 120;
  const dpr = typeof window === "undefined" ? 1 : Math.min(window.devicePixelRatio || 1, 3);

  const label = (e: PageEntry) =>
    e.pageCount === 2 ? `p. ${e.firstPage} · ${e.firstPage + 1}` : `p. ${e.firstPage}`;
  const note = (e: PageEntry) =>
    !e.spread ? `pdf page ${e.index + 1}` : e.split ? `pdf page ${e.index + 1} · split` : "spread kept whole";
</script>

<Panel tag="main" class="canvas">
  {#if session.book}
    {@const book = session.book}
    <div class="title-row">
      <h1 class="grow">pages &amp; spreads</h1>
      <button class="pill" onclick={() => session.setAllSpreads(true)}>✂ split every spread</button>
      <button class="pill" onclick={() => session.setAllSpreads(false)}>keep all whole</button>
    </div>
    <p class="soft">
      {session.spreadCount} of {book.pages.length} pdf pages look like two-page spreads. Click a spread to keep it
      whole or split it.
    </p>

    <div class="grid">
      {#each session.entries as e (e.index)}
        {@const page = book.pages[e.index]}
        {@const w = (THUMB_HEIGHT * page.width) / page.height}
        {#if e.spread}
          <button class="card" class:whole={!e.split} aria-pressed={e.split} onclick={() => session.toggle(e.index)}>
            <span class="thumb" style:width="{w}px">
              <img src={thumbUrl(book.docId, e.index, THUMB_HEIGHT * dpr)} alt="" loading="lazy" />
              {#if e.split}
                <span class="cut" aria-hidden="true"></span>
                <span class="snip" aria-hidden="true">✂</span>
              {/if}
            </span>
            <span class="hand label">{label(e)}</span>
            <span class="soft small">{note(e)}</span>
          </button>
        {:else}
          <div class="card single">
            <span class="thumb" style:width="{w}px">
              <img src={thumbUrl(book.docId, e.index, THUMB_HEIGHT * dpr)} alt="" loading="lazy" />
            </span>
            <span class="hand label">{label(e)}</span>
            <span class="soft small">{note(e)}</span>
          </div>
        {/if}
      {/each}
    </div>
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
      <div><span>book pages</span><b>{session.pageCount}</b></div>
    </div>
    <div class="note">
      Splitting crops each half of the page, so text and art stay sharp. Pages wider than they are tall are treated
      as spreads.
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
  .card {
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: 8px;
    padding: 14px 8px 10px;
    border-radius: 16px;
    border: 2px solid var(--line);
    background: var(--panel);
  }
  .card.whole { background: var(--chip); border-color: var(--soft); }
  .card.single { border-color: transparent; }
  .thumb {
    position: relative;
    height: 120px;
    max-width: 100%;
    border: 2px solid #2e1f3d;
    border-radius: 6px;
    overflow: visible;
    background: var(--paper);
  }
  .thumb img { display: block; width: 100%; height: 100%; object-fit: contain; border-radius: 4px; }
  .cut { position: absolute; left: 50%; top: -8px; bottom: -8px; border-left: 2.5px dashed var(--pink); }
  .snip {
    position: absolute;
    left: calc(50% - 13px);
    top: -14px;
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
  .label { font-size: 20px; }
</style>
