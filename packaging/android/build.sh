#!/bin/bash
# Builds WittyMediaClient.apk, with no Gradle: build.sh [arm64-v8a|armeabi-v7a|x86_64 ...] (all three if none is named).
# With more than one, there is also a WittyMediaClient-<kind>.apk for each: a third of the size for a device that is
# known. javac, d8 and apksigner need Java 17 or newer on the PATH.
# It is signed with the release key when $WMC_ANDROID_KEYSTORE names one (PKCS12, with $WMC_ANDROID_KEYSTORE_PASSWORD
# and $WMC_ANDROID_KEY_ALIAS; make-release-key.sh makes it), else with a debug key (Android's own, or the one
# $WITTY_DEBUG_KEY names, made there if it is missing).
# FFmpeg is built for each kind of device by scripts/ffmpeg.sh (LGPL only, with MediaCodec), kept in
# $WITTY_FFMPEG (default ~/.witty-ffmpeg), and its libraries go in the package beside the app's.
set -euo pipefail
cd "$(dirname "$0")/../.."
sdk=${ANDROID_HOME:?set ANDROID_HOME to the Android SDK}
ndk=${ANDROID_NDK_HOME:-$(ls -d "$sdk"/ndk/* | sort -V | tail -1)}
tools=$(ls -d "$sdk"/build-tools/* | sort -V | tail -1)
platform=$(ls -d "$sdk"/platforms/* | sort -V | tail -1)
bin=$(ls -d "$ndk"/toolchains/llvm/prebuilt/*/bin)
target_dir=${CARGO_TARGET_DIR:-target}
out=$target_dir/android
rm -rf "$out"
mkdir -p "$out/apk"

# No finished file built on a person's computer may hold its folders or its user's name. (CI's runner is nobody's, and
# keeps FFmpeg cached in its home folder.) The compilers write them as /home, and
# FFmpeg, which keeps the folder it was configured for, is built outside the home folder.
toolchain=${WITTY_FFMPEG:-$HOME/.witty-ffmpeg}
case ${CI:-}:$toolchain in :"$HOME"/*) toolchain=/var/tmp/witty-ffmpeg-android ;; esac
# FFmpeg also keeps the compiler's path: an NDK in the home folder is given to it through a link outside.
ffmpeg_ndk=$ndk
case ${CI:-}:$ndk in :"$HOME"/*) ffmpeg_ndk=/var/tmp/witty-ndk-$(basename "$ndk") && ln -sfn "$ndk" "$ffmpeg_ndk" ;; esac
remap=
for dir in "$HOME" "${CARGO_HOME:-$HOME/.cargo}" "$PWD"; do remap="$remap --remap-path-prefix=$dir=/home"; done
map="-ffile-prefix-map=$HOME=/home -ffile-prefix-map=$PWD=/home"
# private <folder>: stops the build if a file in it names one of those. A user name that is part of the app's own name
# is looked for only as a folder.
private() {
	local user want=(-e "$HOME") hits
	[ -z "${CI:-}" ] || return 0
	user=$(id -un)
	case wittymediaclient_witty-client in
	*"$user"*) want+=(-e "/Users/$user" -e "/home/$user/") ;;
	*) want+=(-e "$user") ;;
	esac
	hits=$(LC_ALL=C grep -r -a -l -F "${want[@]}" "$1" || true)
	[ -z "$hits" ] || { printf 'These hold a private path:\n%s\n' "$hits" >&2; exit 1; }
}

[ $# -gt 0 ] || set -- arm64-v8a armeabi-v7a x86_64
for abi in "$@"; do
	case $abi in
	arm64-v8a) target=aarch64-linux-android clang=aarch64-linux-android26-clang ;;
	armeabi-v7a) target=armv7-linux-androideabi clang=armv7a-linux-androideabi26-clang ;;
	x86_64) target=x86_64-linux-android clang=x86_64-linux-android26-clang ;;
	*) echo "No such kind of device: $abi" >&2 && exit 1 ;;
	esac
	name=${target//-/_}
	linker=CARGO_TARGET_$(echo "$name" | tr '[:lower:]' '[:upper:]')_LINKER
	ffmpeg=$(ANDROID_NDK_HOME=$ffmpeg_ndk bash scripts/ffmpeg.sh "$toolchain" "$target" | tail -n 1)
	# The library, and (for the emulator's check) the program that plays a clip with no window.
	env "CC_$name=$bin/$clang" "AR_$name=$bin/llvm-ar" "$linker=$bin/$clang" FFMPEG_DIR="$ffmpeg" \
		SYSROOT="$(dirname "$bin")/sysroot" RUSTFLAGS="-Clink-arg=-Wl,-z,max-page-size=16384,--pack-dyn-relocs=android,--icf=safe$remap" \
		"CFLAGS_$name=$map" "CXXFLAGS_$name=$map" \
		cargo build --release --target "$target" --lib --bin witty-client -p witty-client
	mkdir -p "$out/apk/lib/$abi" "$out/$abi"
	cp "$target_dir/$target/release/libwitty_client.so" "$ffmpeg"/lib/lib*.so "$out/apk/lib/$abi/"
	cp "$target_dir/$target/release/witty-client" "$ffmpeg"/lib/lib*.so "$out/$abi/"
done

# The resources first: they name the R class the app's own classes use.
# The version's numbers, as the build of the library wrote them.
. "$target_dir/$target/release/witty-version.env"
# The two content providers and the launcher's shortcuts go by the released id too. Under the classes' package a
# shortcut opens nothing, and an earlier test build would stop this one from installing.
app=com.wittywilla.wittymediaclient
sed "s|$app\.next\.shelf|$app.shelf|; s|$app\.next\.shared|$app.shared|" packaging/android/AndroidManifest.xml > "$out/AndroidManifest.xml"
rm -rf "$out/java" "$out/res"
cp -R packaging/android/java "$out/java"
cp -R packaging/android/res "$out/res"
sed -i.bak "s|targetPackage=\"$app\.next\"|targetPackage=\"$app\"|" "$out/res/xml/shortcuts.xml"
rm "$out/res/xml/shortcuts.xml.bak"
grep -q "targetPackage=\"$app\"" "$out/res/xml/shortcuts.xml"
sed -i.bak "s|$app\.next\.shelf/|$app.shelf/|" "$out/java/com/wittywilla/wittymediaclient/next/ShelfPictures.java"
sed -i.bak "s|$app\.next\.shared\"|$app.shared\"|" "$out/java/com/wittywilla/wittymediaclient/next/Shared.java"
grep -q "$app\.shelf/" "$out/java/com/wittywilla/wittymediaclient/next/ShelfPictures.java"
grep -q "$app\.shared\"" "$out/java/com/wittywilla/wittymediaclient/next/Shared.java"
"$tools/aapt2" compile --dir "$out/res" -o "$out/res.zip"
"$tools/aapt2" link -I "$platform/android.jar" --manifest "$out/AndroidManifest.xml" -o "$out/bare.apk" "$out/res.zip" \
	--java "$out/gen" --rename-manifest-package "$app" \
	--version-code "$ANDROID_VERSION_CODE" --version-name "$APP_VERSION_SHOWN"
# The classes the library calls into (the module views' web views), as the one dex the app has.
mkdir -p "$out/classes"
# The on-screen keyboard's Java is WittyMediaSDK's, beside its shell.
shell=$(cargo metadata --format-version 1 |
	python3 -c 'import json,sys; print(next(p["manifest_path"] for p in json.load(sys.stdin)["packages"] if p["name"] == "witty-shell"))')
javac -source 17 -target 17 -Xlint:-options -classpath "$platform/android.jar" -d "$out/classes" \
	$(find "$out/java" "$(dirname "$shell")/android/java" "$out/gen" -name '*.java')
"$tools/d8" --min-api 26 --lib "$platform/android.jar" --output "$out/apk" $(find "$out/classes" -name '*.class')
key=${WITTY_DEBUG_KEY:-$HOME/.android/debug.keystore}
if [ -z "${WMC_ANDROID_KEYSTORE:-}" ] && [ ! -f "$key" ]; then
	mkdir -p "$(dirname "$key")"
	keytool -genkeypair -keystore "$key" -storepass android -alias androiddebugkey -keypass android \
		-keyalg RSA -validity 10000 -dname "CN=Android Debug"
fi
# package <name of the apk> <folder under lib/>: the code and resources with those libraries, aligned and signed.
package() {
	cp "$out/bare.apk" "$out/part.apk"
	# Stored, not squeezed, so the system can run the libraries straight from the file.
	(cd "$out/apk" && zip -q -0 -r ../part.apk "$2" && zip -q ../part.apk classes.dex)
	"$tools/zipalign" -f -P 16 4 "$out/part.apk" "$out/$1.apk"
	if [ -n "${WMC_ANDROID_KEYSTORE:-}" ]; then
		"$tools/apksigner" sign --ks "$WMC_ANDROID_KEYSTORE" --ks-key-alias "${WMC_ANDROID_KEY_ALIAS:-wittymediaclient}" \
			--ks-pass env:WMC_ANDROID_KEYSTORE_PASSWORD "$out/$1.apk"
	else
		"$tools/apksigner" sign --ks "$key" --ks-pass pass:android "$out/$1.apk"
	fi
	rm -f "$out/$1.apk.idsig"
	rm "$out/part.apk"
	rm -rf "$out/unpacked"
	unzip -q "$out/$1.apk" -d "$out/unpacked"
	private "$out/unpacked"
	rm -rf "$out/unpacked"
	ls -lh "$out/$1.apk"
}
for abi in "$@"; do private "$out/$abi"; done
package WittyMediaClient lib
if [ $# -gt 1 ]; then
	for abi in "$@"; do package "WittyMediaClient-$abi" "lib/$abi"; done
fi
