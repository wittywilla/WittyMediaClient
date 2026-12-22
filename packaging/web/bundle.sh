#!/usr/bin/env bash
# Puts the web connect page together in one folder, for any web server: bash packaging/web/bundle.sh <folder>
set -euo pipefail
cd "$(dirname "${BASH_SOURCE[0]}")/../.."
out="${1:?a folder to put it in}"
mkdir -p "$out"
cp packaging/web/{index.html,connect.css,connect.js} shared/connect/address.js "$out/"
