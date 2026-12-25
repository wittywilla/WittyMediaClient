#!/usr/bin/env bash
# Lays the app out as the packages have it: stage.sh <folder with the built app> <where to>
# The first is what scripts/linux-baseline.sh makes: witty-client with its libraries beside it.
set -euo pipefail
dist=$(cd "$1" && pwd)
out=$2
cd "$(dirname "$0")/../.."
id=com.wittywilla.wittymediaclient
rm -rf "$out"
mkdir -p "$out/app" "$out/share/applications" "$out/share/metainfo" "$out/share/mime/packages"
cp "$dist"/witty-client "$dist"/*.so* "$out/app/"
cp LICENSE NOTICE "$out/app/"
[ -z "${VERSION:-}" ] || echo "$VERSION" > "$out/version"
chmod 755 "$out/app/witty-client"
cp packaging/linux/$id.desktop "$out/share/applications/"
cp packaging/linux/$id.metainfo.xml "$out/share/metainfo/"
cp packaging/linux/$id.mime.xml "$out/share/mime/packages/$id.xml"
for size in 16x16 24x24 32x32 48x48 64x64 128x128 256x256 512x512; do
	mkdir -p "$out/share/icons/hicolor/$size/apps"
	cp packaging/icons/$size.png "$out/share/icons/hicolor/$size/apps/$id.png"
done
