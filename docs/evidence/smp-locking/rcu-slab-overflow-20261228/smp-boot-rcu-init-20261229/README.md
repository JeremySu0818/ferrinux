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
- The AP requests RCU initialization immediately after the alive release,
  before TSC synchronization, and waits for the control CPU before setting
  `F21_ONLINE`. The BSP wait loop performs the selected initializer and marks
  the handshake complete. This preserves initialization-before-publication
  ordering without giving the AP concurrent access to the global RCU bank.
  The earlier post-online BSP projection was ordering-wrong and is
  superseded; direct AP-side RCU execution remains absent. No online mask is
  inferred from `SlubState::cpu_online` or initialized implicitly during
  grace-period polling.

## Verification

- `focused.log`: the reader/CPU-context regression passes, including the
  incremental BSP/AP sequence. `affected-debug.log` and
  `affected-release.log` each pass 386 tests in 41 clean result blocks.
  Formatting and task Clippy pass (`fmt.log`, `task-clippy.log`).
- `workspace-debug-early.log.gz` and `workspace-release-early.log` each pass
  2,043 tests in 355 result blocks with zero failures, ignored tests, filtered
  tests, or count mismatches. The release raw log SHA-256 is
  `ead6c9a7dfa20c0b964e9217857b41320e2e4a7c95b34d13ec5a450803fd9ece`;
  its job receipt is `workspace-release-early-job.json` (`2ec2e5d3a5c3`).
- The real xtask build and `xtask verify` pass (`payload-verify-early.log` and
  `build-record-early.json`). The live image SHA-256 is
  `d4a92eb7e6a762aec14a1f13e510c5fa56534965a368a680444abbce91e25b1c`;
  the payload SHA-256 is
  `138b5e21518632dd8de3f420068bce0dc0629c1ae2233e7f7f72db73ac6cbecb`.
- The disposable QEMU matrix passes 20/20 checks, with one attempt per boot
  and the completion sentinel present in every log (`matrix-early-summary.log`,
  `matrix-early-job.json` (`89ec0e5b6c33`), and `matrix-early/`). All four flag boot
  comparison families report `DIFF-PASS`. The four regular-boot comparison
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
