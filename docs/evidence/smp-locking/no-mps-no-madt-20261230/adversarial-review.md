# Adversarial review — empty MPS scan and UP fallback

## Claim and first divergence

The claim is limited to the pinned no-valid-MPS state and its existing ACPI/APIC
and topology consumers.  Upstream `mpparse_find_mptable` returns without setting
`smp_found_config` or `mpf_found`; the pre-fix Rust `f16e_find_mptable` instead
raised `mp-absent`.  The distinguishing input is a missing selected MADT plus a
verified invalid floating pointer at `0xf66c0`.  The first observable divergence
was the Rust model panic before the ACPI/APIC sequence, while the reference
continued to one-CPU virtual-wire-no-configuration shutdown.

## Wrong implementations considered

- **Force UP whenever `mpf_found` is false.**  This would incorrectly discard a
  valid ACPI MADT.  The neighboring no-MPS/valid-MADT control instead retains
  `ACPI: Using ACPI (MADT)`, symmetric I/O, and `3 present CPUs plus 1 hotplug
  CPUs` on both sides; all 17 selected observations match.  A global UP fallback
  is therefore ruled out for this input.
- **Suppress MPS validation or treat every malformed floating pointer as valid.**
  The patch removes only the end-of-scan fixture-shape panic.  It does not alter
  `MpfIntel::parse`, MPC checksum/signature/length checks, or the established
  malformed-MPC error paths.  Those paths remain open for their untested input
  domains; this review does not infer parity from the empty-scan result.
- **Accept only an orderly-shutdown marker.**  The pre-fix log proves that marker
  alone is insufficient: it stops at `mp-absent`.  The candidate comparison checks
  19 ordered MPS/ACPI/APIC/topology observations, and the complete normalized diff
  is retained rather than filtered away.
- **Use an unexercised fixture.**  Both probe runs verify the original `_MP_`
  signature/checksum and the sixteen-byte zero write/readback.  The reference log
  independently shows the missing selected instance and no `found SMP MP-table`
  line.  Removing only an initrd APIC override was rejected because the firmware
  MADT remained and the reference still used four CPUs.

## Evidence and remaining uncertainty

Build `fe3f9a3596b8` produced image `68a6722b…`; workspace `cfaf8137e66a` passed
2,246 tests with zero failures or ignores; matrix `e72d17d3a77a` passed 20/20 with
eight first-try boots.  The injected candidate comparison is `compare.txt`, and
the neighboring control is `control-valid-madt/compare.txt`.  Target Clippy has
the same 34-warning baseline as the prior target log; the host no-std Clippy
attempt and its unwinding error are preserved separately.

The strongest surviving alternative is a different firmware shape with another
MPS/MADT combination.  That domain is not closed by these two controls.  Full C
warning stack/register dumps, the type-2 raw NULL-dereference mismatch, physical
page boundaries and non-Q35 mappings, hot-add/RCU/uevent, MSI/proc verification,
and the other SMP gates remain open.  Full normalized log differences are also
preserved; no byte-exact full-log or complete SMP parity claim is made.
