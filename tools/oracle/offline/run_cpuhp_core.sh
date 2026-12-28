#!/bin/bash
# Reproducible C-core/Rust regression check for the offline recheck.
# The C side executes the frozen kernel/cpu.c fragments in
# cpuhp_core_oracle.c; the Rust side runs the corresponding production
# registry tests.  Both are checked against independently derived output.
set -euo pipefail
HERE="$(cd "$(dirname "$0")" && pwd)"
ROOT="$(cd "$HERE/../../.." && pwd)"
REF="$(python3 "$(dirname "$0")/../../ref_paths.py" linux)"
PIN=d88db0afbbce4f1e9d73fcd16ec4ed872b6a5bc5
if [ -n "${FERRINUX_REFERENCE:-}" ]; then
    test "$(git -C "$REF" rev-parse HEAD)" = "$FERRINUX_REFERENCE"
else
    test "$(git -C "$REF" rev-parse HEAD)" = "$PIN"
fi
OUT="$(mktemp -d "${TMPDIR:-/tmp}/ferrinux-cpuhp-core.XXXXXXXX")"
trap 'rm -rf "$OUT"' EXIT
cd "$ROOT"
gcc -std=gnu11 -O0 -Wall "$HERE/cpuhp_core_oracle.c" -o "$OUT/oracle"
"$OUT/oracle" > "$OUT/actual"
diff -u "$HERE/cpuhp_core_oracle.expected" "$OUT/actual"
cat "$OUT/actual"
(
    cd "$ROOT/rust"
    cargo test --locked -p slub --test flush_tests cpuhp_tears_down_starting_state -- --exact
    cargo test --locked -p slub --test flush_tests \
        cpuhp_failure_restores_state_and_retries_without_rerunning_failed_startup -- --exact
    cargo test --locked -p slub --test flush_tests \
        cpuhp_registration_errors_are_atomic -- --exact
    cargo test --locked -p slub --test flush_tests \
        cpuhp_reentry_is_rejected_without_corrupting_transition -- --exact
)
echo "== CPUHP CORE PASS =="
