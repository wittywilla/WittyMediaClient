#!/bin/bash
# Builds WittyMediaClient, FFmpeg linked in: build.sh <output folder> [target ...], where a target is
# aarch64-apple-ios, aarch64-apple-tvos or either with -sim (default: all four). A simulator's app is zipped; a device's
# goes in an unsigned .ipa for AltStore, SideStore or Sideloadly to sign. See docs/RUST-REBUILD.md. FFmpeg is made by
# scripts/ffmpeg.sh in $WITTY_FFMPEG (default ~/.witty-ffmpeg).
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
	*) echo "Not an iPhone's or Apple TV's target: $target" >&2 && exit 1 ;;
	esac
	(
		# Only this system's: the C compiler refuses two at once.
		if [ $system = ios ]; then export IPHONEOS_DEPLOYMENT_TARGET=16.0; else export TVOS_DEPLOYMENT_TARGET=16.0; fi
		made=$(bash scripts/ffmpeg.sh "${WITTY_FFMPEG:-$HOME/.witty-ffmpeg}" "$target")
		eval "$(echo "$made" | grep '^export ' || true)"
		FFMPEG_DIR=$(echo "$made" | tail -n 1)
		export FFMPEG_DIR
		cargo build --locked --release -p witty-client --target "$target"
		app=$(packaging/ios/bundle.sh "$target" | tail -n 1)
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
