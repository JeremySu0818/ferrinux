# RCU offline boot snapshot evidence — 2026-12-29

Base HEAD: `a4b2d867eb5fe9f62b82734f62da64a74c377e33`

Linux pin: `d88db0afbbce4f1e9d73fcd16ec4ed872b6a5bc5`

This unit initializes `rcu_ofl_gp_seq` and `rcu_ofl_gp_state` for possible CPUs
and verifies that CPU starting changes only the online snapshots. It does not
implement the dead transition, callback migration, or barrier entrainment.

## Commands

The pre-fix disposable archive retained the new fields and regression but
removed only the `rcu_ofl_gp_*` assignments from `gp.rs`:

```sh
git archive HEAD rust | tar -x -C /tmp/opencode/rcu-offline-before
CARGO_TARGET_DIR=/tmp/opencode/rcu-offline-before-target \
  cargo test --locked -p rcu --test boot_concurrency \
  starting_records_online_gp_snapshot_and_retry_preserves_it
```

The fixed-tree commands were:

```sh
cargo test --locked -p rcu --test boot_concurrency
cargo test --locked -p rcu
cargo test --release --locked -p rcu
cargo clippy --locked -p rcu --all-targets
python3 tools/tests/context.py --exercise \
  docs/evidence/smp-locking/rcu-offline-boot-snapshots-20261229/workspace-debug.log.gz
```

## Results

- `before.log.gz`: the pre-fix offline snapshot is `0` instead of `12`.
- `focused-after.log.gz`: `boot_concurrency` passes 4/4.
- `rcu-debug.log.gz` and `rcu-release.log.gz`: 47/47 passed in each profile.
- `workspace-debug.log.gz`: 2,066 passed with matching staged Rust input
  identity.
- Clippy and formatting checks pass.

`before-path-error.log.gz` records an invocation-path error from the first scratch
attempt, not a test result.

## Open gates

Dead `rcu_ofl_gp_*` capture, per-CPU callback ownership, `rcu_barrier_entrain`,
live CPU hotplug, focused Miri for this snapshot, and the full 149-test SLUB
SMP Miri group remain open.
