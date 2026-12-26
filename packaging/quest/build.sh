#!/bin/bash
# Builds WittyMediaClient for Meta Quest (arm64 only), with no Gradle: build.sh [all|libs|apk]
#   libs  the native libraries: cargo (with the NDK), FFmpeg, Khronos' OpenXR loader. Needs ANDROID_NDK_HOME (or
#         ANDROID_HOME with an NDK in it).
#   apk   the package from what `libs` made. Needs ANDROID_HOME, and javac, d8, apksigner: Java 17 or newer on PATH.
#         WITTY_LIBS=<folder> takes the libraries of a `libs` run on another computer.
#   all   both, the default.
# Signed with a debug key only, like the phone build (packaging/android/build.sh): $WITTY_DEBUG_KEY, else Android's own,
# made if it is missing. FFmpeg writes the folders it was built from into itself, so it and the way to the NDK are kept
# outside the home folder: $WITTY_FFMPEG, by default under /Users/Shared/witty-build (/var/tmp/witty-build on Linux).
set -euo pipefail
cd "$(dirname "$0")/../.."
step=${1:-all}
target=aarch64-linux-android
target_dir=${CARGO_TARGET_DIR:-target}
out=$target_dir/quest
libs=${WITTY_LIBS:-$out/libs}
neutral=/var/tmp/witty-build
[ ! -d /Users/Shared ] || neutral=/Users/Shared/witty-build
export RUSTFLAGS="${RUSTFLAGS-}"
[ "$step" = apk ] || RUSTFLAGS="$RUSTFLAGS -Clink-arg=-Wl,-z,max-page-size=16384,--pack-dyn-relocs=android,--icf=safe"
. packaging/private-paths.sh

build_libs() {
	local ndk=${ANDROID_NDK_HOME:-}
	[ -n "$ndk" ] || ndk=$(ls -d "${ANDROID_HOME:?set ANDROID_NDK_HOME or ANDROID_HOME}"/ndk/* | sort -V | tail -1)
	mkdir -p "$neutral"
	ln -sfn "$ndk" "$neutral/ndk"
	ndk=$neutral/ndk
	local bin
	bin=$(ls -d "$ndk"/toolchains/llvm/prebuilt/*/bin)
	local clang=$bin/aarch64-linux-android32-clang name=${target//-/_} ffmpeg
	ffmpeg=$(ANDROID_NDK_HOME=$ndk bash scripts/ffmpeg.sh "${WITTY_FFMPEG:-$neutral/ffmpeg}" "$target" | tail -n 1)
	# NDK r30's headers refuse a target with no version, which is what bindgen gives clang by itself.
	env "BINDGEN_EXTRA_CLANG_ARGS_$name=--target=aarch64-linux-android32" "CC_$name=$clang" "CXX_$name=$clang++" "AR_$name=$bin/llvm-ar" \
		"CARGO_TARGET_$(echo "$name" | tr '[:lower:]' '[:upper:]')_LINKER=$clang" \
		FFMPEG_DIR="$ffmpeg" SYSROOT="$(dirname "$bin")/sysroot" \
		cargo build --release --target "$target" --lib -p witty-xr
	rm -rf "$out/libs"
	mkdir -p "$out/libs"
	cp "$target_dir/$target/release/libwitty_xr.so" "$ffmpeg"/lib/lib*.so "$out/libs/"
	. packaging/quest/openxr-loader.sh
	openxr_loader "$out/libs"
	cp "$target_dir/$target/release/witty-version.env" "$out/libs/"
	# The on-screen keyboard's Java is WittyMediaSDK's, beside its shell: with the libraries, so `apk` needs no cargo.
	local shell
	shell=$(cargo metadata --format-version 1 --locked |
		python3 -c 'import json,sys; print(next(p["manifest_path"] for p in json.load(sys.stdin)["packages"] if p["name"] == "witty-shell"))')
	cp -R "$(dirname "$shell")/android/java" "$out/libs/java"
	# NativeActivity finds nothing to start without these, and the app closes at once.
	local exported missing=
	exported=$("$bin/llvm-nm" -D --defined-only "$out/libs/libwitty_xr.so")
	for symbol in ANativeActivity_onCreate android_main; do
		grep -qw "$symbol" <<<"$exported" || missing="$missing $symbol"
	done
	[ -z "$missing" ] || echo "WARNING: libwitty_xr.so has no$missing: this package installs but does not start." >&2
}

build_apk() {
	local sdk=${ANDROID_HOME:?set ANDROID_HOME to the Android SDK} tools platform
	tools=$(ls -d "$sdk"/build-tools/* | sort -V | tail -1)
	platform=$(ls -d "$sdk"/platforms/* | sort -V | tail -1)
	local work=$out/package next=com/wittywilla/wittymediaclient/next
	rm -rf "$work"
	mkdir -p "$work/apk/lib/arm64-v8a" "$work/classes" "$work/java" "$work/assets/licences"
	cp "$libs"/*.so "$work/apk/lib/arm64-v8a/"
	cp "$libs/openxr-loader-LICENSE.txt" "$work/assets/licences/"

	# The phone app's classes, with this package's own addresses for its two providers, so both apps install together.
	cp packaging/android/java/$next/*.java "$work/java/"
	sed -i.bak 's|com\.wittywilla\.wittymediaclient\.next\.shared"|com.wittywilla.wittymediaclient.vr.shared"|' "$work/java/Shared.java"
	sed -i.bak 's|com\.wittywilla\.wittymediaclient\.next\.shelf/|com.wittywilla.wittymediaclient.vr.shelf/|' "$work/java/ShelfPictures.java"
	# A notice's press opens the phone app's window by its class: here it is this package's own.
	# The downloads' own notice does the same.
	sed -i.bak 's|Main\.class|com.wittywilla.wittymediaclient.vr.XrActivity.class|g' "$work/java/Notices.java" "$work/java/Fetching.java"
	grep -q 'vr\.XrActivity\.class' "$work/java/Notices.java"
	grep -q 'vr\.XrActivity\.class' "$work/java/Fetching.java"
	# The check while the app is closed loads this package's library.
	sed -i.bak 's|loadLibrary("witty_client")|loadLibrary("witty_xr")|' "$work/java/NotesJob.java" "$work/java/Notices.java"
	grep -q 'loadLibrary("witty_xr")' "$work/java/NotesJob.java"
	grep -q 'loadLibrary("witty_xr")' "$work/java/Notices.java"
	grep -q 'wittymediaclient\.vr\.shared"' "$work/java/Shared.java"
	grep -q 'wittymediaclient\.vr\.shelf/' "$work/java/ShelfPictures.java"
	. "$libs/witty-version.env"
	# The resources are the phone app's. The widget's class is compiled with the rest, so R is made in its package first.
	"$tools/aapt2" compile --dir packaging/android/res -o "$work/res.zip"
	"$tools/aapt2" link -I "$platform/android.jar" --manifest packaging/quest/AndroidManifest.xml -A "$work/assets" \
		--java "$work/gen" --custom-package com.wittywilla.wittymediaclient.next \
		-o "$work/part.apk" "$work/res.zip" --version-code "$ANDROID_VERSION_CODE" --version-name "$APP_VERSION_SHOWN"
	javac -source 17 -target 17 -Xlint:-options -classpath "$platform/android.jar" -d "$work/classes" \
		"$work"/java/*.java $(find packaging/quest/java "$libs/java" "$work/gen" -name '*.java')
	"$tools/d8" --min-api 32 --lib "$platform/android.jar" --output "$work/apk" $(find "$work/classes" -name '*.class')

	no_private_paths "$work/apk"
	# Libraries stored, not squeezed, so the system can run them straight from the file.
	(cd "$work/apk" && zip -q -0 -r ../part.apk lib && zip -q ../part.apk classes.dex)
	local apk=$out/WittyMediaClient-quest.apk
	"$tools/zipalign" -f -P 16 4 "$work/part.apk" "$apk"
	local key=${WITTY_DEBUG_KEY:-$HOME/.android/debug.keystore}
	if [ ! -f "$key" ]; then
		mkdir -p "$(dirname "$key")"
		keytool -genkeypair -keystore "$key" -storepass android -alias androiddebugkey -keypass android \
			-keyalg RSA -validity 10000 -dname "CN=Android Debug"
	fi
	"$tools/apksigner" sign --ks "$key" --ks-pass pass:android "$apk"
	ls -lh "$apk"
}

case $step in
all) build_libs && build_apk ;;
libs) build_libs ;;
apk) build_apk ;;
*) echo "build.sh [all|libs|apk]" >&2 && exit 64 ;;
esac
