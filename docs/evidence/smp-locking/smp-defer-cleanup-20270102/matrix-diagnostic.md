# Matrix diagnostic: failed full run

Job `40c4f645ffde` exited `1` with 17/20 comparisons passing on immutable image
`05dd7a77fe775b551bb6b940d69c5def1a9b69183d9cd560800c0315591d139a`.
All eight boots used attempt 1. `reg2048` timed out with `qemu_exit=124` and no
init completion marker; its raw log ends in SeaBIOS/`Booting from ROM..`.
`flag4096` reached init but its serial capture was truncated to 130 lines,
lacking the Memory line and SLUB window delimiters; its meminfo and RCU-window
comparisons failed. The other 17 comparisons are `DIFF-PASS` and replay
byte-identically. `matrix-failed/` preserves every raw log, metadata file,
runner receipt, attempt ledger, and comparison; `matrix-failed-audit.log`
records the complete audit.

The previous-image control (`2c9a4d24e63f`) and focused formatted-image
reproduction (`78ffaf8245ca`) both passed their 2048 MiB boots. They support a
transient stall but are diagnostic only and do not replace a fresh full matrix.
No root cause is assigned yet. A fresh full rerun on the same immutable image is
required; no closure or final commit is claimed from this failed run.
