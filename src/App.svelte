<script lang="ts">
  import { onMount } from "svelte";
  import { getCurrentWebview } from "@tauri-apps/api/webview";
  import Panel from "./lib/Panel.svelte";
  import About from "./lib/About.svelte";
  import Doodle, { type DoodleName } from "./lib/Doodle.svelte";
  import { inApp, startupFile } from "./lib/core";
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

  $effect(() => {
    document.documentElement.dataset.theme = dark ? "dark" : "light";
  });

  // Dropping a PDF anywhere on the window opens it.
  onMount(() => {
    if (!inApp) return;
    startupFile().then(async (path) => {
      if (path && (await session.open(path))) step = "pages";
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
          step = "import";
          await session.open(pdf);
        }
      }
    });
    return () => void unlisten.then((f) => f());
  });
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
    <button class="pill primary" onclick={() => (step = "export")}>make booklet ✦</button>
  </header>

  <About bind:open={aboutOpen} />

  {#if !inApp}
    <p class="notice">The PDF work runs in Rust, so open this with <code>cargo tauri dev</code> rather than a plain browser.</p>
  {/if}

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

    {#if step === "import"}
      <ImportStep onnext={() => (step = "pages")} />
    {:else if step === "pages"}
      <PagesStep onimport={() => (step = "import")} />
    {:else if step === "signatures"}
      <SignaturesStep />
    {:else}
      <ExportStep onimport={() => (step = "import")} />
    {/if}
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
  .file { display: flex; gap: 8px; align-items: baseline; background: var(--panel); border: 2px solid var(--line); border-radius: 999px; padding: 6px 14px; font-size: 14px; min-width: 0; }
  .file b { overflow: hidden; text-overflow: ellipsis; white-space: nowrap; max-width: 320px; }
  .spacer { flex: 1; }
  .theme { display: flex; gap: 4px; background: var(--panel); border: 2px solid var(--line); border-radius: 999px; padding: 4px; }
  .theme button { width: 40px; height: 36px; border-radius: 999px; border: 0; background: transparent; display: grid; place-items: center; }
  .theme button[aria-pressed="true"] { background: var(--pink); color: #2e1f3d; }
  .about { width: 48px; height: 48px; border-radius: 999px; border: 2px solid var(--line); background: var(--panel); display: grid; place-items: center; }

  .kicker { font-size: 20px; color: var(--soft); padding: 0 10px 4px; }
  .step { display: flex; align-items: center; gap: 12px; text-align: left; padding: 10px 12px; min-height: 56px; border-radius: 16px; border: 2px solid transparent; background: transparent; }
  .step[aria-current="step"] { background: var(--selected); border-color: var(--line); }
  .step-text { display: flex; flex-direction: column; }
  .step-label { font-size: 22px; }
  .step-hint { font-size: 12px; color: var(--soft); }
  .tip { margin: 10px 8px 2px; padding: 12px; border-radius: 14px; background: var(--chip); font-size: 13px; line-height: 1.45; }
  .tip .hand { display: block; font-size: 19px; }
</style>
