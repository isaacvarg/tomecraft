#!/usr/bin/env bash
# Download a pinned libpdfium build from bblanchon/pdfium-binaries into
# src-tauri/pdfium/, where `cargo tauri build` picks it up for the AppImage
# and the .deb (see bundle.linux in src-tauri/tauri.conf.json).
#
# Usage: scripts/fetch-pdfium.sh [x64|arm64]   (defaults to this machine)
set -euo pipefail

# Keep this close to nixpkgs' pdfium (8110) and at or above the API level
# pdfium-render is built for (pdfium_7881 in crates/render/Cargo.toml).
release="chromium/8111"

arch="${1:-}"
if [ -z "$arch" ]; then
  case "$(uname -m)" in
    x86_64) arch=x64 ;;
    aarch64 | arm64) arch=arm64 ;;
    *) echo "unsupported machine: $(uname -m)" >&2; exit 1 ;;
  esac
fi

case "$arch" in
  x64) sha256="bdc60126399f39fe768566a18d4be055a7b3681bc9e248e8a6656b4f6cae0aa2" ;;
  arm64) sha256="042de247138f96341534cccf24ed21c2550a7245b936bb4a60d2340120000f05" ;;
  *) echo "unknown arch: $arch (expected x64 or arm64)" >&2; exit 1 ;;
esac

root="$(cd "$(dirname "$0")/.." && pwd)"
dest="$root/src-tauri/pdfium"
tmp="$(mktemp -d)"
trap 'rm -rf "$tmp"' EXIT

url="https://github.com/bblanchon/pdfium-binaries/releases/download/$release/pdfium-linux-$arch.tgz"
echo "Fetching $url"
curl -fsSL -o "$tmp/pdfium.tgz" "$url"
echo "$sha256  $tmp/pdfium.tgz" | sha256sum -c --quiet -

mkdir -p "$tmp/x"
tar -xzf "$tmp/pdfium.tgz" -C "$tmp/x" lib/libpdfium.so LICENSE
mkdir -p "$dest"
install -m 0755 "$tmp/x/lib/libpdfium.so" "$dest/libpdfium.so"
install -m 0644 "$tmp/x/LICENSE" "$dest/LICENSE"
echo "$release $arch" >"$dest/VERSION"
echo "Installed $dest/libpdfium.so ($release, $arch)"
