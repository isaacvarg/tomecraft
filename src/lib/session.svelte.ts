// The book being worked on, shared by every step.
import { openBook, type Book, type DuplexFlip, type ImpositionOptions, type PaperChoice } from "./core";

/** A PDF page as it appears in the finished book. */
export type PageEntry = {
  index: number; // 0-based PDF page
  spread: boolean;
  split: boolean;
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

  imposition = $derived<ImpositionOptions>({
    sheetsPerSignature: this.sheets,
    keepLastPageLast: this.keepLastPageLast,
    flip: this.flip,
  });
}

export const settings = new Settings();

class Session {
  book = $state<Book | null>(null);
  /** Per PDF page: cut into two book pages? Only spreads can be split. */
  splits = $state<boolean[]>([]);
  loading = $state(false);
  error = $state<string | null>(null);
  dragging = $state(false);

  entries = $derived.by<PageEntry[]>(() => {
    const out: PageEntry[] = [];
    let next = 1;
    this.book?.pages.forEach((p, index) => {
      const split = this.splits[index] ?? false;
      out.push({ index, spread: p.spread, split, firstPage: next, pageCount: split ? 2 : 1 });
      next += split ? 2 : 1;
    });
    return out;
  });

  /** Pages in the finished book. */
  pageCount = $derived(this.entries.reduce((n, e) => n + e.pageCount, 0));
  spreadCount = $derived(this.book?.pages.filter((p) => p.spread).length ?? 0);

  async open(path: string): Promise<boolean> {
    this.loading = true;
    this.error = null;
    try {
      const book = await openBook(path);
      this.book = book;
      this.splits = book.pages.map((p) => p.spread);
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
}

export const session = new Session();
