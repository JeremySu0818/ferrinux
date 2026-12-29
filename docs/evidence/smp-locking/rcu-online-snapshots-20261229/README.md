# RCU online GP snapshot evidence — 2026-12-29

Base HEAD: `eba6ea1da3c0346687783bb580d9e5511cbb0d3a`

Linux pin: `d88db0afbbce4f1e9d73fcd16ec4ed872b6a5bc5`

This unit covers only the possible-CPU boot snapshot and the selected CPU's
`rcutree_report_cpu_starting` snapshot/retry transition. It does not implement
offline callback migration or close the full SLUB SMP Miri gate.

## Commands

The pre-fix disposable archive retained the new fields and regression but
removed the snapshot assignments from `gp.rs`:

```sh
git archive HEAD rust | tar -x -C /tmp/opencode/rcu-online-before
CARGO_TARGET_DIR=/tmp/opencode/rcu-online-before-target \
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
  docs/evidence/smp-locking/rcu-online-snapshots-20261229/workspace-debug.log.gz
```

## Results

- `before.log.gz`: the pre-fix regression fails with snapshot `0` instead of `12`.
- `focused-after.log.gz`: `boot_concurrency` passes 4/4.
- `rcu-debug.log.gz` and `rcu-release.log.gz`: 47/47 passed in each profile.
- `workspace-debug.log.gz`: 2,066 passed with matching staged Rust input
  identity.
- Clippy and formatting checks pass.

`before-path-error.log.gz` records an invocation-path error from the first scratch
attempt, not a test result.

## Open gates

The regression does not prove offline `rcu_ofl_gp_*` state, per-CPU callback
ownership, `rcu_barrier_entrain`, live CPU hotplug, or the full 149-test SLUB
SMP Miri group. Those, including focused Miri for this snapshot, remain open.
