<script lang="ts">
  import Panel from "../lib/Panel.svelte";
  import Doodle from "../lib/Doodle.svelte";
  import { planSignatures, slotLabel, type DuplexFlip, type Plan } from "../lib/core";
  import { session } from "../lib/session.svelte";

  // Used only when no book is open, to try the maths with any page count.
  let manualPages = $state(126);
  let sheets = $state(4);
  let flip = $state<DuplexFlip>("shortEdge");
  let keepLastPageLast = $state(true);
  let sigIndex = $state(0);
  let sheetIndex = $state(0);

  let plan = $state<Plan | null>(null);
  let error = $state<string | null>(null);

  const pages = $derived(session.book ? session.pageCount : Math.max(1, Math.floor(manualPages || 1)));

  $effect(() => {
    planSignatures(pages, { sheetsPerSignature: sheets, keepLastPageLast, flip })
      .then((p) => {
        plan = p;
        error = null;
        sigIndex = Math.min(sigIndex, p.signatures.length - 1);
        sheetIndex = Math.min(sheetIndex, sheets - 1);
      })
      .catch((e) => (error = String(e)));
  });

  const sig = $derived(plan?.signatures[sigIndex]);
  const sheet = $derived(sig?.sheets[sheetIndex]);
  const perSig = $derived(sheets * 4);
  const range = (i: number) => `${i * perSig + 1}–${Math.min((i + 1) * perSig, plan?.pageCount ?? 0)}`;
</script>

<Panel tag="main" class="canvas">
  {#if error}
    <p class="notice">Couldn't plan signatures: {error}</p>
  {/if}

  {#if plan && sig && sheet}
    <div class="title-row">
      <h1>signature {sigIndex + 1}, sheet {sheetIndex + 1}</h1>
      <span class="soft">pages {range(sigIndex)} · fold in half, nest {sheets} sheets</span>
    </div>

    <div class="sides">
      <div class="side">
        <span class="hand side-label">front</span>
        <div class="paper">
          <span class="hand">{slotLabel(sheet.front[0])}</span>
          <span class="hand">{slotLabel(sheet.front[1])}</span>
        </div>
      </div>
      <div class="side">
        <span class="hand side-label">back {plan.rotateBacks ? "(printed upside down)" : ""}</span>
        <div class="paper" class:rotated={plan.rotateBacks}>
          <span class="hand">{slotLabel(sheet.back[0])}</span>
          <span class="hand">{slotLabel(sheet.back[1])}</span>
        </div>
      </div>
    </div>

    <span class="section">sheets in this signature</span>
    <div class="row">
      {#each sig.sheets as sh, k}
        <button class="tile" aria-pressed={k === sheetIndex} onclick={() => (sheetIndex = k)}>
          sheet {k + 1} · {slotLabel(sh.front[0])}|{slotLabel(sh.front[1])} / {slotLabel(sh.back[0])}|{slotLabel(sh.back[1])}
        </button>
      {/each}
    </div>

    <span class="section">all signatures · {plan.signatures.length}</span>
    <div class="sig-grid">
      {#each plan.signatures as _, g}
        <button class="sig" aria-pressed={g === sigIndex} onclick={() => { sigIndex = g; sheetIndex = 0; }}>
          <Doodle name="book" size={30} />
          <span class="hand">sig {g + 1}</span>
          <span class="soft small">p. {range(g)}</span>
        </button>
      {/each}
    </div>
  {/if}
</Panel>

<Panel tag="aside" label="Fold settings" class="settings">
  <span class="panel-title">fold settings</span>

  {#if session.book}
    <div class="facts">
      <div><span>book pages</span><b>{session.pageCount}</b></div>
    </div>
  {:else}
    <label class="field">
      book pages <span class="soft small">(no book open, try any count)</span>
      <input type="number" min="1" max="2000" bind:value={manualPages} />
    </label>
  {/if}

  <div class="field">
    sheets per signature
    <div class="stepper">
      <button aria-label="Fewer sheets" onclick={() => (sheets = Math.max(1, sheets - 1))}>−</button>
      <span class="hand count">{sheets}</span>
      <button aria-label="More sheets" onclick={() => (sheets = Math.min(12, sheets + 1))}>+</button>
      <span class="soft small">= {perSig} pages each</span>
    </div>
  </div>

  <div class="field">
    duplex flip
    <div class="row">
      <button class="chip" aria-pressed={flip === "shortEdge"} onclick={() => (flip = "shortEdge")}>short edge</button>
      <button class="chip" aria-pressed={flip === "longEdge"} onclick={() => (flip = "longEdge")}>long edge</button>
    </div>
  </div>

  <label class="check">
    <input type="checkbox" bind:checked={keepLastPageLast} />
    last page on the back cover
  </label>

  {#if plan}
    <div class="note">
      {plan.signatures.length} signatures, {plan.signatures.length * sheets} sheets.
      {#if plan.blanks > 0}
        {plan.blanks} blank page{plan.blanks === 1 ? "" : "s"} added
        {keepLastPageLast ? "before the back cover" : "at the end"}.
      {/if}
    </div>
  {/if}
</Panel>

<style>
  .sides { display: grid; grid-template-columns: repeat(2, minmax(0, 1fr)); gap: 18px; }
  .side { display: flex; flex-direction: column; gap: 8px; }
  .side-label { font-size: 21px; }
  .paper { display: flex; aspect-ratio: 11 / 8.5; border: 2.5px solid #2e1f3d; border-radius: 10px; overflow: hidden; background: var(--paper); color: var(--paper-ink); }
  .paper span { flex: 1; display: grid; place-items: center; font-size: 54px; }
  .paper span:first-child { border-right: 2px dashed var(--pink); }
  .paper.rotated { transform: rotate(180deg); }
  @media (prefers-reduced-motion: no-preference) { .paper { transition: transform 300ms ease; } }

  .tile { min-height: 44px; padding: 4px 14px; border-radius: 12px; border: 2px solid transparent; background: var(--chip); font-size: 13px; font-weight: 700; }
  .tile[aria-pressed="true"] { background: var(--selected); border-color: var(--line); }
  .sig-grid { display: grid; grid-template-columns: repeat(auto-fill, minmax(110px, 1fr)); gap: 10px; }
  .sig { display: flex; flex-direction: column; align-items: center; gap: 2px; padding: 10px 6px; border-radius: 16px; border: 2px solid var(--soft); background: var(--panel); }
  .sig .hand { font-size: 20px; }
  .sig[aria-pressed="true"] { background: var(--selected); border-color: var(--line); }

  .stepper { display: flex; align-items: center; gap: 10px; }
  .stepper button { width: 44px; height: 44px; border-radius: 50%; border: 2px solid var(--line); background: var(--chip); font-size: 22px; font-weight: 800; }
  .count { font-size: 34px; min-width: 34px; text-align: center; }
</style>
