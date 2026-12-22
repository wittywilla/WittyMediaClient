#!/bin/sh
# Makes WittyMediaClient.app for a simulator from a built target: bundle.sh aarch64-apple-ios-sim|aarch64-apple-tvos-sim
# Signing for devices and the store comes later; see docs/RUST-REBUILD.md.
set -eu
cd "$(dirname "$0")/../.."
target=$1
target_dir=${CARGO_TARGET_DIR:-target}
out="$target_dir/$target/release/WittyMediaClient.app"
rm -rf "$out"
mkdir -p "$out"
cp "$target_dir/$target/release/witty-client" "$out/"
cp packaging/ios/Info.plist "$out/"
case $target in
*tvos*) platform=AppleTVSimulator sdk=appletvsimulator family='<array><integer>3</integer></array>' ;;
*) platform=iPhoneSimulator sdk=iphonesimulator family='<array><integer>1</integer><integer>2</integer></array>' ;;
esac
# The version's numbers, as the build of the app wrote them.
. "$target_dir/$target/release/witty-version.env"
plutil -insert CFBundleShortVersionString -string "$APPLE_SHORT_VERSION" "$out/Info.plist"
plutil -insert CFBundleVersion -string "$APPLE_BUNDLE_VERSION" "$out/Info.plist"
plutil -insert UIDeviceFamily -xml "$family" "$out/Info.plist"
plutil -insert CFBundleSupportedPlatforms -xml "<array><string>$platform</string></array>" "$out/Info.plist"
# The colour of the window until the app draws.
xcrun actool packaging/ios/Assets.xcassets --compile "$out" --platform "$sdk" --minimum-deployment-target 16.0 \
	--output-format human-readable-text >/dev/null
# An Apple TV's home screen: the extension that reads the rows the app writes, in a folder the two share.
case $target in
*tvos*)
	shelf="$out/PlugIns/TopShelf.appex"
	mkdir -p "$shelf"
	xcrun --sdk "$sdk" swiftc -target arm64-apple-tvos16.0-simulator -module-name TopShelf -parse-as-library \
		-application-extension -O -Xlinker -e -Xlinker _NSExtensionMain -framework TVServices \
		-o "$shelf/TopShelf" packaging/ios/TopShelf/ContentProvider.swift
	cp packaging/ios/TopShelf/Info.plist "$shelf/"
	plutil -insert CFBundleShortVersionString -string "$APPLE_SHORT_VERSION" "$shelf/Info.plist"
	plutil -insert CFBundleVersion -string "$APPLE_BUNDLE_VERSION" "$shelf/Info.plist"
	plutil -insert CFBundleSupportedPlatforms -xml "<array><string>$platform</string></array>" "$shelf/Info.plist"
	codesign --force --sign - --entitlements packaging/ios/TopShelf/group.entitlements "$shelf"
	codesign --force --sign - --entitlements packaging/ios/TopShelf/group.entitlements "$out"
	;;
*) codesign --force --sign - "$out" ;;
esac
echo "$out"
