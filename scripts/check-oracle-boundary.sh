#!/usr/bin/env bash
# The binaries sheaf ships (sheaf-app's, sheaf-cli's) have sheaf-render
# without its feature `oracle`, and no pdf-raster-oracle, whose rubric that
# feature brings, on every target: PDFium asked what sheaf reads for itself,
# and two pictures scored against each other, are for tests
# (docs/oracles.md). `just boundaries` and CI run it.
set -euo pipefail
cd "$(dirname "${BASH_SOURCE[0]}")/.."
for crate in sheaf-app sheaf-cli; do
  tree=$(cargo tree -p "$crate" -e normal --target all --prefix none --no-dedupe -f '{p} features={f}')
  # Each sheaf-render in the crate's normal tree, with its features.
  found=$(grep '^sheaf-render ' <<<"$tree" | sort -u || true)
  if [ -z "$found" ]; then
    echo "the check no longer sees $crate's dependency on sheaf-render"; exit 1
  fi
  if grep -qE 'features=(.*,)?oracle(,|$)' <<<"$found"; then
    echo "$crate ships with sheaf-render's oracle:"; echo "$found"; exit 1
  fi
  rubric=$(grep '^pdf-raster-oracle ' <<<"$tree" | sort -u || true)
  if [ -n "$rubric" ]; then
    echo "$crate ships with the tests' rubric:"; echo "$rubric"; exit 1
  fi
done
