# Krealloc ownership and cleanup retry — 2027-01-01

Base: `7f2e2a625c87af045e7ea3784a764cce840122e8`

Pinned Linux: `d88db0afbbce4f1e9d73fcd16ec4ed872b6a5bc5`

Status: bounded Rust model repair; not a pinned-Linux differential, a live
runtime integration, or closure of the `large` dependency row.

## Source contract and mismatch

The pin's `__do_krealloc` allocates a replacement, copies with an infallible
`memcpy`, and the outer wrapper frees a distinct old object only after a
non-null replacement (`mm/slub.c:7034-7058`). The Rust model exposed fallible
slab and buddy frees after that copy. An error could therefore leave the new
address only in a local variable, while sheaf, freelist, PCP, or buddy state
had already changed. Blind replacement cleanup or blind old-free retry is not
a valid rollback.

## Bounded ownership repair

- `preflight_kfree` checks the known slab and large free preconditions before
  replacement allocation and again after the copy. A preflight failure occurs
  before the old-free transition and leaves the old bytes and allocation
  intact.
- `KreallocPending` is transient `SlubState` metadata containing both object
  identities, the original error, the cleanup error, and the transition stage.
  `pending_krealloc` inspects it; `take_pending_krealloc` transfers it to an
  explicit recovery caller without modifying allocator state. The public
  `krealloc` result type remains `Result<Option<u64>, SlabError>`.
- A replacement cleanup preflight failure can be repaired and retried through
  the same public call. Successful cleanup returns the original copy or
  old-free-preflight error.
- Once a free has actually been entered and failed, the record enters
  `OldFreeStarted` or `Cleanup { started: true }`. A blind retry returns
  `SlabError::KreallocPending(old, replacement)` instead of guessing whether a
  transfer committed. Explicit recovery is required; no rollback is claimed.

The regressions cover cleanup preflight failure followed by retry and reuse,
an entered old-free failure and explicit recovery, an entered cleanup failure
with both errors retained, and large-old-free preflight rejection followed by
successful growth after repair.

## Verification

Commands were run from `rust/` unless noted.

- `CARGO_BUILD_JOBS=24 cargo test --locked -p slub --test kmalloc_api_tests`:
  **22 passed**, exit 0 (`focused/debug.log`).
- `CARGO_BUILD_JOBS=24 cargo test --locked --release -p slub --test kmalloc_api_tests`:
  **22 passed**, exit 0 (`focused/release.log`).
- `CARGO_BUILD_JOBS=24 cargo test --locked -p slub`: **410 passed**, zero failed
  and zero ignored (`focused/native-debug.log`).
- `CARGO_BUILD_JOBS=24 cargo test --locked --release -p slub`: **410 passed**,
  zero failed and zero ignored (`focused/native-release.log`).
- `cargo fmt --check -p slub` and
  `CARGO_BUILD_JOBS=24 cargo clippy --locked -p slub --all-targets`: exit 0.
- From the repository root, the staged workspace gate
  `python3 tools/tests/context.py --exercise docs/evidence/allocator-krealloc-ownership-20270101/workspace.log.gz`
  ran `cd rust && cargo test --workspace --locked`: **2,628 passed**, exit 0,
  with zero failed and zero ignored results. The raw log records the base, pin,
  and exact staged Rust blob identities. The full release workspace also passed
  **2,628 tests** with zero failed and zero ignored results
  (`workspace-release.log`). An initial relative-path launch error is retained
  separately in `workspace-release-launch-error.log`; Cargo did not start for
  that attempt.
- `CARGO_BUILD_JOBS=24 cargo check --locked -p kernel-x86-64 --target
  x86_64-unknown-none`: exit 0 with the same eight pre-existing warnings.
  Payload Clippy retains the pre-existing `main.rs:41618`
  redundant-comparison error (`payload-clippy.log`); it is not a clean lint
  claim.
- Isolated parent/candidate host probes measured `SlubState` at `0x3a2f0` and
  `0x3a360` bytes respectively, a 112-byte (`0x70`) increase from the transient
  pending record (`layout.txt`). This is a layout observation, not a boot
  parity claim.
- Build job `f73b5909dd37` passed with exit 0. Its raw log records a byte-exact
  image round-trip and image
  `6804cef59b035cab935ad7def05d3dc291b6c1d583c3137ac17e4618a56c2c2e`;
  `build-record.json` binds the same hash. `cargo run --locked -p xtask -- verify
  dist/ferrinux-mb1-x86_64.bin` also passed (`verify.log`). Q35 matrix job
  `d04bc98e677a` passed **20/20** checks on the same image; `reg256`, `flag256`,
  and `flag2048` each used attempt 2 after one PIT retry, and every other boot
  used attempt 1. All eight final logs have the init completion sentinel and
  image-bound metadata. See `matrix/README.md` and `matrix-logs.tar.gz`.

## Remaining gates

- The preflight is not a proof that every later sheaf, freelist, RCU, PCP, or
  intrusive buddy transition is atomic. An entered free can have partial
  effects; the pending record preserves identities but does not claim rollback
  or automatic retry. Complete post-commit recovery remains open.
- No production `krealloc` caller was found in the Rust tree. These are real
  public-API allocator fixtures, not a live Linux differential.
- The same-address guard remains source-derived and unexercised because no
  valid allocator producer for `new == p` was found.
- The original `large` row, full allocator/RCU/IRQ/online/SMP gates, and all
  unrelated GP, NPROC, calibration, audit, VFS, registry, and runtime parity
  gates remain open. `smp` remains `recheck`.
