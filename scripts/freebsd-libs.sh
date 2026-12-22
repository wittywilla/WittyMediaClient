#!/usr/bin/env bash
# The FreeBSD libraries the app links that FreeBSD's base system has not: the web view (WebKitGTK and GTK) and what finds
# game controllers. Fetches FreeBSD's own packages, checks each against the repository's list, and unpacks only their
# libraries, for a cross build from Linux. Prints the folder to give the linker (the last line). They aren't shipped: on
# FreeBSD the app's package asks for them.
#
#   bash scripts/freebsd-libs.sh <folder>          (needs curl, python3, zstd)
set -euo pipefail
OUT="$1"
REPO=https://pkg.freebsd.org/FreeBSD:14:amd64/quarterly
PACKAGES="webkit2-gtk_41 gtk3 glib cairo pango gdk-pixbuf2 at-spi2-core libsoup3 harfbuzz libudev-devd libinotify"
mkdir -p "$OUT/packages" "$OUT/root"
OUT="$(cd "$OUT" && pwd)"
curl -fsSL --retry 5 --retry-all-errors "$REPO/packagesite.pkg" | tar --zstd -xO packagesite.yaml > "$OUT/packagesite.yaml"
# One package a line, as JSON. Its checksum is BLAKE2b in pkg's own base 32 (z-base-32 letters, the low bits first).
python3 - "$OUT" "$REPO" $PACKAGES <<'PY'
import hashlib, json, os, subprocess, sys
out, repo, wanted = sys.argv[1], sys.argv[2], set(sys.argv[3:])
LETTERS = "ybndrfg8ejkmcpqxot1uwisza345h769"
def checksum(data):
    bits = int.from_bytes(hashlib.blake2b(data).digest(), "little")
    return "2$" + "".join(LETTERS[bits >> at & 31] for at in range(0, 512, 5))
for line in open(os.path.join(out, "packagesite.yaml"), encoding="utf-8"):
    package = json.loads(line)
    if package["name"] not in wanted:
        continue
    wanted.discard(package["name"])
    file = os.path.join(out, "packages", package["name"] + "-" + package["version"] + ".pkg")
    if not os.path.exists(file):
        address = repo + "/" + (package.get("repopath") or package["path"])
        subprocess.run(["curl", "-fsSL", "--retry", "5", "--retry-all-errors", "-o", file + ".part", address], check=True)
        os.replace(file + ".part", file)
    if checksum(open(file, "rb").read()) != package["sum"]:
        os.remove(file)
        sys.exit(package["name"] + " is not the file the repository lists")
if wanted:
    sys.exit("FreeBSD has no package " + ", ".join(sorted(wanted)))
PY
for file in "$OUT"/packages/*.pkg; do
  tar --zstd -xf "$file" -C "$OUT/root" --wildcards '*/lib/*.so*' 2> >(grep -v "Removing leading" >&2 || true)
done
libs="$(find "$OUT/root" -type d -path '*usr/local/lib' | head -n 1)"
[ -e "$libs/libwebkit2gtk-4.1.so" ] || { echo "The packages have no WebKitGTK library." >&2; exit 1; }
echo "$libs"
