# Current state

**Incomplete.** Pin `d88db0afbbce4f1e9d73fcd16ec4ed872b6a5bc5`; `smp` is `recheck`, blocking `workers`.

NPROC DIFF-FAIL: ref 7880 vs `0e1dc669…` 8029; geometry open.
Other open milestones: Region growth `0e1dc669…`, unknown options `2f1582ce…`, initial argv/envp `d52fbea4…`; see PLAN.md.

Overflow `51974e37…`: FADT reset/restart; workspace `f145ebf399d7` (2,565), Q35 `25fc49748491` 20/20; backtrace/EFI/BIOS open.

TSS `1f777ac6…`: corrected GDT/IOPERM copy, workspace 0af05b21d4bf (2594), Q35 acdda10f939b 20/20. GP/sharing/lockdown/cred_jar/auxv open.

Signal ordering: workspace 781aa038ad46 (2591), Q35 370a19dd3847 20/20. GP entry/core dumps open.

Syscall/ELF/TSS/Signal/FADT/Socket/Netlink fixes: `a24149de…`..`15de6caa…` match Linux (20/20 SKB, 14/14 NLS).
Open DAC/flags `1bb8e03d…`: 21/21 OPN match Linux, workspace be5ac5126f49 (2611), Q35 d79bc8a0329b 20/20. Next fix mark_rodata_ro start bound.
Early loglevel `91e07a19…`: workspace/Q35 pass; full `loglevel=6` open.

Other: cmdline, blacklist, init options, nosave/mem trim, VT8237, credentials/routes, VFS, registry/krealloc, SMP open; see PLAN.md.

```sh
python3 tools/tests/context.py smp arch/x86/mm/init_64.c:1355-1405 rust/arch/x86/mm/src/lib.rs:155-205 rust/arch/x86/mm/tests/mm_cells.rs:1-80
```

Jobs: docs/engineering/job-delivery.md.
