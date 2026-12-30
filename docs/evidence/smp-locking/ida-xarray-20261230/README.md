# XArray-backed IDA candidate — 2026-12-30

## Scope and source identity

Base HEAD is `a86bebb2b062d6fca766d58018ba0c563c50d043`; the pinned Linux
reference is `d88db0afbbce4f1e9d73fcd16ec4ed872b6a5bc5`.  The candidate adds
`rust/lib/idr`, moves the driver-model IDA behind a compatibility re-export,
and uses real per-HID IDAs for ACPI bus-ID instance allocation.  It also
separates the pinned 8-byte `acpi_bus_id` from the device-name buffer and
preserves full-width `%02x` instance formatting.

This is a partial model, not completion of the SMP obligation.  The bitmap
pool is bounded and the host XArray/RCU environment is serialized.  No
permanent production outgoing-CPU `call_rcu` producer or hotplug acceptance
is claimed.

## Host verification

- `cargo test -p drivers-base --test ida_tests --offline`: 10 passed,
  including value/bitmap/tree boundaries, lowest-free reuse, allocation
  failure preservation, real node callbacks, `INT_MAX`, and the pinned
  first-entry lookup boundary.
- `cargo test -p acpi-parse --test ida --offline`: 3 passed.
- Complete `drivers-base` and `acpi-parse` suites passed.
- `cargo clippy --locked -p idr -p drivers-base -p acpi-parse -p xarray
  --all-targets --offline` completed without new diagnostics.
- The first workspace exercise failed in the existing race-sensitive SLUB
  test `pcs_flush_all_detaches_and_flushes` with `RcuGracePending`.  The
  isolated test and the complete `slub --test flush_tests` target both passed
  on rerun.  The failed log is retained as `workspace.log.gz`.
- The retry workspace exercise passed **2,193 tests**, with zero failures and
  zero ignored cases.  Its raw log is `workspace-retry.log.gz`; its staged
  blob IDs match `staged-inputs.txt` and the current index.  After adding the
  pinned first-entry regression, the final workspace exercise passed **2,194
  tests** with the same zero-failure/zero-ignored result; its raw log is
  `workspace-final.log.gz`.  After initializing the production bitmap pool
  and adding the no-rebuild boot regression, `workspace-final2.log.gz` passed
  **2,195 tests** with the same zero-failure/zero-ignored result.
- A temporary 507-operation pinned-C/Rust differential matched every external
  return value in both debug and release.  `differential.txt` records the seed,
  commands, scope limit, and raw `differential-*.out` streams.  It does not
  establish warning-text fidelity, failure injection, concurrency, or full
  `INT_MAX` coverage.

## Payload and disposable-VM verification

The first payload attempt failed because the new crate lacked `#![no_std]`;
that attempt is not a pass.  After adding the attribute, the build and
`xtask verify` passed.  The build record is `build-record.json`, and the image
SHA-256 is:

```
8d9d3b809eff4f4a1ee3d38ae8c54ffb6fe69a7d888568e39ba6cbe45758cccb
```

Matrix job `c6fcc3570d16` exited 0 with **20/20 DIFF-PASS**.  All eight boots
completed on attempt 1, reached `FERRINUX-INIT: done, requesting orderly
shutdown`, and reported no W+X pages.  Every metadata file names the image
hash above.  The complete raw matrix output, comparisons, attempts, and
metadata are preserved in `matrix-logs.tar.gz`; the launcher output and job
receipt are `matrix-driver.log` and `matrix-job.json`.

After the production bitmap-pool initialization and no-rebuild regression,
the final2 build record is `build-record-final2.json`; `xtask verify` passed on
image `88e80c3e21360cf987e795492f853f01ebcfe75646a989ca02e5c46c9a407314`.
Matrix job `191dc1c9eb21` exited 0 with **20/20 DIFF-PASS**.  `reg256` needed
attempt 2 after the harness's recognized PIT platform flake; every other boot
used attempt 1.  All eight final logs completed and reported no W+X pages.
The complete raw output is in `matrix-logs-final2.tar.gz`; the launcher,
receipt, and review are `matrix-driver-final2.log`, `matrix-job-final2.json`,
and `matrix-review-final2.txt`.

## Pinned differential checks

A temporary export of the pinned userspace radix-tree harness was built
without changing the reference checkout.  Its existing `idr-test` completed
**87,613,861 of 87,613,861 tests passed**.  A focused C probe using the same
ID set produced:

```
find_first_range(1001,2023)=-2
find_first_range(1024,2023)=1054
```

The Rust regression asserts the same two results.  This preserves the
pinned first-nonempty-XArray-index behavior rather than replacing it with an
idealized “scan all later entries” interpretation.  A separate 20,000-step
Rust model comparison over mixed allocate/free/range/find operations passed
against a model of that pinned lookup algorithm; it is host-model evidence,
not a substitute for the production caller.

## Remaining gates

- Establish a real production XArray/SLUB `call_rcu` producer through a live
  caller on the outgoing CPU and verify callback identity migration, reader
  preservation, and failure unwind.  Host IDA callback tests are not payload
  acceptance.
- Replace or explicitly bound the 128-object bitmap pool and prove the full
  `INT_MAX` input domain, including concurrent callers and allocation-failure
  warning fidelity.
- Implement safe per-HID bus-id object removal after `ida_is_empty`; do not
  drop or move live XArray storage while callbacks remain pending.
- The uncompressed layout retains its pre-existing
  `FERRINUX-PANIC-MODEL: f15 tables rsdp-bootparam out of model 0x0` sentinel.
  General AML, scheduler/IRQ interleaving, `maxcpus>4`, registry/descriptor/
  physical-node lifetime, duplicate `-acpitable`, unused initrd
  `acpi_table_initrd_scan`, allocation-warning fidelity, IOAPIC misroute
  statistics, and Intel/Centaur `_PDC` handling remain open.
