#!/usr/bin/env bash
# Builds the release app on this Linux machine and every package of it: build.sh <output folder>
# The app needs a C library at least as new as the one it is built with; scripts/linux-baseline.sh builds in the oldest
# system a release is for, where docker or podman is. Needs the build packages that script lists, and patchelf.
# WITTY_VERSION as for any build; FFmpeg is made in $WITTY_FFMPEG (default ~/.witty-ffmpeg).
set -euo pipefail
mkdir -p "$1"
out=$(cd "$1" && pwd)
cd "$(dirname "$0")/../.."
FFMPEG_DIR=$(bash scripts/ffmpeg.sh "${WITTY_FFMPEG:-$HOME/.witty-ffmpeg}" | tail -n 1)
export FFMPEG_DIR
. packaging/private-paths.sh
cargo build --locked --release -p witty-client -p web-view-library
built=${CARGO_TARGET_DIR:-target}/release
dist=$out/app
rm -rf "$dist"
mkdir -p "$dist"
cp "$built/witty-client" "$built/libwitty_webview_gtk.so" "$dist/"
bash scripts/bundle-ffmpeg.sh "$FFMPEG_DIR" "$dist/witty-client"
bash packaging/linux/check.sh "$dist"
env -u LD_LIBRARY_PATH "$dist/witty-client" --version
no_private_paths "$dist"
. "$built/witty-version.env"
bash packaging/linux/appimage.sh "$dist" "$APP_VERSION" "$out"
bash packaging/linux/package.sh "$dist" "$APP_VERSION" "$out"
