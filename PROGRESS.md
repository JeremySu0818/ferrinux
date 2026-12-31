# Current state

**Incomplete.** Pin `d88db0afbbce4f1e9d73fcd16ec4ed872b6a5bc5`; `smp` is `recheck`, blocking `workers`.

NPROC DIFF-FAIL: ref 7880 vs `0e1dc669…` 8029; geometry open.
Other open milestones: Region growth `0e1dc669…`, unknown options `2f1582ce…`, initial argv/envp `d52fbea4…`; see PLAN.md.

Overflow `51974e37…`: FADT reset/restart; workspace `f145ebf399d7` (2,565), Q35 `25fc49748491` 20/20; backtrace/EFI/BIOS open.

IOPERM `b21f397e…`: unshared bitmap; workspace `7c0efd28…` (2,582), Q35 `40873ec2…` 20/20. GP/sharing/lockdown/cred_jar/auxv open.

GP signal state: bounded `task::signal`; workspace `b468b4b2e5ef` (2,587), repro `6f558ee4b16b` failed as expected. Hardware #GP/CLI-STI/core dump open. Evidence: `docs/evidence/smp-locking/gp-termination-20261231/`.

Syscall ABI `0f4314a6…`: diff pass; workspace `4033634e50fa` (2,560), Q35 `9936947cdf74` 20/20; dispatch/SMP open.
Early loglevel `91e07a19…`: workspace/Q35 pass; full `loglevel=6` open.

Other: cmdline, blacklist, init options, nosave/mem trim, VT8237, credentials/routes, VFS, registry/krealloc, SMP open; see PLAN.md.

```sh
python3 tools/tests/context.py smp drivers/acpi/acpica/exoparg2.c:365-415 rust/drivers/acpi/acpi-parse/src/exec.rs:1200-1275 rust/drivers/tty/src/serial8250_port.rs:340-395
```

Jobs: docs/engineering/job-delivery.md.
