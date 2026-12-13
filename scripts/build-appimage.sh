#!/usr/bin/env bash
# Build the AppImage, with libpdfium bundled, inside an Ubuntu 22.04 container.
# The AppImage lands in target/appimage/.
#
# Usage: scripts/build-appimage.sh   (needs Docker or Podman)
#        BUNDLES=appimage,deb scripts/build-appimage.sh   (the .deb too, as releases do)
set -euo pipefail

root="$(cd "$(dirname "$0")/.." && pwd)"
engine="${CONTAINER_ENGINE:-$(command -v docker || command -v podman)}"
image="tomecraft-appimage-build"
out="$root/target/appimage"
bundles="${BUNDLES:-appimage}"

"$engine" build -t "$image" "$root/scripts/appimage"
mkdir -p "$out"

# Build from a copy of the git-tracked files so the host's node_modules and
# target/ are left alone. The cargo cache volume makes rebuilds faster.
git -C "$root" ls-files -z --cached --others --exclude-standard \
  | tar -C "$root" --null -T - -cf - \
  | "$engine" run --rm -i \
      -v "$out:/out" \
      -v tomecraft-appimage-cargo:/usr/local/cargo/registry \
      -e APPIMAGE_EXTRACT_AND_RUN=1 \
      "$image" bash -euo pipefail -c "
        mkdir /build && cd /build && tar -xf -
        scripts/fetch-pdfium.sh
        pnpm install --frozen-lockfile
        tauri build --bundles $bundles
        cp target/release/bundle/appimage/*.AppImage /out/
        if [ -d target/release/bundle/deb ]; then cp target/release/bundle/deb/*.deb /out/; fi
        chown -R $(id -u):$(id -g) /out
      "

ls -1 "$out"
