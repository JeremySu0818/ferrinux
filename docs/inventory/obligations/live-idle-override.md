# Idle boot-override obligations

Status: partially addressed; the active `smp` obligation remains **recheck**.

The shared `kernel-idle` crate implements the pinned numeric override values,
exact `idle=poll`/`halt`/`nomwait` parsing, ordered early-option effects, and
the `cpu_idle_force_poll` counter.  The payload uses that state for `_PDC`
capability bits, and the `_CST` model now uses `IDLE_NOMWAIT=2` rather than
confusing it with `IDLE_POLL=3`.

Verified evidence is in `docs/evidence/smp-locking/idle-override-20261230/`:
the pre-fix `(FFH, HLT)` counterexample, focused host regressions, six pinned
reference/candidate early-diagnostic differentials, and the workspace/release
records.  Payload matrix job `4706c947725f` passes 20/20 DIFF-PASS on image
`5dc8322dec602633292b8709c4fa9539c5d957ecfccb18dda44d1399b901a9d8` (one
permitted `reg512` PIT retry).

The following remain open:

1. `select_idle_routine`, `mwait_idle`, `default_idle`, and the actual scheduler
   use of `cpu_idle_force_poll`; parsing and state do not claim idle execution.
2. Full `boot_cpu_data` feature filtering/forced capabilities and Xen dom0
   `xen_sanitize_proc_cap_bits`.
3. The missing-selected-MADT UP/MPS fallback, production outgoing-CPU
   XArray/SLUB `call_rcu` production, and the other documented SMP/AML/lifetime
   obligations.
4. Additional early-option consumers and complete command-line integration
   remain open.  The shared helper now covers `iommu`, `swiotlb`, `netconsole`,
   `idle`, and `acpi_apic_instance`; see `live-early-options.md` for the scoped
   evidence and the intentional B-39-1 iommu gate.
