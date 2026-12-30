# Superseded pre-comment matrix attempt

Job `1e4b52fd9a38` launched the Q35 matrix with Rust object ID
`8e156bc923a74558a0f1502681230d81575a9c4e` for
`rust/arch/x86/kernel/kernel-x86-64/src/main.rs`. A final review then corrected
that file's stale socket-option comment, producing object ID
`abba2a1cd8d9e8ba26f6ac399d9edc9cd762c726`. The running matrix therefore no
longer tested the intended source snapshot and must not be acknowledged as the
final gate.

The first 256 MiB boot emitted the permitted `tsc era pit-fail` diagnostic and
remained in QEMU until its timeout. The superseded process group was stopped
only to avoid five timeout retries after the source invalidation; this was not
a pass/fail decision based on elapsed time. The job is interrupted, with no
passing comparisons. The runner receipt and gzip-compressed raw log are
preserved here. A fresh build, workspace gate, and matrix are required for the
corrected source.
