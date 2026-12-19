#!/usr/bin/env bash
# Builds the FFmpeg the app plays with and bundles: WittyMediaPlayer's own minimal LGPL build, made by its own scripts
# at the commit Cargo.toml pins wmp-media to, so the app and the player always have the same one. Prints the folder to
# give cargo as FFMPEG_DIR. Nothing is installed on the system; everything lands in the toolchain folder.
#
#   bash scripts/ffmpeg.sh [toolchain folder]        (default: $WMP_TOOLCHAIN, else ~/.witty-ffmpeg)
#
# Linux and macOS need what WittyMediaPlayer's scripts/setup-toolchain-unix.sh lists (a C compiler, make, CMake, Ninja,
# NASM, curl, xz); Windows runs it in MSYS2's MINGW64 shell (scripts/setup-toolchain.sh there installs its own tools).
set -euo pipefail

HERE="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
REV="$(sed -n 's/^wmp-media = .*rev = "\([0-9a-f]*\)".*/\1/p' "$HERE/Cargo.toml")"
[ -n "$REV" ] || { echo "Cargo.toml pins no wmp-media commit." >&2; exit 1; }
T="${1:-${WMP_TOOLCHAIN:-$HOME/.witty-ffmpeg}}"
mkdir -p "$T"
T="$(cd "$T" && pwd)"
SRC="$T/wmp-$REV"
if [ ! -f "$SRC/scripts/ffmpeg-components.sh" ]; then
  rm -rf "$SRC"
  mkdir -p "$SRC"
  git -C "$SRC" init -q
  git -C "$SRC" fetch -q --depth 1 https://github.com/wittywilla/WittyMediaPlayer "$REV"
  git -C "$SRC" checkout -q FETCH_HEAD
fi
export WMP_TOOLCHAIN="$T"
P="$T/ffmpeg-min"
case "$(uname -s)" in
  MINGW*|MSYS*)
    bash "$SRC/scripts/setup-toolchain.sh" >&2
    # Rust's MSVC target links import libraries by their MSVC names (avcodec.lib), which FFmpeg's MinGW build puts
    # beside the DLLs; made from the DLLs' own exports where it didn't.
    for dll in "$P"/bin/av*.dll "$P"/bin/sw*.dll; do
      name="$(basename "$dll" .dll)"
      base="${name%-*}"
      if [ -f "$P/bin/$base.lib" ]; then
        cp "$P/bin/$base.lib" "$P/lib/$base.lib"
      elif [ ! -f "$P/lib/$base.lib" ]; then
        command -v gendef >/dev/null || pacman -S --needed --noconfirm mingw-w64-x86_64-tools-git >&2
        gendef - "$dll" > "$T/$base.def"
        dlltool -m i386:x86-64 -d "$T/$base.def" -l "$P/lib/$base.lib" -D "$name.dll"
      fi
    done
    ;;
  *) bash "$SRC/scripts/setup-toolchain-unix.sh" >&2 ;;
esac
echo "$P"
