# Build environment for the AppImage. Ubuntu 22.04 keeps the glibc baseline
# old enough for the AppImage to run on most current distros; building on
# NixOS would tie it to /nix/store. Used by scripts/build-appimage.sh.
FROM ubuntu:22.04

ARG RUST_VERSION=1.99.1
ARG NODE_VERSION=24.22.3
ARG PNPM_VERSION=12.9.0
ARG TAURI_CLI_VERSION=2.12.6

ENV DEBIAN_FRONTEND=noninteractive
RUN apt-get update && apt-get install -y --no-install-recommends \
      build-essential ca-certificates curl file pkg-config xz-utils \
      libwebkit2gtk-4.1-dev libgtk-3-dev libsoup-3.0-dev librsvg2-dev libssl-dev \
    && rm -rf /var/lib/apt/lists/*

ENV RUSTUP_HOME=/usr/local/rustup CARGO_HOME=/usr/local/cargo PATH=/usr/local/cargo/bin:/usr/local/node/bin:$PATH
RUN curl -fsSL https://sh.rustup.rs | sh -s -- -y --profile minimal --default-toolchain "$RUST_VERSION"

RUN set -eu; \
    case "$(uname -m)" in x86_64) a=x64 ;; aarch64) a=arm64 ;; *) exit 1 ;; esac; \
    f="node-v$NODE_VERSION-linux-$a.tar.xz"; \
    cd /tmp; \
    curl -fsSLO "https://nodejs.org/dist/v$NODE_VERSION/$f"; \
    curl -fsSL "https://nodejs.org/dist/v$NODE_VERSION/SHASUMS256.txt" | grep " $f\$" | sha256sum -c -; \
    mkdir /usr/local/node; tar -xJf "$f" -C /usr/local/node --strip-components=1; rm "$f"; \
    npm install -g "pnpm@$PNPM_VERSION" "@tauri-apps/cli@$TAURI_CLI_VERSION"
