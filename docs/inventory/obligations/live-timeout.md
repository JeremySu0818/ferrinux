# Socket timeout producer and ABI

Status: bounded native timeout ABI and rate-limit implementation verified;
deferred reset logging, live interval-reset suppression, contention/IRQ, and
general scheduler/SMP parity remain open.

Pinned `sock_set_timeout`/`sock_get_timeout` use two signed 64-bit fields on the
native x86_64 path.  Invalid `tv_usec` returns `-EDOM` before changing state.
Negative `tv_sec` stores zero and then conditionally emits the current task's
comm/PID warning.  Positive values convert to jiffies with rounded-up microseconds;
`MAX_SCHEDULE_TIMEOUT` is returned as zero seconds and microseconds.  Short get
buffers copy only the requested prefix; overlong buffers copy 16 bytes; a data
fault returns before the `SOL_SOCKET` length writeback.

The integrated init-task candidate supplies the actual current slot, PID 1, and
exec-time comm transition.  The timeout consumer must use that current identity,
not a hard-coded `init` string.  Persistent `net_ratelimit_state` needs the live
`time_timer::get_jiffies_64()` counter, interval `5 * HZ`, burst 10, and locking.
The static per-call-site `warned < 10` check precedes `net_ratelimit()` and its
increment follows a permitted result.

Verification: final target build `ffb18d81f682`, `xtask verify`, reference
transcript DIFF-PASS at 1,114 bytes per side with three matching init/PID-1
warnings, 2,417 staged workspace tests, and final matrix job `8fb21c508f2f` at
20/20.  Evidence: `docs/evidence/smp-locking/timeout-impl-20261231/`.

The current-identity read now occurs after a permitted rate-limit result, so
suppressed warnings do not perform an unnecessary identity borrow.  The final
input identity and affected verification are tracked in the evidence directory.

Remaining boundaries: deferred `printk_deferred` reset-count logging and its
console ordering, IRQ-save/trylock behavior under contention, general scheduler
and PID namespaces, credentials, and a fresh differential including interval
reset/suppression.  The existing probe covers the native ABI and three negative
warnings but does not close those cases.
