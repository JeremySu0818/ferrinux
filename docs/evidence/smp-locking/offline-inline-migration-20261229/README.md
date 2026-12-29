# Inline offline RCU migration evidence — 2026-12-29

Base HEAD: `41fbd73163a950cb738b53f2ab49d4d0a9db77dd`

Linux pin: `d88db0afbbce4f1e9d73fcd16ec4ed872b6a5bc5`

This unit covers inline offline queue migration and barrier-token ordering. It
does not implement linked slab-continuation migration or the kernel RCU
`rcu_barrier_entrain` state machine.

## Commands

The pre-fix disposable archive contained the same real zero-length sheaf
callback fixture used by the fixed regression:

```sh
git archive HEAD rust | tar -x -C /tmp/opencode/offline-migration-before
CARGO_TARGET_DIR=/tmp/opencode/offline-migration-before-target \
  cargo test --locked -p slub --test offline_migration_repro
```

The fixed-tree commands were:

```sh
cargo test --locked -p slub --test rcu_tests
cargo test --locked -p slub
cargo test --release --locked -p slub
cargo clippy --locked -p slub --all-targets
python3 tools/tests/context.py --exercise \
  docs/evidence/smp-locking/offline-inline-migration-20261229/workspace-debug-final3.log.gz
```

## Results

- `before.log.gz`: the pre-fix barrier fails with `RcuCpuUnavailable(1)`.
- `focused-after.log.gz`: 21 passed in the RCU target.
- `slub-debug.log.gz` and `slub-release.log.gz`: 346 passed in each profile.
- `workspace-debug-final3.log.gz`: 2,070 passed with matching staged Rust input
  identity. `workspace-debug-final2.log.gz` retains an earlier unrelated
  kobject parallel-test failure; that target passed alone and the rerun passed.
- Clippy and formatting checks pass.

## Open gates

Linked slab-continuation migration, migration beyond the inline capacity,
dead snapshot capture, kernel barrier sequence/head/snapshot/count/completion
state, live CPU hotplug, focused Miri for this snapshot, and the full 149-test
SLUB SMP Miri group remain open.
