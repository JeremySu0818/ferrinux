# SPDX-License-Identifier: GPL-2.0-only
# Sourced by the four replay scripts. Keep generated files out of the checkout.
HERE=$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)
ROOT=$(cd "$HERE/../../../.." && pwd)
REF=${FERRINUX_REF_LINUX:-"$ROOT/../ferrinux-ref/linux"}
test "$(git -C "$REF" rev-parse HEAD)" = d88db0afbbce4f1e9d73fcd16ec4ed872b6a5bc5
OUT=$(mktemp -d)
trap 'rm -rf "$OUT"' EXIT
CORPUS="$HERE/${1}overflow-scenarios.txt"
python3 "$HERE/make_${1//-/_}overflow_corpus.py" | cmp - "$CORPUS"
git -C "$ROOT" archive 020d2e1dc62fbb4dda8183bfc3e45782ae4d7fdb -- rust | tar -xf - -C "$OUT"
if [[ -n "${2:-}" ]]; then
    gzip -dc "$HERE/${1}overflow-mutant.patch.gz" |
        patch --batch --fuzz=0 "$OUT/rust/mm/slub/src/$2.rs"
fi
export CARGO_TARGET_DIR="$OUT/target"
