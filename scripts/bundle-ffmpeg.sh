#!/usr/bin/env bash
# Puts the FFmpeg the app was built with beside it, and makes the app load that one and nothing from the system: the
# libraries go in the app's own folder (Linux and Windows) or beside it under @rpath (macOS).
#
#   bash scripts/bundle-ffmpeg.sh <FFMPEG_DIR> <the app's binary>
set -euo pipefail
FF="$1"
BIN="$2"
DIR="$(cd "$(dirname "$BIN")" && pwd)"
case "$(uname -s)" in
  Linux)
    # libva with it, where FFmpeg decodes in hardware through it: the graphics drivers it loads are the system's.
    for lib in "$FF"/lib/libav*.so.* "$FF"/lib/libsw*.so.* "$FF"/lib/libva*.so.*; do
      [ -e "$lib" ] || continue
      # The names the libraries are asked for by (libavcodec.so.62), as real files.
      name="$(basename "$lib")"
      case "$name" in *.so.[0-9]*.[0-9]*) continue ;; esac
      cp -L "$lib" "$DIR/$name"
    done
    patchelf --set-rpath '$ORIGIN' "$BIN"
    for lib in "$DIR"/libav*.so.* "$DIR"/libsw*.so.* "$DIR"/libva*.so.*; do
      [ ! -e "$lib" ] || patchelf --set-rpath '$ORIGIN' "$lib"
    done
    ;;
  Darwin)
    refs() { otool -L "$1" | awk 'NR > 1 { print $1 }' | grep -E "^$FF/lib/|^@rpath/lib(av|sw)" || true; }
    for ref in $(refs "$BIN"); do cp -L "$FF/lib/$(basename "$ref")" "$DIR/"; done
    # What the libraries need of each other.
    for _ in 1 2; do
      for d in "$DIR"/libav*.dylib "$DIR"/libsw*.dylib; do
        for ref in $(refs "$d"); do [ -f "$DIR/$(basename "$ref")" ] || cp -L "$FF/lib/$(basename "$ref")" "$DIR/"; done
      done
    done
    chmod u+w "$DIR"/lib*.dylib
    for f in "$BIN" "$DIR"/libav*.dylib "$DIR"/libsw*.dylib; do
      [ "$f" = "$BIN" ] || install_name_tool -id "@rpath/$(basename "$f")" "$f"
      for ref in $(refs "$f"); do install_name_tool -change "$ref" "@rpath/$(basename "$ref")" "$f"; done
    done
    install_name_tool -add_rpath "@executable_path" "$BIN" 2>/dev/null || true
    for f in "$BIN" "$DIR"/lib*.dylib; do codesign --force --sign - "$f"; done
    ;;
  MINGW*|MSYS*|CYGWIN*)
    cp "$FF"/bin/av*.dll "$FF"/bin/sw*.dll "$DIR/"
    # The MinGW runtime libraries they need, when the build has any (scripts/ffmpeg.sh).
    for lib in "$FF"/runtime/*.dll; do
      if [ -f "$lib" ]; then cp "$lib" "$DIR/"; fi
    done
    ;;
  *) echo "No bundling for $(uname -s)." >&2; exit 1 ;;
esac
echo "FFmpeg is beside $BIN"
