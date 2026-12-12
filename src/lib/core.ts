// Typed wrappers around the Rust commands in src-tauri/src/main.rs.
import { invoke, isTauri } from "@tauri-apps/api/core";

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

export const inApp = isTauri();

export function planSignatures(pages: number, options: ImpositionOptions): Promise<Plan> {
  return invoke<Plan>("plan_signatures", { pages, options });
}

export const slotLabel = (s: Slot) => (s.kind === "page" ? String(s.page) : "—");
