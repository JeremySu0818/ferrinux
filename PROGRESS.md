# Current state

**Incomplete.** Pin `d88db0afbbce4f1e9d73fcd16ec4ed872b6a5bc5`; `smp` is `recheck`, blocking `workers`.

NPROC DIFF-FAIL: ref 7880 vs `0e1dc669…` 8029; geometry open.
Other open milestones: Region growth `0e1dc669…`, unknown options `2f1582ce…`, initial argv/envp `d52fbea4…`; see PLAN.md.

Overflow `51974e37…`: FADT reset/restart; workspace `f145ebf399d7` (2,565), Q35 `25fc49748491` 20/20; backtrace/EFI/BIOS open.

TSS `1f777ac6…`: corrected GDT/IOPERM copy, workspace 0af05b21d4bf (2594), Q35 acdda10f939b 20/20. GP/sharing/lockdown/cred_jar/auxv open.

Signal ordering: workspace 781aa038ad46 (2591), Q35 370a19dd3847 20/20. GP entry/core dumps open.

Syscall frame/exit `a24149de…`: matrix 20/20. ELF `502193cd…`: wide-elf and page probe pass, workspace aa64d666da75 (2602). Q35 e574dc5d6990 20/20. Entry `0f181314…`: c4622ecc6c26 (2602), Q35 7d3ebee6ee5f 20/20.
Write `454234c5…`: 15 returns match Linux, 9acf23f89bab (2602), Q35 3f394a760796 20/20.
Read `51e1e97d…`: 15 returns match Linux, 084ef500d7c6 (2602), Q35 f5fdeaac4221 20/20. Next fix read O_ACCMODE.
Early loglevel `91e07a19…`: workspace/Q35 pass; full `loglevel=6` open.

Other: cmdline, blacklist, init options, nosave/mem trim, VT8237, credentials/routes, VFS, registry/krealloc, SMP open; see PLAN.md.

```sh
python3 tools/tests/context.py smp fs/file_table.c:200-206 rust/kernel/syscall/src/lib.rs:430-437 rust/arch/x86/kernel/kernel-x86-64/src/main.rs:41033-41055
```

Jobs: docs/engineering/job-delivery.md.
