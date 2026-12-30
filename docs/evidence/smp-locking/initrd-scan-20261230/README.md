# Initrd ACPI table-install scan — 2026-12-30

## Scope and source identity

Base HEAD is `24e2517df611d70902eca7a8f89dcb80fb37fc56`; the pinned Linux
reference is `d88db0afbbce4f1e9d73fcd16ec4ed872b6a5bc5`.

The candidate implements the pinned copied-initrd override and scan path.  It
walks the stable blob in archive order, excludes RSDT/XSDT, preserves original
indices and consumed bits, prints `Table Upgrade: install`, and installs through
a physical-only installer without a second override lookup.  The override
selector also consumes a matching bit before rejecting an equal or older
revision, and the scan runs from `early_acpi_boot_init` before `initmem_init`.

The earlier candidate in this directory (image `be897b113421…`, matrix job
`fce1042b19f7`) is superseded by the revised snapshot below.  Its raw matrix is
retained in `matrix/`; it is not evidence for the revised image.

## Host verification

- `cargo test -p acpi-parse --test initrd_scan --offline`: 3 passed, covering
  root exclusion, original indices, short trailing fragments, invalid lengths,
  identity controls, and consumed-bit revision decisions.
- `cargo test -p acpi-acpica --test tbtables_cells --offline`: 16 passed,
  including physical installation without an override lookup and the exact
  install diagnostic.
- Complete `acpi-parse` and `acpi-acpica` suites passed in debug and release.
- Host-crate Clippy and target `kernel-x86-64` Clippy completed; existing
  payload warnings remain.  Focused rustfmt checks on `main.rs`, `tables.rs`,
  `initrd_scan.rs`, and `tbtables.rs` passed.  Crate-wide format checks retain
  pre-existing formatting debt, including the two old `tbtables_cells.rs`
  hunks; no unrelated reformatting was done.
- `python3 tools/tests/context.py --exercise
  docs/evidence/smp-locking/initrd-scan-20261230/workspace-consumed.log.gz`:
  **2,199 passed**, zero failures and zero ignored cases across 373 result
  lines.  The five revised staged Rust/tool/test entries match
  `workspace-consumed-inputs.txt`; the job receipt and driver log are retained
  beside the raw log.

## Pre-fix counterexample

A disposable archive with an equal-OEM-revision `FACP_OLD` before the newer
FACP override exposed two mismatches in the earlier candidate: Rust installed
`FACP_OLD` again and emitted the SSDT install after NUMA/NODE_DATA.  The pinned
kernel consumed the equal-revision table without installing it and emitted the
SSDT install before NUMA.  The raw pre-fix logs, archive, and unified diff are
`final/revision-before-*` and `final/revision-before-compare.txt`.

An initial archive accidentally used a halt-only init; both kernels timed out
after `HALT-INIT: ready`.  That tooling error, the missing-metadata checker
invocation, and the custom three-CPU RCU-checker exception are documented in
`final/tooling-errors.md`; none is counted as a kernel pass or failure.

## Final disposable-VM differentials

`final/initrd-scan-standard.cpio` contains the standard shutdown init plus
APIC, FACP, and an additional valid empty SSDT override.
`final/initrd-scan-revision.cpio` adds the equal-revision `FACP_OLD` case.
Both pinned and revised Rust kernels were run with 2048 MiB and four requested
CPUs; the APIC override leaves three online CPUs in this fixture.  All four
boots exited 0 through `isa-debug-exit` (`qemu_exit=99`), reached
`FERRINUX-INIT: done, requesting orderly shutdown`, and reported no W+X pages.

For each archive, `compare.txt` equivalents (`standard-compare.txt` and
`revision-compare.txt`), meminfo, zonemap, and cmdline/logbuf checks are
DIFF-PASS.  The normalized ACPI windows are also byte-identical: 48 lines for
the standard fixture and 49 for the revision fixture.  Both emit only:

```
ACPI: Table Upgrade: install [SSDT-BOCHS -BXPC    ]
```

The revision fixture emits no `Table Upgrade: install [FACP-…]` line, and the
install precedes `No NUMA configuration found` and `NODE_DATA(0)`.  Raw logs,
metadata, reports, and both archives are under `final/`;
`standard-acpi-window.txt` and `revision-acpi-window.txt` record the exact
window comparison.  The custom RCU checker exceptions are retained separately
and are not acceptance evidence; the normal four-CPU matrix below is the
applicable RCU-window gate.

The clean payload build record is `final/build-record.json`; `xtask verify`
passed on image
`a107e84518e86dcb6014739a19f507e109155476ccc0deb0154f54e8631f1143`.
`final/image.sha256` and `final/inputs.txt` retain the artifact and input
identities.

## Normal payload matrix

Normal matrix job `18405dbe2813` failed 18/20 because the flag-2048 serial
capture was truncated; its raw attempts, comparisons, receipt, and input IDs
are preserved in `matrix-failed-consumed/`.  Two independent flag-2048 boots
with the identical image and command line produced complete 389-line logs and
passed meminfo, RCU-window, zonemap, and cmdline checks; see `final/retry/`.
Those retries do not convert the failed job into a pass.

Fresh full matrix job `29f182ec8959` passed with exit 0: **20/20 DIFF-PASS**
on image `a107e84518e86dcb6014739a19f507e109155476ccc0deb0154f54e8631f1143`.
All eight boots completed with `qemu_exit=99`, no panic/model sentinel, and no
W+X pages.  `reg256` required the permitted second PIT attempt; every other
boot completed on attempt 1.  The raw matrix, archive, receipt, input IDs, and
audit are in `matrix-consumed-retry/` and `matrix-consumed-retry-audit.txt`.
The failed `18405dbe2813` capture and independent retries above remain
history, as does the superseded `be897b113421…` matrix.

## Remaining gates

The production outgoing-CPU XArray/SLUB `call_rcu` producer remains
unimplemented.  The caller audit found no live secondary-CPU producer: ACPI
per-HID allocation stays below the XArray node boundary, vmalloc only
initializes its queues, and SLUB offline cleanup has no vmalloc-backed
producer.  No synthetic callback or host-only probe is accepted as closure.
The bounded IDA bitmap pool, serialized host model, per-HID bus-id removal,
full `INT_MAX` allocation domain, malformed copied-blob parity, uncompressed
layout sentinel, general AML, scheduler/IRQ interleaving, `maxcpus>4`,
registry/descriptor/physical-node lifetime, duplicate-MADT/`acpi_apic_instance`
and missing-selected-MADT fallback, duplicate `-acpitable`,
allocation-warning fidelity, IOAPIC misroute statistics, and Intel/Centaur
`_PDC` handling also remain open.  `smp` stays `recheck`.
