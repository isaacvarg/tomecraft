// Typed wrappers around the Rust commands in src-tauri/src/main.rs.
import { invoke, isTauri } from "@tauri-apps/api/core";
import { open, save } from "@tauri-apps/plugin-dialog";
import { revealItemInDir } from "@tauri-apps/plugin-opener";

export type Slot = { kind: "page"; page: number } | { kind: "blank" };
export type Sheet = { front: [Slot, Slot]; back: [Slot, Slot] };
export type Signature = { sheets: Sheet[] };
export type Plan = {
  pageCount: number;
  blanks: number;
  rotateBacks: boolean;
  signatures: Signature[];
};
export type DuplexFlip = "shortEdge" | "longEdge";
export type ImpositionOptions = {
  sheetsPerSignature: number;
  keepLastPageLast: boolean;
  flip: DuplexFlip;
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
  /** Write one PDF per signature, named after `output` (book-sig01.pdf, …). */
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

/** Ask where to save a PDF. Resolves to null if cancelled. */
export async function chooseSavePath(defaultPath: string, title?: string): Promise<string | null> {
  const path = await save({ defaultPath, title, filters: [{ name: "PDF", extensions: ["pdf"] }] });
  if (!path) return null;
  return path.toLowerCase().endsWith(".pdf") ? path : `${path}.pdf`;
}

export const showInFolder = (path: string) => revealItemInDir(path);

export const slotLabel = (s: Slot) => (s.kind === "page" ? String(s.page) : "—");
