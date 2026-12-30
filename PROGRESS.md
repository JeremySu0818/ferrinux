# Current state

**Incomplete.** Linux v7.3.9 pin `d88db0afbbce4f1e9d73fcd16ec4ed872b6a5bc5`
in `../ferrinux-ref/linux`. **Active ID `smp`** blocks `workers` and stays
**recheck**.

Commit `c5375c9a` added initrd ACPI overrides and hot-add registration/binding;
its workspace `cb170c17381e` and retry matrix `2930454692bc` passed. Evidence:
`docs/evidence/smp-locking/hotadd-initrd-20261230/`. Registration does not imply
an online transition.

The uncommitted candidate fixes XArray node-free CPU ownership through
`task::current_cpu()` and uses a real XArray producer in the offline regression;
workspace `04077ca1f047` passed 2,180 tests with no failures or ignored cases.
A valid `-smp 3,maxcpus=4` remove/reinsert differential matched possible/present/
online masks, but used the older image. Fresh payload `4e0a81d6…` passed
build/verify. Two earlier matrix runs had truncated captures; independent retries
passed, and final job `ea55c420850c` passed 20/20 with eight complete panic-free
boots. Final remove/reinsert also matched the reference. Next: connect a permanent
production XArray/SLUB `call_rcu` producer through a real vmalloc caller. The payload has a per-CPU
`VmapBlockQueue` and ACPI offline caller, but no live vmalloc mutation leaves an
XArray callback pending; a disposable probe is not production evidence. General
AML, scheduler/IRQ, `maxcpus>4`, lifetime, duplicate `-acpitable`, and W+X remain
open.

```sh
python3 tools/tests/context.py smp kernel/rcu/tree.c:4523-4571 rust/kernel/rcu/src/gp.rs:3170-3260 rust/kernel/rcu/tests/offline_tests.rs:62-130
```

Context maintenance isolation and page refresh passed 40 tooling tests.
Jobs: docs/engineering/job-delivery.md.
