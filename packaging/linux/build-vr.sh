#!/usr/bin/env bash
# Builds the headset app for this Linux machine as a tar.gz and an AppImage: build-vr.sh <output folder>
# Needs what packaging/linux/build.sh needs, and CMake (Khronos' OpenXR loader is built from source into the program).
# FFmpeg and libva go in the package; Vulkan and an OpenXR runtime (SteamVR or Monado) are the computer's, and the
# launcher says so in plain words when one is missing. WITTY_VERSION as for any build.
set -euo pipefail
mkdir -p "$1"
out=$(cd "$1" && pwd)
cd "$(dirname "$0")/../.."
# FFmpeg writes the folder it was built from into itself: not one under the home folder.
FFMPEG_DIR=$(bash scripts/ffmpeg.sh "${WITTY_FFMPEG:-/var/tmp/witty-build/ffmpeg}" | tail -n 1)
export FFMPEG_DIR
. packaging/private-paths.sh
cargo build --release -p witty-xr --features built-in-loader
built=${CARGO_TARGET_DIR:-target}/release
. "$built/witty-version.env"
name=wittymediaclient-vr-$APP_VERSION-linux-$(uname -m)
id=com.wittywilla.wittymediaclient.vr

work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
dist=$work/$name
mkdir -p "$dist"
cp "$built/witty-media-vr" "$dist/"
bash scripts/bundle-ffmpeg.sh "$FFMPEG_DIR" "$dist/witty-media-vr"
cp LICENSE NOTICE "$dist/"
no_private_paths "$dist"

cat >"$dist/witty-media-vr.sh" <<'LAUNCH'
#!/bin/sh
# Starts the headset app, after saying in words what the computer is missing.
here=$(dirname "$(readlink -f "$0")")
say() {
	echo "$1" >&2
	# Started from the menu there is no terminal to read.
	[ -t 2 ] || ! command -v notify-send >/dev/null || notify-send "WittyMediaClient VR" "$1"
}
runtime_here() {
	[ -n "${XR_RUNTIME_JSON:-}" ] && { [ -f "$XR_RUNTIME_JSON" ]; return; }
	IFS=:
	for folder in "${XDG_CONFIG_HOME:-$HOME/.config}" ${XDG_CONFIG_DIRS:-/etc/xdg} /usr/local/etc /etc; do
		for file in "$folder/openxr/1/active_runtime.json" "$folder/openxr/1/active_runtime.$(uname -m).json"; do
			[ -f "$file" ] && { unset IFS; return 0; }
		done
	done
	unset IFS
	return 1
}
# `--look <folder>` draws pictures with no headset, so it needs neither.
if [ "${1:-}" != --look ]; then
	PATH=$PATH:/sbin:/usr/sbin
	if command -v ldconfig >/dev/null && ! ldconfig -p | grep -q 'libvulkan\.so\.1'; then
		say "Vulkan is missing. Install your system's Vulkan loader (libvulkan1 or vulkan-loader) and graphics driver."
		exit 1
	fi
	if ! runtime_here; then
		say "No OpenXR runtime is set. Install SteamVR or Monado and make it the active OpenXR runtime, then start again."
		exit 1
	fi
fi
exec "$here/witty-media-vr" "$@"
LAUNCH
chmod 755 "$dist/witty-media-vr.sh" "$dist/witty-media-vr"

cat >"$dist/$id.desktop" <<DESKTOP
[Desktop Entry]
Type=Application
Name=WittyMediaClient VR
GenericName=Media player for headsets
Comment=Watch your WittyMediaServer in a headset
Exec=witty-media-vr.sh
Icon=$id
Terminal=false
Categories=AudioVideo;Video;Player;TV;
Keywords=vr;headset;openxr;media;video;music;
DESKTOP
cp packaging/icons/256x256.png "$dist/$id.png"

# Everything it loads is every desktop's own, or beside it.
base='^(linux-vdso|ld-linux.*|libc|libm|libdl|librt|libpthread|libmvec|libgcc_s|libstdc\+\+|libasound|libudev|libX.*|libxcb.*|libxkbcommon.*|libwayland-.*|libEGL|libGL.*|libvulkan|libcap)\.so'
bad=0
for file in "$dist/witty-media-vr" "$dist"/lib*.so*; do
	while read -r lib _ path _; do
		case $path in "$dist"/*) continue ;; esac
		[[ ${lib##*/} =~ $base ]] && continue
		echo "$(basename "$file") needs ${lib##*/} from the computer" >&2
		bad=1
	done < <(env -u LD_LIBRARY_PATH ldd "$file")
done
[ $bad = 0 ]

tar -C "$work" --owner=0 --group=0 -czf "$out/$name.tar.gz" "$name"

. packaging/linux/tools.sh
dir=$work/AppDir
mkdir -p "$dir/usr/lib" "$dir/usr/share/applications" "$dir/usr/share/icons/hicolor/256x256/apps"
cp -R "$dist" "$dir/usr/lib/wittymediaclient-vr"
ln -s usr/lib/wittymediaclient-vr/witty-media-vr.sh "$dir/AppRun"
cp "$dist/$id.desktop" "$dir/"
cp "$dist/$id.desktop" "$dir/usr/share/applications/"
cp "$dist/$id.png" "$dir/"
cp "$dist/$id.png" "$dir/usr/share/icons/hicolor/256x256/apps/"
tool=$(fetch_tool appimagetool)
runtime=$(fetch_tool appimage-runtime)
ARCH=$(uname -m) "$tool" --appimage-extract-and-run --no-appstream --runtime-file "$runtime" "$dir" "$out/$name.AppImage"
ls -l "$out"
