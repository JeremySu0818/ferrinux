# Current state

**Incomplete.** Linux v7.3.9 pin `d88db0afbbce4f1e9d73fcd16ec4ed872b6a5bc5`
in `../ferrinux-ref/linux`. **Active ID `smp`** blocks `workers` and stays
**recheck**.

The initrd-scan revision implements copied-blob override/scan transitions,
including consumption before equal/older revision rejection and the
pre-`initmem_init` install position.  Its workspace exercise passed 2,199 tests
with no failures or ignored cases; fresh standard/equal-revision pinned
differentials match the ACPI windows.  Payload build/verify passed on image
`a107e84518e86dcb6014739a19f507e109155476ccc0deb0154f54e8631f1143`.
Matrix `18405dbe2813` failed 18/20 on a truncated flag-2048 capture; two
independent retries passed the affected checks.  Fresh full matrix
`29f182ec8959` passed 20/20 on the same image, with the permitted `reg256`
PIT retry preserved.  Evidence: `docs/evidence/smp-locking/initrd-scan-20261230/final/`,
`matrix-consumed-retry/`, the failed-matrix archive, and `workspace-consumed*`
records; the pre-fix counterexample is kept.

Open: bounded IDA pool, serialized host model, per-HID removal, malformed
copied-blob parity, production outgoing-CPU `call_rcu`, uncompressed sentinel,
general AML, scheduler/IRQ, `maxcpus>4`, duplicate-MADT/`acpi_apic_instance`,
lifetime, and duplicate `-acpitable`.
Prior units: `8795dbdf` (IDA), `c5375c9a` (hot-add), `e174e400` (XArray
ownership), `a6d611d8` (NX/W+X).  Next: find a real pinned secondary-CPU
allocation caller; never substitute a synthetic producer.

```sh
python3 tools/tests/context.py smp kernel/rcu/tree.c:4523-4571 rust/kernel/rcu/src/gp.rs:3170-3260 rust/kernel/rcu/tests/offline_tests.rs:62-130
```

Jobs: docs/engineering/job-delivery.md.
