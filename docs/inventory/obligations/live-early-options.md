# Early-option integration obligations

Status: partially addressed; the active `smp` obligation remains **recheck**.

`NextArg::find_param` and the shared early-parameter helper now cover quoted
values, hyphen/underscore names, first-match behavior, and bare `--` handling.
The `iommu` and `swiotlb` handlers run in the ordered early pass rather than
being parsed again in the later detection era.  The independent C oracle and
11 final early-option controls pass on image `dab1dd5b…`; workspace job
`01bf1b942b12` passed 2,211 tests and matrix job `dc1542a63b89` passed 20/20.

The following remain open:

1. The B-39-1 iommu-option gate remains intentionally out of model; the
   `forcesac` controls are not acceptance passes.
2. Actual `select_idle_routine`, `mwait_idle`/`default_idle`, and scheduler use
   of `cpu_idle_force_poll`.
3. Additional early-option consumers and full command-line integration, full
   `boot_cpu_data` feature filtering/forced capabilities, and Xen dom0
   `xen_sanitize_proc_cap_bits`.
4. The missing-selected-MADT UP/MPS fallback, production outgoing-CPU
   XArray/SLUB `call_rcu` production, and the other documented SMP/AML/lifetime
   obligations.

Evidence: `docs/evidence/smp-locking/early-options-20261230/`.
