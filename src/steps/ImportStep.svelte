<script lang="ts">
  import Panel from "../lib/Panel.svelte";
  import Doodle from "../lib/Doodle.svelte";
  import { pickPdf } from "../lib/core";
  import { session } from "../lib/session.svelte";

  let { onnext }: { onnext: () => void } = $props();

  async function browse() {
    const path = await pickPdf();
    if (path) await session.open(path);
  }

  // Size of a single book page, from the first non-spread page (or half a spread).
  const pageSize = $derived.by(() => {
    const pages = session.book?.pages ?? [];
    const single = pages.find((p) => !p.spread);
    const p = single ?? (pages[0] ? { width: pages[0].width / 2, height: pages[0].height } : null);
    if (!p) return null;
    const inch = (pt: number) => (pt / 72).toFixed(2).replace(/\.?0+$/, "");
    return `${inch(p.width)} × ${inch(p.height)} in`;
  });
</script>

<Panel tag="main" class="canvas">
  <h1>bring in a tome</h1>

  <button class="drop" class:over={session.dragging} onclick={browse} disabled={session.loading}>
    <Doodle name="book" size={90} />
    {#if session.loading}
      <span class="hand big">opening…</span>
    {:else}
      <span class="hand big">drop a pdf here</span>
      <span class="soft">or click to browse</span>
    {/if}
  </button>

  {#if session.error}
    <p class="notice">Couldn't open that PDF: {session.error}</p>
  {/if}
</Panel>

<Panel tag="aside" label="What we found" class="settings">
  <span class="panel-title">what we found</span>
  {#if session.book}
    <div class="facts">
      <div><span>file</span><b class="name">{session.book.name}</b></div>
      <div><span>pdf pages</span><b>{session.book.pages.length}</b></div>
      <div><span>two-page spreads</span><b>{session.spreadCount}</b></div>
      <div><span>single pages</span><b>{session.book.pages.length - session.spreadCount}</b></div>
      <div><span>book page size</span><b>{pageSize}</b></div>
      <div><span>book pages</span><b>{session.pageCount}</b></div>
    </div>
    <button class="pill primary" onclick={onnext}>looks right → pages</button>
  {:else}
    <p class="soft">Open a PDF and Tomecraft will check which pages are two-page spreads.</p>
  {/if}
</Panel>

<style>
  .drop {
    min-height: 300px;
    border: 3px dashed var(--line);
    border-radius: 22px;
    background: var(--chip);
    display: flex;
    flex-direction: column;
    align-items: center;
    justify-content: center;
    gap: 10px;
  }
  .drop.over { background: var(--selected); border-color: var(--pink); }
  .drop:disabled { cursor: progress; }
  .big { font-size: 30px; }
  .name { overflow-wrap: anywhere; text-align: right; }
</style>
