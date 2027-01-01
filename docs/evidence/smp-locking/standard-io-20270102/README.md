# Standard PC I/O resource producers — 2027-01-02

Pin `d88db0afbbce4f1e9d73fcd16ec4ed872b6a5bc5`; `smp` remains **recheck**.
This unit addresses the previously unmodeled legacy ISA resources in the live
resource tree; it does not close NPROC geometry, full SMP/RCU/scheduler, or the
rewrite.

## Pinned operation and ordering

`arch/x86/kernel/setup.c:633-664` defines ten static `standard_io_resources`
entries and `reserve_standard_io_resources` requests each with
`IORESOURCE_BUSY | IORESOURCE_IO`. `setup_arch` calls the producer at
`setup.c:1259`, after `e820__reserve_resources` (including its firmware-map
leg) and `e820__register_nosave_regions`, and before `e820__setup_pci_gap` at
`:1261`. The C caller ignores each `request_resource` return value.

The Rust producer is `resource::standard_io::reserve_standard_io_resources`.
It uses caller-owned external `ResourceRec` storage, initializes all records
before the first request, preserves exact names/ranges/flags, and returns each
request result for live validation. Attachment/geometry failures remain
fail-loud model errors; request conflicts are not hidden or turned into a new
producer error. The payload calls it between the existing nosave and PCI-gap
operations in `f16d1_nosave_and_pci_gap`.

## Verification so far

- `census-resource-debug.log` and `census-resource-release.log`: complete
  resource crate targets, 65 passed, 0 failed, 0 ignored in each profile. The
  added regression covers exact records, PCI-window re-homing with more than
  eight children, RTC/serial insertion order, conflict preservation,
  attachment failure, and external base arithmetic.
- Workspace debug `12404086b936` and release `c1369fe78104` each passed 2770
  tests with zero failures; `census-workspace-compare.txt` records identical
  normalized target/result sets.
- Census build `16dbff6abbc9` and verification `560dabc7f96f` passed on
  immutable image `a2bdbd6f6b0d2c23e717f0faaad8e5e281f48804148d68d92250fa2149eb2397`.
- Focused boot `0ac216835baf` reached one completion marker with no panic
  sentinel; `census-focused/compare.txt` is DIFF-PASS for conditions, E820,
  and the baseline protocol subset.
- Full matrix `96905853bcbb` finished 19/20: all comparisons passed except
  `reg256`, which timed out with firmware-only output. The complete failed
  matrix is in `census-matrix-failed/`. An isolated monitor-enabled `reg256`
  control passed with DIFF-PASS in `reg256-monitor/`. Five uninstrumented
  repeats produced four full streams and one completion-bearing but truncated
  middle stream; all raw logs and the early-subset comparisons are retained in
  `reg256-repeat/`, so this is not a clean full-boot pass. Earlier matrix
  `fa1a0b0e83fc` finished 0/20 with firmware-only logs in `matrix-failed/`.
  Clean matrix `380f1d6fa6d3` passed 20/20 with all boots on attempt 1;
  `matrix-clean/audit.txt` records complete logs, byte-identical originals,
  comparison replays, and matching source/workspace snapshots.
- Resource Clippy passes. Payload Clippy retains the known no-std unwinding
  error in `census-payload-clippy.log`; changed resource files pass rustfmt
  with edition 2021. The payload has the same five pre-existing rustfmt hunks
  as HEAD, with no new formatting hunks in this repair.
- NPROC geometry, full SMP/RCU/scheduler behavior, registry destruction/
  capacity, unsupported per-CPU paths, remaining legacy IO work, and the
  payload's known no-std Clippy error remain open.

## Remaining audit edge

The reentrancy helper at `main.rs:23300` still uses eight-entry snapshots for
its selected window. The pinned Q35 ACPI path selects the memory window, and
the disabled fallback does not re-home the standard records into that fallback;
however, the fallback's device-only child count was not independently bounded
in this audit. Keep a future unbounded reentrancy census open for that broader
configuration; no disabled-ACPI closure is claimed here.
