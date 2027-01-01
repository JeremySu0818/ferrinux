# O(1) ns_to_timespec64, realtime reads, and settod limit parity

Pinned Linux `kernel/time/time.c:535-554` implements `ns_to_timespec64` with
O(1) unsigned division (`div_u64_rem`), avoiding per-second loops and handling
`i64::MIN` without signed overflow. `kernel/time/timekeeping.c:972-990` and
`:1932-1947` read `tk->xtime_sec` and `tk->raw_sec` directly and add
`timekeeping_get_ns` via `timespec64_add_ns`, avoiding signed 64-bit `ktime_t`
wrap. `include/linux/time64.h:41-42,117-125` defines `TIME_SETTOD_SEC_MAX` as
`KTIME_SEC_MAX - 30 * 365 * 86400` and rejects `tv_sec >= TIME_SETTOD_SEC_MAX`.

Previously `ns_to_timespec64` looped one second per iteration through
`set_normalized_timespec64` (up to 9.22 billion iterations for user-reachable
`KTIME_MAX` timers), `ktime_get_real_ts64` routed through signed 64-bit
`ktime_t`, and `timespec64_valid_settod` accepted values up to `KTIME_SEC_MAX`.

The regression fails on the base (`timespec64_valid_settod` accepted
`TIME_SETTOD_SEC_MAX`) and passes 20/20 in both debug and release after repair.
`cargo fmt --check -p timekeeping` and
`cargo clippy --locked -p timekeeping --all-targets -- -D warnings` pass cleanly.
Staged workspace exercise (`workspace.log.gz`) passes 2,803/0 (an initial
parallel run failed in unrelated `mm/slub/tests/flush_tests.rs` on
`RcuGracePending` and is retained in `run.tar.gz`). Payload build and verify
(image `f05b542e6ad3fec19beea9026abb2a894af1a35b1309f4573f9aff2df1fcd145`) and
all 20/20 Q35 matrix comparisons passed on attempt 1.
