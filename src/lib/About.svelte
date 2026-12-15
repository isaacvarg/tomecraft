<script lang="ts">
  // The About screen: version, how this copy was installed, and updates.
  // Nothing goes to the network until "check for updates" is pressed.
  import Doodle from "./Doodle.svelte";
  import {
    about,
    checkForUpdate,
    inApp,
    installUpdate,
    openLink,
    restartUpdated,
    type About,
    type Progress,
    type UpdateCheck,
  } from "./core";

  let { open = $bindable(false) }: { open?: boolean } = $props();

  let dialog: HTMLDialogElement;
  let info = $state<About | null>(null);
  let checking = $state(false);
  let result = $state<UpdateCheck | null>(null);
  let error = $state<string | null>(null);
  let installing = $state(false);
  let progress = $state<Progress | null>(null);
  let installed = $state(false);
  let copied = $state<string | null>(null);

  $effect(() => {
    if (open && !dialog.open) {
      dialog.showModal();
      if (inApp && !info) about().then((a) => (info = a), (e) => (error = String(e)));
    } else if (!open && dialog.open) {
      dialog.close();
    }
  });

  async function check() {
    checking = true;
    error = null;
    try {
      result = await checkForUpdate();
    } catch (e) {
      error = String(e);
    } finally {
      checking = false;
    }
  }

  async function update() {
    installing = true;
    error = null;
    progress = null;
    try {
      await installUpdate((p) => (progress = p));
      installed = true;
    } catch (e) {
      error = String(e);
    } finally {
      installing = false;
    }
  }

  async function restart() {
    try {
      await restartUpdated();
    } catch (e) {
      error = String(e);
    }
  }

  async function copy(command: string) {
    try {
      await navigator.clipboard.writeText(command);
      copied = command;
      setTimeout(() => copied === command && (copied = null), 1500);
    } catch {
      copied = null;
    }
  }

  // A click on the backdrop lands on the dialog itself, outside its box.
  function closeOnBackdrop(e: MouseEvent) {
    if (e.target !== dialog) return;
    const r = dialog.getBoundingClientRect();
    const inside = e.clientX >= r.left && e.clientX <= r.right && e.clientY >= r.top && e.clientY <= r.bottom;
    if (!inside) open = false;
  }

  const mb = (bytes: number) => `${(bytes / 1_000_000).toFixed(1)} MB`;
  const percent = (p: Progress) => (p.total ? Math.min(100, Math.round((p.done / p.total) * 100)) : null);
  const date = (iso: string | null) =>
    iso ? new Date(iso).toLocaleDateString(undefined, { year: "numeric", month: "long", day: "numeric" }) : null;
</script>

<dialog
  bind:this={dialog}
  aria-labelledby="about-title"
  onclose={() => (open = false)}
  onclick={closeOnBackdrop}
>
  <div class="outline" aria-hidden="true"></div>
  <div class="head">
    <Doodle name="book" size={48} />
    <div>
      <h2 id="about-title" class="hand">tomecraft</h2>
      <span class="soft">version <b class="version">{info?.version ?? "…"}</b></span>
    </div>
  </div>

  <p class="soft">Turns roleplaying-book PDFs into print-ready signatures for bookbinding.</p>

  <div class="facts">
    <div><span>installed as</span><b>{info?.installLabel ?? "…"}</b></div>
    {#if info?.install.kind === "appImage"}
      <div><span>file</span><span class="path" title={info.install.path}><bdi>{info.install.path}</bdi></span></div>
    {/if}
  </div>

  <section class="updates" aria-label="Updates">
    <span class="section">updates</span>

    {#if !result}
      <button class="pill" onclick={check} disabled={checking || !inApp}>
        {checking ? "checking…" : "check for updates"}
      </button>
    {:else if !result.check.newer}
      <span class="ok">You have the latest version.</span>
      <button class="chip" onclick={check} disabled={checking}>{checking ? "checking…" : "check again"}</button>
    {:else}
      {@const latest = result.check.latest}
      {@const steps = result.steps}
      <span>
        <b>Version {latest.version}</b> is out{date(latest.published) ? `, from ${date(latest.published)}` : ""}.
        <button class="link" onclick={() => openLink(latest.url)}>what's new</button>
      </span>

      {#if steps.automatic}
        {#if installed}
          <span class="ok">Version {latest.version} is installed. Restart to use it.</span>
          <button class="pill primary" onclick={restart}>restart now</button>
        {:else}
          <span class="soft">{steps.summary}</span>
          <button class="pill primary" onclick={update} disabled={installing}>
            {installing ? "updating…" : `update to ${latest.version}`}
          </button>
          {#if installing && progress}
            {@const pct = percent(progress)}
            <div class="bar" role="progressbar" aria-label="Download" aria-valuenow={pct ?? undefined} aria-valuemin="0" aria-valuemax="100">
              <div style:width={`${pct ?? 100}%`} class:unknown={pct === null}></div>
            </div>
            <span class="soft small">
              {mb(progress.done)}{progress.total ? ` of ${mb(progress.total)}` : ""}
            </span>
          {/if}
        {/if}
      {:else}
        <span class="soft">{steps.summary}</span>
        {#if steps.download}
          <button class="pill" onclick={() => steps.download && openLink(steps.download)}>download</button>
        {/if}
        {#each steps.commands as command (command)}
          <div class="command">
            <code>{command}</code>
            <button class="chip" onclick={() => copy(command)}>{copied === command ? "copied" : "copy"}</button>
          </div>
        {/each}
      {/if}
    {/if}

    {#if error}
      <p class="notice">{error}</p>
    {/if}
  </section>

  <div class="foot">
    {#if info}
      <button class="link" onclick={() => info && openLink(info.homepage)}>project page</button>
      <button class="link" onclick={() => info && openLink(info.releasesPage)}>all releases</button>
    {/if}
    <span class="soft small">MIT license</span>
    <span class="spacer"></span>
    <button class="pill" onclick={() => (open = false)}>close</button>
  </div>
</dialog>

<style>
  dialog {
    position: fixed;
    width: min(480px, calc(100vw - 40px));
    max-height: calc(100vh - 40px);
    overflow: auto;
    padding: 24px 26px;
    border: 0;
    background: var(--panel);
    color: var(--ink);
    box-shadow: 0 6px 0 var(--shadow);
    border-radius: 24px 20px 26px 21px / 21px 26px 20px 24px;
  }
  dialog[open] { display: flex; flex-direction: column; gap: 16px; }
  dialog::backdrop { background: rgb(46 31 61 / 0.45); }
  @media (prefers-reduced-motion: no-preference) {
    dialog[open] { animation: stick 340ms cubic-bezier(0.34, 1.5, 0.5, 1); }
    dialog[open]::backdrop { animation: dim 200ms ease-out; }
  }
  /* Slapped on like a sticker. */
  @keyframes stick { from { opacity: 0; transform: translateY(24px) scale(0.92) rotate(-2deg); } }
  @keyframes dim { from { opacity: 0; } }
  .outline {
    position: absolute;
    inset: 0;
    border: 2.5px solid var(--line);
    border-radius: inherit;
    pointer-events: none;
  }
  p { margin: 0; }
  .head { display: flex; align-items: center; gap: 14px; }
  h2 { margin: 0 0 4px; font-size: 40px; }
  .version { color: var(--ink); }
  /* Right-to-left so a long path loses its start, not the file name; <bdi> keeps the path itself left-to-right. */
  .path { min-width: 0; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; direction: rtl; text-align: right; }

  .updates { display: flex; flex-direction: column; align-items: flex-start; gap: 10px; padding: 14px; border-radius: 16px; background: var(--chip); }
  .updates > .pill, .updates > .chip { align-self: flex-start; }
  .ok { font-weight: 700; }
  .command { display: flex; align-items: center; gap: 8px; width: 100%; }
  code {
    flex: 1;
    min-width: 0;
    padding: 8px 10px;
    border-radius: 10px;
    background: var(--panel);
    border: 2px solid var(--line);
    font-size: 13px;
    overflow-wrap: anywhere;
    user-select: all;
  }
  .bar { width: 100%; height: 12px; border-radius: 999px; border: 2px solid var(--line); background: var(--panel); overflow: hidden; }
  .bar div { height: 100%; background: var(--pink); }
  .bar .unknown { opacity: 0.5; }

  .link { border: 0; background: none; padding: 0; color: inherit; font-weight: 700; text-decoration: underline; text-underline-offset: 3px; }
  .foot { display: flex; flex-wrap: wrap; align-items: center; gap: 8px 14px; font-size: 14px; }
  .spacer { flex: 1; }
</style>
