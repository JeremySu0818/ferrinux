#!/bin/sh
# Regenerate the baseline coverage inventory from the pinned reference checkout.
# Usage: tools/inventory/run.sh [ref-path] [out-dir]
set -eu
REF="${1:-$(python3 "$(dirname "$0")/../ref_paths.py" linux)}"
OUT="${2:-$(cd "$(dirname "$0")/../.." && pwd)/docs/inventory}"
exec python3 "$(dirname "$0")/gen_inventory.py" --ref "$REF" --out "$OUT"
