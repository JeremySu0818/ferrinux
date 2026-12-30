# `_PDC` vendor and capability obligations

Status: partially addressed; the active `smp` obligation remains **recheck**.

The x86 vendor gate now admits only the pinned Intel and Centaur vendors, and
the capability-bit computation has focused coverage for EST, ACPI, HWP, MWAIT,
and `IDLE_NOMWAIT` inputs.  Workspace job `cbd6db3ee1eb` passed 2,202 tests;
payload matrix job `6688012c89c5` passed 20/20 DIFF-PASS on image
`f49da8262981e856fe223795a65eb4a6114188294b2e8c630760dedb79daa6c1` (one
permitted `flag512` PIT retry).  Evidence is in
`docs/evidence/smp-locking/pdc-vendor-20261230/`.

The following remain open:

1. The `idle=nomwait` early-option path and its effect on idle routine
   selection.  The payload currently passes the default no-override value to
   the capability helper; it does not claim that leg.
2. `acpi_early_processor_set_pdc` namespace walking and the `_OSC`-to-`_PDC`
   fallback across processor/device objects.
3. The complete `boot_cpu_data` feature-word filtering/forced-capability path
   and Xen dom0 `xen_sanitize_proc_cap_bits`; the shared helper currently
   covers the raw CPUID inputs and the default idle policy only.
4. Production outgoing-CPU XArray/SLUB `call_rcu` production and the other
   documented SMP, AML, lifetime, and malformed-input obligations.
