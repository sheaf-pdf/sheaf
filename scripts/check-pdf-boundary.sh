#!/usr/bin/env bash
# Only sheaf-doc depends on the PDF layer's crates (pdfs, pdf-*, and the
# family's cff-font and ccitt): every other crate reaches them through
# sheaf_doc::pdf. Reads each workspace crate's direct dependencies, of every
# kind and target. `just boundaries` and CI run it.
set -euo pipefail
cd "$(dirname "${BASH_SOURCE[0]}")/.."
# "0<crate>" is a workspace crate, and "1<crate>" a dependency of the last.
edges=$(cargo tree --workspace -e normal,build,dev --target all --depth 1 --prefix depth --no-dedupe \
  | awk '/^0/ { from = substr($1, 2) }
         /^1(pdfs|pdf-.*|cff-font|ccitt) / { print from, substr($1, 2) }' | sort -u)
# sheaf-doc's own say that the check sees them.
if ! grep -q '^sheaf-doc pdfs$' <<<"$edges"; then
  echo "the check no longer sees sheaf-doc's dependency on pdfs"; exit 1
fi
bad=$(grep -v '^sheaf-doc ' <<<"$edges" || true)
if [ -n "$bad" ]; then
  echo "crates outside sheaf-doc depend on the PDF layer directly:"; echo "$bad"; exit 1
fi
