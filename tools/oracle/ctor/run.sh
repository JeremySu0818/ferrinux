#!/bin/bash
# Ctor acceptance differential: frozen SLUB fragments versus the production
# Rust mirror over tools/oracle/ctor/scenarios.txt.
#
# The context verifier supplies FERRINUX_ID=ctor, FERRINUX_REFERENCE, and
# separate FERRINUX_LINUX_OBSERVATIONS / FERRINUX_RUST_OBSERVATIONS paths.
# An optional first argument preserves the scratch output directory; with no
# argument the disposable directory is removed on exit.
set -euo pipefail

HERE="$(cd "$(dirname "$0")" && pwd)"
ROOT="$(cd "$HERE/../../.." && pwd)"
cd "$ROOT"
REF="$(python3 tools/ref_paths.py linux)"
CORPUS="$ROOT/tools/oracle/ctor/scenarios.txt"
if [ "$#" -gt 0 ]; then
    OUT="$1"
    mkdir -p "$OUT"
    OUT="$(cd "$OUT" && pwd)"
    trap - EXIT
else
    OUT="$(mktemp -d /tmp/opencode/ferrinux-ctor.XXXXXXXX)"
    trap 'rm -rf "$OUT"' EXIT
fi

if [ -n "${FERRINUX_ID:-}" ] && [ "$FERRINUX_ID" != "ctor" ]; then
    echo "FATAL: this harness verifies the 'ctor' row (got $FERRINUX_ID)" >&2
    exit 1
fi
if [ -n "${FERRINUX_REFERENCE:-}" ]; then
    REF_HEAD="$(git -C "$REF" rev-parse HEAD)"
    if [ "$REF_HEAD" != "$FERRINUX_REFERENCE" ]; then
        echo "FATAL: reference HEAD $REF_HEAD != FERRINUX_REFERENCE $FERRINUX_REFERENCE" >&2
        exit 1
    fi
fi

echo "== ctor acceptance harness =="
echo "id:       ${FERRINUX_ID:-ctor}"
echo "revision: ${FERRINUX_REVISION:-$(git rev-parse HEAD)}"
echo "reference: $REF ($(git -C "$REF" rev-parse HEAD))"
echo "corpus:   $CORPUS ($(grep -c '^S ' "$CORPUS") scenarios)"
gcc --version | head -1
cargo --version

echo "== 1/4 frozen fragments =="
python3 tools/oracle/slub-init/generate_oracle.py --ref "$REF" --out "$OUT" >/dev/null

echo "== 2/4 oracle compile =="
gcc -std=gnu11 -O2 -Wall -Wno-format -Wno-unused-variable \
    -Wno-unused-but-set-variable -Wno-unused-function \
    -I "$OUT" -c tools/oracle/slub-init/oracle_main.c -o "$OUT/oracle_main.o"
bash tools/oracle/slub-init/link.sh "$OUT" "$REF"

echo "== 3/4 run both sides =="
"$OUT/oracle" "$CORPUS" "$OUT/c-dump.txt"
(
    cd "$ROOT/rust"
    FERRINUX_SLUBINIT_SCENARIOS="$CORPUS" \
    FERRINUX_SLUBINIT_DUMP="$OUT/rust-dump.txt" \
        cargo test -q -p slub --test slub_init_oracle_dump
)

echo "-- C dump ($(wc -l < "$OUT/c-dump.txt") lines) --"
cat "$OUT/c-dump.txt"
echo "-- Rust dump ($(wc -l < "$OUT/rust-dump.txt") lines) --"
cat "$OUT/rust-dump.txt"
if ! cmp -s "$OUT/c-dump.txt" "$OUT/rust-dump.txt"; then
    echo "FATAL: C vs Rust dump divergence:" >&2
    diff -u "$OUT/c-dump.txt" "$OUT/rust-dump.txt" >&2 || true
    exit 1
fi
echo "BYTE-IDENTICAL: the pin and the mirror agree on every record"

echo "== 4/4 observations =="
python3 tools/oracle/ctor/observations.py "$CORPUS" "$OUT/c-dump.txt" \
    "${FERRINUX_LINUX_OBSERVATIONS:-$OUT/linux-observations.jsonl}"
python3 tools/oracle/ctor/observations.py "$CORPUS" "$OUT/rust-dump.txt" \
    "${FERRINUX_RUST_OBSERVATIONS:-$OUT/rust-observations.jsonl}"
echo "== PASS =="
