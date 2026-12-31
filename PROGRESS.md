# Current state

**Incomplete.** Pin `d88db0afbbce4f1e9d73fcd16ec4ed872b6a5bc5`; `smp` is `recheck`, blocking `workers`.

NPROC DIFF-FAIL: reference 7880 versus `0e1dc669…` 8029 (64 tokens); reservation geometry unresolved.

Region growth `0e1dc669…`: workspace/Q35 pass; geometry and slab/failure diagnostics open.

Unknown options `2f1582ce…`: workspace/Q35 and allocation/suffix+ACPI witnesses pass; handlers/overflow open.

Initial argv/envp `d52fbea4…`: focused tests, workspace `e5c62d05c89e` (2,558), Q35 `af1515357a98` (20/20), paired probes pass; complete auxv/stack randomization open. Evidence: `docs/evidence/smp-locking/init-stack-argv-envp-20261231/`.

Syscall ABI `0f4314a6…`: register differential passes; workspace `4033634e50fa` (2,560), Q35 `9936947cdf74` (20/20). `dispatch` remains `recheck`; syscall/SMP gates open. Evidence: `docs/evidence/smp-locking/syscall-register-abi-20261231/`.

Early loglevel `91e07a19…`: workspace 2,554/Q35 20/20 pass; dquot notice verified; full `loglevel=6` open. Evidence: `docs/evidence/smp-locking/`.

Other bounded work: command-line, initcall blacklist, init options, nosave/mem trim, VT8237 (`RESUME_EARLY` open). Credentials/routes, VFS, registry/`krealloc`, SMP gates open; see `PLAN.md`.

```sh
python3 tools/tests/context.py smp drivers/acpi/acpica/exoparg2.c:365-415 rust/drivers/acpi/acpi-parse/src/exec.rs:1200-1275 rust/drivers/tty/src/serial8250_port.rs:340-395
```

Jobs: docs/engineering/job-delivery.md.
