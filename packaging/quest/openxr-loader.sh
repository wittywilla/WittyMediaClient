# Khronos' OpenXR loader for Android (Apache-2.0 OR MIT), from Maven Central at one version, checked. Source it, then
# `openxr_loader <folder>` puts libopenxr_loader.so (arm64-v8a) and its licence there. Nothing is installed.
OPENXR_LOADER_VERSION=1.1.65
OPENXR_LOADER_SHA256=a298c326085b09181c85235fb04d37510939bd30938ed4322c093c09780e8643

sha256_of() { if command -v sha256sum >/dev/null; then sha256sum "$1"; else shasum -a 256 "$1"; fi | cut -d' ' -f1; }

# One file of an archive, to stdout (a build machine may have no unzip).
from_zip() {
	if command -v unzip >/dev/null; then unzip -p "$1" "$2"
	else python3 -I -c 'import sys,zipfile; sys.stdout.buffer.write(zipfile.ZipFile(sys.argv[1]).read(sys.argv[2]))' "$1" "$2"; fi
}

openxr_loader() { # <folder>
	local cache=${WITTY_TOOLS:-$HOME/.witty-packaging} name=openxr_loader_for_android-$OPENXR_LOADER_VERSION.aar
	mkdir -p "$cache" "$1"
	if [ ! -f "$cache/$name" ] || [ "$(sha256_of "$cache/$name")" != $OPENXR_LOADER_SHA256 ]; then
		curl -fsSL --retry 3 -o "$cache/$name.part" \
			"https://repo1.maven.org/maven2/org/khronos/openxr/openxr_loader_for_android/$OPENXR_LOADER_VERSION/$name"
		[ "$(sha256_of "$cache/$name.part")" = $OPENXR_LOADER_SHA256 ] ||
			{ echo "$name is not the pinned file; stopping." >&2; return 1; }
		mv "$cache/$name.part" "$cache/$name"
	fi
	from_zip "$cache/$name" jni/arm64-v8a/libopenxr_loader.so >"$1/libopenxr_loader.so"
	from_zip "$cache/$name" META-INF/LICENSE >"$1/openxr-loader-LICENSE.txt"
}
