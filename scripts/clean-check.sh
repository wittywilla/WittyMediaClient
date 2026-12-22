#!/usr/bin/env bash
# The app needs nothing installed to play: run on a release build with FFmpeg bundled (scripts/bundle-ffmpeg.sh). It
# checks the app and its libraries load nothing media-shaped from the system, then plays a clip with no window and no
# sound (`--selftest-play`), which fails unless pictures came and the clock ran.
#
#   bash scripts/clean-check.sh <folder with the app> <clip> [all|libraries|play]
#
# Linux plays it in a bare container of the oldest distribution the release is for ($CLEAN_IMAGE, default
# ubuntu:22.04, the one it is built in: scripts/linux-baseline.sh), with no FFmpeg, mpv or VLC; Windows and macOS on
# the machine, after the library check. `libraries` only checks what the app loads (for a build made for another
# machine, such as Windows on ARM from an x86-64 one); `play` only plays (on that other machine).
set -euo pipefail
DIR="$(cd "$1" && pwd)"
CLIP="$2"
MODE="${3:-all}"
fail() { echo "clean-check: $*" >&2; exit 1; }
case "$(uname -s)" in
  Linux)
    cp "$CLIP" "$DIR/clip"
    # The bare image of the oldest system the release is for.
    docker run --rm -v "$DIR:/app:ro" "${CLEAN_IMAGE:-ubuntu:22.04}" sh -euc '
      # The system sound library is all a desktop has to have; nothing that plays, and no web view.
      apt-get update -qq
      apt-get install -y -qq --no-install-recommends libasound2t64 >/dev/null 2>&1 \
        || apt-get install -y -qq --no-install-recommends libasound2 >/dev/null
      if command -v ffmpeg mpv vlc >/dev/null 2>&1 || ls /usr/lib/*/libavcodec* /usr/lib/*/libmpv* 2>/dev/null; then
        echo "the container has a player"; exit 1
      fi
      ldd /app/witty-client
      if ldd /app/witty-client | grep -q "not found"; then echo "a library is missing"; exit 1; fi
      if ldd /app/witty-client | grep -E "lib(av|sw|va)" | grep -qv "=> /app/"; then echo "FFmpeg is not the bundled one"; exit 1; fi
      /app/witty-client --selftest-play /app/clip
      # The web view is opened with the first view, and finds all it needs once the system has WebKitGTK.
      apt-get install -y -qq --no-install-recommends libwebkit2gtk-4.1-0 libudev1 >/dev/null
      if ldd /app/libwitty_webview_gtk.so | grep "not found"; then echo "the web view lacks a library"; exit 1; fi'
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
    if [ "$MODE" = play ]; then
      "$DIR/witty-client.exe" --selftest-play "$CLIP"
      echo "clean-check: the app plays with only what it brings"
      exit 0
    fi
    OBJDUMP="$(rustc --print sysroot)/lib/rustlib/$(rustc -vV | sed -n 's/^host: //p')/bin/llvm-objdump.exe"
    bundled="$(cd "$DIR" && ls *.dll 2>/dev/null | tr 'A-Z' 'a-z')"
    for f in "$DIR/witty-client.exe" "$DIR"/*.dll; do
      for dll in $("$OBJDUMP" -p "$f" | sed -n 's/.*DLL Name: //p' | tr 'A-Z' 'a-z'); do
        echo "$bundled" | grep -qx "$dll" && continue
        # Names of Windows' own functions rather than files: the system finds the library behind each (API sets).
        case "$dll" in api-ms-win-*|ext-ms-win-*) continue ;; esac
        # Only Windows' own: what every Windows has in System32.
        [ -f "/c/Windows/System32/$dll" ] || fail "$(basename "$f") needs $dll, which Windows doesn't have"
        case "$dll" in vcruntime*|msvcp*|libgcc*|libstdc*|libwinpthread*|libc++*|libunwind*) fail "$(basename "$f") needs $dll" ;; esac
      done
    done
    if [ "$MODE" = libraries ]; then
      echo "clean-check: the app loads only Windows' own libraries and what it brings"
      exit 0
    fi
    "$DIR/witty-client.exe" --selftest-play "$CLIP"
    ;;
  *) fail "no check for $(uname -s)" ;;
esac
echo "clean-check: the app plays with only what it brings"
