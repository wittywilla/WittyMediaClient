#!/usr/bin/env bash
# Makes the .deb, .rpm and Arch packages: package.sh <folder with the built app> <version> <output folder>
# Uses nfpm (https://nfpm.goreleaser.com) when it is installed, else the pinned one of tools.sh. The Flatpak and the Snap have their own files here.
set -euo pipefail
dist=$(cd "$1" && pwd)
export VERSION=$2
mkdir -p "$3"
out=$(cd "$3" && pwd)
cd "$(dirname "$0")/../.."
case $(uname -m) in
x86_64) export ARCH=amd64 ;;
aarch64) export ARCH=arm64 ;;
*) echo "No packages for $(uname -m)" >&2 && exit 1 ;;
esac
if command -v nfpm >/dev/null; then nfpm=nfpm; else . packaging/linux/tools.sh && nfpm=$(fetch_tool nfpm); fi
STAGE=$(mktemp -d)
export STAGE
trap 'rm -rf "$STAGE"' EXIT
bash packaging/linux/stage.sh "$dist" "$STAGE"
# nfpm fills in the names from the environment only in some places: this does it everywhere.
sed -e "s|\${STAGE}|$STAGE|; s|\${VERSION}|$VERSION|; s|\${ARCH}|$ARCH|" packaging/linux/nfpm.yaml > "$STAGE/nfpm.yaml"
for kind in deb rpm archlinux; do
	case $kind in archlinux) ending=pkg.tar.zst ;; *) ending=$kind ;; esac
	"$nfpm" package --config "$STAGE/nfpm.yaml" --packager $kind \
		--target "$out/wittymediaclient-$VERSION-linux-$ARCH.$ending"
done
ls -l "$out"
