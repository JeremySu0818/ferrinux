# Current state

**Incomplete.** Linux v7.3.9 pin `d88db0afbbce4f1e9d73fcd16ec4ed872b6a5bc5`
in `../ferrinux-ref/linux`. **Active ID `smp`** blocks `workers` and stays
**recheck**.

The current XArray-backed IDA unit adds `rust/lib/idr`, real ACPI per-HID
instances, and pinned first-entry/range regressions.  Its final workspace
exercise passed 2,195 tests with no failures or ignored cases, and a 507-step
pinned-C differential matched in debug and release.  The final2 payload
build/verify passed on image
`88e80c3e21360cf987e795492f853f01ebcfe75646a989ca02e5c46c9a407314`; matrix
job `191dc1c9eb21` passed 20/20 (one permitted PIT retry on reg256).  Evidence:
`docs/evidence/smp-locking/ida-xarray-20261230/`.  The bounded bitmap pool,
serialized host model, per-HID object removal, and permanent production
outgoing-CPU `call_rcu` producer remain open.

Prior verified units: `c5375c9a` (initrd ACPI/hot-add; registration does not
online a CPU), `e174e400` (XArray node-free ownership), and `a6d611d8`
(NX/W+X; image `0b92ee2f…`, matrix `dbf0a7aaea47`).  The uncompressed layout
retains `f15 tables rsdp-bootparam`; general AML, scheduler/IRQ, `maxcpus>4`,
lifetime, and duplicate `-acpitable` remain open.  Next: connect a permanent
production XArray/SLUB `call_rcu` producer through a real vmalloc caller.

```sh
python3 tools/tests/context.py smp kernel/rcu/tree.c:4523-4571 rust/kernel/rcu/src/gp.rs:3170-3260 rust/kernel/rcu/tests/offline_tests.rs:62-130
```

Context maintenance isolation and page refresh passed 40 tooling tests.
Jobs: docs/engineering/job-delivery.md.
