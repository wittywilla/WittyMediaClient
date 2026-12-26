#!/bin/bash
# Builds WittyMediaClient, FFmpeg linked in: build.sh <output folder> [target ...], where a target is
# aarch64-apple-ios, aarch64-apple-tvos, aarch64-apple-visionos or one of them with -sim (default: iPhone's and
# Apple TV's; a Vision Pro's is asked for by name, because not every Mac has that system's tools). A simulator's app is zipped; a device's
# goes in an unsigned .ipa for AltStore, SideStore or Sideloadly to sign. See docs/RUST-REBUILD.md. FFmpeg is made by
# scripts/ffmpeg.sh in $WITTY_FFMPEG (default: a folder in /Users/Shared, so no user name gets into it).
set -euo pipefail
mkdir -p "$1"
out=$(cd "$1" && pwd)
shift
cd "$(dirname "$0")/../.."
[ $# -gt 0 ] || set -- aarch64-apple-ios aarch64-apple-tvos aarch64-apple-ios-sim aarch64-apple-tvos-sim
for target in "$@"; do
	case $target in
	aarch64-apple-ios | aarch64-apple-ios-sim) system=ios ;;
	aarch64-apple-tvos | aarch64-apple-tvos-sim) system=tvos ;;
	aarch64-apple-visionos | aarch64-apple-visionos-sim) system=visionos ;;
	*) echo "Not an iPhone's, Apple TV's or Vision Pro's target: $target" >&2 && exit 1 ;;
	esac
	(
		# Only this system's: the C compiler refuses two at once.
		case $system in
		ios) export IPHONEOS_DEPLOYMENT_TARGET=16.0 sdk=iphoneos ;;
		tvos) export TVOS_DEPLOYMENT_TARGET=16.0 sdk=appletvos ;;
		visionos) export XROS_DEPLOYMENT_TARGET=2.0 sdk=xros ;;
		esac
		made=$(bash scripts/ffmpeg.sh "${WITTY_FFMPEG:-neutral}" "$target")
		eval "$(echo "$made" | grep '^export ' || true)"
		FFMPEG_DIR=$(echo "$made" | tail -n 1)
		export FFMPEG_DIR
		# Some of FFmpeg's libraries name GCC's C++ library in their own lists. Apple has LLVM's, which is linked too, so an
		# empty library answers to the other name.
		stub=$(dirname "$FFMPEG_DIR")/cxx-stub
		if [ ! -f "$stub/libstdc++.a" ]; then
			mkdir -p "$stub"
			case $target in *-sim) sdk=${sdk%os}simulator ;; esac
			arch=arm64
			xcrun --sdk $sdk clang -arch $arch -c -x c /dev/null -o "$stub/empty.o"
			xcrun --sdk $sdk ar rcs "$stub/libstdc++.a" "$stub/empty.o"
		fi
		export LIBRARY_PATH="$stub"
		. packaging/private-paths.sh
		cargo build --locked --release -p witty-client --target "$target"
		app=$(packaging/ios/bundle.sh "$target" | tail -n 1)
		no_private_paths "$app"
		. "${CARGO_TARGET_DIR:-target}/$target/release/witty-version.env"
		case $target in
		*-sim) ditto -c -k --keepParent "$app" "$out/wittymediaclient-$APP_VERSION-$system-simulator-arm64.zip" ;;
		*)
			ipa="$out/wittymediaclient-$APP_VERSION-$system.ipa"
			stage=$(mktemp -d)
			mkdir "$stage/Payload"
			ditto "$app" "$stage/Payload/$(basename "$app")"
			rm -f "$ipa"
			# -y keeps symbolic links as links, -X leaves out the Mac's extra attributes.
			(cd "$stage" && zip -qryX "$ipa" Payload)
			rm -rf "$stage"
			echo "IPA: $ipa"
			if [ $system = tvos ]; then
				cp packaging/ios/TopShelf/group.entitlements "$out/wittymediaclient-$APP_VERSION-tvos.entitlements"
			fi
			;;
		esac
	)
done
ls -l "$out"
