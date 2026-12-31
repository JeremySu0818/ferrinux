# Current state

**Incomplete.** Pin `d88db0afbbce4f1e9d73fcd16ec4ed872b6a5bc5`; `smp` is `recheck`, blocking `workers`.

GP/loglevel: `1732264b…` ws/Q35 + quiet pass; SP/trace/core-dump/VMA/calibration/audit open.

NPROC DIFF-FAIL: ref 7881 vs current 8029; reservation geometry open.
Large/krealloc: `ea36f73a`; Q35 20/20; live/post-commit gates open.
Pool: release/map-change audits documented; implementation open.
Other: region/options/argv open; see PLAN.md.

Overflow `51974e37…`: FADT reset/restart; workspace `f145ebf399d7` (2,565), Q35 `25fc49748491` 20/20; backtrace/EFI/BIOS open.

TSS `1f777ac6…`: corrected GDT/IOPERM copy, workspace 0af05b21d4bf (2594), Q35 acdda10f939b 20/20. GP/sharing/lockdown/cred_jar/auxv open.

Signal ordering: workspace 781aa038ad46 (2591), Q35 370a19dd3847 20/20. GP entry/core dumps open.

Boot b02ae322… Q35 OK; evidence/debug-early-console-final-20270101
Task RCU `7f57e272…`: active_task_ids, workspace e374a1f4b3ce (2619), Q35 7c3e52b3a3df 20/20.
Audit `afc7defe..e61fae47` (162), 23 repair commits through `6fcac26b`.
Interface review routing: 5fb52d65429f (42 tool tests).
Early loglevel `91e07a19…`: workspace/Q35 pass; full `loglevel=6` open.

Other: cmdline, blacklist, init options, nosave/mem trim, VT8237, credentials/routes, VFS, registry/krealloc, SMP open; see PLAN.md.

```sh
python3 tools/tests/context.py smp kernel/sys.c:520-620 rust/kernel/task/src/credential.rs:660-772 rust/kernel/task/src/exec.rs:50-150
```

Job docs/engineering/job-delivery.md.
