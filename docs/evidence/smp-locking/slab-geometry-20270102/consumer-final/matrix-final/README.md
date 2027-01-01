# SLUB consumer final matrix evidence

Job `357173c01ee3` ran the full 20-check matrix on immutable image
`/tmp/opencode/slub-consumer-image-2a205328.bin`.
The job exited 0 with 20/20 `DIFF-PASS` comparisons. All eight boots completed
on their first attempt with the init completion marker.

- `logs/`: final raw serial logs and their QEMU metadata.
- `logs/attempts/`: runner receipts for every boot.
- `attempts.txt`: attempt ledger; no retries were needed.
- `cmp-*.txt`: all 20 recorded comparison verdicts.
- `audit.log`: independent replay and identity audit. It replays each comparison
  against the original byte-identical raw log because the recorded verdicts
  embed the original `/tmp` paths.

QEMU exit 99 is the fixture's expected isa-debug-exit shutdown status; each
runner receipt records `RAN-TO-END`, and each raw log ends with exactly one
`FERRINUX-INIT: done, requesting orderly shutdown` marker.

This is integration evidence for the SLUB consumer correction, not closure of
real SMP/RCU/scheduler behavior, NPROC geometry, legacy IO producers, or other
subsystem obligations.
