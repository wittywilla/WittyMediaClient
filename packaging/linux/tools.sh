#!/usr/bin/env bash
# The packaging tools, fetched at fixed versions into $WITTY_TOOLS (default ~/.witty-packaging) and checked against the
# SHA-256 their publishers give for each release. Source it: `. packaging/linux/tools.sh`, then `fetch_tool <name>`
# prints the tool's path. Nothing is installed on the system.
WITTY_TOOLS="${WITTY_TOOLS:-$HOME/.witty-packaging}"

pinned() { # <url> <file> <sha256>
	mkdir -p "$WITTY_TOOLS"
	if ! echo "$3  $WITTY_TOOLS/$2" | sha256sum -c --quiet - >/dev/null 2>&1; then
		curl -fsSL --retry 3 -o "$WITTY_TOOLS/$2.part" "$1"
		echo "$3  $WITTY_TOOLS/$2.part" | sha256sum -c --quiet - >&2 || { echo "$2 is not the published file; stopping." >&2; return 1; }
		mv "$WITTY_TOOLS/$2.part" "$WITTY_TOOLS/$2"
	fi
}

fetch_tool() { # nfpm | appimagetool | appimage-runtime (x86-64)
	[ "$(uname -m)" = x86_64 ] || { echo "The pinned tools are for x86-64." >&2; return 1; }
	case $1 in
	nfpm)
		pinned https://github.com/goreleaser/nfpm/releases/download/v2.49.2/nfpm_2.49.2_Linux_x86_64.tar.gz \
			nfpm-2.49.2.tar.gz 494554fc9105c0bcea5c5e8e6cb9b4ac155ff5b22f27501c9e9e8d8803ca1c15 || return 1
		tar -xzf "$WITTY_TOOLS/nfpm-2.49.2.tar.gz" -C "$WITTY_TOOLS" nfpm
		echo "$WITTY_TOOLS/nfpm"
		;;
	appimagetool)
		pinned https://github.com/AppImage/appimagetool/releases/download/1.9.1/appimagetool-x86_64.AppImage \
			appimagetool-1.9.1.AppImage ed4ce84f0d9caff66f50bcca6ff6f35aae54ce8135408b3fa33abfc3cb384eb0 || return 1
		chmod +x "$WITTY_TOOLS/appimagetool-1.9.1.AppImage"
		echo "$WITTY_TOOLS/appimagetool-1.9.1.AppImage"
		;;
	appimage-runtime)
		pinned https://github.com/AppImage/type2-runtime/releases/download/20251108/runtime-x86_64 \
			appimage-runtime-20251108 2fca8b443c92510f1483a883f60061ad09b46b978b2631c807cd873a47ec260d || return 1
		echo "$WITTY_TOOLS/appimage-runtime-20251108"
		;;
	*) echo "No such tool: $1" >&2; return 1 ;;
	esac
}
