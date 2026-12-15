# Tomecraft

Turn a roleplaying-book PDF into a print-ready PDF of folded signatures for bookbinding:
split two-page spreads, order the pages, impose them onto sheets, export.

## Stack

| Part | What |
|---|---|
| `crates/core` | Rust library: spread detection, page layout, signature imposition. No GUI, fully unit-tested. |
| `crates/render` | Opens PDFs and renders page thumbnails with pdfium, on its own worker thread. |
| `crates/export` | Writes the imposed PDF with lopdf: pages placed as vector Form XObjects, spreads split by clipping. |
| `crates/update` | The running version, how it was installed, the latest GitHub release, and the AppImage's self-update. |
| `crates/cli` | `tomecraft` command-line tool on top of the core. Handy for checking the maths. |
| `src-tauri` | Tauri 2 desktop app: exposes the core to the UI as commands. |
| `src` | Svelte 5 + Vite frontend (the lavender/plum "sticker" look). |
| `flake.nix` | Dev shell with Rust, Node, pnpm, `cargo-tauri`, WebKitGTK, and pdfium; packages for the app and the CLI. |
| `scripts` | Fetch a pinned libpdfium and build the AppImage (and .deb) in a container. |
| `.github/workflows` | Publishes a release, with AppImages, .debs and checksums, when a version tag is pushed. |

Pages are never rasterized: a spread is split by cropping each half, so text and vector art stay sharp.

## Printing on a printer without automatic duplex

If your printer can't print both sides by itself, choose **one side at a time** on the Signatures screen
(or pass `--manual-duplex` to `tomecraft export`).
Each signature then gets two PDFs that sort in printing order, for example `book-sig01-1-fronts.pdf` and `book-sig01-2-backs.pdf`:

1. Print the fronts file.
2. Take the stack out without changing its order, turn it over, and put it back in the tray.
3. Print the backs file, then fold the sheets in half together.

The Export screen spells this out for every signature.
How the backs must be prepared depends on the printer and on how you turn the stack, so there are two settings:

- **Reverse the order of the backs**: the backs file starts with the last sheet. Off by default.
  Printers that put pages out face up (most inkjets) hand you a stack that's back in order once turned over;
  printers that stack face down (most lasers) usually need this on.
- **Turn the backs upside down** (180°): on by default, for putting the stack back with the edge that came out
  first going in first again. Turn it off if you'd rather turn the stack end over end, so that edge goes in last.

The defaults suit printers that take paper at the back and put pages out face up, like the Canon PIXMA G620.
To check yours, print the **test sheet** from the Signatures screen (or `tomecraft test-sheet test.pdf`):
two sheets, printed as fronts then backs. Each sheet should say the same letter on both sides, and side 2 should be the
right way up when you turn the sheet like a page in a book. In the app, answering those two questions sets the options for you,
and they're remembered.

## Install

### Nix and NixOS

Run it straight from the flake:

```bash
nix run github:isaacvarg/tomecraft
```

From a checkout, build the desktop app (`result/bin/tomecraft-app`) or the command-line tool:

```bash
nix build
```

```bash
nix build .#tomecraft-cli
```

```bash
nix run .#cli -- --help
```

The Nix package uses nixpkgs' pdfium, so nothing is downloaded at runtime.
It sets `PDFIUM_DYNAMIC_LIB_PATH` only if it isn't already set, so you can override it.

On NixOS, add the flake as an input and install the package:

```nix
# flake.nix
{
  inputs.tomecraft.url = "github:isaacvarg/tomecraft";
  # Optional: build against your own nixpkgs instead of the one in tomecraft's lock file.
  # inputs.tomecraft.inputs.nixpkgs.follows = "nixpkgs";

  outputs = { nixpkgs, tomecraft, ... }: {
    nixosConfigurations.my-machine = nixpkgs.lib.nixosSystem {
      modules = [
        ({ pkgs, ... }: {
          environment.systemPackages = [
            tomecraft.packages.${pkgs.stdenv.hostPlatform.system}.default
            tomecraft.packages.${pkgs.stdenv.hostPlatform.system}.tomecraft-cli # optional
          ];
        })
      ];
    };
  };
}
```

With Home Manager, add the same packages to `home.packages`.
The package installs a `Tomecraft` desktop entry and icons.

### AppImage and .deb (other distros)

Download the AppImage or the .deb for your machine from the [releases page](https://github.com/isaacvarg/tomecraft/releases).
Make the AppImage executable (`chmod +x Tomecraft_*.AppImage`) and run it; install the .deb with `sudo apt install ./Tomecraft_*.deb`.

The AppImage carries its own libpdfium and WebKitGTK. Like most AppImages it uses the host's graphics
libraries (GL/EGL/GLES, Wayland, X11), which every desktop install has.
To build it yourself, use an Ubuntu 22.04 container (needs Docker or Podman):

```bash
scripts/build-appimage.sh
```

The AppImage lands in `target/appimage/`. Set `BUNDLES=appimage,deb` to build the .deb as well.
Building on an older distro keeps it running on newer ones; building on NixOS isn't supported,
because linuxdeploy can't find GTK's files in the Nix store and the result would depend on `/nix/store`.

## Version and updates

In the app, the **ⓘ** button at the top opens the About screen: it shows the version and how this copy was installed,
and **check for updates** compares it with the latest release on GitHub. The app only goes online when you press that button.

From the terminal:

```bash
tomecraft --version
```

```bash
tomecraft version
```

```bash
tomecraft update
```

`tomecraft version` also says how it was installed; `tomecraft update` checks GitHub and prints the steps to update.

How an update is installed depends on how Tomecraft was installed:

| Installed as | Updating |
|---|---|
| AppImage | The About screen downloads the new AppImage, checks it against the release's `SHA256SUMS`, and puts it in place of the old file (same name, so shortcuts keep working). Then **restart now**. |
| .deb | Download the new .deb from the release, then `sudo apt install ./Tomecraft_<version>_<arch>.deb`. |
| Nix profile | `nix profile upgrade tomecraft` (or `tomecraft-cli`). |
| NixOS or Home Manager | In your system flake: `nix flake update tomecraft`, then `sudo nixos-rebuild switch --flake .` (or `home-manager switch --flake .`). |
| `nix run` | `nix run github:isaacvarg/tomecraft --refresh` |
| From a checkout | `git pull`, then build again. |

The install is recognised from where the program lives: `$APPIMAGE` for an AppImage, `/nix/store` for Nix
(and which Nix profile links to it), `/usr` for the .deb.

### Where libpdfium comes from

| Build | libpdfium | Found through |
|---|---|---|
| `nix develop`, `nix build` | nixpkgs' `pdfium` | `PDFIUM_DYNAMIC_LIB_PATH` |
| AppImage, .deb | [bblanchon/pdfium-binaries](https://github.com/bblanchon/pdfium-binaries), pinned and checksummed in `scripts/fetch-pdfium.sh` | `usr/lib/tomecraft/` next to `usr/bin/` |

`crates/render` looks in `$PDFIUM_DYNAMIC_LIB_PATH`, then next to the executable, then in `../lib/tomecraft/` relative to it, then in the system library path.
To bump pdfium, change the release and checksums in `scripts/fetch-pdfium.sh`.
Keep it at or above the API level set in `crates/render/Cargo.toml`.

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

For a printer without automatic duplex, write fronts and backs files per signature
(`--reverse-backs`/`--no-reverse-backs` and `--rotate-backs`/`--no-rotate-backs` adjust the backs):

```bash
cargo run -p tomecraft-cli -- export book.pdf -o book-booklet.pdf --manual-duplex
```

Write the two-sheet test print that checks those settings:

```bash
cargo run -p tomecraft-cli -- test-sheet test.pdf --paper a4
```

Type-check the frontend:

```bash
pnpm check
```

Build an AppImage and .deb outside the container (on a non-Nix distro with Tauri's prerequisites installed).
First fetch libpdfium into `src-tauri/pdfium/`, where the bundler picks it up:

```bash
scripts/fetch-pdfium.sh
```

```bash
cargo tauri build
```

### Releasing

1. Bump `version` in `Cargo.toml` (and `package.json` to match), and commit.
2. Tag the commit and push the tag:

   ```bash
   git tag v0.2.0 && git push origin v0.2.0
   ```

The release workflow checks that the tag matches `Cargo.toml`, builds the AppImage and .deb for x86_64 and arm64 in the
Ubuntu 22.04 container, and publishes them with `SHA256SUMS`. The AppImage updater needs that file, and expects Tauri's
file names (`Tomecraft_<version>_<arch>.AppImage`).

### Notes

- Flakes only see files tracked by git, so `git add` new files before `nix develop` or `nix build` picks them up.
- After changing `pnpm-lock.yaml`, update the `pnpmDeps` hash in `flake.nix`: set it to `lib.fakeHash`, run `nix build`, and copy the hash from the error.
- With NVIDIA's own driver the app sets `WEBKIT_DISABLE_DMABUF_RENDERER=1` for itself, because WebKitGTK can show a blank
  window there. It makes animations slower. Set the variable to `1` if you get a blank window on another GPU, or to `0` to
  try the fast path on NVIDIA.
- Regenerate app icons after editing `assets/icon.svg`:
  `magick -background none -density 300 assets/icon.svg -resize 1024x1024 assets/icon.png && cargo tauri icon assets/icon.png -o src-tauri/icons`
  (then delete the generated `android/`, `ios/` and `Square*` files).

## Status

- [x] Signature imposition (sheets per signature, blank padding, back cover kept last, duplex flip or one side at a time)
- [x] Spread detection and page mapping (pure logic)
- [x] Signatures screen wired to the core
- [x] Read PDFs and render thumbnails (pdfium-render)
- [x] Import screen: file picker, drag-and-drop, open from the command line
- [x] Pages screen: split or keep each spread
- [x] Pages screen: reorder, adjust split point
- [x] Write the imposed PDF (lopdf), with crop-based splitting, creep, fold and collation marks
- [x] Export screen and `tomecraft export` command
- [x] One PDF per signature
- [x] Printing one side at a time (no automatic duplex): fronts and backs files, back-side options, test sheet
- [x] Package for NixOS (flake package) and AppImage with pdfium bundled
- [x] Version on the About screen and `tomecraft version`; update check; AppImage self-update; release workflow
