<script lang="ts">
  import Panel from "./lib/Panel.svelte";
  import Doodle, { type DoodleName } from "./lib/Doodle.svelte";
  import { inApp, planSignatures, slotLabel, type DuplexFlip, type Plan } from "./lib/core";

  type Step = "import" | "pages" | "signatures" | "export";
  const steps: { id: Step; label: string; hint: string; icon: DoodleName }[] = [
    { id: "import", label: "import", hint: "pdf in", icon: "import" },
    { id: "pages", label: "pages", hint: "split spreads, reorder", icon: "scissors" },
    { id: "signatures", label: "signatures", hint: "fold & order sheets", icon: "stack" },
    { id: "export", label: "export", hint: "print-ready pdf", icon: "printer" },
  ];

  let step = $state<Step>("signatures");
  let dark = $state(false);

  // Signature settings. Page count is typed in until PDF import exists.
  let pages = $state(126);
  let sheets = $state(4);
  let flip = $state<DuplexFlip>("shortEdge");
  let keepLastPageLast = $state(true);
  let sigIndex = $state(0);
  let sheetIndex = $state(0);

  let plan = $state<Plan | null>(null);
  let error = $state<string | null>(null);

  $effect(() => {
    document.documentElement.dataset.theme = dark ? "dark" : "light";
  });

  $effect(() => {
    if (!inApp) return;
    const n = Math.max(1, Math.floor(pages || 1));
    planSignatures(n, { sheetsPerSignature: sheets, keepLastPageLast, flip })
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
  const range = (i: number) =>
    `${i * perSig + 1}–${Math.min((i + 1) * perSig, plan?.pageCount ?? 0)}`;
</script>

<svg width="0" height="0" style="position:absolute" aria-hidden="true">
  <defs>
    <filter id="grain">
      <feTurbulence type="fractalNoise" baseFrequency="0.9" numOctaves="2" stitchTiles="stitch" />
      <feColorMatrix type="saturate" values="0" />
    </filter>
  </defs>
</svg>

<div class="backdrop" aria-hidden="true">
  <div class="blob b1"></div>
  <div class="blob b2"></div>
  <div class="blob b3"></div>
  <svg class="grain"><rect width="100%" height="100%" filter="url(#grain)" /></svg>
</div>

<div class="app">
  <header>
    <div class="brand">
      <Doodle name="book" size={40} />
      <span class="hand logo">tomecraft</span>
    </div>
    <div class="file">no book yet · {pages} pages</div>
    <div class="spacer"></div>
    <div class="theme" role="group" aria-label="Theme">
      <button aria-label="Light theme" aria-pressed={!dark} onclick={() => (dark = false)}>
        <Doodle name="sun" size={20} />
      </button>
      <button aria-label="Dark theme" aria-pressed={dark} onclick={() => (dark = true)}>
        <Doodle name="moon" size={20} />
      </button>
    </div>
    <button class="pill primary" onclick={() => (step = "export")}>make booklet ✦</button>
  </header>

  <div class="workspace">
    <Panel tag="nav" label="Steps" class="steps">
      <span class="hand kicker">the steps</span>
      {#each steps as s (s.id)}
        <button class="step" aria-current={step === s.id ? "step" : undefined} onclick={() => (step = s.id)}>
          <Doodle name={s.icon} />
          <span class="step-text">
            <span class="hand step-label">{s.label}</span>
            <span class="step-hint">{s.hint}</span>
          </span>
        </button>
      {/each}
      <p class="tip">
        <span class="hand">tip</span>
        Pages stay vector: splitting crops, it never turns your book into pictures.
      </p>
    </Panel>

    <Panel tag="main" class="canvas">
      {#if !inApp}
        <p class="notice">
          The page maths runs in Rust, so open this with <code>cargo tauri dev</code> rather than a plain browser.
        </p>
      {:else if error}
        <p class="notice">Couldn't plan signatures: {error}</p>
      {/if}

      {#if step === "signatures" && plan && sig && sheet}
        <div class="title-row">
          <h1 class="hand">signature {sigIndex + 1}, sheet {sheetIndex + 1}</h1>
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

        <span class="hand section">sheets in this signature</span>
        <div class="row">
          {#each sig.sheets as sh, k}
            <button class="tile" aria-pressed={k === sheetIndex} onclick={() => (sheetIndex = k)}>
              sheet {k + 1} · {slotLabel(sh.front[0])}|{slotLabel(sh.front[1])} / {slotLabel(sh.back[0])}|{slotLabel(sh.back[1])}
            </button>
          {/each}
        </div>

        <span class="hand section">all signatures · {plan.signatures.length}</span>
        <div class="sig-grid">
          {#each plan.signatures as _, g}
            <button class="sig" aria-pressed={g === sigIndex} onclick={() => { sigIndex = g; sheetIndex = 0; }}>
              <Doodle name="book" size={30} />
              <span class="hand">sig {g + 1}</span>
              <span class="soft small">p. {range(g)}</span>
            </button>
          {/each}
        </div>
      {:else if step !== "signatures"}
        <h1 class="hand">{step}</h1>
        <p class="soft">Not built yet. The signatures step is wired to the Rust core; this one comes next.</p>
      {/if}
    </Panel>

    <Panel tag="aside" label="Settings" class="settings">
      <span class="hand panel-title">fold settings</span>

      <label class="field">
        book pages
        <input type="number" min="1" max="2000" bind:value={pages} />
      </label>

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
  </div>
</div>

<style>
  .backdrop { position: fixed; inset: 0; overflow: hidden; z-index: 0; pointer-events: none; }
  .blob { position: absolute; background: var(--blob-1); }
  .b1 { width: 620px; height: 480px; left: -140px; top: 260px; border-radius: 58% 42% 55% 45%; }
  .b2 { width: 540px; height: 420px; right: -120px; top: -120px; border-radius: 45% 55% 40% 60%; background: var(--blob-2); }
  .b3 { width: 460px; height: 360px; right: 180px; bottom: -160px; border-radius: 50% 50% 38% 62%; }
  .grain { position: absolute; inset: 0; width: 100%; height: 100%; opacity: 0.16; mix-blend-mode: multiply; }

  .app { position: relative; z-index: 1; padding: 22px 28px 32px; display: flex; flex-direction: column; gap: 20px; }

  header { display: flex; flex-wrap: wrap; align-items: center; gap: 16px; }
  .brand { display: flex; align-items: center; gap: 10px; }
  .logo { font-size: 38px; }
  .file { background: var(--panel); border: 2px solid var(--line); border-radius: 999px; padding: 6px 14px; font-size: 14px; font-weight: 700; }
  .spacer { flex: 1; }
  .theme { display: flex; gap: 4px; background: var(--panel); border: 2px solid var(--line); border-radius: 999px; padding: 4px; }
  .theme button { width: 40px; height: 36px; border-radius: 999px; border: 0; background: transparent; display: grid; place-items: center; }
  .theme button[aria-pressed="true"] { background: var(--pink); color: #2e1f3d; }

  .workspace { display: flex; flex-wrap: wrap; gap: 20px; align-items: flex-start; }
  .workspace :global(.steps) { flex: 1 1 200px; max-width: 230px; padding: 16px 12px; gap: 6px; }
  .workspace :global(.canvas) { flex: 999 1 560px; min-width: 0; }
  .workspace :global(.settings) { flex: 1 1 270px; max-width: 320px; }

  .kicker { font-size: 20px; color: var(--soft); padding: 0 10px 4px; }
  .step { display: flex; align-items: center; gap: 12px; text-align: left; padding: 10px 12px; min-height: 56px; border-radius: 16px; border: 2px solid transparent; background: transparent; }
  .step[aria-current="step"] { background: var(--selected); border-color: var(--line); }
  .step-text { display: flex; flex-direction: column; }
  .step-label { font-size: 22px; }
  .step-hint { font-size: 12px; color: var(--soft); }
  .tip { margin: 10px 8px 2px; padding: 12px; border-radius: 14px; background: var(--chip); font-size: 13px; line-height: 1.45; }
  .tip .hand { display: block; font-size: 19px; }

  h1 { margin: 0; font-size: 36px; }
  .title-row { display: flex; flex-wrap: wrap; align-items: baseline; gap: 12px; }
  .soft { color: var(--soft); font-size: 14px; }
  .small { font-size: 12px; }
  .section { font-size: 22px; }
  .notice { margin: 0; padding: 12px 14px; border-radius: 14px; background: var(--pink-soft); color: #2e1f3d; font-size: 14px; }

  .sides { display: grid; grid-template-columns: repeat(2, minmax(0, 1fr)); gap: 18px; }
  .side { display: flex; flex-direction: column; gap: 8px; }
  .side-label { font-size: 21px; }
  .paper { display: flex; aspect-ratio: 11 / 8.5; border: 2.5px solid #2e1f3d; border-radius: 10px; overflow: hidden; background: var(--paper); color: var(--paper-ink); }
  .paper span { flex: 1; display: grid; place-items: center; font-size: 54px; }
  .paper span:first-child { border-right: 2px dashed var(--pink); }
  .paper.rotated { transform: rotate(180deg); }
  @media (prefers-reduced-motion: no-preference) { .paper { transition: transform 300ms ease; } }

  .row { display: flex; flex-wrap: wrap; gap: 8px; }
  .tile { min-height: 44px; padding: 4px 14px; border-radius: 12px; border: 2px solid transparent; background: var(--chip); font-size: 13px; font-weight: 700; }
  .tile[aria-pressed="true"] { background: var(--selected); border-color: var(--line); }
  .sig-grid { display: grid; grid-template-columns: repeat(auto-fill, minmax(110px, 1fr)); gap: 10px; }
  .sig { display: flex; flex-direction: column; align-items: center; gap: 2px; padding: 10px 6px; border-radius: 16px; border: 2px solid var(--soft); background: var(--panel); }
  .sig .hand { font-size: 20px; }
  .sig[aria-pressed="true"] { background: var(--selected); border-color: var(--line); }

  .panel-title { font-size: 26px; }
  .field { display: flex; flex-direction: column; gap: 8px; font-size: 14px; font-weight: 700; }
  .field input[type="number"] { min-height: 40px; padding: 0 12px; border-radius: 12px; border: 2px solid var(--line); background: var(--chip); font-weight: 500; }
  .stepper { display: flex; align-items: center; gap: 10px; }
  .stepper button { width: 44px; height: 44px; border-radius: 50%; border: 2px solid var(--line); background: var(--chip); font-size: 22px; font-weight: 800; }
  .count { font-size: 34px; min-width: 34px; text-align: center; }
  .check { display: flex; align-items: center; gap: 10px; font-size: 14px; font-weight: 700; }
  .check input { width: 20px; height: 20px; }
  .note { padding: 12px; border-radius: 14px; background: var(--chip); font-size: 13px; line-height: 1.45; }
</style>
