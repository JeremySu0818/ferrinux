# Early loglevel and console suppression — bounded milestone

Status: partially addressed; the active `smp` obligation remains **recheck**.

The pinned early `quiet`, `debug`, `loglevel`, and `ignore_loglevel` handlers now
have a real state producer in `rust/kernel/printk/src/early.rs`.  The console
configuration is signed and is used by the live flush rather than a fresh
default.  An early prescan establishes state before the first record, and the
C-position replay preserves diagnostic event order and final-state suppression.
Focused parser/state tests pass in debug and release.

Build jobs `f1c0004a696a` and `c37755397fb4` produced images `70223fe5…` and
`91e07a19…`; both pass image verification.  Quiet, `loglevel=4`, zero/negative
and overflow suppression, option ordering, malformed values, and the
`ignore_loglevel` diagnostic match the tested reference outcomes.  The
`loglevel=6` case remains **DIFF-FAIL** because existing per-message severity
and debug-record producers are incomplete.  Intermittent reference-side `.`
serial artifacts are preserved separately and are not normalized into a pass.

Workspace job `1c08538c6663` passed **2,554 tests** with zero failed and zero
ignored, and Q35 matrix job `aabb1f3df00e` passed **20/20 DIFF-PASS** with no
retries.  Complete initial-stack auxv/stack randomization, allocation-failure
injection, overflow termination parity, NPROC geometry, and the other recorded
VFS/PM/registry/SMP gates remain open.  The bounded argv/envp consumer is
verified separately on image `d52fbea4…`.

Evidence: `docs/evidence/smp-locking/early-loglevel-20261231/`.
