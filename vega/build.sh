#!/usr/bin/env bash
# Builds WittyMediaClient for Vega OS (Fire TV) into a .vpkg.
#
#   WITTY_FFMPEG=<folder> bash vega/build.sh <armv7|aarch64|x86_64>
#
# armv7 is every Fire TV there is; aarch64 and x86_64 are the SDK's virtual device, on an Apple and on an Intel or AMD
# computer. WITTY_FFMPEG is where FFmpeg's shared libraries for that architecture are, with lib/ in it.
#
# The package holds no folder of the building computer and no path with its user's name in it (packaging/private-paths.sh);
# the build stops if it would. FFmpeg writes the folders it was built from into itself: build it outside the home folder.
#
# Also read: VEGA_ENV (the SDK's env file, else ~/vega/env), WITTY_RUST_TARGET (the Rust target, else the one below),
# RUSTFLAGS (added to), CARGO_TARGET_DIR.
#
# Exits 2 when the SDK is not installed.
#
# SPDX-License-Identifier: GPL-3.0-only
set -euo pipefail

HERE="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
ROOT="$(dirname "$HERE")"
ARCH="${1:-}"

case "$ARCH" in
  # The processor of the Fire TV sticks in 32 bits, with NEON.
  armv7) TARGET=armv7-unknown-linux-gnueabihf; FLAGS="-C target-cpu=cortex-a7 -C target-feature=+neon,+vfp4" ;;
  aarch64) TARGET=aarch64-unknown-linux-gnu; FLAGS="" ;;
  x86_64) TARGET=x86_64-unknown-linux-gnu; FLAGS="" ;;
  *) echo "Usage: WITTY_FFMPEG=<folder> bash vega/build.sh <armv7|aarch64|x86_64>" >&2; exit 1 ;;
esac
TARGET="${WITTY_RUST_TARGET:-$TARGET}"

# 1. The SDK.
VEGA_ENV="${VEGA_ENV:-$HOME/vega/env}"
if [ ! -f "$VEGA_ENV" ]; then
  cat >&2 <<EOF
The Vega SDK is not installed: there is no $VEGA_ENV.

Its terms are for the owner of this project to accept, so nothing here installs it. The owner has to do that:
  https://developer.amazon.com/docs/vega/2.0/install-vega-sdk
Then run this again.
EOF
  exit 2
fi
set +u
# shellcheck disable=SC1090
source "$VEGA_ENV"
set -u
if ! command -v vega >/dev/null; then
  echo "$VEGA_ENV is there, but it gives no 'vega' command. The SDK has to be installed again by the owner." >&2
  exit 2
fi

FFMPEG="${WITTY_FFMPEG:-}"
if [ -z "$FFMPEG" ] || [ ! -d "$FFMPEG/lib" ]; then
  echo "WITTY_FFMPEG has to name the folder with FFmpeg's shared libraries for $ARCH, with lib/ in it." >&2
  exit 1
fi
FFMPEG="$(cd "$FFMPEG" && pwd)"

# 2. The Rust library.
cd "$ROOT"
export RUSTFLAGS="${RUSTFLAGS:-} --cfg vega $FLAGS"
# Also sets CFLAGS and CXXFLAGS, which CMake reads for the glue.
. packaging/private-paths.sh
cargo rustc -p witty-vega --release --target "$TARGET" --crate-type staticlib
LIB="${CARGO_TARGET_DIR:-$ROOT/target}/$TARGET/release/libwitty_vega.a"
case "$LIB" in /*) ;; *) LIB="$ROOT/$LIB" ;; esac
[ -f "$LIB" ] || { echo "cargo made no $LIB" >&2; exit 1; }

# 3. The glue and the package. The SDK's own tool runs CMake, with a toolchain only it knows how to set up. It is not
# documented to pass -D on, so CMakeLists.txt reads the two paths from this file.
mkdir -p "$HERE/inputs"
cat > "$HERE/inputs/$ARCH.cmake" <<EOF
set(WITTY_RUST_LIB [==[$LIB]==])
set(WITTY_FFMPEG [==[$FFMPEG]==])
EOF
cd "$HERE"
vega build -t "$ARCH" -b Release

OUT="$(find "$HERE/build/$ARCH-release" -name '*.vpkg' -print 2>/dev/null | head -n 1)"
[ -n "$OUT" ] || { echo "vega build ended, but there is no .vpkg in $HERE/build/$ARCH-release" >&2; exit 1; }
look=$(mktemp -d)
trap 'rm -rf "$look"' EXIT
unzip -q "$OUT" -d "$look" || { echo "Cannot open $OUT to see what it holds." >&2; rm -f "$OUT"; exit 1; }
no_private_paths "$look" || { rm -f "$OUT"; exit 1; }
echo "$OUT"
