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

The idle/`next_arg` fixes add exact override state and pinned quoting/name
matching.  Workspace `14f5f39d5580`/`cbfb076cf69a` passed 2,206/2,210 tests;
release tests passed 273/277, 14 early differentials passed, and matrices
`4706c947725f`/`39ca5fa002c1` passed 20/20 on images `5dc8322…`/`99f25c6…`
(one `reg512` retry in the first).  Evidence:
`docs/evidence/smp-locking/idle-override-20261230/` and
`docs/evidence/smp-locking/next-arg-20261230/`; prior units are under
`docs/evidence/smp-locking/`.

Open: idle execution/scheduler poll, IDA pool/domain, per-HID/malformed/lifetime,
production `call_rcu`, uncompressed sentinel, general AML/scheduler/IRQ,
`maxcpus>4`, missing-MADT fallback, and duplicate `-acpitable`.  Prior:
`8795dbdf`, `c5375c9a`, `e174e400`, `a6d611d8`.  Next: implement the
missing-selected-MADT fallback or a real production allocation caller; never
substitute a synthetic producer.

```sh
python3 tools/tests/context.py smp kernel/rcu/tree.c:4523-4571 rust/kernel/rcu/src/gp.rs:3170-3260 rust/kernel/rcu/tests/offline_tests.rs:62-130
```

Jobs: docs/engineering/job-delivery.md.
