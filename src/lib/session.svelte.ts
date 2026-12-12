// The book being worked on, shared by every step.
import {
  clampSplit,
  MIDDLE,
  openBook,
  type Book,
  type DuplexFlip,
  type ImpositionOptions,
  type PageChoice,
  type PaperChoice,
} from "./core";

/** A PDF page as it appears in the finished book. */
export type PageEntry = {
  index: number; // 0-based PDF page
  position: number; // 0-based place in the book order
  spread: boolean;
  split: boolean;
  splitAt: number; // where a split spread is cut, as a fraction of its width
  firstPage: number; // 1-based book page it starts on
  pageCount: 1 | 2;
};

/** How the book gets folded and printed. Shared by the Signatures and Export steps. */
class Settings {
  sheets = $state(4);
  flip = $state<DuplexFlip>("shortEdge");
  keepLastPageLast = $state(true);
  paper = $state<PaperChoice>("letter");
  actualSize = $state(false);
  creepMm = $state(0);
  foldMarks = $state(true);
  collationMarks = $state(true);
  /** Write each signature to its own PDF. */
  perSignature = $state(false);

  imposition = $derived<ImpositionOptions>({
    sheetsPerSignature: this.sheets,
    keepLastPageLast: this.keepLastPageLast,
    flip: this.flip,
  });
}

export const settings = new Settings();

class Session {
  book = $state<Book | null>(null);
  /** PDF page indices in book order. */
  order = $state<number[]>([]);
  /** Per PDF page: cut into two book pages? Only spreads can be split. */
  splits = $state<boolean[]>([]);
  /** Per PDF page: where it's cut, as a fraction of its width. Kept when a spread is set whole. */
  splitAt = $state<number[]>([]);
  loading = $state(false);
  error = $state<string | null>(null);
  dragging = $state(false);

  entries = $derived.by<PageEntry[]>(() => {
    const out: PageEntry[] = [];
    const pages = this.book?.pages ?? [];
    let next = 1;
    this.order.forEach((index, position) => {
      const page = pages[index];
      if (!page) return;
      const split = this.splits[index] ?? false;
      const splitAt = this.splitAt[index] ?? MIDDLE;
      out.push({ index, position, spread: page.spread, split, splitAt, firstPage: next, pageCount: split ? 2 : 1 });
      next += split ? 2 : 1;
    });
    return out;
  });

  /** The page layout sent to the export. */
  choices = $derived<PageChoice[]>(
    this.entries.map((e) => ({ pdfPage: e.index, split: e.split ? e.splitAt : null })),
  );

  /** Pages in the finished book. */
  pageCount = $derived(this.entries.reduce((n, e) => n + e.pageCount, 0));
  spreadCount = $derived(this.book?.pages.filter((p) => p.spread).length ?? 0);
  /** The pages are no longer in the PDF's own order. */
  reordered = $derived(this.order.some((index, position) => index !== position));
  /** Split spreads cut somewhere other than the middle. */
  movedCuts = $derived(this.entries.filter((e) => e.split && e.splitAt !== MIDDLE).length);

  async open(path: string): Promise<boolean> {
    this.loading = true;
    this.error = null;
    try {
      const book = await openBook(path);
      this.book = book;
      this.order = book.pages.map((_, i) => i);
      this.splits = book.pages.map((p) => p.spread);
      this.splitAt = book.pages.map(() => MIDDLE);
      return true;
    } catch (e) {
      this.error = String(e);
      return false;
    } finally {
      this.loading = false;
    }
  }

  toggle(index: number) {
    if (this.book?.pages[index]?.spread) this.splits[index] = !this.splits[index];
  }

  setAllSpreads(split: boolean) {
    if (this.book) this.splits = this.book.pages.map((p) => p.spread && split);
  }

  /** Move a cut, as a fraction of the page width (kept within the allowed range). */
  setSplitAt(index: number, at: number) {
    if (index >= 0 && index < this.splitAt.length) this.splitAt[index] = clampSplit(at);
  }

  /** Move the page at book position `from` so it ends up at position `to`. */
  move(from: number, to: number) {
    const n = this.order.length;
    if (from < 0 || from >= n || to < 0 || to >= n || from === to) return;
    const order = [...this.order];
    const [index] = order.splice(from, 1);
    order.splice(to, 0, index);
    this.order = order;
  }

  resetOrder() {
    this.order = this.order.map((_, i) => i);
  }
}

export const session = new Session();
