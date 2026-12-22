#!/bin/bash
# Makes WittyMediaClient.app and its disk image: bundle.sh <folder with the built app> <output folder>
# The first is a folder with witty-client and its libraries beside it (scripts/bundle-ffmpeg.sh), and witty-version.env.
# It is signed for this Mac alone; the developer's signature comes later, see docs/RUST-REBUILD.md.
set -euo pipefail
dist=$(cd "$1" && pwd)
mkdir -p "$2"
out=$(cd "$2" && pwd)
cd "$(dirname "$0")/../.."
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
app="$work/image/WittyMediaClient.app"
mkdir -p "$app/Contents/MacOS" "$app/Contents/Resources"
cp "$dist/witty-client" "$dist"/*.dylib "$app/Contents/MacOS/"
cp packaging/macos/Info.plist "$app/Contents/"
cp packaging/icons/icon.icns LICENSE NOTICE "$app/Contents/Resources/"
# The version's numbers, as the build of the app wrote them.
. "$dist/witty-version.env"
plutil -insert CFBundleShortVersionString -string "$APPLE_SHORT_VERSION" "$app/Contents/Info.plist"
plutil -insert CFBundleVersion -string "$APPLE_BUNDLE_VERSION" "$app/Contents/Info.plist"
for lib in "$app"/Contents/MacOS/*.dylib; do codesign --force --sign - "$lib"; done
codesign --force --sign - "$app"
cp "packaging/macos/Uninstall WittyMediaClient.command" "$work/image/"
ln -s /Applications "$work/image/Applications"
image="$out/wittymediaclient-$APP_VERSION_SHOWN-macos-$(uname -m).dmg"
hdiutil create -volname WittyMediaClient -srcfolder "$work/image" -ov -format UDZO "$image"
echo "$image"
