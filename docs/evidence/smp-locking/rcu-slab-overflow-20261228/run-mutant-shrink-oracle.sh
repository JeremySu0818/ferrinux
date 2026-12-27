#!/bin/bash
set -euo pipefail
source "$(dirname "$0")/setup.sh" "shrink-" "shrink"
python3 "$ROOT/tools/oracle/slub-init/generate_oracle.py" --ref "$REF" --out "$OUT" >/dev/null
gcc -std=gnu11 -O2 -Wall -Wno-format -Wno-unused-variable \
  -Wno-unused-but-set-variable -Wno-unused-function -I "$OUT" \
  -c "$ROOT/tools/oracle/slub-init/oracle_main.c" -o "$OUT/oracle_main.o"
bash "$ROOT/tools/oracle/slub-init/link.sh" "$OUT" "$REF"
"$OUT/oracle" "$CORPUS" "$OUT/c-dump.txt"
set +e
(
  cd "$OUT/rust"
  FERRINUX_SLUBINIT_SCENARIOS="$CORPUS" \
  FERRINUX_SLUBINIT_DUMP="$OUT/rust-dump.txt" \
    cargo test --locked -q -p slub --test slub_init_oracle_dump
) > "$OUT/rust-test.log" 2>&1
rc=$?
set -e
if [ "$rc" -eq 0 ]; then
  echo 'ERROR: shrink capacity mutant was not detected' >&2
  exit 1
fi
test "$rc" -eq 101
grep -q 's target512: RcuQueueOverflow' "$OUT/rust-test.log"
echo "DETECTED: shrink capacity mutant failed as expected (exit $rc)"
echo "C slab callbacks: $(grep -c '^W slab' "$OUT/c-dump.txt")"
tail -25 "$OUT/rust-test.log"
