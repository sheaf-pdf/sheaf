#!/usr/bin/env bash
# The binaries sheaf ships (sheaf-app's, sheaf-cli's) have sheaf-render
# without its feature `oracle`, on every target: PDFium asked what sheaf
# reads for itself is for tests (docs/oracles.md). `just boundaries` and CI
# run it.
set -euo pipefail
cd "$(dirname "${BASH_SOURCE[0]}")/.."
for crate in sheaf-app sheaf-cli; do
  # Each sheaf-render in the crate's normal tree, with its features.
  found=$(cargo tree -p "$crate" -e normal --target all --prefix none --no-dedupe -f '{p} features={f}' \
    | grep '^sheaf-render ' | sort -u || true)
  if [ -z "$found" ]; then
    echo "the check no longer sees $crate's dependency on sheaf-render"; exit 1
  fi
  if grep -qE 'features=(.*,)?oracle(,|$)' <<<"$found"; then
    echo "$crate ships with sheaf-render's oracle:"; echo "$found"; exit 1
  fi
done
