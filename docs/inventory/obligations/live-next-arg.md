# `next_arg` and early-option obligations

Status: partially addressed; the active `smp` obligation remains **recheck**.

The new `lib/cmdline` crate implements the pinned `next_arg` quote/whitespace
handling and `parameq` dash normalization, and the payload uses it for the
combined `idle=`/`acpi_apic_instance` early pass.  The independent C oracle
matches 18 targeted forms; seven reference/candidate boot differentials and
payload matrix job `39ca5fa002c1` passes 20/20 on image `99f25c63…`.

The following remain open:

1. Other early-option consumers and complete command-line integration; the
   tokenizer does not implement unrelated subsystem handlers.
2. Actual `select_idle_routine`, `mwait_idle`/`default_idle`, and scheduler use
   of `cpu_idle_force_poll`.
3. Full `boot_cpu_data` feature filtering/forced capabilities and Xen dom0
   `xen_sanitize_proc_cap_bits`.
4. The missing-selected-MADT UP/MPS fallback, production outgoing-CPU
   XArray/SLUB `call_rcu` production, and the other documented SMP/AML/lifetime
   obligations.

The shared helper also exposes `remaining()` for the pinned after-dashes
second pass.  Its delimiter regression test and the unknown-option producer's
paired probes pass on image `2f1582ce…`; workspace job `9457fe0871c1` passes
2,550 tests and matrix job `af198058f495` passes 20/20.  The bounded initial
argv/envp consumer is verified separately on image `d52fbea4…`; this does not
close the other early consumers or complete initial-stack auxv/stack
randomization.

Evidence: `docs/evidence/smp-locking/next-arg-20261230/`.  The subsequent
shared-helper and early-handler integration is recorded in
`docs/inventory/obligations/live-early-options.md` and
`docs/evidence/smp-locking/early-options-20261230/`.
