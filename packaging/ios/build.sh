#!/bin/bash
# Builds WittyMediaClient.app for a simulator, FFmpeg linked in: build.sh <output folder> [aarch64-apple-ios-sim |
# aarch64-apple-tvos-sim ...]. No device signing; see docs/RUST-REBUILD.md. FFmpeg is made by scripts/ffmpeg.sh in
# $WITTY_FFMPEG (default ~/.witty-ffmpeg).
set -euo pipefail
mkdir -p "$1"
out=$(cd "$1" && pwd)
shift
cd "$(dirname "$0")/../.."
[ $# -gt 0 ] || set -- aarch64-apple-ios-sim aarch64-apple-tvos-sim
for target in "$@"; do
	case $target in
	aarch64-apple-ios-sim) system=ios ;;
	aarch64-apple-tvos-sim) system=tvos ;;
	*) echo "Only the simulators: $target" >&2 && exit 1 ;;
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
		ditto -c -k --keepParent "$app" "$out/wittymediaclient-$APP_VERSION-$system-simulator-arm64.zip"
	)
done
ls -l "$out"
