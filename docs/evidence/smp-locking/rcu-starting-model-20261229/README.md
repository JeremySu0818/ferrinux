# Corrected RCU starting/retry model — 2026-12-29

Base implementation: `6e0c5791b32a6427fc58ed600a0bcc16addddbfb`.
Pinned Linux: `d88db0afbbce4f1e9d73fcd16ec4ed872b6a5bc5`.

## Scope and distinguishing state

This replacement models the pinned starting operation with both
`RcuData::cpu_started` and `RcuNode::expmaskinitnext`. `cpu_started`, not the
ever-online `beenonline` bit, controls the starting early-out. The operation
sets `qsmaskinitnext` before deriving `newcpu` from `expmaskinitnext`, and an
offline CPU may have a disabled callback list until `prepare_cpu` re-enables
it. The related test fixtures now distinguish started CPUs from offline ones.

The representative input is CPU 1 with `beenonline = true`,
`cpu_started = false`, `qsmaskinitnext = 0`, `expmaskinitnext = 1 << 1`,
`ncpus = 2`, and `n_online_cpus = 1`. The pin requires the retry to leave
`ncpus = 2`, raise the online count to 2, and leave both masks consistent; a
second starting call must be an early-out with no count change. The deliberate
old-`qsmaskinitnext` control fails with `left: 3, right: 2`
(`control-before.log`); the corrected control passes (`control-after.log`).
`starting-model.patch` is the exact nine-file replacement patch.

This is still not a complete offline implementation: callback migration,
`rcu_ofl_gp_*`, `rcu_onl_gp_*`, and the architecture/hotplug handoff remain
separate open work.

## Live verification

Run from `rust/` unless noted otherwise:

- `cargo test --locked -p rcu --test boot_concurrency --test gp_tests` and the
  release equivalent: **23/23 passed** in each profile, 0 failed, 0 ignored.
- `cargo test --locked -p task`: **13/13 passed**.
- `cargo test --locked -p slub --test smp_context_tests`: **1/1 passed**.
- `cargo test --locked -p rcu` and the release equivalent: **46/46 passed** in
  each profile, 0 failed, 0 ignored.
- From the repository root,
  `python3 tools/tests/context.py --exercise docs/evidence/smp-locking/rcu-starting-model-20261229/workspace-debug.log.gz`:
  **2,059 passed**, 0 failed, 0 ignored, exit 0. The gzip log binds the staged
  Rust object IDs and pin.
- `cargo test --workspace --release --locked`: **2,059 passed**, 0 failed,
  0 ignored, exit 0 (`workspace-release.log`).
- `cargo fmt --check -p rcu -p task -p slub` and
  `cargo clippy --locked -p rcu -p task -p slub --all-targets`: passed with no
  warnings.

`host-logs.tar.gz` contains all 11 raw live/control logs and was verified
byte-for-byte after archiving. The earlier `rcu-retry-20261229` directory is
retained only as superseded-candidate history; it is not current verification.

## Miri and remaining gates

Focused Miri job `aef31a7429c2` passed **7/7** (`smp_rcu_startup` 1/1,
`smp_context_tests` 1/1, `cpuhp_up_tests` 5/5), with zero failed or ignored
tests. Its raw evidence is in
`../slub-smp-focused-starting-model-20261229/` and the job was ACKed after
review. That focused run does not include the new RCU `boot_concurrency`
regression or the full SLUB SMP group.

The full 149-test SLUB SMP Miri run remains unverified. At the last check only
13,354 MiB was available versus the 13,312 MiB full-group admission budget, so
the memory-heavy group was not launched. Payload build and `xtask verify` pass
for image `3a86f1e300cb1585e7a9f2941f1ad119c7cfcd52504498d82c6a3ae9b8f1691c`;
see `payload-build-record.json`, `payload-hashes.txt`, and `payload-verify.log`.
QEMU matrix job `49191c863a46` passed **20/20 DIFF-PASS** with eight
first-attempt boots and no retries, and was ACKed after raw review. Four
regular-boot metadata condition checks remain explicitly skipped because
replacement `.meta` files were absent. Evidence:
`../qemu-rcu-starting-model-20261229/README.md`. No complete AP/RCU
offline/online, live SMP/IRQ/hotplug, or whole-rewrite claim is made.
