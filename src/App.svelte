<script lang="ts">
  import { onMount } from "svelte";
  import { getCurrentWebview } from "@tauri-apps/api/webview";
  import Panel from "./lib/Panel.svelte";
  import About from "./lib/About.svelte";
  import Backdrop from "./lib/Backdrop.svelte";
  import ClickSparks from "./lib/ClickSparks.svelte";
  import Doodle, { type DoodleName } from "./lib/Doodle.svelte";
  import { inApp, startupFile } from "./lib/core";
  import { turnPage } from "./lib/motion";
  import { session } from "./lib/session.svelte";
  import ImportStep from "./steps/ImportStep.svelte";
  import PagesStep from "./steps/PagesStep.svelte";
  import SignaturesStep from "./steps/SignaturesStep.svelte";
  import ExportStep from "./steps/ExportStep.svelte";

  type Step = "import" | "pages" | "signatures" | "export";
  const steps: { id: Step; label: string; hint: string; icon: DoodleName }[] = [
    { id: "import", label: "import", hint: "pdf in", icon: "import" },
    { id: "pages", label: "pages", hint: "split & order", icon: "scissors" },
    { id: "signatures", label: "signatures", hint: "fold & order sheets", icon: "stack" },
    { id: "export", label: "export", hint: "print-ready pdf", icon: "printer" },
  ];

  let step = $state<Step>("import");
  let dark = $state(false);
  let aboutOpen = $state(false);
  let stage: HTMLElement;

  const place = $derived(steps.findIndex((s) => s.id === step));
  let forward = true; // which way the page turns

  function go(to: Step) {
    if (to === step) return;
    forward = steps.findIndex((s) => s.id === to) > place;
    step = to;
    // Coming from far down a long step, start the next one at its top.
    if (stage.getBoundingClientRect().top < 0) stage.scrollIntoView();
  }

  // Before other effects, so the backdrop reads the new theme's colours.
  $effect.pre(() => {
    document.documentElement.dataset.theme = dark ? "dark" : "light";
  });

  // Dropping a PDF anywhere on the window opens it.
  onMount(() => {
    if (!inApp) return;
    startupFile().then(async (path) => {
      if (path && (await session.open(path))) go("pages");
    });
    const unlisten = getCurrentWebview().onDragDropEvent(async (event) => {
      const e = event.payload;
      if (e.type === "enter" || e.type === "over") {
        session.dragging = true;
      } else if (e.type === "leave") {
        session.dragging = false;
      } else if (e.type === "drop") {
        session.dragging = false;
        const pdf = e.paths.find((p) => p.toLowerCase().endsWith(".pdf"));
        if (pdf) {
          go("import");
          await session.open(pdf);
        }
      }
    });
    return () => void unlisten.then((f) => f());
  });
</script>

<Backdrop {dark} />
<ClickSparks />

<div class="app">
  <header>
    <div class="brand">
      <Doodle name="book" size={40} />
      <span class="hand logo">tomecraft</span>
    </div>
    <div class="file">
      {#if session.book}
        <b>{session.book.name}</b>
        <span class="soft">{session.book.pages.length} pdf pages → {session.pageCount} book pages</span>
      {:else}
        <b>no book yet</b>
      {/if}
    </div>
    <div class="spacer"></div>
    <div class="theme" role="group" aria-label="Theme">
      <button aria-label="Light theme" aria-pressed={!dark} onclick={() => (dark = false)}>
        <Doodle name="sun" size={20} />
      </button>
      <button aria-label="Dark theme" aria-pressed={dark} onclick={() => (dark = true)}>
        <Doodle name="moon" size={20} />
      </button>
    </div>
    <button class="about" aria-label="About Tomecraft" title="About Tomecraft" onclick={() => (aboutOpen = true)}>
      <Doodle name="info" size={22} />
    </button>
    <button class="pill primary" onclick={() => go("export")}>make booklet ✦</button>
  </header>

  <About bind:open={aboutOpen} />

  {#if !inApp}
    <p class="notice">The PDF work runs in Rust, so open this with <code>cargo tauri dev</code> rather than a plain browser.</p>
  {/if}

  <div class="workspace">
    <Panel tag="nav" label="Steps" class="steps">
      <span class="hand kicker">the steps</span>
      <div class="step-list" style:--count={steps.length} style:--place={place}>
        <div class="marker" aria-hidden="true"></div>
        {#each steps as s (s.id)}
          <button class="step" aria-current={step === s.id ? "step" : undefined} onclick={() => go(s.id)}>
            <Doodle name={s.icon} />
            <span class="step-text">
              <span class="hand step-label">{s.label}</span>
              <span class="step-hint">{s.hint}</span>
            </span>
          </button>
        {/each}
      </div>
      <p class="tip">
        <span class="hand">tip</span>
        Pages stay vector: splitting crops, it never turns your book into pictures.
      </p>
    </Panel>

    <!-- Steps share one grid cell, so the old and new one overlap while the page turns. -->
    <div class="stage" bind:this={stage}>
      {#key step}
        <div class="view" in:turnPage={() => forward} out:turnPage={() => forward}>
          {#if step === "import"}
            <ImportStep onnext={() => go("pages")} />
          {:else if step === "pages"}
            <PagesStep onimport={() => go("import")} />
          {:else if step === "signatures"}
            <SignaturesStep />
          {:else}
            <ExportStep onimport={() => go("import")} />
          {/if}
        </div>
      {/key}
    </div>
  </div>
</div>

<style>
  .app { position: relative; z-index: 1; padding: 22px 28px 32px; display: flex; flex-direction: column; gap: 20px; }

  header { display: flex; flex-wrap: wrap; align-items: center; gap: 16px; }
  .brand { display: flex; align-items: center; gap: 10px; }
  .logo { font-size: 38px; }
  .file { display: flex; gap: 8px; align-items: baseline; background: var(--panel); border: 2px solid var(--line); border-radius: 999px; padding: 6px 14px; font-size: 14px; min-width: 0; }
  .file b { overflow: hidden; text-overflow: ellipsis; white-space: nowrap; max-width: 320px; }
  .spacer { flex: 1; }
  .theme { display: flex; gap: 4px; background: var(--panel); border: 2px solid var(--line); border-radius: 999px; padding: 4px; }
  .theme button { width: 40px; height: 36px; border-radius: 999px; border: 0; background: transparent; display: grid; place-items: center; }
  .theme button[aria-pressed="true"] { background: var(--pink); color: #2e1f3d; }
  .about { width: 48px; height: 48px; border-radius: 999px; border: 2px solid var(--line); background: var(--panel); display: grid; place-items: center; }

  .kicker { font-size: 20px; color: var(--soft); padding: 0 10px 4px; }
  .step-list { --gap: 6px; position: relative; display: grid; grid-auto-rows: 1fr; gap: var(--gap); }
  /* The highlight behind the current step. It slides to the next one. */
  .marker {
    position: absolute;
    inset: 0 0 auto;
    height: calc((100% - var(--gap) * (var(--count) - 1)) / var(--count));
    transform: translateY(calc((100% + var(--gap)) * var(--place)));
    border-radius: 16px 14px 17px 14px / 14px 17px 14px 16px;
    border: 2px solid var(--line);
    background: var(--selected);
  }
  .step { position: relative; display: flex; align-items: center; gap: 12px; text-align: left; padding: 10px 12px; min-height: 56px; border-radius: 16px; border: 2px solid transparent; background: transparent; }
  .step-text { display: flex; flex-direction: column; }
  .step-label { font-size: 22px; }
  .step-hint { font-size: 12px; color: var(--soft); }
  @media (prefers-reduced-motion: no-preference) {
    .marker { transition: transform 420ms cubic-bezier(0.34, 1.4, 0.5, 1); }
  }
  .tip { margin: 10px 8px 2px; padding: 12px; border-radius: 14px; background: var(--chip); font-size: 13px; line-height: 1.45; }
  .tip .hand { display: block; font-size: 19px; }
</style>
