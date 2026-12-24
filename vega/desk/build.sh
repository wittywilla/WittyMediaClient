#!/usr/bin/env bash
# Builds the app for a desk (desk.c) on a Linux computer with an x86-64 processor, and prints where the program is.
#
#   FFMPEG_DIR=<folder> bash vega/desk/build.sh
#
# Needs a C compiler and Mesa's EGL and OpenGL ES headers (Debian: libegl-dev libgles-dev).
#
# SPDX-License-Identifier: GPL-3.0-only
set -euo pipefail
HERE="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
cd "$HERE/../.."
TARGET=x86_64-unknown-linux-gnu
export RUSTFLAGS="${RUSTFLAGS:-} --cfg vega"
cargo rustc -p witty-vega --target "$TARGET" --crate-type staticlib "$@"
OUT="${CARGO_TARGET_DIR:-target}/$TARGET/debug"
cc -O1 -g -Wall -Wextra vega/desk/desk.c "$OUT/libwitty_vega.a" -o "$OUT/witty-desk" \
  -L"$FFMPEG_DIR/lib" -Wl,-rpath,"$FFMPEG_DIR/lib" -Wl,--gc-sections \
  -lavformat -lavfilter -lavcodec -lswscale -lswresample -lavutil -lEGL -lGLESv2 -lpthread -ldl -lm
echo "$OUT/witty-desk"
