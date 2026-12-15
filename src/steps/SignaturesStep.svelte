<script lang="ts">
  import Panel from "../lib/Panel.svelte";
  import Doodle from "../lib/Doodle.svelte";
  import TestSheet from "../lib/TestSheet.svelte";
  import { planSignatures, slotLabel, type Plan } from "../lib/core";
  import { session, settings } from "../lib/session.svelte";

  // Used only when no book is open, to try the maths with any page count.
  let manualPages = $state(126);
  let sigIndex = $state(0);
  let sheetIndex = $state(0);

  let plan = $state<Plan | null>(null);
  let error = $state<string | null>(null);

  const pages = $derived(session.book ? session.pageCount : Math.max(1, Math.floor(manualPages || 1)));

  $effect(() => {
    planSignatures(pages, settings.imposition)
      .then((p) => {
        plan = p;
        error = null;
        sigIndex = Math.min(sigIndex, p.signatures.length - 1);
        sheetIndex = Math.min(sheetIndex, settings.sheets - 1);
      })
      .catch((e) => (error = String(e)));
  });

  const sig = $derived(plan?.signatures[sigIndex]);
  const sheet = $derived(sig?.sheets[sheetIndex]);
  const perSig = $derived(settings.sheets * 4);
  const range = (i: number) => `${i * perSig + 1}–${Math.min((i + 1) * perSig, plan?.pageCount ?? 0)}`;
</script>

<Panel tag="main" class="canvas">
  {#if error}
    <p class="notice">Couldn't plan signatures: {error}</p>
  {/if}

  {#if plan && sig && sheet}
    <div class="title-row">
      <h1>signature {sigIndex + 1}, sheet {sheetIndex + 1}</h1>
      <span class="soft">pages {range(sigIndex)} · fold in half, nest {settings.sheets} sheets</span>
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

    {#if settings.oneSideAtATime}
      <TestSheet />
    {/if}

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
      <button aria-label="Fewer sheets" onclick={() => (settings.sheets = Math.max(1, settings.sheets - 1))}>−</button>
      {#key settings.sheets}<span class="hand count">{settings.sheets}</span>{/key}
      <button aria-label="More sheets" onclick={() => (settings.sheets = Math.min(12, settings.sheets + 1))}>+</button>
      <span class="soft small">= {perSig} pages each</span>
    </div>
  </div>

  <div class="field">
    your printer
    <div class="row">
      <button class="chip" aria-pressed={settings.printing === "bothSides"} onclick={() => (settings.printing = "bothSides")}>
        prints both sides
      </button>
      <button
        class="chip"
        aria-pressed={settings.printing === "oneSideAtATime"}
        onclick={() => (settings.printing = "oneSideAtATime")}
      >
        one side at a time
      </button>
    </div>
  </div>

  {#if settings.oneSideAtATime}
    <div class="field">
      backs
      <label class="check">
        <input type="checkbox" bind:checked={settings.reverseBacks} />
        reverse the order of the backs
      </label>
      <label class="check">
        <input type="checkbox" bind:checked={settings.rotateBacks} />
        turn the backs upside down
      </label>
    </div>
    <div class="note">
      You print every front, turn the stack over by hand and print every back, so each signature gets a fronts PDF and
      a backs PDF. The starting settings suit printers that take paper at the back and put pages out face up, like
      many inkjets. The test sheet finds the right ones for yours.
    </div>
  {:else}
    <div class="field">
      duplex flip
      <div class="row">
        <button class="chip" aria-pressed={settings.flip === "shortEdge"} onclick={() => (settings.flip = "shortEdge")}>short edge</button>
        <button class="chip" aria-pressed={settings.flip === "longEdge"} onclick={() => (settings.flip = "longEdge")}>long edge</button>
      </div>
    </div>
  {/if}

  <label class="check">
    <input type="checkbox" bind:checked={settings.keepLastPageLast} />
    last page on the back cover
  </label>

  {#if plan}
    <div class="note">
      {plan.signatures.length} signatures, {plan.signatures.length * settings.sheets} sheets.
      {#if plan.blanks > 0}
        {plan.blanks} blank page{plan.blanks === 1 ? "" : "s"} added
        {settings.keepLastPageLast ? "before the back cover" : "at the end"}.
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
  @media (prefers-reduced-motion: no-preference) {
    .count { animation: pop 260ms cubic-bezier(0.34, 1.56, 0.64, 1); }
  }
  @keyframes pop { from { transform: scale(0.6) rotate(-8deg); } }
</style>
