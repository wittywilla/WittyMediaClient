#!/bin/sh
# Makes the FreeBSD package, on FreeBSD: package.sh <folder with the built app> <version> <output folder>
set -eu
dist=$(cd "$1" && pwd)
version=$(echo "$2" | tr - .)
mkdir -p "$3"
out=$(cd "$3" && pwd)
cd "$(dirname "$0")/../.."
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
root=$work/root/usr/local
mkdir -p "$root/bin" "$root/lib"
bash packaging/linux/stage.sh "$dist" "$work/stage"
cp -R "$work/stage/app" "$root/lib/wittymediaclient"
cp -R "$work/stage/share" "$root/share"
install -m 755 packaging/freebsd/wittymediaclient.sh "$root/bin/wittymediaclient"
(cd "$work/root" && find . -type f -o -type l | sed 's|^\./|/|') > "$work/plist"
cat > "$work/+MANIFEST" <<END
name: wittymediaclient
origin: multimedia/wittymediaclient
version: "$version"
comment: Connect to your WittyMediaServer
desc: Watch, listen and read what is on a WittyMediaServer that you run yourself.
maintainer: wittywilla@users.noreply.github.com
www: https://github.com/wittywilla/WittyMediaClient
prefix: /usr/local
licenselogic: single
licenses: [GPLv3+]
categories: [multimedia]
END
pkg create -M "$work/+MANIFEST" -p "$work/plist" -r "$work/root" -o "$out"
ls -l "$out"
