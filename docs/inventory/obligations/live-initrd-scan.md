# Initrd ACPI table-install scan obligations

Status: partially addressed; the active `smp` obligation remains **recheck**.

The copied-initrd path now mirrors the pinned override/scan transitions:
`acpi_table_initrd_override` consumes a matching bit before rejecting an
equal or older revision, and `acpi_table_initrd_scan` walks the stable blob
in archive order, excludes RSDT/XSDT and consumed entries, prints the install
diagnostic, and installs through the physical-only path before `initmem_init`.
The pre-fix counterexample and the final standard/equal-revision
differentials are preserved in
`docs/evidence/smp-locking/initrd-scan-20261230/final/`.

The following remain open and must not be inferred from that result:

1. A permanent production outgoing-CPU XArray/SLUB `call_rcu` producer and
   its migration through a real ACPI offline caller.  The disposable probe,
   host model, and normal boot matrix are not production RCU acceptance.
2. The bounded IDA bitmap pool, serialized host model, full `INT_MAX`
   allocation domain, caller synchronization, and per-HID bus-id removal;
   see [live-ida-xarray.md](live-ida-xarray.md).
3. Malformed copied-blob parity remains partially open. Valid `070702`
   archives and regular-file checksum mismatches are covered on image
   `45b6aef7…`: valid archives boot normally, and a bad checksum logs
   `Initramfs unpacking failed: bad data checksum` before orderly init
   shutdown on both sides. Workspace job `4d1daaf217d0` passed 2,486 tests,
   and final Q35 matrix job `e28df750230b` passed 20/20 with no retries.
   The bounded malformed-boundary follow-up on image `2ec22ef8…` adds clean
   EOF, all-header validation, raw/gzip boundary errors, unterminated names,
   and broken-padding diagnostics. Twenty selected raw/gzip cases match;
   workspace job `b046b2a6a528` passed 2,493 and final Q35 matrix job
   `8138ee8c5158` passed 20/20 with no retries. The trailer follow-up on image
   `316be2bc…` resumes after `TRAILER!!!`, covering raw/gzip trailing errors
   and concatenated-init consumption; workspace job `dbe6177ad153` passed 2,495
   and Q35 matrix job `6882cacb36b3` passed 20/20 with no retries. The
   duplicate-name follow-up on image `7d9e3fb3…` replaces same-name `nlink == 1`
   regular entries and handles non-regular removal/re-creation; raw and gzip
   duplicate-init probes match. Workspace job `b0f3828b6e6d` passed 2,496 and
   Q35 matrix job `2ab25c135fea` passed 20/20 with no retries. The gzip-error
   follow-up on image `969eb871…` preserves partial output and pinned inner
   diagnostics; the truncated stream matches full init/shutdown and the other
   malformed-gzip diagnostics match. Workspace job `15c409668482` passed 2,498
   and Q35 matrix job `619c13ac267e` passed 20/20 with no retries. Evidence:
   `docs/evidence/smp-locking/firmware-crc-20261231/`,
   `docs/evidence/smp-locking/initramfs-malformed-20261231/final/`,
   `docs/evidence/smp-locking/initramfs-trailing-20261231/`,
   `docs/evidence/smp-locking/initramfs-duplicate-20261231/`, and
   `docs/evidence/smp-locking/initramfs-gzip-errors-20261231/clean/`.
   Bounded regular-file hardlink identity, current-inode relations and
   `nlink > 1` content sharing are implemented through archive-history lookup
   and firmware consumers. The init task provides bounded `stat`/`open`/`read`/`write`
   for retained regular files with coordinated descriptors and mutable extents.
   On image `939407ae…`, hardlink and file-plus-socket controls match and live
   ctime matches with timing tolerance. Final image `2e7d3817…` additionally
   passes seven clean-EOF header/name/body differentials, including zero-filled
   unread bodies and allocated block counts, plus write/mode-3, hardlink, and
   deterministic full-stat regressions (workspace-final 2530, build
   `76ee13ed6c42`, Q35 `4186443e1cf4` 20/20). Full `struct stat` metadata,
   general path resolution, non-regular VFS lifecycle, links outside the retained
   table, general sparse allocation, and full rootfs/general parity remain open.
   Other compression/concatenated streams and full no-init/root mount/panic-log
   parity also remain open; bounded exec fallback and registry root lookup are
   verified on image `a4be4d86…`. Immutable direct-parse unread tails are an
   explicit bounded-model gap.
   See the final READMEs for raw traces.
4. The uncompressed-layout `f15 tables rsdp-bootparam` sentinel, general
   AML, scheduler/IRQ interleaving, `maxcpus>4`, registry/descriptor/
   physical-node lifetime, duplicate `-acpitable`, allocation-warning
   fidelity, IOAPIC misroute statistics, and Intel/Centaur `_PDC` handling.
5. Missing-selected-MADT fallback: early `acpi_apic_instance` parsing,
   instance-aware lookup, and `check_multiple_madt` warnings are implemented
   for present tables.  The early MPS header caller matches the reference
   header differential.  The repeated-registration unit now emits one stable
   warning identity at each repeated LAPIC/boot-APIC site and reaches orderly
   shutdown in the two-MADT `acpi_apic_instance=3` fixture; the valid control
   emits no warnings.  Full C warning stack/register dumps, complete UP/PIC
   routing, the type-2 mismatch and malformed MPC behavior beyond the verified
   final-entry/default/no-IRQ cases,
   and other parity gates remain open, so this is not a topology-only or
   full-fallback completion claim.
   Current reference and candidate logs are preserved in
   `docs/evidence/smp-locking/duplicate-madt-20261230/missing-current-*`,
   `docs/evidence/smp-locking/mps-early-20261230/`,
   `docs/evidence/smp-locking/mps-late-20261230/`, and
   `docs/evidence/smp-locking/repeated-warnings-20261230/`.  The shared MPS
   parsing primitives are recorded separately in
   [live-mpparse.md](live-mpparse.md); their presence does not close this
   fallback or the malformed-MPC parity gap.

6. Non-Q35 initial descriptor and device-probe paths.  The firmware-derived
   descriptor check accepts the six-table `pc` shape and its MPS/APIC prefix
   matches 18 observations.  The no-MCFG candidate now emits the direct type-1
   line and no ECAM records, but the later ACPI `enable-fail` remains; full
   non-Q35 parity and the ACPI-disabled lineage are not claimed.  Evidence:
   `docs/evidence/smp-locking/firmware-desc-pc-20261230/no-mcfg/` and
   `docs/evidence/smp-locking/firmware-desc-pc-20261230/pc-probe/`.

7. Initial processor-scan hot-add completion.  The new namespace caller attaches
   offline-capable CPU3 through the real mapping/registration/binding path;
   disabled and all-enabled controls match 15 and 14 selected observations and
   the Q35 matrix passes 20/20.  Production outgoing-CPU RCU/uevent, full online
   transition, scheduler/IRQ interleaving, and other SMP gates remain open.
   Evidence: `docs/evidence/smp-locking/hotadd-scan-20261230/`.

8. Offline cleanup logging and early notification state.  The current candidate
   models the `SYSTEM_RUNNING` predicate and matches the running remove/reinsert
   differential, including masks, QMP events, hot-add, and offline messages;
   its workspace and Q35 matrix pass.  In the early mask probe the reference
   retains CPU1 while Rust removes it and reaches an ACPI model panic; early
   removal admission, the complete system-state enum, production outgoing-CPU
   RCU/uevent, and other hotplug gates remain open.
   Evidence: `docs/evidence/smp-locking/offline-log-20261230/`.

Fresh full matrix job `29f182ec8959` passed 20/20 DIFF-PASS on image
`a107e845…`; its raw evidence is in `matrix-consumed-retry/`.  It does not
close any of the items above.
