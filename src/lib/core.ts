// Typed wrappers around the Rust commands in src-tauri/src/main.rs.
import { invoke, isTauri } from "@tauri-apps/api/core";
import { open } from "@tauri-apps/plugin-dialog";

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

export const slotLabel = (s: Slot) => (s.kind === "page" ? String(s.page) : "—");
