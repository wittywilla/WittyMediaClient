#!/usr/bin/env bash
# Builds the FFmpeg the app plays with and bundles: WittyMediaPlayer's own build, made by its own scripts
# at the commit Cargo.toml pins wmp-media to, so the app and the player always have the same one. Prints the folder to
# give cargo as FFMPEG_DIR (the last line). Nothing is installed on the system; everything lands in the toolchain folder.
#
#   bash scripts/ffmpeg.sh [toolchain folder] [Rust target]   (default: $WMP_TOOLCHAIN, else ~/.witty-ffmpeg)
#
# With a Rust target (iPhone, iPad, Apple TV, Android, FreeBSD, Windows on ARM), WittyMediaPlayer's
# scripts/setup-toolchain-cross.sh builds it for that system instead: its top says what each needs. Then the lines
# before the folder are `export ...` lines for cargo (the sysroot, the linker), meant for `eval`:
#
#   out="$(bash scripts/ffmpeg.sh ~/.witty-ffmpeg aarch64-linux-android)"
#   eval "$(echo "$out" | grep '^export ')"; export FFMPEG_DIR="$(echo "$out" | tail -n 1)"
#
# A toolchain folder of "neutral" is one in /Users/Shared, for the packing scripts.
#
# Linux and macOS need what WittyMediaPlayer's scripts/setup-toolchain-unix.sh lists (a C compiler, make, CMake, Ninja,
# NASM, curl, xz); Windows runs it in MSYS2's MINGW64 shell (scripts/setup-toolchain.sh there installs its own tools).
set -euo pipefail

HERE="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
# WMP_REV takes the scripts of another player commit, where the pinned one's can't build (a download that moved).
REV="${WMP_REV:-$(sed -n 's/^wmp-media = .*rev = "\([0-9a-f]*\)".*/\1/p' "$HERE/Cargo.toml")}"
[ -n "$REV" ] || { echo "Cargo.toml pins no wmp-media commit." >&2; exit 1; }
T="${1:-${WMP_TOOLCHAIN:-$HOME/.witty-ffmpeg}}"
# FFmpeg writes the folder it is built in into its own libraries, so what is packed is built in one that names nobody
# ("neutral", on a Mac). It is this account's alone: another's libraries are never linked.
if [ "$T" = neutral ]; then
  T="/Users/Shared/witty-ffmpeg-$(id -u)"
  mkdir -p -m 700 "$T"
  [ -O "$T" ] && [ ! -L "$T" ] || { echo "$T belongs to someone else: name another folder" >&2; exit 1; }
fi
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
# Windows: make's line for each installed header makes FFmpeg 9.1's install command longer than Windows takes, which
# V=1 leaves out.
sed -i.bak 's|-s install >>|-s V=1 install >>|' "$SRC/scripts/setup-toolchain.sh"
if [ -n "${2:-}" ]; then
  # The player's cross script keeps a build whose options are the same, even from an older FFmpeg: that one goes here.
  want="$(sed -n 's/^FFMPEG_VERSION=//p' "$SRC/scripts/setup-toolchain-cross.sh")"
  built="$T/cross/$2/ffmpeg-min/include/libavutil/ffversion.h"
  [ ! -f "$built" ] || grep -q "FFMPEG_VERSION \"$want\"" "$built" || rm -rf "$T/cross/$2/ffmpeg-min"
  # The system's compiler names the oldest version itself. With these set, the programs FFmpeg runs on the building
  # machine are built for the device too, and macOS kills them.
  WMP_TOOLCHAIN="$T/cross" exec env -u IPHONEOS_DEPLOYMENT_TARGET -u TVOS_DEPLOYMENT_TARGET -u XROS_DEPLOYMENT_TARGET \
    bash "$SRC/scripts/setup-toolchain-cross.sh" "$2"
fi
export WMP_TOOLCHAIN="$T"
# The oldest macOS the app is for (packaging/macos/Info.plist): without it FFmpeg's libraries load only on a system as
# new as the one that built them. A folder built without it has to be removed, as it isn't rebuilt for this.
[ "$(uname -s)" != Darwin ] || export MACOSX_DEPLOYMENT_TARGET="${MACOSX_DEPLOYMENT_TARGET:-12.0}"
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
    # The MinGW runtime libraries FFmpeg's DLLs import (libwinpthread, for its clocks), which no Windows has: kept in
    # runtime/ for scripts/bundle-ffmpeg.sh. Windows' own aren't in /mingw64/bin, so they never match.
    rm -rf "$P/runtime"
    mkdir -p "$P/runtime"
    runtime() { # <dll>
      local dll
      for dll in $(objdump -p "$1" | sed -n 's/^[[:space:]]*DLL Name: //p'); do
        if [ -e "$P/runtime/$dll" ] || [ -e "$P/bin/$dll" ] || [ ! -f "/mingw64/bin/$dll" ]; then continue; fi
        cp "/mingw64/bin/$dll" "$P/runtime/"
        runtime "$P/runtime/$dll"
      done
    }
    for dll in "$P"/bin/av*.dll "$P"/bin/sw*.dll; do runtime "$dll"; done
    echo "MinGW runtime libraries that go with it: $(ls "$P/runtime" | paste -sd' ' -)" >&2
    ;;
  *) bash "$SRC/scripts/setup-toolchain-unix.sh" >&2 ;;
esac
echo "$P"
