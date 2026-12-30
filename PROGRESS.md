# Current state

**Incomplete.** Linux v7.3.9 pin `d88db0afbbce4f1e9d73fcd16ec4ed872b6a5bc5`
in `../ferrinux-ref/linux`. **Active ID `smp`** blocks `workers` and stays
**recheck**.

Verified local units:
- `0e9ba1d0`: initrd scan, 2,199 tests, matrix `29f182ec8959` 20/20 (one
  `reg256` PIT retry); failed `18405dbe2813` and retries are preserved.
- `da7797b3`: duplicate MADT handling, 2,201 tests, matrix `92a69727d62d`
  20/20; the missing-selected-MADT UP/MPS fallback remains open.
- `c8241849`: `_PDC` Intel/Centaur gating and raw capability bits, 2,202 tests,
  matrix `6688012c89c5` 20/20; idle execution, namespace, and feature/Xen gates
  remain open.

Local unit `297d7e69` and the early MPS integration are committed.  The
partial late candidate clears MPS on a missing selected MADT, reuses early
boot-APIC registration, selects one-CPU topology, and performs the IRQ2
cascade request.  Workspace `f7696ca3fac2` passed 2,215 tests, release tests
passed 4, and normal matrix `e3f2b75d2fcc` passed 20/20 on image `0331dff4…`
with all boots on attempt 1.  The normal control passes; the missing-instance
control reaches one CPU but stops at fixed four-CPU geometry/PIC gates.
Evidence: `docs/evidence/smp-locking/mps-late-20261230/`; earlier units remain
under `docs/evidence/smp-locking/`.

Open: fixed-geometry/PIC and repeated-warning fallback, late MPC entries,
malformed-MPC parity, idle execution, IDA/lifetime, production RCU/uevent,
uncompressed sentinel, AML/scheduler/IRQ, `maxcpus>4`, and duplicate
`-acpitable`.  Prior: `8795dbdf`, `c5375c9a`, `e174e400`.  Next: migrate
geometry consumers to live topology and implement PIC/virtual-wire handling
or a real production caller; never substitute a synthetic producer.

```sh
python3 tools/tests/context.py smp kernel/rcu/tree.c:4523-4571 rust/kernel/rcu/src/gp.rs:3170-3260 rust/kernel/rcu/tests/offline_tests.rs:62-130
```

Jobs: docs/engineering/job-delivery.md.
