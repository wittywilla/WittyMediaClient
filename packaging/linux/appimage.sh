#!/usr/bin/env bash
# Makes the AppImage and the tarball, which carry FFmpeg and the app's other libraries:
# appimage.sh <folder with the built app> <version> <output folder>
set -euo pipefail
dist=$(cd "$1" && pwd)
version=$2
mkdir -p "$3"
out=$(cd "$3" && pwd)
cd "$(dirname "$0")/../.."
. packaging/linux/tools.sh
id=com.wittywilla.wittymediaclient
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
VERSION=$version bash packaging/linux/stage.sh "$dist" "$work/stage"
name=wittymediaclient-$version-linux-$(uname -m)

mkdir -p "$work/$name"
cp -R "$work/stage/app/." "$work/stage/share" "$work/$name/"
tar -C "$work" --owner=0 --group=0 -cJf "$out/$name.tar.xz" "$name"

# The AppImage's folder: the app's own folder as the packages have it, and at the top what the desktop reads.
dir=$work/AppDir
mkdir -p "$dir/usr/lib"
cp -R "$work/stage/app" "$dir/usr/lib/wittymediaclient"
cp -R "$work/stage/share" "$dir/usr/share"
ln -s usr/lib/wittymediaclient/witty-client "$dir/AppRun"
cp packaging/linux/$id.desktop "$dir/"
cp packaging/icons/256x256.png "$dir/$id.png"
tool=$(fetch_tool appimagetool)
runtime=$(fetch_tool appimage-runtime)
# It is an AppImage itself; this runs it where there is no FUSE. No AppStream check: it would need another program.
ARCH=$(uname -m) "$tool" --appimage-extract-and-run --no-appstream --runtime-file "$runtime" "$dir" "$out/$name.AppImage"
ls -l "$out"
