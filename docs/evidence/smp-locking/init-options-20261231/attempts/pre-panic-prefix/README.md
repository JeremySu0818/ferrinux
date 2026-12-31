# Superseded requested-init panic prefix attempt

The pre-prefix candidate image, build record, workspace log, and Q35 matrix are
preserved here. Its missing-`init=` comparison failed because Rust emitted
`Requested init /missing failed (error -2).` without the pinned
`Kernel panic - not syncing:` prefix. The reference emits the full prefixed
panic. The source was corrected afterward; these artifacts are not final proof.
