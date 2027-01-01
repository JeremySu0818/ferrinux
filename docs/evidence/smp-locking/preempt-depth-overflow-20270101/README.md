# SLUB preemption-depth overflow regression — 2027-01-01

Pin `d88db0afbbce4f1e9d73fcd16ec4ed872b6a5bc5`; base `858639698d6cf5cc04c6bd34069e1f9a3c57072e`.
The active `smp` obligation remains **recheck**. This is a model-boundary repair,
not a live SMP or Linux differential closure claim.

## Contract and counterexample

The pinned non-RT local-lock and spinlock paths bracket their critical sections
with preemption accounting (`include/linux/local_lock_internal.h` and
`include/linux/preempt.h`). The x86 counter is an `unsigned long`; the inspected
reference configuration has `CONFIG_PREEMPT_COUNT=y` and
`CONFIG_HAS_SEPARATE_PREEMPT_RESCHED_BITS=y`. The SLUB model instead stores its
nesting depth in `u32`. That width difference is retained and documented here;
no behavior at the model's `u32::MAX` boundary is presented as a pinned-Linux
overflow result.

The production operations are `defer_free_on_cpu`, `NodeLists::lock_irqsave` /
`trylock_irqsave`, and `Barn::lock_irqsave` / `trylock_irqsave`. Their previous
saturating increments could lose one level of an outer nesting depth when the
model counter was `u32::MAX`.

Distinguishing input: start with outer depth `u32::MAX`, no owned queue entry,
and no held node/barn lock. The required model transition is an explicit
`PreemptDepthOverflow` rejection before queue or lock mutation, preserving the
outer depth. Blocking node/barn acquisition returns that error; trylock returns
`None`; deferred free returns the error and leaves its queue empty. Ordinary
nested acquisition and queue-overflow cleanup remain controls.

The first red defer run observed `(result.is_err(), depth, pending) =
(false, 4294967294, 1)` instead of `(true, 4294967295, 0)`. The sibling red run
observed `Ok(true)` instead of `Err(PreemptDepthOverflow)`. Raw logs:

- `before-defer.log`
- `before-defer-state.log`
- `before-siblings.log`

## Repair

`rust/mm/slub/src/lock.rs` adds a checked increment for serialized depth fields
and makes the atomic defer increment return `Result`. `defer_free_on_cpu` now
propagates that failure before calling `llist_add`. `NodeLists` and `Barn` use
the same checked operation before changing ownership or IRQ state. The new
`SlabError::PreemptDepthOverflow` is explicitly a model representational limit,
not a Linux errno. `defer_free` and both `SharedSlub` defer entry points propagate
the error through their existing `Result` paths; node/barn callers retain `?`
propagation or the established trylock decline. Existing saturating decrement
behavior is unchanged for valid paired brackets; invalid manually corrupted
states are not claimed as a new Linux contract.

Changed production files:

- `rust/mm/slub/src/defer.rs`
- `rust/mm/slub/src/lock.rs`
- `rust/mm/slub/src/sheaf.rs`
- `rust/mm/slub/src/slab.rs`

Regressions are in `rust/mm/slub/tests/defer_tests.rs` and
`rust/mm/slub/tests/smp_ownership_tests.rs`.

## Completed checks

From `rust/`, with `CARGO_BUILD_JOBS=24`:

- `cargo test --locked -p slub --test defer_tests --test smp_ownership_tests --test lock_tests`:
  **61 passed, 0 failed, 0 ignored** (`focused-debug.log`).
- `cargo test --release --locked -p slub --test defer_tests --test smp_ownership_tests --test lock_tests`:
  **61 passed, 0 failed, 0 ignored** (`focused-release.log`).
- `cargo test --locked -p slub`: **418 passed, 0 failed, 0 ignored**
  (`slub-debug.log`).
- `cargo test --release --locked -p slub`: **418 passed, 0 failed, 0 ignored**
  (`slub-release.log`).
- `cargo fmt --check -p slub` and `cargo clippy --locked -p slub --all-targets`
  passed (`fmt.log`, `clippy.log`).
- Staged `python3 tools/tests/context.py --exercise
  docs/evidence/smp-locking/preempt-depth-overflow-20270101/workspace.log.gz`:
  **2,683 passed, 0 failed, 0 ignored** across 426 targets. The original log
  records base, pin, staged object IDs, and `Exit 0` (`workspace.log.gz`).
- Full release workspace job `63447d045fb5` exited 0 with **2,683 passed,
  0 failed, 0 ignored** across 426 targets (`workspace-release.log`).

Payload build job `6de4963ea937` exited 0. Its raw log and record are
`build.log` and `dist/build-record-preempt-depth-overflow-20270101.json`.
The exact image is `dist/ferrinux-mb1-x86_64.bin`, SHA256
`271f41af48ce12b0fc2e32c1a7abaddd3d0e5e73ed01444022fa362f14444c43`.
`xtask verify` passed (`verify.log`).

Initial Q35 matrix job `543a7ecd94b4` exited 1 with **16/20** checks passing.
The `flag512` boot timed out before kernel output; its four comparisons failed.
The complete attempt is preserved in `matrix-attempt1/` and `matrix.log`.
The first identical-image reproduction reached init but produced only 124
lines and failed the meminfo and RCU-window comparisons (`repro1-*`). The second
reproduction produced 390 lines, QEMU exit 99, and all four specialized
`DIFF-PASS` results (`repro2-*`). The truncation pattern matches previously
recorded intermittent flag512 capture failures; no root cause is claimed from
that similarity. These focused results do not replace a full matrix. Fresh
full-matrix job `d11e3abfbf80` exited 0 with **20/20** checks passing; all eight
boots reached the model on attempt 1. The raw comparisons, logs, metadata, and
job receipt are preserved in `matrix-retry1/`, `matrix-retry1.log`, and
`matrix-retry1-job.json`. The initial failed attempt remains preserved and is
not counted as a pass.

## Remaining gaps

The `u32` model width, real scheduler migration, IRQ interleaving, CPU
hotplug, live production callers at this boundary, post-commit failure recovery,
and matched pinned-Linux differential execution remain open. The dependency
preview and `python3 tools/tests/dependencies.py --reopen smp` found no new
register transition; all affected rows remain `recheck`.
