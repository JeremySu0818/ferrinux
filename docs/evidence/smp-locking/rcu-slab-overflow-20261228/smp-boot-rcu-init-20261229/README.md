# Live RCU boot/AP online initialization — 2026-12-29

Base implementation: `e282fe6db2641ccf0ac5150567489aa2aac9e5dd`.
Pinned Linux: `d88db0afbbce4f1e9d73fcd16ec4ed872b6a5bc5`.
Status: partial `smp` recovery; this is not SMP, RCU, allocator, MM, or VMA
closure.

## Contract and distinguishing sequence

Pinned early `rcu_init` initializes possible-CPU geometry but publishes only
the boot CPU online (`kernel/rcu/tree.c:4953-4977`). AP `start_secondary`
later performs `rcutree_report_cpu_starting` (`arch/x86/kernel/smpboot.c`,
the AP entry sequence cited by `docs/design/f21-ap-bringup.md`). A fresh
bank must therefore go `0b0001` -> `0b0011` -> `0b0111` as APs publish,
with `ncpus` and `n_online_cpus` increasing exactly once per CPU and existing
slots preserved. Initializing every possible CPU at the early SLUB call would
incorrectly report four online CPUs.

The previous Rust tree had `boot_smp_cpus_if_needed` only in tests and no
production producer. The new regression in `reader_cpu_context.rs` checks
that sequence and the offline geometry of the remaining slots.

## Implementation

- `kernel-x86-64` now has a direct `rcu` dependency and lockfile entry.
- Immediately before `kmem_cache_init`, the BSP calls
  `boot_smp_cpus_if_needed(0b0001)`, modeling the per-CPU portion of early
  `rcu_init` without changing the later announcement window.
- The AP calls `boot_smp_cpus_if_needed(1u64 << cpu)` immediately after the
  alive release and before TSC synchronization. `G_BOOT_DRIVER` serializes
  concurrent initializers; the BSP wait loop only observes `F21_ONLINE` after
  TSC synchronization and calibration. This matches direct AP initialization
  ordering without unserialized global access. Earlier BSP-mediated and
  post-online candidates are superseded. General RCU concurrency beyond boot
  initialization remains open. No online mask is inferred from
  `SlubState::cpu_online` or initialized implicitly during grace-period polling.

## Verification

- `focused.log`: the reader/CPU-context regression passes, including the
  incremental BSP/AP sequence. `focused-direct.log`: four concurrent online
  initializers complete without overlapping slot borrows. `affected-direct-debug.log`
  and `affected-direct-release.log` each pass 387 tests in 42 clean result
  blocks. Formatting and RCU/task Clippy pass (`fmt-direct.log`,
  `clippy-direct.log`).
- `workspace-debug-direct.log.gz` and `workspace-release-direct.log` each pass
  2,044 tests in 356 result blocks with zero failures, ignored tests, filtered
  tests, or count mismatches. The release raw log SHA-256 is
  `ba7b8da17662285adc718b18ebd87d9e612b0963855a4c1544ce7452906bd6a6`;
  its job receipt is `workspace-release-direct-job.json` (`55e174949035`).
- The real xtask build and `xtask verify` pass (`payload-verify-direct.log` and
  `build-record-direct.json`). The live image SHA-256 is
  `a177dbfe852d74f7521cbe00acc5f243f58611fbbf2c19abd2fda3de0e0323dc`;
  the payload SHA-256 is
  `4c03ea35697769e67cb39cb4c8950f027bb104e09f101ac1cb9c451161b23e2d`.
- The disposable QEMU matrix passes 20/20 checks with the completion sentinel
  present in every log (`matrix-direct-summary.log`, `matrix-direct-job.json`
  (`ec07d69adba1`), and `matrix-direct/`). `flag256` required the bounded
  second attempt after a PIT platform flake; every other boot passed on attempt
  1. All four flag boot comparison families report `DIFF-PASS`. The four regular-boot comparison
  files also report `DIFF-PASS`, but each explicitly records
  `conditions equivalence: SKIPPED (meta not supplied)`; those conditions
  are not claimed as verified.
- The proper pinned RCU oracle passes all four corpora with x8 identical
  repeats: `corpus` 8,724 lines, `corpus-gp` 1,386, `corpus-xa` 740, and
  `corpus-task` 1,337 (`oracle.log.gz`, empty `oracle-diff-corpus*.txt`,
  and associated provenance/observation files).

Earlier host `cargo check` attempts are not payload gates: one lacked the
scratch-generated `build_info_gen.rs`, and the next lacked the required
no-std panic/build configuration. The proper xtask build above is the
payload evidence. The failed matrix launch and its empty log are retained in
the scratch evidence record; no test was counted from that launch.

## Remaining boundaries

The regular-boot meta conditions remain unverified as noted above. Real AP
side RCU execution, scheduler/IRQ interleaving, CPU migration, hotplug, and
full RCU node-tree/workqueue initialization remain open. The new producer
covers the model's single-node per-CPU bank and online masks only; it does
not close SMP or the boot B-24-1 machinery. Miri was not launched (the
recorded admission requirement remains 13,312 MiB versus 7,985 MiB last
recorded available). Next registered work remains ctor closure, registry
allocator design, and the remaining SMP/IRQ/hotplug obligations.
