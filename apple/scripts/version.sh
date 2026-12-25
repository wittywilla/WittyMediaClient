#!/bin/bash
# The Apple apps' version numbers, from Cargo.toml's version, as `KEY=value` lines: version.sh [Cargo.toml]
# The same numbers as crates/witty-client/src/version.rs gives a release (docs/RUST-REBUILD.md, "Versions and channels").
set -euo pipefail
cargo=${1:-$(dirname "$0")/../../Cargo.toml}
version=$(sed -n 's/^version = "\(.*\)"/\1/p' "$cargo" | head -1)
pattern='^([0-9]+)\.([0-9]+)\.([0-9]+)(-(alpha|beta)(\.([1-9][0-9]?))?)?$'
[[ $version =~ $pattern ]] || { echo "Cargo.toml's version isn't a release's: \"$version\"" >&2; exit 1; }
major=${BASH_REMATCH[1]} minor=${BASH_REMATCH[2]} patch=${BASH_REMATCH[3]} word=${BASH_REMATCH[5]} n=${BASH_REMATCH[7]:-0}
case $word in
alpha) stage=$n ;;
beta) stage=$((40 + n)) ;;
*) stage=99 ;;
esac
echo "APPLE_VERSION=$major.$minor.$patch"
echo "APPLE_BUILD=$(((major + 1) * 100 + minor)).$patch.$stage"
