#!/bin/bash
# The relink kit of an iPhone, iPad or Apple TV build, which has FFmpeg linked in (it is LGPL): the app as a static
# library without FFmpeg, a three-line main, and the command that links them with an FFmpeg of one's own.
#
#   relink-kit.sh <target>      (aarch64-apple-ios, aarch64-apple-tvos, or their -sim)
#
# FFMPEG_DIR is the FFmpeg the app was built with (scripts/ffmpeg.sh); the kit lands in
# $CARGO_TARGET_DIR/<target>/release/relink-kit.tar.gz. CI links it again and plays a clip with the result.
set -eu
cd "$(dirname "$0")/../.."
target=$1
: "${FFMPEG_DIR:?set FFMPEG_DIR to the FFmpeg the app was built with}"
# The oldest system the app is for, as the app itself was built (see the `apple` job in .github/workflows/rust.yml).
case $target in
*tvos*) export TVOS_DEPLOYMENT_TARGET="${TVOS_DEPLOYMENT_TARGET:-16.0}" ;;
*) export IPHONEOS_DEPLOYMENT_TARGET="${IPHONEOS_DEPLOYMENT_TARGET:-16.0}" ;;
esac
target_dir=${CARGO_TARGET_DIR:-target}
. packaging/private-paths.sh
out="$target_dir/$target/release/relink-kit"
rm -rf "$out"
mkdir -p "$out"
# The same code as the app, as one static library. FFmpeg is linked `static:-bundle` on these systems, so it isn't in it.
# Without colour, and with any colour codes taken out: where cargo colours its notes (CARGO_TERM_COLOR=always, as CI
# sets), the code that ends the colour is stuck to the last library's name, and the linker looks for a library of that name.
notes=$(cargo rustc --color never --locked --release -p witty-client --lib --target "$target" --crate-type staticlib -- --print native-static-libs 2>&1 \
	| tee /dev/stderr | sed "s/$(printf '\033')\[[0-9;]*m//g" | sed -n 's/.*native-static-libs: //p' | tail -n 1)
cp "$target_dir/$target/release/libwitty_client.a" "$out/"
case $target in
*tvos-sim) sdk=appletvsimulator triple=arm64-apple-tvos16.0-simulator ;;
*tvos) sdk=appletvos triple=arm64-apple-tvos16.0 ;;
*ios-sim) sdk=iphonesimulator triple=arm64-apple-ios16.0-simulator ;;
*) sdk=iphoneos triple=arm64-apple-ios16.0 ;;
esac
cat > "$out/main.c" <<'C'
int witty_client_main(void);
int main(void) { return witty_client_main(); }
C
# What the app links besides itself and FFmpeg's own libraries: the system's.
system=$(echo "$notes" | tr ' ' '\n' | grep -vE '^-l(avcodec|avformat|avutil|avfilter|swresample|swscale)$' | tr '\n' ' ')
cat > "$out/link.sh" <<SH
#!/bin/sh
# Links WittyMediaClient again with the FFmpeg in \$1 (a folder with lib/libavcodec.a and the rest, built as
# WittyMediaPlayer's scripts/setup-toolchain-cross.sh $target does, from FFmpeg's source of your choosing).
set -eu
here=\$(cd "\$(dirname "\$0")" && pwd)
ff=\$1
# What FFmpeg needs of the system: a static build says so in Libs, one with shared libraries too in Libs.private.
private=\$(sed -n -e 's/^Libs.private://p' -e 's/^Libs://p' "\$ff"/lib/pkgconfig/lib*.pc | tr ' ' '\n' | grep -E '^-l|^-framework|^[A-Z]' \\
	| grep -vE '^-l(avcodec|avformat|avutil|avfilter|swresample|swscale)\$' | tr '\n' ' ')
xcrun --sdk $sdk clang -target $triple -isysroot "\$(xcrun --sdk $sdk --show-sdk-path)" -o "\$here/witty-client" "\$here/main.c" "\$here/libwitty_client.a" \\
	"\$ff/lib/libavfilter.a" "\$ff/lib/libavformat.a" "\$ff/lib/libavcodec.a" "\$ff/lib/libswresample.a" \\
	"\$ff/lib/libswscale.a" "\$ff/lib/libavutil.a" \$private $system
echo "\$here/witty-client: put it in WittyMediaClient.app in place of the one there, and sign the app again."
SH
chmod +x "$out/link.sh"
cat > "$out/README.txt" <<TXT
WittyMediaClient for $target has FFmpeg (LGPL-2.1 or later) linked into it. This kit lets you link it again with
an FFmpeg you changed: run ./link.sh <your FFmpeg> (a static build for $target). The app's source is GPL-3.0 and
at https://github.com/wittywilla/WittyMediaClient; FFmpeg's at https://ffmpeg.org.
TXT
no_private_paths "$out"
tar -czf "$target_dir/$target/release/relink-kit.tar.gz" -C "$target_dir/$target/release" relink-kit
echo "$target_dir/$target/release/relink-kit.tar.gz"
