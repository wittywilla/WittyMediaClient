#!/bin/bash
# Makes the Xcode project, with the version from Cargo.toml: generate.sh (xcodegen has to be on the PATH).
# On GitHub the numbers are kept for the job's later steps too.
set -euo pipefail
cd "$(dirname "$0")/.."
numbers=$(bash scripts/version.sh)
while IFS= read -r line; do export "${line?}"; done <<<"$numbers"
[ -z "${GITHUB_ENV:-}" ] || echo "$numbers" >>"$GITHUB_ENV"
xcodegen generate
