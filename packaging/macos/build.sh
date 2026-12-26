#!/bin/bash
# Builds the release app for this Mac and its disk image: build.sh <output folder>
# FFmpeg is made by scripts/ffmpeg.sh in $WITTY_FFMPEG (default ~/.witty-ffmpeg); WITTY_VERSION as for any build.
set -euo pipefail
mkdir -p "$1"
out=$(cd "$1" && pwd)
cd "$(dirname "$0")/../.."
export MACOSX_DEPLOYMENT_TARGET=12.0
FFMPEG_DIR=$(bash scripts/ffmpeg.sh "${WITTY_FFMPEG:-$HOME/.witty-ffmpeg}" | tail -n 1)
export FFMPEG_DIR
. packaging/private-paths.sh
cargo build --locked --release -p witty-client
built=${CARGO_TARGET_DIR:-target}/release
dist=$(mktemp -d)
trap 'rm -rf "$dist"' EXIT
cp "$built/witty-client" "$built/witty-version.env" "$dist/"
bash scripts/bundle-ffmpeg.sh "$FFMPEG_DIR" "$dist/witty-client"
# Nothing from Homebrew or the toolchain, everything runs on the oldest system, and it starts.
for f in "$dist/witty-client" "$dist"/*.dylib; do
	! otool -L "$f" | tail -n +2 | grep -E "/opt/homebrew/|/usr/local/|$FFMPEG_DIR" || { echo "$f loads a library from this Mac" >&2; exit 1; }
	minos=$(vtool -show-build "$f" | awk '$1 == "minos" { print $2 }')
	[ "${minos%%.*}" -le 12 ] || { echo "$f needs macOS $minos" >&2; exit 1; }
done
"$dist/witty-client" --version
no_private_paths "$dist"
bash packaging/macos/bundle.sh "$dist" "$out"
