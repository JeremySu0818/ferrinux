# Rust priority counterexample attempt

The raw log shows current Rust ignoring `init=/altinit`: after the expected
`Failed to execute /init (error -13)`, it tries `/sbin/init`, `/etc/init`,
`/bin/init`, and `/bin/sh`, then emits the no-working-init panic. The reference
runs `/altinit` and completes. This is a failed-attempt record, not a passing
boot or a final differential result. Job `85d6fc28a01f` then exited `3` after
the 60-second timeout; its receipt and metadata are retained here. The source
was not changed while that probe was live.
