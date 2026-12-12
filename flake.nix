{
  description = "Tomecraft: turn RPG book PDFs into print-ready bookbinding signatures";

  inputs.nixpkgs.url = "github:NixOS/nixpkgs/nixos-unstable";

  outputs = { self, nixpkgs }:
    let
      systems = [ "x86_64-linux" "aarch64-linux" ];
      forAll = f: nixpkgs.lib.genAttrs systems (system: f nixpkgs.legacyPackages.${system});
    in
    {
      devShells = forAll (pkgs:
        let
          # Native libraries Tauri 2 links against on Linux.
          tauriLibs = with pkgs; [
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
        in
        {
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
            ] ++ tauriLibs;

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
