<script lang="ts">
  import Panel from "../lib/Panel.svelte";
  import {
    chooseSavePath,
    exportBook,
    planSignatures,
    showInFolder,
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
      settings.perSignature ? "Name the signature PDFs (each gets -sig01, -sig02, … added)" : undefined,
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

  const fileName = (path: string) => path.split(/[\\/]/).pop() ?? path;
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

    <div class="row">
      <button class="pill primary big" onclick={save} disabled={saving}>
        {saving ? "making booklet…" : settings.perSignature ? "save signature pdfs" : "save booklet pdf"}
      </button>
    </div>

    {#if error}
      <p class="notice">Couldn't make the booklet: {error}</p>
    {/if}
    {#if result}
      <div class="done">
        <span class="hand done-title">booklet saved ✦</span>
        {#if result.files.length > 1}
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
  <label class="check">
    <input type="checkbox" bind:checked={settings.perSignature} />
    one pdf per signature
  </label>

  <div class="note">
    Creep makes up for paper thickness: inner sheets of a signature stick out once folded. About the paper's
    thickness (0.1 mm for office paper) is a good start.
  </div>
</Panel>

<style>
  .tiles { display: grid; grid-template-columns: repeat(auto-fill, minmax(130px, 1fr)); gap: 12px; }
  .tile { display: flex; flex-direction: column; gap: 4px; padding: 14px; border-radius: 16px; background: var(--chip); font-size: 13px; }
  .n { font-size: 42px; }
  .checklist { margin: 0; padding-left: 22px; display: flex; flex-direction: column; gap: 8px; font-size: 15px; line-height: 1.45; }
  .big { font-size: 24px; min-height: 52px; padding: 0 26px; }
  .big:disabled { cursor: progress; opacity: 0.8; }
  .done { display: flex; flex-direction: column; gap: 10px; padding: 16px; border-radius: 16px; background: var(--selected); border: 2px solid var(--line); font-size: 14px; }
  .done-title { font-size: 26px; }
  input[type="range"] { width: 100%; }
</style>
