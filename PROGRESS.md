# Current state

**Incomplete.** Pin `d88db0afbbce4f1e9d73fcd16ec4ed872b6a5bc5`; `smp` is `recheck`, blocking `workers`.

GP/loglevel: `1732264b…` ws/Q35 + quiet pass; SP/trace/core-dump/VMA/calibration/audit open.

NPROC DIFF-FAIL: ref 7881 vs current 8029; reservation geometry open.
Per-CPU: producer/hints verified; debug+release/image pass;
Q35 20/20. Section, dynamic callers, NPROC gates open.
Earlycon: ws/release/Q35 pass; gaps open.
Krealloc `ea36f73a`: Q35 20/20; live gates open.
Pool: preflights fixed; ws/release 2633; Q35 20/20.
Early serial/video: Q35 20/20; early-serial-video-20270101.
Overflow `51974e37…`: FADT reset/restart; workspace/Q35 pass; backtrace/EFI/BIOS open.

TSS `1f777ac6…`: corrected GDT/IOPERM copy, workspace 0af05b21d4bf (2594), Q35 acdda10f939b 20/20. GP/sharing/lockdown/cred_jar/auxv open.

Signal ordering: workspace 781aa038ad46 (2591), Q35 370a19dd3847 20/20. GP entry/core dumps open.

Shared lock: SMP blocked; evidence lock
Task RCU `7f57e272…`: active_task_ids, workspace e374a1f4b3ce (2619), Q35 7c3e52b3a3df 20/20.
Audit `afc7defe..e61fae47` (162), 23 repair commits through `6fcac26b`.
Interface review routing: 5fb52d65429f (42 tool tests).
Early loglevel `91e07a19…`: workspace/Q35 pass; full `loglevel=6` open.

Other: see PLAN for remaining units.

```sh
python3 tools/tests/context.py smp include/linux/local_lock_internal.h:145-203 rust/mm/slub/src/shared.rs:247-287 rust/mm/slub/tests/defer_tests.rs:1305-1346
```

Job docs/engineering/job-delivery.md.
