# Netlink `SO_MAX_PACING_RATE` — 2026-12-31

Status: the pinned per-socket pacing state, 64-bit set import, and length-dependent
get representation are implemented. The pre-change counterexample, candidate
build/image verification, complete live differential, workspace gate, and Q35
matrix gate pass.

## Counterexample and owner

Pinned `sk_setsockopt` initializes `ulval` from the signed first word, mapping
`~0U` to `~0UL` and zero-extending other unsigned 32-bit values. On x86_64 it
then imports a full eight-byte value when `optlen >= 8`, updates
`sk_max_pacing_rate`, changes pacing status only from `SK_PACING_NONE` to
`SK_PACING_NEEDED` for non-maximum values, and lowers `sk_pacing_rate` when the
new maximum is smaller. Both rates start at `~0UL`.

Pinned `sk_getsockopt` returns eight bytes when the caller's input length is at
least eight; otherwise it returns the maximum rate clamped to `0xffffffff` in a
four-byte record. The previous Rust handlers returned `ENOPROTOOPT` and had no
pacing state or 64-bit import path.

The implementation adds per-socket `max_pacing_rate`, `pacing_rate`, and
`pacing_status`, a length-aware get method, and the syscall's first-word plus
optional eight-byte imports. Faults occur before any socket state changes.
The probe checks initial 64-bit and 32-bit gets, maximum and special negative
values, a 64-bit value requiring 32-bit clamping, short/bad pointers, unchanged
state after faults, short gets, and negative lengths. Internal tests also check
rate clamping and status transitions.

## Verification state

- The pre-change image `4eec840a2eb4c067efa1b23f424607a61b9669f52e2a1af56e5a7cc783a7d097`
  and raw reference/Rust logs are in `before/`; the baseline comparison is
  intentionally `DIFF-FAIL`.
- Focused net-core tests pass **51/51** and kernel-syscall tests pass **7/7** in
  debug and release. Net-core Clippy and rustfmt checks pass.
- Build job `1919490e32d8` exited 0 and produced image
  `a569237ffc6a8b67f2da967565bb4327e3911969a5fe3ae24f37166f82f07d7c`;
  `verify.log.gz` records successful `xtask verify`. The complete normalized
  reference/candidate transcript is **DIFF-PASS** at 11,728 bytes per side.
- Workspace job `553a8da3ff73` passed **2,376 tests** across 392 result groups
  with zero failures or ignored cases and `Exit 0`; its header matches the four
  changed Rust inputs. `RUN-workspace.log.gz` and `workspace-inputs.txt` preserve
  the result. Q35 matrix job `7c10e20a2ad8` passed **20/20 DIFF-PASS** with one
  attempt per boot on image `a569237f…`; all eight raw boot logs reached
  completion without a model panic.

## Remaining boundary

This covers socket state and ABI behavior only. qdisc/FQ packet scheduling,
actual pacing, other socket families, general socket/sysfs behavior, and the
broader SMP/RCU gates remain open. This is not a claim of general socket or SMP
parity.
