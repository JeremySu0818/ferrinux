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
retries.  A later bounded producer fix on image `9110a6b6…` changes the dquot
message to `KERN_NOTICE`: its `loglevel=6` record now matches the reference,
and the `loglevel=5` and default controls also match. Workspace job
`fdaa3c432078` passed 2,560 tests, and Q35 matrix job `2d2be4465838` passed
20/20 with no retries. Full `loglevel=6` severity and debug-record parity
remains open. The follow-up image `1732264b…` passes build/verify and workspace
job `7c567dc3485b` (2,624 tests); `loglevel=5` has a zero-line normalized diff,
and the mapped `loglevel=6` notice/warning records match. The deferred
`audit: type=2000` record keeps that probe **DIFF-FAIL**; calibration drops need
the structural permitted-outcome review, and announcement-model subsystems
remain open. The first Q35 matrix attempt failed with two truncated flag
captures; unchanged-image focused checks passed, and fresh full-matrix retry job
`00022c66d90c` passed **20/20** (`reg256` attempt 2, `flag2048` attempt 3). Complete initial-stack auxv/stack randomization, overflow termination
parity, NPROC geometry, and the other recorded VFS/PM/registry/SMP gates remain
open. The bounded argv/envp consumer and unknown-string allocation-failure
diagnostic are verified separately on image `d52fbea4…`.

Evidence: `docs/evidence/smp-locking/early-loglevel-20261231/` and
`docs/evidence/smp-locking/dquot-notice-20261231/`.

The separate setup-time BIOS `debug` producer is bounded in
[live-setup-debug-console.md](live-setup-debug-console.md). Its default-BIOS
quiet/parser results do not close the full loglevel/debug or enabled-early-serial
gates above.
