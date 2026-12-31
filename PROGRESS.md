# Current state

**Incomplete.** Pin `d88db0afbbce4f1e9d73fcd16ec4ed872b6a5bc5`; `smp` is `recheck`, blocking `workers`.

NPROC DIFF-FAIL: ref 7880 vs `0e1dc669…` 8029; geometry open.
Other open milestones: Region growth `0e1dc669…`, unknown options `2f1582ce…`, initial argv/envp `d52fbea4…`; see PLAN.md.

Overflow `51974e37…`: FADT reset/restart; workspace `f145ebf399d7` (2,565), Q35 `25fc49748491` 20/20; backtrace/EFI/BIOS open.

TSS `1f777ac6…`: corrected GDT/IOPERM copy, workspace 0af05b21d4bf (2594), Q35 acdda10f939b 20/20. GP/sharing/lockdown/cred_jar/auxv open.

Signal ordering: workspace 781aa038ad46 (2591), Q35 370a19dd3847 20/20. GP entry/core dumps open.

Syscall/ELF/TSS/Signal/FADT/Socket/Netlink/Open fixes: `a24149de…`..`1bb8e03d…` match Linux (20/20 SKB, 14/14 NLS, 21/21 OPN).
mark_rodata_ro bounds `d86afc4a…`: 14/14 arch-x86-mm, workspace 41be9369c077 (2612), Q35 487cb8a4da87 20/20. Next fix e1000e cap walk.
Early loglevel `91e07a19…`: workspace/Q35 pass; full `loglevel=6` open.

Other: cmdline, blacklist, init options, nosave/mem trim, VT8237, credentials/routes, VFS, registry/krealloc, SMP open; see PLAN.md.

```sh
python3 tools/tests/context.py smp drivers/pci/pci.h:125-175 rust/drivers/net/ethernet/intel/src/lib.rs:365-415 rust/drivers/net/ethernet/intel/tests/intel_init.rs:1-80
```

Jobs: docs/engineering/job-delivery.md.
