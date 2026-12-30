# MPS parser and missing-MADT obligations

Status: partially addressed; the active `smp` obligation remains **recheck**.

The `rust/arch/x86/kernel/mpparse` crate provides the pinned 16-byte
floating-pointer parser and an allocation-free MPC header/entry model.  The
live `f16e_smp_scan_config` caller uses the floating-pointer parser, preserving
the scan's signature/length/checksum/specification order and reservation
behavior.  The early `f16e_parse_early_smp_config` caller now uses the MPC
header parser at `setup.c:1199`; its normal and missing-instance controls and
header differential are in `docs/evidence/smp-locking/mps-early-20261230/`.
Committed `f6a58168` also clears MPS on a missing selected MADT, reuses
early boot-APIC registration, selects one-CPU UP topology, performs the IRQ2
cascade request, and implements PIC SCI/GSI registration, PIC resource and
legacy-IRQ paths, live `_PIC`/`_PRT` evaluation, and dynamic IRQ/MSI
allocation.  The missing-instance and normal controls reach orderly shutdown;
the missing control now has one-CPU UP topology and the reference link/ATA
IRQ values, but full repeated LAPIC/topology warning stack traces and full log
parity remain open.  Workspace `workspace-final2-20261230.log.gz` passed 2,228 tests, and
final build job `c316a2aff578` verified image `abd8dcaf…`.  Final3 matrix job
`661839538a6a` passed 20/20 on that image with complete raw logs; its evidence
is in `final3-matrix/`.  The truncated final2 capture and successful diagnostic
are preserved separately.  The earlier normal matrix `6233e905e08c` is pre-fix
evidence in `pinned-matrix/`.  Invalid QEMU 11.2
attempt `6b5507f1b41e` is preserved separately and is not a result.
Earlier parser/early/late evidence remains under
`docs/evidence/smp-locking/mps-parser-20261230/`,
`docs/evidence/smp-locking/mps-early-20261230/`, and
`docs/evidence/smp-locking/mps-late-20261230/`; current evidence is in
`docs/evidence/smp-locking/mps-pic-20261230/`.

The late-MPC candidate in
`docs/evidence/smp-locking/late-mpc-20261230/` connects valid entries through
the real late caller and handles the no-IO-APIC ACPI-LAPIC/MPS path, including
live MPS IRQ/PnP/request state.  Build job `0423bd060dbc` verified image
`e147c9e11605d746ee2d8420c29f5a04aaf55627e6db8cf46709b55a693364ac`;
workspace job `2c0138d6fc7c` passed 2,232 tests, and normal matrix job
`f6a86c918480` passed 20/20 on the first attempt for all eight boots.  The
all-enabled and disabled-CPU controls reach orderly shutdown; the disabled
control still lacks the reference hot-add event.  This is partial evidence,
not a fallback-completion claim.

The repeated-warning implementation in
`docs/evidence/smp-locking/repeated-warnings-20261230/` adds independent
`WARN_ON_ONCE` call-site state and the real second LAPIC/boot-APIC registration
after the missing-MADT MPS disable.  Final workspace job `ba4307754bca` passed
2,234 tests; image `7044a554…` passed verification; matrix job `5690d58c78d0`
passed 20/20 on all eight boots.  The missing control emits one stable warning
identity at each site and shuts down; the valid control emits none.  Full C
warning stack/register dumps remain open, so this is not full log or fallback
parity.

The late-MPC unknown-entry dump implementation in
`docs/evidence/smp-locking/mpc-unknown-20261230/` formats the validated full
table with the pinned hex/ASCII layout and `(____ptrval____)` prefix.  Final
workspace job `f24adde8b1b9` passed 2,236 tests; image `f64f3108…` passed
verification; matrix job `8ae9866bc59f` passed 20/20 on all eight boots.  The
four-vCPU reference and Rust probes emit the same 13 rows and reach orderly
shutdown.  This closes the tested unknown-entry dump path only; malformed MPC
handling and full warning stack/register dumps remain open.

The default-MPS and no-explicit-IRQ implementation in
`docs/evidence/smp-locking/mpc-default-20261230/` derives CPU, bus, IO-APIC,
IRQ, ELCR, and SCI state through the live callers.  Final build job
`02bc7131d53f` verified image `36b3bdf0…`; `workspace9.log.gz` passed 2,242
tests.  Final matrix job `b0ce23ba22df` passed 20/20 on all eight boots.  Type-1/
3/4/5/6/7, no-IRQ, and normal controls match the reference sequences and reach
orderly shutdown.  Type 2 remains an observed reference/Rust mismatch;
malformed MPC extents, other configurations, and the remaining SMP gates stay
open.

The short declared MPC extent unit in
`docs/evidence/smp-locking/mpc-short-20261230/` adds `MpcTable::parse_mapped`
for declarations shorter than the 44-byte fixed header.  It preserves the
declared checksum/entry extent while requiring initialized header bytes, and
both live early/late callers use it.  The zero-IO-APIC timer/vector path also
follows the pinned early return.  Build job `8c8c8899cc81` verified image
`12c7a6de…`; fresh workspace job `043a30a964dd` passed 2,244 tests, the short
and normal probes shut down, and matrix job `a74111bb86d9` passed 20/20.  This
closes only the tested 40-byte declaration case, not general malformed-MPC
parity.

The type-2 IRQ cfg investigation in `docs/evidence/smp-locking/type2-cfg-20261230/`
traces the pinned missing vector-parent state and reads the live cfg vector in
the Rust timer path.  Final build `db7dea67c99a` produced image `abc3e4a8…`;
workspace `1a852f258300` passed 2,244 tests, the normal control shut down, and
matrix `3015029dbb86` passed 20/20.  The candidate now fails explicitly on
missing cfg, but the pinned reference still has its raw NULL dereference, so
the external type-2 mismatch remains open.

The mapped final-entry MPC unit in `docs/evidence/smp-locking/mpc-extents-20261230/`
uses a side-effect-free strict preflight before a bounded C-mapped fallback for
truncated known entries.  Final build `ef2e4b44cfd3` produced image `2aa7e4f9…`;
workspace `35d5fddea457` passed 2,246 tests, matrix `56ce9e17e48c` passed 20/20,
and the 40-byte, 43/44/45/46/64/65-byte and normal controls match the reference.
Physical page-boundary and non-Q35 mapping cases remain open.

The UP fallback unit in `docs/evidence/smp-locking/mpc-up-fallback-20261230/`
derives clamped counts and live domain widths, distinguishes the two
virtual-wire modes, clears `nr_ioapics` on disable, and returns the UP topology
before the MADT census.  Final build `03a65c594987` produced image `0859c920…`;
workspace `010b148fb813` passed 2,246 tests, matrix `98fb5105c19c` passed 20/20,
and all four header-fault comparisons plus the normal control match.  Missing-MADT
completeness, physical-map cases, and the type-2 raw mismatch remain open.

The no-MPS/no-selected-MADT unit in `docs/evidence/smp-locking/no-mps-no-madt-20261230/`
removes the invalid empty-scan `mp-absent` failure and preserves the pinned false
state for later ACPI/APIC callers.  Build `fe3f9a3596b8` produced image `68a6722b…`;
workspace `cfaf8137e66a` passed 2,246 tests, matrix `e72d17d3a77a` passed 20/20,
and the injected comparison matches 19 key observations.  A no-MPS/valid-MADT
control also matches 17 observations and retains ACPI SMP (`3 present + 1
hotplug`).  Full warning traces, other missing-MADT/MPS combinations, physical-map
cases, and the remaining SMP gates stay open.

The following remain open:

1. Complete the late MPC state machine beyond the verified valid-entry,
   final-unknown-entry dump, and tested default/no-IRQ paths: failure cleanup
   at `setup.c:1241-1242` and the remaining configurations.  Processor
   registration, bus, IO-APIC/IRQ ownership, and the no-IO-APIC MPS path are
   implemented for the tested Q35 inputs; the early header caller, late MPS
   disable, early boot-APIC registration, UP topology, and IRQ2 cascade remain
   partial for the other configurations.
2. Complete the full warning stack/register-dump behavior and the remaining
   missing-selected-MADT/MPS combinations, MSI, and proc/sysfs verification.
   The two-MADT `acpi_apic_instance=3` counterexample now reaches one-CPU UP/PIC
   boot with one stable warning identity at each repeated registration site;
   the valid control emits no warnings.  Full C stack/register details,
   interrupt-table parity, and remaining lifetime gates are not closed; a
   one-CPU shortcut or stable warning line is not parity.  The link descriptor
   flag decoding, nonzero `_PRT` SourceIndex handling, persistent penalty
   state, diagnostic ordering, and runtime named-integer writes are implemented
   and host-tested; their replacement full payload matrix passed with complete
   raw logs.
3. Resolve the default type-2 mismatch (the pinned `setup_IO_APIC` NULL
   dereference versus Rust `timer-no-cfg`) and differential-test malformed MPC
   extents and unknown entries beyond the verified final-entry and offset-88
   mid-table cases.  The restored image `2a554534…` probe reconfirmed that
   boundary; its type-1 control matches `..TIMER` and orderly shutdown.  Types
   3-7 also match on the restored image, including type 5's ELCR fallback pair.
   Evidence: `docs/evidence/smp-locking/type2-cfg-20261230/restored/` and
   `docs/evidence/smp-locking/type2-cfg-20261230/restored/types-3-7/`.  Continue
   with the 40-byte short-header, 43/44/45/46/64/65-byte, and four header-fault cases.
   Missing-MADT completeness and non-Q35/other physical mapping cases remain
   open; the Q35 page-boundary relocation is verified in
   `docs/evidence/smp-locking/mpc-extents-20261230/page-boundary/`.  The current bounded errors are deliberate safe-boundary
   behavior, not a claim of C out-of-bounds/read/dump parity or reproduction of
   the reference's raw NULL dereference.
4. Establish a real production outgoing-CPU XArray/SLUB `call_rcu` producer;
   no synthetic callback or host-only probe closes that gate.

The normal payload matrix does not exercise items 1–4.
