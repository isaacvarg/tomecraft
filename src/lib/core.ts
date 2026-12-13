// Typed wrappers around the Rust commands in src-tauri/src/main.rs.
import { Channel, invoke, isTauri } from "@tauri-apps/api/core";
import { open, save } from "@tauri-apps/plugin-dialog";
import { openUrl, revealItemInDir } from "@tauri-apps/plugin-opener";

export type Slot = { kind: "page"; page: number } | { kind: "blank" };
export type Sheet = { front: [Slot, Slot]; back: [Slot, Slot] };
export type Signature = { sheets: Sheet[] };
export type Plan = {
  pageCount: number;
  blanks: number;
  rotateBacks: boolean;
  /** Fronts and backs are printed as separate runs, turning the stack by hand. */
  oneSideAtATime: boolean;
  /** The backs run starts with the last sheet. */
  reverseBacks: boolean;
  signatures: Signature[];
};
export type DuplexFlip = "shortEdge" | "longEdge";
/** Whether the printer turns the paper itself, or the stack is turned by hand between runs. */
export type Printing = "bothSides" | "oneSideAtATime";
/** How the backs are prepared when printing one side at a time (see ManualBacks in crates/core). */
export type ManualBacks = { reverse: boolean; rotate: boolean };
export type ImpositionOptions = {
  sheetsPerSignature: number;
  keepLastPageLast: boolean;
  flip: DuplexFlip;
  printing: Printing;
  backs: ManualBacks;
};

export type PdfPage = { width: number; height: number; spread: boolean };

/** How one PDF page goes into the book; a list of these in book order is the page layout. */
export type PageChoice = {
  pdfPage: number; // 0-based
  /** Cut into two book pages at this fraction of the width, or null to keep whole. */
  split: number | null;
};
/** Where a spread is cut by default, and how far the cut may move (same as crates/core/src/layout.rs). */
export const MIDDLE = 0.5;
export const MIN_SPLIT = 0.25;
export const MAX_SPLIT = 0.75;
export const clampSplit = (at: number) => (Number.isFinite(at) ? Math.min(MAX_SPLIT, Math.max(MIN_SPLIT, at)) : MIDDLE);
export type Book = { docId: number; path: string; name: string; pages: PdfPage[] };

export const inApp = isTauri();

export function planSignatures(pages: number, options: ImpositionOptions): Promise<Plan> {
  return invoke<Plan>("plan_signatures", { pages, options });
}

export function openBook(path: string): Promise<Book> {
  return invoke<Book>("open_book", { path });
}

/** A PDF the app was launched with, if any. */
export function startupFile(): Promise<string | null> {
  return invoke<string | null>("startup_file");
}

/** Ask for a PDF with the system file picker. Resolves to null if cancelled. */
export async function pickPdf(): Promise<string | null> {
  const path = await open({ multiple: false, directory: false, filters: [{ name: "PDF", extensions: ["pdf"] }] });
  return typeof path === "string" ? path : null;
}

/** Address of a page thumbnail served by the app's `thumb://` scheme. */
export function thumbUrl(docId: number, page: number, height: number): string {
  // Windows and Android webviews need custom schemes as http://<scheme>.localhost.
  const base = /Windows|Android/.test(navigator.userAgent) ? "http://thumb.localhost" : "thumb://localhost";
  return `${base}/${docId}/${page}?h=${Math.round(height)}`;
}

export type PaperChoice = "letter" | "legal" | "tabloid" | "a4" | "a3";
export type ExportRequest = {
  source: string;
  output: string;
  /** Every PDF page once, in book order. */
  pages: PageChoice[];
  imposition: ImpositionOptions;
  paper: PaperChoice;
  actualSize: boolean;
  creepMm: number;
  foldMarks: boolean;
  collationMarks: boolean;
  /** Write one PDF per signature, named after `output` (book-sig01.pdf, …).
   * Printing one side at a time always writes book-sig01-1-fronts.pdf, book-sig01-2-backs.pdf, … */
  perSignature: boolean;
};
export type ExportResult = {
  /** The first (or only) file written. */
  path: string;
  /** Every file written, in print order. */
  files: string[];
  bookPages: number;
  signatures: number;
  sheets: number;
  blanks: number;
  outputPages: number;
};

export function exportBook(request: ExportRequest): Promise<ExportResult> {
  return invoke<ExportResult>("export_book", { request });
}

/** Write the two-sheet test print as a fronts and a backs file named after `output`. Resolves to both paths. */
export function writeTestSheet(output: string, paper: PaperChoice, backs: ManualBacks): Promise<string[]> {
  return invoke<string[]>("write_test_sheet", { output, paper, backs });
}

/** Ask where to save a PDF. Resolves to null if cancelled. */
export async function chooseSavePath(defaultPath: string, title?: string): Promise<string | null> {
  const path = await save({ defaultPath, title, filters: [{ name: "PDF", extensions: ["pdf"] }] });
  if (!path) return null;
  return path.toLowerCase().endsWith(".pdf") ? path : `${path}.pdf`;
}

export const showInFolder = (path: string) => revealItemInDir(path);

export const slotLabel = (s: Slot) => (s.kind === "page" ? String(s.page) : "—");

export const fileName = (path: string) => path.split(/[\\/]/).pop() ?? path;

/** How to turn the stack over between the fronts and the backs, for the current settings. */
export function turnStack(backs: ManualBacks): { short: string; full: string } {
  return backs.rotate
    ? {
        short: "turn it over, same edge in first",
        full: "Turn the stack over and put it back in the tray with the edge that came out of the printer first going in first again.",
      }
    : {
        short: "turn it end over end, other edge in first",
        full: "Turn the stack over end to end and put it back in the tray, so the edge that came out of the printer first now goes in last.",
      };
}

/** How this copy was installed (see Install in crates/update). */
export type Install =
  | { kind: "appImage"; path: string }
  | { kind: "nix"; via: "profile" | "configuration" | "other" }
  | { kind: "deb" }
  | { kind: "source"; exe: string };
/** What to do to update (see Steps in crates/update). */
export type UpdateSteps = {
  /** The app can download and install the update itself (AppImage). */
  automatic: boolean;
  summary: string;
  /** A file to download first, if any. */
  download: string | null;
  /** Commands to run, in order. */
  commands: string[];
};
export type About = {
  version: string;
  install: Install;
  installLabel: string;
  steps: UpdateSteps;
  homepage: string;
  releasesPage: string;
};
export type Release = { version: string; url: string; notes: string; published: string | null };
export type UpdateCheck = {
  check: { current: string; latest: Release; newer: boolean };
  steps: UpdateSteps;
};
export type Progress = { done: number; total: number | null };

export function about(): Promise<About> {
  return invoke<About>("about");
}

/** Ask GitHub for the latest release. Rejects with a readable message if it can't. */
export function checkForUpdate(): Promise<UpdateCheck> {
  return invoke<UpdateCheck>("check_for_update");
}

/** Replace this AppImage with the release the last check found. */
export function installUpdate(onProgress: (p: Progress) => void): Promise<void> {
  const channel = new Channel<Progress>();
  channel.onmessage = onProgress;
  return invoke("install_update", { onProgress: channel });
}

/** Start the updated AppImage and close this window. */
export function restartUpdated(): Promise<void> {
  return invoke("restart_updated");
}

/** Open a Tomecraft GitHub page in the browser. */
export const openLink = (url: string) => openUrl(url);
