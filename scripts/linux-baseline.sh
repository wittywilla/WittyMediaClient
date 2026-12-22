#!/usr/bin/env bash
# Builds the Linux release app, with its FFmpeg bundled, inside Ubuntu 22.04: a program links against the C library of
# the system it is built on and runs only where that one or a newer one is, so the release is built on the oldest
# system it is for (glibc 2.35), not on the newest. Uses docker, or podman where there is no docker; nothing is
# installed on the machine itself.
#
#   bash scripts/linux-baseline.sh <output folder>
#
# The output folder gets witty-client, its web view's library and FFmpeg's libraries beside it (scripts/bundle-ffmpeg.sh). The toolchains and
# FFmpeg are kept between runs in $WITTY_BASELINE_CACHE (default ~/.witty-baseline).
set -euo pipefail
HERE="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
OUT="$1"
mkdir -p "$OUT"
OUT="$(cd "$OUT" && pwd)"
CACHE="${WITTY_BASELINE_CACHE:-$HOME/.witty-baseline}"
mkdir -p "$CACHE"
IMAGE="${WITTY_BASELINE_IMAGE:-ubuntu:22.04}"
RUN="$(command -v docker || command -v podman)" || { echo "docker or podman is needed." >&2; exit 1; }
"$RUN" run --rm -v "$HERE:/src" -v "$CACHE:/cache" -v "$OUT:/out" -e CARGO_HOME=/cache/cargo -e RUSTUP_HOME=/cache/rustup \
  -e CARGO_TARGET_DIR=/cache/target -e DEBIAN_FRONTEND=noninteractive "$IMAGE" bash -euo pipefail -c '
  apt-get update -qq
  apt-get install -y -qq --no-install-recommends build-essential cmake ninja-build nasm pkg-config curl xz-utils bzip2 python3 ca-certificates \
    git clang libclang-dev libasound2-dev libwebkit2gtk-4.1-dev libudev-dev patchelf >/dev/null
  if [ ! -x /cache/cargo/bin/rustup ]; then
    curl -fsSL https://sh.rustup.rs | sh -s -- -y -q --profile minimal --default-toolchain none --no-modify-path
  fi
  export PATH=/cache/cargo/bin:$PATH
  cd /src
  # Git asks whose the checkout is, as the owner differs inside the container.
  git config --global --add safe.directory "*"
  FFMPEG_DIR="$(bash scripts/ffmpeg.sh /cache/ffmpeg)"
  export FFMPEG_DIR
  cargo build --locked --release -p witty-client -p witty-webview-gtk
  cp /cache/target/release/{witty-client,libwitty_webview_gtk.so} /out/
  bash scripts/bundle-ffmpeg.sh "$FFMPEG_DIR" /out/witty-client
  echo "Built in $(. /etc/os-release && echo "$PRETTY_NAME"), C library $(ldd --version | head -n 1 | sed "s/.* //")"'
ls -l "$OUT"
