#!/bin/sh
# Makes WittyMediaClient.app from a built target: bundle.sh aarch64-apple-ios|aarch64-apple-tvos|aarch64-apple-visionos[-sim]
# A simulator's is signed ad hoc. A device's is left unsigned, for whoever signs it on install; see docs/RUST-REBUILD.md.
set -eu
cd "$(dirname "$0")/../.."
target=$1
target_dir=${CARGO_TARGET_DIR:-target}
out="$target_dir/$target/release/WittyMediaClient.app"
rm -rf "$out"
mkdir -p "$out"
cp "$target_dir/$target/release/witty-client" "$out/"
cp packaging/ios/Info.plist "$out/"
cp LICENSE NOTICE "$out/"
# A Vision Pro's system has its own numbers.
case $target in *visionos*) plutil -replace MinimumOSVersion -string 2.0 "$out/Info.plist" ;; esac
case $target in
aarch64-apple-tvos-sim) platform=AppleTVSimulator sdk=appletvsimulator triple=arm64-apple-tvos16.0-simulator ;;
aarch64-apple-tvos) platform=AppleTVOS sdk=appletvos triple=arm64-apple-tvos16.0 ;;
aarch64-apple-ios-sim) platform=iPhoneSimulator sdk=iphonesimulator ;;
aarch64-apple-ios) platform=iPhoneOS sdk=iphoneos ;;
aarch64-apple-visionos-sim) platform=XRSimulator sdk=xrsimulator ;;
aarch64-apple-visionos) platform=XROS sdk=xros ;;
*) echo "Not an iPhone's, Apple TV's or Vision Pro's target: $target" >&2 && exit 1 ;;
esac
case $target in
*tvos*) family='<array><integer>3</integer></array>' ;;
*visionos*) family='<array><integer>7</integer></array>' ;;
*) family='<array><integer>1</integer><integer>2</integer></array>' ;;
esac
# The version's numbers, as the build of the app wrote them.
. "$target_dir/$target/release/witty-version.env"
plutil -insert CFBundleShortVersionString -string "$APPLE_SHORT_VERSION" "$out/Info.plist"
plutil -insert CFBundleVersion -string "$APPLE_BUNDLE_VERSION" "$out/Info.plist"
plutil -insert UIDeviceFamily -xml "$family" "$out/Info.plist"
plutil -insert CFBundleSupportedPlatforms -xml "<array><string>$platform</string></array>" "$out/Info.plist"
# The icon, the mark shown while the app starts and the colour of the window until the app draws. A television's icon is
# layered and comes with its Top Shelf pictures, so it has a catalog of its own.
case $target in
*tvos*) assets=packaging/ios/tvOS.xcassets icon="App Icon & Top Shelf Image" devices="--target-device tv" ;;
*visionos*) assets=packaging/ios/Assets.xcassets icon=AppIcon devices="--target-device vision" minimum=2.0 ;;
*) assets=packaging/ios/Assets.xcassets icon=AppIcon devices="--target-device iphone --target-device ipad" ;;
esac
partial=$(mktemp)
# shellcheck disable=SC2086
xcrun actool "$assets" --compile "$out" --platform "$sdk" --minimum-deployment-target "${minimum:-16.0}" $devices \
	--app-icon "$icon" --output-partial-info-plist "$partial" --output-format human-readable-text >/dev/null
/usr/libexec/PlistBuddy -c "Merge $partial" "$out/Info.plist" >/dev/null
rm -f "$partial"
cp packaging/ios/PrivacyInfo.xcprivacy "$out/"
# An Apple TV's home screen: the extension that reads the rows the app writes, in a folder the two share.
case $target in
*tvos*)
	shelf="$out/PlugIns/TopShelf.appex"
	mkdir -p "$shelf"
	xcrun --sdk "$sdk" swiftc -target "$triple" -module-name TopShelf -parse-as-library \
		-application-extension -O -file-prefix-map "$HOME=/home" -file-prefix-map "$PWD=/build" -Xlinker -e -Xlinker _NSExtensionMain -framework TVServices \
		-o "$shelf/TopShelf" packaging/ios/TopShelf/ContentProvider.swift
	cp packaging/ios/TopShelf/Info.plist "$shelf/"
	plutil -insert CFBundleShortVersionString -string "$APPLE_SHORT_VERSION" "$shelf/Info.plist"
	plutil -insert CFBundleVersion -string "$APPLE_BUNDLE_VERSION" "$shelf/Info.plist"
	plutil -insert CFBundleSupportedPlatforms -xml "<array><string>$platform</string></array>" "$shelf/Info.plist"
	;;
esac
# A device's app carries no signature: the signer gives the app and its extension the App Group
# (TopShelf/group.entitlements).
case $target in
*-sim)
	case $target in
	*tvos*)
		codesign --force --sign - --entitlements packaging/ios/TopShelf/group.entitlements "$out/PlugIns/TopShelf.appex"
		codesign --force --sign - --entitlements packaging/ios/TopShelf/group.entitlements "$out"
		;;
	*) codesign --force --sign - "$out" ;;
	esac
	;;
esac
echo "$out"
