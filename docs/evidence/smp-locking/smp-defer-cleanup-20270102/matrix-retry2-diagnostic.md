# Second full-matrix retry diagnostic: failed run

Job `7539d6ab8b10` exited `1` with 15/20 comparisons passing on immutable image
`05dd7a77fe775b551bb6b940d69c5def1a9b69183d9cd560800c0315591d139a`.
Both the regular and meminfo 512 MiB attempts timed out with
`final=no-completion-sentinel` and only SeaBIOS/iPXE/`Booting from ROM..` output.
The other six boots completed on attempt 1, and the other 15 comparisons are
`DIFF-PASS` and replay byte-identically. `matrix-retry2-failed/` preserves every
raw log, metadata file, runner receipt, attempt ledger, and comparison;
`matrix-retry2-failed-audit.log` records the complete audit.

The isolated regular and meminfo 512 MiB reproductions (`8e23d2eb839d` and
`c3df3d4d49b7`) and previous-image controls passed with complete logs and
`DIFF-PASS` checks. A caller audit found no `SharedSlub` references under
`rust/arch/x86`, and the compressed boot stack remains at the pinned 16 KiB size
with no boot-source changes. No root cause is assigned. A fresh full rerun with
QEMU logs directed to the approved temporary directory is required; no closure
or final commit is claimed from this failed run.
