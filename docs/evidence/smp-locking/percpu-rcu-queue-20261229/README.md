# Per-CPU SLUB RCU queue evidence — 2026-12-29

Base HEAD: `342776b23f3b521c217cbc319d8c49aa4f92b107`

Linux pin: `d88db0afbbce4f1e9d73fcd16ec4ed872b6a5bc5`

This unit covers CPU-owned SLUB callback queues and all-possible-CPU SLUB
barrier dispatch. It does not implement offline queue migration or the kernel
RCU `rcu_barrier_entrain` state machine.

## Commands

The pre-fix disposable archive contained only the minimal ownership regression:

```sh
git archive HEAD rust | tar -x -C /tmp/opencode/percpu-before
CARGO_TARGET_DIR=/tmp/opencode/percpu-before-target \
  cargo test --locked -p slub --test queue_ownership_repro
```

The fixed-tree commands were:

```sh
cargo test --locked -p slub --test rcu_tests --test flush_tests
cargo test --locked -p slub
cargo test --release --locked -p slub
cargo clippy --locked -p slub --all-targets
python3 tools/tests/context.py --exercise \
  docs/evidence/smp-locking/percpu-rcu-queue-20261229/workspace-debug.log.gz
```

## Results

- `before.log.gz`: the pre-fix CPU0 queue length is `1` instead of `0`.
- `focused-after.log.gz`: 44 passed in the RCU and flush targets.
- `slub-debug.log.gz` and `slub-release.log.gz`: 343 passed in each profile.
- `workspace-debug.log.gz`: 2,067 passed with matching staged Rust input
  identity.
- Clippy and formatting checks pass.

## Open gates

Offline queue migration, fixed-capacity migration overflow handling, dead
snapshot capture, kernel barrier sequence/head/snapshot/count/completion state,
live CPU hotplug, focused Miri for this snapshot, and the full 149-test SLUB
SMP Miri group remain open.
