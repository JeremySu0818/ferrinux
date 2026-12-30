# Current state

**Incomplete.** Linux v7.3.9 pin `d88db0afbbce4f1e9d73fcd16ec4ed872b6a5bc5`
in `../ferrinux-ref/linux`. **Active ID `smp`** blocks `workers` and stays
**recheck**.

Commit `c5375c9a` added initrd ACPI overrides and hot-add registration/binding;
its workspace `cb170c17381e` and retry matrix `2930454692bc` passed. Evidence:
`docs/evidence/smp-locking/hotadd-initrd-20261230/`. Registration does not imply
an online transition.

Commit `e174e400` fixed XArray node-free CPU ownership; its workspace and final
matrix passed. The uncommitted W+X candidate enables conditional EFER.NXE on
BSP/AP entry paths and NX on uncovered huge PMDs. Workspace `8d9952b0bd39` passed
2,181 tests with no failures or ignored cases. Image `0b92ee2f…` passed build/
verify, matrix `dbf0a7aaea47` passed 20/20 with eight complete panic-free boots
and zero W+X pages, and final remove/reinsert matched the reference. Next: commit
this verified unit, then connect a permanent payload XArray/SLUB producer. The
uncompressed layout retains its pre-existing `f15 tables rsdp-bootparam` sentinel;
general AML, scheduler/IRQ, `maxcpus>4`, lifetime, and duplicate `-acpitable`
remain open.

```sh
python3 tools/tests/context.py smp kernel/rcu/tree.c:4523-4571 rust/kernel/rcu/src/gp.rs:3170-3260 rust/kernel/rcu/tests/offline_tests.rs:62-130
```

Context maintenance isolation and page refresh passed 40 tooling tests.
Jobs: docs/engineering/job-delivery.md.
