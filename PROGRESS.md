# Current state

**Incomplete.** Pin `d88db0afbbce4f1e9d73fcd16ec4ed872b6a5bc5`; `smp` is `recheck`, blocking `workers`.

NPROC DIFF-FAIL: ref 7880 vs `0e1dc669…` 8029; geometry open.
Other open milestones: Region growth `0e1dc669…`, unknown options `2f1582ce…`, initial argv/envp `d52fbea4…`; see PLAN.md.

Overflow `51974e37…`: FADT reset/restart; workspace `f145ebf399d7` (2,565), Q35 `25fc49748491` 20/20; backtrace/EFI/BIOS open.

TSS `1f777ac6…`: corrected GDT/IOPERM copy, workspace 0af05b21d4bf (2594), Q35 acdda10f939b 20/20. GP/sharing/lockdown/cred_jar/auxv open.

Signal ordering: workspace 781aa038ad46 (2591), Q35 370a19dd3847 20/20. GP entry/core dumps open.

Syscall/ELF/TSS/Signal fixes: frame `a24149de…`, ELF `502193cd…`, entry `0f181314…`, Write `454234c5…`, Read `51e1e97d…`, O_ACCMODE `17be8739…`, Reboot `1df5b72d…`, PID/uname `de4fe25d…` match Linux.
FADT GAS bounds `ce651674…`: workspace 080df44194c0 (2604), Q35 12fb23a771fd 20/20. Next fix socket/netlink syscall boundary.
Early loglevel `91e07a19…`: workspace/Q35 pass; full `loglevel=6` open.

Other: cmdline, blacklist, init options, nosave/mem trim, VT8237, credentials/routes, VFS, registry/krealloc, SMP open; see PLAN.md.

```sh
python3 tools/tests/context.py smp net/socket.c:2584-2680 rust/arch/x86/kernel/kernel-x86-64/src/main.rs:40343-40415 rust/arch/x86/kernel/kernel-x86-64/src/main.rs:41370-41485
```

Jobs: docs/engineering/job-delivery.md.
