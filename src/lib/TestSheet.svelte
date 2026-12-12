<script lang="ts">
  // A two-sheet test print for printing one side at a time. It's printed like a
  // signature (fronts, turn the stack, backs), then two questions about how it
  // came out set the back settings.
  import { chooseSavePath, fileName, inApp, showInFolder, turnStack, writeTestSheet } from "./core";
  import { session, settings } from "./session.svelte";

  type Answer = "yes" | "no" | null;

  let files = $state<string[] | null>(null);
  let saving = $state(false);
  let error = $state<string | null>(null);
  let upright = $state<Answer>(null);
  let matched = $state<Answer>(null);
  // The steps as they were when the test sheet was made, so answering doesn't rewrite them.
  let turn = $state(turnStack(settings.imposition.backs));

  function defaultPath() {
    const book = session.book?.path;
    const dir = book ? book.slice(0, Math.max(book.lastIndexOf("/"), book.lastIndexOf("\\")) + 1) : "";
    return `${dir}tomecraft-test-sheet.pdf`;
  }

  async function save() {
    const output = await chooseSavePath(defaultPath(), "Name the test sheet (-1-fronts and -2-backs get added)");
    if (!output) return;
    saving = true;
    error = null;
    try {
      files = await writeTestSheet(output, settings.paper, settings.imposition.backs);
      turn = turnStack(settings.imposition.backs);
      upright = null;
      matched = null;
    } catch (e) {
      error = String(e);
    } finally {
      saving = false;
    }
  }

  function answerUpright(a: Answer) {
    if (upright) return;
    upright = a;
    if (a === "no") settings.rotateBacks = !settings.rotateBacks;
  }

  function answerMatched(a: Answer) {
    if (matched) return;
    matched = a;
    if (a === "no") settings.reverseBacks = !settings.reverseBacks;
  }
</script>

<div class="card">
  <span class="section">test sheet</span>
  <span class="soft">
    Not sure how your printer wants the backs? Print this two-sheet test the same way as a signature, then answer two
    questions. It uses the {settings.paper} paper size from the Export screen.
  </span>

  <div class="row">
    <button class="pill" onclick={save} disabled={saving || !inApp}>
      {saving ? "making test sheet…" : files ? "save a new test sheet" : "save test sheet"}
    </button>
    {#if files}
      <button class="pill" onclick={() => files && showInFolder(files[0])}>show in folder</button>
    {/if}
  </div>
  {#if error}
    <p class="notice">Couldn't make the test sheet: {error}</p>
  {/if}

  {#if files}
    <ol class="steps">
      <li>Print <b>{fileName(files[0])}</b>. Print it at 100%, one-sided.</li>
      <li>Take the 2 sheets out without changing their order. {turn.full}</li>
      <li>Print <b>{fileName(files[1])}</b>.</li>
    </ol>

    <div class="question">
      <span>Turn sheet A over like a page in a book. Is the side 2 writing the right way up?</span>
      <span class="soft small">Its arrow should sit right behind side 1's arrow and point the same way.</span>
      <div class="row">
        <button class="chip" aria-pressed={upright === "yes"} disabled={!!upright} onclick={() => answerUpright("yes")}>yes</button>
        <button class="chip" aria-pressed={upright === "no"} disabled={!!upright} onclick={() => answerUpright("no")}>
          no, it's upside down
        </button>
      </div>
      {#if upright === "yes"}
        <span class="ok">Great, the backs are the right way round.</span>
      {:else if upright === "no"}
        <span class="ok">
          Fixed: the backs {settings.rotateBacks ? "are now turned upside down" : "are no longer turned upside down"}.
          From now on, {turnStack(settings.imposition.backs).full.replace(/^T/, "t")}
        </span>
      {/if}
    </div>

    <div class="question">
      <span>Does each sheet say the same letter on both sides: A with A, B with B?</span>
      <div class="row">
        <button class="chip" aria-pressed={matched === "yes"} disabled={!!matched} onclick={() => answerMatched("yes")}>yes</button>
        <button class="chip" aria-pressed={matched === "no"} disabled={!!matched} onclick={() => answerMatched("no")}>
          no, they're swapped
        </button>
      </div>
      {#if matched === "yes"}
        <span class="ok">Great, the sheet order is right.</span>
      {:else if matched === "no"}
        <span class="ok">
          Fixed: the backs now print {settings.reverseBacks ? "last sheet first" : "first sheet first"}.
        </span>
      {/if}
    </div>

    {#if upright === "no" || matched === "no"}
      <span class="soft small">Save and print a new test sheet to check the new settings.</span>
    {:else if upright === "yes" && matched === "yes"}
      <span class="soft small">Your printer is set up. These settings are remembered.</span>
    {/if}
  {/if}
</div>

<style>
  .card { display: flex; flex-direction: column; gap: 10px; padding: 16px; border-radius: 16px; border: 2px solid var(--soft); background: var(--panel); }
  .steps { margin: 0; padding-left: 22px; display: flex; flex-direction: column; gap: 6px; font-size: 14px; line-height: 1.45; }
  .question { display: flex; flex-direction: column; gap: 6px; font-size: 14px; font-weight: 700; }
  .ok { font-weight: 500; }
  .chip:disabled[aria-pressed="false"] { opacity: 0.5; }
</style>
