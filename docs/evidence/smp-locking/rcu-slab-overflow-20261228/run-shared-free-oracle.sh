#!/bin/bash
set -euo pipefail
ROOT=/tmp/opencode/ferrinux-rcu-overflow/shared-diff
REF=/home/jeremy/ferrinux-ref/linux
OUT=/tmp/opencode/ferrinux-rcu-overflow/oracle-shared-free
CORPUS=/tmp/opencode/ferrinux-rcu-overflow/shared-free-scenarios.txt
mkdir -p "$OUT"
python3 "$ROOT/tools/oracle/slub-init/generate_oracle.py" --ref "$REF" --out "$OUT" >/dev/null
gcc -std=gnu11 -O2 -Wall -Wno-format -Wno-unused-variable \
  -Wno-unused-but-set-variable -Wno-unused-function -I "$OUT" \
  -c "$ROOT/tools/oracle/slub-init/oracle_main.c" -o "$OUT/oracle_main.o"
bash "$ROOT/tools/oracle/slub-init/link.sh" "$OUT" "$REF"
"$OUT/oracle" "$CORPUS" "$OUT/c-dump.txt"
(
  cd "$ROOT/rust"
  FERRINUX_SHARED_ALLOC=1 \
  FERRINUX_SHARED_FREE=1 \
  FERRINUX_SLUBINIT_SCENARIOS="$CORPUS" \
  FERRINUX_SLUBINIT_DUMP="$OUT/rust-dump.txt" \
    cargo test -q -p slub --test slub_init_oracle_dump
)
if ! cmp -s "$OUT/c-dump.txt" "$OUT/rust-dump.txt"; then
  echo 'C/Rust shared-free dumps differ' >&2
  diff -u "$OUT/c-dump.txt" "$OUT/rust-dump.txt" | head -120 >&2 || true
  exit 1
fi
echo "BYTE-IDENTICAL: $(wc -l < "$OUT/c-dump.txt") lines"
echo "C allocations: $(grep -c '^O A' "$OUT/c-dump.txt")"
echo "C frees: $(grep -c '^O F' "$OUT/c-dump.txt")"
