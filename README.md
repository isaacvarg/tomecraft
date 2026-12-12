# Tomecraft

Turn a roleplaying-book PDF into a print-ready PDF of folded signatures for bookbinding:
split two-page spreads, order the pages, impose them onto sheets, export.

## Stack

| Part | What |
|---|---|
| `crates/core` | Rust library: spread detection, page layout, signature imposition. No GUI, fully unit-tested. |
| `crates/render` | Opens PDFs and renders page thumbnails with pdfium, on its own worker thread. |
| `crates/export` | Writes the imposed PDF with lopdf: pages placed as vector Form XObjects, spreads split by clipping. |
| `crates/cli` | `tomecraft` command-line tool on top of the core. Handy for checking the maths. |
| `src-tauri` | Tauri 2 desktop app: exposes the core to the UI as commands. |
| `src` | Svelte 5 + Vite frontend (the lavender/plum "sticker" look). |
| `flake.nix` | Dev shell with Rust, Node, pnpm, `cargo-tauri`, WebKitGTK, and pdfium. |

Pages are never rasterized: a spread is split by cropping each half, so text and vector art stay sharp.

## Develop

Everything runs inside the Nix dev shell:

```bash
nix develop
```

Install frontend packages once:

```bash
pnpm install
```

Run the app with hot reload:

```bash
cargo tauri dev
```

Run all tests (the render tests need pdfium, which the dev shell provides):

```bash
cargo test --workspace
```

Open a specific PDF on launch (also how "Open with Tomecraft" works):

```bash
cargo tauri dev -- -- path/to/book.pdf
```

Try the imposition maths from the terminal:

```bash
cargo run -p tomecraft-cli -- plan --pages 126 --sheets 4
```

Make a print-ready booklet from the terminal (see `--help` for paper, flip, creep and marks):

```bash
cargo run -p tomecraft-cli -- export book.pdf -o book-booklet.pdf --sheets 4
```

Type-check the frontend:

```bash
pnpm check
```

Build an AppImage and .deb:

```bash
cargo tauri build
```

### Notes

- Flakes only see files tracked by git, so `git add` new files before `nix develop` picks them up.
- The shell sets `WEBKIT_DISABLE_DMABUF_RENDERER=1` to avoid blank windows on some GPU/Wayland setups.
  Remove it from `flake.nix` if rendering is fine without it.
- Regenerate app icons after editing `assets/icon.svg`:
  `magick -background none -density 300 assets/icon.svg -resize 1024x1024 assets/icon.png && cargo tauri icon assets/icon.png -o src-tauri/icons`
  (then delete the generated `android/`, `ios/` and `Square*` files).

## Status

- [x] Signature imposition (sheets per signature, blank padding, back cover kept last, duplex flip)
- [x] Spread detection and page mapping (pure logic)
- [x] Signatures screen wired to the core
- [x] Read PDFs and render thumbnails (pdfium-render)
- [x] Import screen: file picker, drag-and-drop, open from the command line
- [x] Pages screen: split or keep each spread
- [x] Pages screen: reorder, adjust split point
- [x] Write the imposed PDF (lopdf), with crop-based splitting, creep, fold and collation marks
- [x] Export screen and `tomecraft export` command
- [x] One PDF per signature
- [ ] Package for NixOS (flake package) and AppImage with pdfium bundled
