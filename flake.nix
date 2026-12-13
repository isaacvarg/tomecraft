{
  description = "Tomecraft: turn RPG book PDFs into print-ready bookbinding signatures";

  inputs.nixpkgs.url = "github:NixOS/nixpkgs/nixos-unstable";

  outputs = { self, nixpkgs }:
    let
      systems = [ "x86_64-linux" "aarch64-linux" ];
      forAll = f: nixpkgs.lib.genAttrs systems (system: f nixpkgs.legacyPackages.${system});

      # Native libraries Tauri 2 links against on Linux.
      tauriLibs = pkgs: with pkgs; [
        webkitgtk_4_1
        gtk3
        libsoup_3
        glib
        glib-networking
        cairo
        pango
        gdk-pixbuf
        atk
        librsvg
        openssl
      ];

      version = (builtins.fromTOML (builtins.readFile ./Cargo.toml)).workspace.package.version;

      # Only the files the builds need, so README edits don't trigger rebuilds.
      src = pkgs: pkgs.lib.fileset.toSource {
        root = ./.;
        fileset = pkgs.lib.fileset.unions [
          ./Cargo.toml
          ./Cargo.lock
          ./crates
          ./src-tauri
          ./src
          ./index.html
          ./package.json
          ./pnpm-lock.yaml
          ./svelte.config.js
          ./tsconfig.json
          ./vite.config.ts
        ];
      };

      meta = pkgs: {
        description = "Turn RPG book PDFs into print-ready bookbinding signatures";
        license = with pkgs.lib.licenses; [ mit asl20 ];
        platforms = systems;
      };

      # The `tomecraft` command-line tool. It doesn't render, so it needs no pdfium.
      cli = pkgs: pkgs.rustPlatform.buildRustPackage {
        pname = "tomecraft-cli";
        inherit version;
        src = src pkgs;
        cargoLock.lockFile = ./Cargo.lock;

        cargoBuildFlags = [ "-p" "tomecraft-cli" ];
        # The update check's TLS (rustls with aws-lc) links nixpkgs' aws-lc.
        nativeBuildInputs = [ pkgs.pkg-config ];
        buildInputs = [ pkgs.aws-lc ];
        # The app crate needs WebKitGTK to build, so test the rest of the workspace.
        cargoTestFlags = [ "-p" "tomecraft-core" "-p" "tomecraft-render" "-p" "tomecraft-export" "-p" "tomecraft-update" "-p" "tomecraft-cli" ];
        preCheck = ''
          export PDFIUM_DYNAMIC_LIB_PATH=${pkgs.pdfium}/lib
        '';

        meta = meta pkgs // { mainProgram = "tomecraft"; };
      };

      # The Tauri desktop app, built through its .deb bundle by cargo-tauri.hook.
      app = pkgs: pkgs.rustPlatform.buildRustPackage (finalAttrs: {
        pname = "tomecraft";
        inherit version;
        src = src pkgs;
        cargoLock.lockFile = ./Cargo.lock;

        pnpmDeps = pkgs.fetchPnpmDeps {
          inherit (finalAttrs) pname version src;
          inherit (pkgs) pnpm;
          fetcherVersion = 5;
          hash = "sha256-jKUzUeI/Nqrzl/bC3YqY1DpOj2n598iAI59Mfn8GpfA=";
        };

        nativeBuildInputs = with pkgs; [
          cargo-tauri.hook
          nodejs_24
          pnpm
          pnpmConfigHook
          pkg-config
          wrapGAppsHook3
        ];

        # aws-lc: for the update check's TLS, as in the CLI.
        buildInputs = (tauriLibs pkgs) ++ [ pkgs.gsettings-desktop-schemas pkgs.aws-lc ];

        buildAndTestSubdir = "src-tauri";

        # The .deb normally carries a downloaded libpdfium (see
        # scripts/fetch-pdfium.sh); here nixpkgs' pdfium is used instead.
        tauriBuildFlags = [ "--config" ''{"bundle":{"linux":{"deb":{"files":null}}}}'' ];

        # Tests run in the CLI package; the app crate's would rebuild everything.
        doCheck = false;

        preFixup = ''
          gappsWrapperArgs+=(
            --set-default PDFIUM_DYNAMIC_LIB_PATH "${pkgs.pdfium}/lib"
            # Same workaround as the dev shell: avoids blank windows with
            # WebKitGTK on some GPU/Wayland setups (notably NVIDIA).
            --set-default WEBKIT_DISABLE_DMABUF_RENDERER 1
          )
        '';

        meta = meta pkgs // { mainProgram = "tomecraft-app"; };
      });
    in
    {
      packages = forAll (pkgs: rec {
        tomecraft = app pkgs;
        tomecraft-cli = cli pkgs;
        default = tomecraft;
      });

      apps = forAll (pkgs:
        let p = self.packages.${pkgs.stdenv.hostPlatform.system}; in
        {
          default = {
            type = "app";
            program = pkgs.lib.getExe p.tomecraft;
            meta.description = "Tomecraft desktop app";
          };
          cli = {
            type = "app";
            program = pkgs.lib.getExe p.tomecraft-cli;
            meta.description = "Tomecraft command-line tool";
          };
        });

      devShells = forAll (pkgs: {
        default = pkgs.mkShell {
          packages = with pkgs; [
            # Rust
            rustc
            cargo
            clippy
            rustfmt
            rust-analyzer
            cargo-tauri

            # Frontend
            nodejs_24
            pnpm

            # Build helpers
            pkg-config
            imagemagick # for regenerating app icons

            # PDF rendering (thumbnails)
            pdfium
          ] ++ tauriLibs pkgs;

          # pdfium-render loads libpdfium at runtime from here.
          PDFIUM_DYNAMIC_LIB_PATH = "${pkgs.pdfium}/lib";

          # TLS + GSettings schemas so file dialogs and https work in the webview.
          GIO_MODULE_DIR = "${pkgs.glib-networking}/lib/gio/modules";

          shellHook = ''
            export XDG_DATA_DIRS="${pkgs.gsettings-desktop-schemas}/share/gsettings-schemas/${pkgs.gsettings-desktop-schemas.name}:${pkgs.gtk3}/share/gsettings-schemas/${pkgs.gtk3.name}:$XDG_DATA_DIRS"
            # Avoids blank windows with WebKitGTK on some GPU/Wayland setups (notably NVIDIA).
            # Remove this line if rendering is fine without it.
            export WEBKIT_DISABLE_DMABUF_RENDERER=1
          '';
        };
      });
    };
}
