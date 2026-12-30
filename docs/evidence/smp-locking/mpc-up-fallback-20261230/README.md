# UP fallback after malformed MPC headers — 2026-12-30

Status: candidate differential verification complete; local commit pending.
No full UP/SMP parity claim.

Bad checksum, bad specification, null LAPIC, and bad signature probes all reach
the pinned `smp_check_mpc` error and disable SMP.  The reference then continues
with one present CPU and PIC routing.  The pre-fix Rust payload reaches the same
error and one-CPU topology print, but stops at `f16d3-endstate` instead of
continuing.

The pinned `topology_init_possible_cpus` clamps `assigned`/`disabled` after
`restrict_to_up()` and computes package/core widths from the possible-CPU APIC
maps; it does not require those widths to equal `allowed`.  The Rust endstate
check incorrectly compared both values with the original four-CPU shape and
raw pre-clamp totals.  The candidate derives clamped counts and live domain
widths instead, while retaining the actual `nr_cpu_ids`, `total_cpus`, possible,
and present mask checks.

`checksum/`, `spec/`, `null/`, and `signature/` preserve the reference and
pre-fix Rust logs, metadata, and table images.  `tools/` contains the temporary
fault-injection drivers.  The candidate also distinguishes `APIC_VIRTUAL_WIRE` from
`APIC_VIRTUAL_WIRE_NO_CONFIG`, clears `nr_ioapics` when IO-APIC support is
disabled, and returns the clamped UP topology before the MADT census.  Final
build job `03a65c594987` produced image
`0859c9208a77e853ca8d54fd631fda424cbe573bde464a1217ba49afbc218f81` and passed
`xtask verify`.  All four fault comparisons report `SEQUENCE_MATCH True`, and
the normal control shuts down.  Fresh workspace job `010b148fb813` passed 2,246 tests and matrix job
`98fb5105c19c` passed 20/20.  The four fault comparisons and normal control are
preserved in `compare-*.txt` and `normal-control2/`.  Local commit is pending.
The type-2 raw NULL-dereference mismatch, missing-MADT/UP fallback completeness,
physical-map cases, and other SMP gates remain separate and open.
