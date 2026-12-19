#!/usr/bin/env bash
# The app needs nothing installed to play: run on a release build with FFmpeg bundled (scripts/bundle-ffmpeg.sh). It
# checks the app and its libraries load nothing media-shaped from the system, then plays a clip with no window and no
# sound (`--selftest-play`), which fails unless pictures came and the clock ran.
#
#   bash scripts/clean-check.sh <folder with the app> <clip>
#
# Linux plays it in a bare container of the build's own distribution (no FFmpeg, mpv or VLC); Windows and macOS on the machine, after the
# library check.
set -euo pipefail
DIR="$(cd "$1" && pwd)"
CLIP="$2"
fail() { echo "clean-check: $*" >&2; exit 1; }
case "$(uname -s)" in
  Linux)
    cp "$CLIP" "$DIR/clip"
    # The bare image of the system it was built on, so its C library is as new as the build's.
    . /etc/os-release
    docker run --rm -v "$DIR:/app:ro" "$ID:$VERSION_ID" sh -euc '
      # The system sound library is all a desktop has to have; nothing that plays.
      apt-get update -qq && apt-get install -y -qq --no-install-recommends libasound2t64 >/dev/null
      if command -v ffmpeg mpv vlc >/dev/null 2>&1 || ls /usr/lib/*/libavcodec* /usr/lib/*/libmpv* 2>/dev/null; then
        echo "the container has a player"; exit 1
      fi
      ldd /app/witty-client
      if ldd /app/witty-client | grep -q "not found"; then echo "a library is missing"; exit 1; fi
      if ldd /app/witty-client | grep -E "lib(av|sw)" | grep -qv "=> /app/"; then echo "FFmpeg is not the bundled one"; exit 1; fi
      /app/witty-client --selftest-play /app/clip'
    rm -f "$DIR/clip"
    ;;
  Darwin)
    BIN="$DIR/witty-client"
    for f in "$BIN" "$DIR"/lib*.dylib; do
      if otool -L "$f" | awk 'NR > 1 { print $1 }' | grep -E "^(/opt/homebrew|/usr/local)/"; then
        fail "$(basename "$f") loads a library from Homebrew"
      fi
    done
    env -u DYLD_LIBRARY_PATH -u DYLD_FALLBACK_LIBRARY_PATH "$BIN" --selftest-play "$CLIP"
    ;;
  MINGW*|MSYS*|CYGWIN*)
    OBJDUMP="$(rustc --print sysroot)/lib/rustlib/x86_64-pc-windows-msvc/bin/llvm-objdump.exe"
    bundled="$(cd "$DIR" && ls *.dll 2>/dev/null | tr 'A-Z' 'a-z')"
    for f in "$DIR/witty-client.exe" "$DIR"/*.dll; do
      for dll in $("$OBJDUMP" -p "$f" | sed -n 's/.*DLL Name: //p' | tr 'A-Z' 'a-z'); do
        echo "$bundled" | grep -qx "$dll" && continue
        # Only Windows' own: what every Windows has in System32.
        [ -f "/c/Windows/System32/$dll" ] || fail "$(basename "$f") needs $dll, which Windows doesn't have"
        case "$dll" in vcruntime*|msvcp*|libgcc*|libstdc*|libwinpthread*) fail "$(basename "$f") needs $dll" ;; esac
      done
    done
    "$DIR/witty-client.exe" --selftest-play "$CLIP"
    ;;
  *) fail "no check for $(uname -s)" ;;
esac
echo "clean-check: the app plays with only what it brings"
