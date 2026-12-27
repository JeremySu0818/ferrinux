#!/bin/bash
set -euo pipefail
source "$(dirname "$0")/setup.sh" "shrink-" ""
python3 "$ROOT/tools/oracle/slub-init/generate_oracle.py" --ref "$REF" --out "$OUT" >/dev/null
gcc -std=gnu11 -O2 -Wall -Wno-format -Wno-unused-variable \
  -Wno-unused-but-set-variable -Wno-unused-function -I "$OUT" \
  -c "$ROOT/tools/oracle/slub-init/oracle_main.c" -o "$OUT/oracle_main.o"
bash "$ROOT/tools/oracle/slub-init/link.sh" "$OUT" "$REF"
"$OUT/oracle" "$CORPUS" "$OUT/c-dump.txt"
(
  cd "$OUT/rust"
  FERRINUX_SLUBINIT_SCENARIOS="$CORPUS" \
  FERRINUX_SLUBINIT_DUMP="$OUT/rust-dump.txt" \
    cargo test --locked -q -p slub --test slub_init_oracle_dump
)
if ! cmp -s "$OUT/c-dump.txt" "$OUT/rust-dump.txt"; then
  echo 'C/Rust shrink overflow dumps differ' >&2
  diff -u "$OUT/c-dump.txt" "$OUT/rust-dump.txt" | head -120 >&2 || true
  exit 1
fi
echo "BYTE-IDENTICAL: $(wc -l < "$OUT/c-dump.txt") lines"
echo "C slab callbacks: $(grep -c '^W slab' "$OUT/c-dump.txt")"
echo "Rust slab callbacks: $(grep -c '^W slab' "$OUT/rust-dump.txt")"
