# Shared-slab unlock failure recovery — 2027-01-01

## Contract and counterexample

The active obligation is `smp` (`recheck`). The pinned local-lock release path
releases the lock and enables preemption; the Rust serialized `CpuLock::unlock`
returns an error before changing `held` or preemption depth when unlock fails.
`SharedSheafLockGuard` must preserve that ownership rule on its additional
owner-check failure path.

Distinguishing input: acquire a guard with owner 0, change only the guard's
owner to 1, and unlock. The pinned owner cell remains owned by 0. The required
result is `LocalUnlockUnheld` with owner 0 and preemption depth 1 retained for
explicit recovery. The old implementation returned the error but cleared the
guard and decremented depth to 0. The unwind form has the same defect.

## Evidence

- `failed.log`: the new wrong-owner and unwind regressions fail before the fix
  (0 passed, 2 failed), with depth 0 versus the required 1.
- `fixed-focused.log.gz`: all three focused tests pass in debug, including the
  normal-unlock control and both failure cases.
- `fixed-release-focused.log.gz`: the same three focused tests pass in release.
- `clippy.log` and `fmt.log`: SLUB Clippy and formatting pass.
- `launch-debug.log`, `launch-release.log`, and `launch-inputs.txt`: two initial
  job launches failed before tests because they used the repository-root
  workspace instead of `rust/Cargo.toml`; these are retained as launch errors,
  not test failures.

The correction makes `unlock` release preemption only after a successful owner
unlock. `Drop` retries owner unlock on unwind and releases preemption only if
that retry succeeds; a persistent failure leaves owner and depth intact for the
caller to recover. Both production call sites propagate unlock errors.

Correct-manifest full SLUB jobs `1ded2e2835f4` (debug) and `b64bf0e98883`
(release) each passed **410 tests**, with zero ignored and no failure markers;
raw logs and input identities are in `slub-debug-full.log.gz`,
`slub-release-full.log.gz`, and `slub-inputs.txt`. Debug workspace job `e0677dae2d1d`
passed **2,628 tests**; release workspace job `96093a772e01` also passed
**2,628 tests**. The corrected payload builds and verifies as image
`3cb559230594ffb51bd298c4c2a75201aa3c9912fc26a2b17d68519392c49915`
(`build.log`, `verify.log.gz`, and `dist/build-record-shared-lock-unlock-20270101.json`).
Q35 matrix job `15f68e55e514` passed **20/20 DIFF-PASS** on that image, with
all boots on attempt 1. Payload target check passes with the same eight
pre-existing warnings; release Clippy retains the pre-existing `main.rs:41618`
redundant-comparison error (31 warnings; `payload-clippy-release.log.gz`). Raw
matrix evidence is in `q35-logs.tar.gz` and `q35-summary.txt`. Real SMP
scheduling, IRQ interleaving, CPU migration/hotplug, and direct pinned-C
differential execution remain unverified; serialized fixtures do not close them.
