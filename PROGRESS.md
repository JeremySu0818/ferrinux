# Current state

**Incomplete.** Linux v7.3.9 pin `d88db0afbbce4f1e9d73fcd16ec4ed872b6a5bc5`
in `../ferrinux-ref/linux`. **Active ID `smp`** blocks `workers` and stays
**recheck**.

Local commit `0e9ba1d0` completed the initrd scan: 2,199 workspace tests,
standard/equal-revision pinned differentials, image `a107e845…`, and matrix
`29f182ec8959` 20/20 (permitted `reg256` PIT retry).  The failed `18405dbe2813`
capture and two independent retries are preserved.

Local commit `da7797b3` adds strict early parsing, instance-aware lookup,
and the post-scan duplicate probe.  It passed 2,201 workspace tests and matrix
`92a69727d62d` 20/20 on image `cd93a5b3…`.  The missing-selected-MADT UP/MPS
fallback remains open.  Evidence: `docs/evidence/smp-locking/duplicate-madt-20261230/`
and `docs/evidence/smp-locking/initrd-scan-20261230/`.

The `_PDC` fix corrects Intel/Centaur gating and raw capability bits.  Workspace
`cbd6db3ee1eb` passed 2,202 tests; matrix `6688012c89c5` passed 20/20 on image
`f49da826…` (one `flag512` PIT retry).  Idle/namespace/full-feature/Xen and
missing-MADT/RCU gates remain open.  Evidence:
`docs/evidence/smp-locking/pdc-vendor-20261230/`.

Open: bounded IDA pool/model/domain, per-HID lifetime, malformed copied-blob
parity, production outgoing-CPU `call_rcu`, uncompressed sentinel, general AML,
scheduler/IRQ, `maxcpus>4`, missing-selected-MADT fallback, lifetime, and
duplicate `-acpitable`.  Prior units: `8795dbdf`, `c5375c9a`, `e174e400`,
`a6d611d8`.  Next: implement the missing-selected-MADT fallback or establish a
real secondary-CPU allocation caller; never substitute a synthetic producer.

```sh
python3 tools/tests/context.py smp kernel/rcu/tree.c:4523-4571 rust/kernel/rcu/src/gp.rs:3170-3260 rust/kernel/rcu/tests/offline_tests.rs:62-130
```

Jobs: docs/engineering/job-delivery.md.
