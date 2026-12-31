# Current state

**Incomplete.** Pin `d88db0afbbce4f1e9d73fcd16ec4ed872b6a5bc5`; `smp` is `recheck`, blocking `workers`.

NPROC DIFF-FAIL: ref 7880 vs `0e1dc669…` 8029; geometry open.
Other open milestones: Region growth `0e1dc669…`, unknown options `2f1582ce…`, initial argv/envp `d52fbea4…`; see PLAN.md.

Overflow `51974e37…`: FADT reset/restart; workspace `f145ebf399d7` (2,565), Q35 `25fc49748491` 20/20; backtrace/EFI/BIOS open.

TSS `1f777ac6…`: corrected GDT/IOPERM copy, workspace 0af05b21d4bf (2594), Q35 acdda10f939b 20/20. GP/sharing/lockdown/cred_jar/auxv open.

Signal ordering: workspace 781aa038ad46 (2591), Q35 370a19dd3847 20/20. GP entry/core dumps open.

Syscall/ELF/TSS/Signal fixes: frame `a24149de…`, ELF `502193cd…`, entry `0f181314…`, Write/Read/O_ACCMODE/Reboot/PID/uname, FADT `ce651674…` match Linux.
Socket boundary `14249363…`: 20/20 SKB match Linux, workspace e275fef695e0 (2607), Q35 9df14cf6a712 20/20. Next fix netlink non-root send/uevent caps.
Early loglevel `91e07a19…`: workspace/Q35 pass; full `loglevel=6` open.

Other: cmdline, blacklist, init options, nosave/mem trim, VT8237, credentials/routes, VFS, registry/krealloc, SMP open; see PLAN.md.

```sh
python3 tools/tests/context.py smp net/netlink/af_netlink.c:1084-1130 rust/net/core/src/uevent.rs:620-660 rust/net/core/src/uevent.rs:885-985
```

Jobs: docs/engineering/job-delivery.md.
