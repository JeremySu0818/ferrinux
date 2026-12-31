# Current state

**Incomplete.** Pin `d88db0afbbce4f1e9d73fcd16ec4ed872b6a5bc5`; `smp` is `recheck`, blocking `workers`.

NPROC DIFF-FAIL: ref 7880 vs `0e1dc669…` 8029 (64 tokens); geometry open.

Region growth `0e1dc669…`: workspace/Q35 pass; geometry/slab/failure open.

Unknown options `2f1582ce…`: earlier workspace/Q35 and allocation/suffix+ACPI witnesses pass; handlers open.

Overflow `51974e37…`: FADT reset/restart; workspace `f145ebf399d7` (2,565), build/verify/lint/10 probes pass. Matrix `25fc49748491` 20/20; backtrace/non-IO/EFI/BIOS open. Evidence: `docs/evidence/smp-locking/overflow-termination-20261231/`.

Initial argv/envp `d52fbea4…`: probes pass; auxv/randomization open.

Auxv/exec: set-ID commit; four auxv passes on 38fec2f6…; workspace 97212ca7… (2,574), Q35 a6841670… 20/20. auxv/randomization, cred_jar alloc, iopl open. Evidence: docs/evidence/smp-locking/.

Syscall ABI `0f4314a6…`: diff passes; workspace `4033634e50fa` (2,560), Q35 `9936947cdf74` (20/20). `dispatch`/SMP open.

Early loglevel `91e07a19…`: workspace 2,554/Q35 20/20 pass; dquot verified; full `loglevel=6` open. Evidence: `docs/evidence/smp-locking/`.

Other: cmdline, blacklist, init options, nosave/mem trim, VT8237 (RESUME_EARLY), credentials/routes, VFS, registry/krealloc, SMP open; see PLAN.md.

```sh
python3 tools/tests/context.py smp drivers/acpi/acpica/exoparg2.c:365-415 rust/drivers/acpi/acpi-parse/src/exec.rs:1200-1275 rust/drivers/tty/src/serial8250_port.rs:340-395
```

Jobs: docs/engineering/job-delivery.md.
