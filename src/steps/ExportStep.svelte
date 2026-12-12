<script lang="ts">
  import Panel from "../lib/Panel.svelte";
  import {
    chooseSavePath,
    exportBook,
    fileName,
    planSignatures,
    showInFolder,
    turnStack,
    type ExportResult,
    type PaperChoice,
    type Plan,
  } from "../lib/core";
  import { session, settings } from "../lib/session.svelte";

  let { onimport }: { onimport: () => void } = $props();

  const papers: { id: PaperChoice; label: string }[] = [
    { id: "letter", label: "letter" },
    { id: "legal", label: "legal" },
    { id: "tabloid", label: "tabloid" },
    { id: "a4", label: "a4" },
    { id: "a3", label: "a3" },
  ];

  let plan = $state<Plan | null>(null);
  let saving = $state(false);
  let result = $state<ExportResult | null>(null);
  let error = $state<string | null>(null);

  $effect(() => {
    if (!session.book) return;
    planSignatures(session.pageCount, settings.imposition).then((p) => (plan = p));
  });

  // A result only describes the book and settings it was made with.
  $effect(() => {
    void session.book?.docId;
    void session.choices;
    void settings.imposition;
    void settings.paper;
    void settings.actualSize;
    void settings.creepMm;
    void settings.foldMarks;
    void settings.collationMarks;
    void settings.perSignature;
    result = null;
  });

  function defaultOutput(sourcePath: string) {
    return sourcePath.replace(/\.pdf$/i, "") + "-booklet.pdf";
  }

  async function save() {
    const book = session.book;
    if (!book) return;
    // Per signature, the chosen name is the stem: book-booklet.pdf → book-booklet-sig01.pdf, …
    const output = await chooseSavePath(
      defaultOutput(book.path),
      settings.oneSideAtATime
        ? "Name the PDFs (each gets -sig01-1-fronts, -sig01-2-backs, … added)"
        : settings.perSignature
          ? "Name the signature PDFs (each gets -sig01, -sig02, … added)"
          : undefined,
    );
    if (!output) return;
    if (output === book.path) {
      error = "Choose a different file name so the original book isn't overwritten.";
      return;
    }
    saving = true;
    error = null;
    try {
      result = await exportBook({
        source: book.path,
        output,
        pages: session.choices,
        imposition: settings.imposition,
        paper: settings.paper,
        actualSize: settings.actualSize,
        creepMm: settings.creepMm,
        foldMarks: settings.foldMarks,
        collationMarks: settings.collationMarks,
        perSignature: settings.perSignature,
      });
    } catch (e) {
      error = String(e);
    } finally {
      saving = false;
    }
  }

  const turn = $derived(turnStack(settings.imposition.backs));
  /** What the backs files look like on screen, and why. */
  const backsNote = $derived(
    settings.reverseBacks && settings.rotateBacks
      ? "The backs files start with the last sheet and look upside down on screen. That's on purpose: it's what makes them land right."
      : settings.reverseBacks
        ? "The backs files start with the last sheet. That's on purpose: it's what makes them land right."
        : settings.rotateBacks
          ? "The backs files look upside down on screen. That's on purpose: it's what makes them land right."
          : "",
  );
  /** sig01, sig02, …, padded like the file names. */
  const sigName = (g: number, count: number) => `sig${String(g + 1).padStart(Math.max(2, String(count).length), "0")}`;
  /** The fronts and backs file of signature `g`, once saved. */
  const runFiles = (g: number) => (result && result.files.length === 2 * (plan?.signatures.length ?? 0) ? [result.files[2 * g], result.files[2 * g + 1]] : null);
</script>

<Panel tag="main" class="canvas">
  {#if session.book}
    <h1>ready to print ✦</h1>

    {#if plan}
      <div class="tiles">
        <div class="tile"><span class="hand n">{plan.pageCount}</span><span>book pages</span></div>
        <div class="tile"><span class="hand n">{plan.signatures.length}</span><span>signatures</span></div>
        <div class="tile">
          <span class="hand n">{plan.signatures.length * settings.sheets}</span><span>sheets of {settings.paper}</span>
        </div>
        <div class="tile"><span class="hand n">{plan.blanks}</span><span>blank pages added</span></div>
      </div>
    {/if}

    {#if settings.oneSideAtATime && plan}
      <span class="section">printing one side at a time</span>
      <ul class="checklist">
        <li>Print at 100% / actual size, with no "fit to page", and one-sided.</li>
        <li>
          Between the fronts and the backs, take the stack out without changing its order. {turn.full} If the backs
          come out wrong, print the test sheet on the Signatures screen.
        </li>
        {#if backsNote}
          <li>{backsNote}</li>
        {/if}
        {#if settings.collationMarks}
          <li>Stack the folded signatures: the black marks on the spines should form a diagonal.</li>
        {/if}
      </ul>

      <span class="section">step by step</span>
      <ol class="checklist sigs">
        {#each plan.signatures as sig, g}
          {@const name = sigName(g, plan.signatures.length)}
          {@const files = runFiles(g)}
          <li>
            Print <b>{files ? fileName(files[0]) : `${name} fronts`}</b> ({sig.sheets.length} sheet{sig.sheets.length === 1 ? "" : "s"})
            → take the stack out without reordering, {turn.short}
            → print <b>{files ? fileName(files[1]) : `${name} backs`}</b>
            → fold the sheets in half together, the first sheet on the outside.
          </li>
        {/each}
      </ol>
    {:else}
    <span class="section">before you print</span>
    <ol class="checklist">
      <li>Print double-sided, flipping on the <b>{settings.flip === "shortEdge" ? "short" : "long"} edge</b>.</li>
      <li>Print at 100% / actual size, with no "fit to page".</li>
      <li>Keep each signature's {settings.sheets} sheets together, fold them in half, then nest them in order.</li>
      {#if settings.perSignature}
        <li>Each signature is its own file: print them in order, -sig01 first.</li>
      {/if}
      {#if settings.collationMarks}
        <li>Stack the folded signatures: the black marks on the spines should form a diagonal.</li>
      {/if}
    </ol>
    {/if}

    <div class="row">
      <button class="pill primary big" onclick={save} disabled={saving}>
        {saving
          ? "making booklet…"
          : settings.oneSideAtATime
            ? "save fronts & backs pdfs"
            : settings.perSignature
              ? "save signature pdfs"
              : "save booklet pdf"}
      </button>
    </div>

    {#if error}
      <p class="notice">Couldn't make the booklet: {error}</p>
    {/if}
    {#if result}
      <div class="done">
        <span class="hand done-title">booklet saved ✦</span>
        {#if settings.oneSideAtATime}
          <span>
            <b>{result.files.length} files</b>, {fileName(result.files[0])} to {fileName(result.files[result.files.length - 1])}:
            a fronts and a backs file for each signature, {result.outputPages} pdf pages in all ({result.sheets} sheets).
            Follow the steps above.
          </span>
        {:else if result.files.length > 1}
          <span>
            <b>{result.files.length} files</b>, {fileName(result.files[0])} to {fileName(result.files[result.files.length - 1])}:
            one per signature, {result.outputPages} pdf pages in all ({result.sheets} sheets, printed both sides).
          </span>
        {:else}
          <span>
            <b>{fileName(result.path)}</b>: {result.outputPages} pdf pages ({result.sheets} sheets, printed both sides).
          </span>
        {/if}
        <div><button class="pill" onclick={() => result && showInFolder(result.path)}>show in folder</button></div>
      </div>
    {/if}
  {:else}
    <h1>export</h1>
    <p class="soft">Open a book first.</p>
    <div><button class="pill primary" onclick={onimport}>open a pdf</button></div>
  {/if}
</Panel>

<Panel tag="aside" label="Output settings" class="settings">
  <span class="panel-title">output</span>

  <div class="field">
    paper
    <div class="row">
      {#each papers as p (p.id)}
        <button class="chip" aria-pressed={settings.paper === p.id} onclick={() => (settings.paper = p.id)}>
          {p.label}
        </button>
      {/each}
    </div>
  </div>

  <div class="field">
    page size
    <div class="row">
      <button class="chip" aria-pressed={!settings.actualSize} onclick={() => (settings.actualSize = false)}>fit to sheet</button>
      <button class="chip" aria-pressed={settings.actualSize} onclick={() => (settings.actualSize = true)}>actual size</button>
    </div>
  </div>

  <label class="field">
    creep
    <span class="soft small">
      {settings.creepMm === 0 ? "off" : `inner pages shift ${settings.creepMm.toFixed(2)} mm per sheet`}
    </span>
    <input type="range" min="0" max="0.5" step="0.05" bind:value={settings.creepMm} />
  </label>

  <label class="check">
    <input type="checkbox" bind:checked={settings.foldMarks} />
    fold marks
  </label>
  <label class="check">
    <input type="checkbox" bind:checked={settings.collationMarks} />
    collation marks on the spine
  </label>
  {#if settings.oneSideAtATime}
    <label class="check">
      <input type="checkbox" checked disabled />
      fronts &amp; backs pdfs per signature
    </label>
  {:else}
    <label class="check">
      <input type="checkbox" bind:checked={settings.perSignature} />
      one pdf per signature
    </label>
  {/if}

  <div class="note">
    Creep makes up for paper thickness: inner sheets of a signature stick out once folded. About the paper's
    thickness (0.1 mm for office paper) is a good start.
  </div>
</Panel>

<style>
  .tiles { display: grid; grid-template-columns: repeat(auto-fill, minmax(130px, 1fr)); gap: 12px; }
  .tile { display: flex; flex-direction: column; gap: 4px; padding: 14px; border-radius: 16px; background: var(--chip); font-size: 13px; }
  .n { font-size: 42px; }
  .sigs { gap: 10px; }
  .checklist { margin: 0; padding-left: 22px; display: flex; flex-direction: column; gap: 8px; font-size: 15px; line-height: 1.45; }
  .big { font-size: 24px; min-height: 52px; padding: 0 26px; }
  .big:disabled { cursor: progress; opacity: 0.8; }
  .done { display: flex; flex-direction: column; gap: 10px; padding: 16px; border-radius: 16px; background: var(--selected); border: 2px solid var(--line); font-size: 14px; }
  .done-title { font-size: 26px; }
  input[type="range"] { width: 100%; }
</style>
