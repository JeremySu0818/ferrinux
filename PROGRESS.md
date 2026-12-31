# Current state

**Incomplete.** Pin `d88db0afbbce4f1e9d73fcd16ec4ed872b6a5bc5`; `smp` is `recheck`, blocking `workers`.

NPROC DIFF-FAIL: reference 7880 versus `0e1dc669…` 8029 (64 tokens); reservation geometry is unresolved.

Region growth `0e1dc669…`: focused/workspace/Q35 pass; geometry and slab/failure diagnostics remain open. Evidence: `docs/evidence/smp-locking/`.

Unknown options `2f1582ce…`: workspace/Q35 pass; overflow termination and handler integration remain open. Evidence: `docs/evidence/smp-locking/`.

Initial argv/envp `d52fbea4…`: seven focused tests pass in debug/release; workspace `e5c62d05c89e` passed 2,558 (zero failed/ignored), and Q35 `af1515357a98` passed 20/20 with no retries. Paired probes match. Complete auxv/stack randomization and other gates remain open. Evidence: `docs/evidence/smp-locking/init-stack-argv-envp-20261231/`.

Early loglevel `91e07a19…`: workspace 2,554 and Q35 20/20 pass; `loglevel=6` severity/debug records remain open. Evidence: `docs/evidence/smp-locking/early-loglevel-20261231/`.

Other bounded work: command-line, initcall blacklist, init options, nosave/mem trim, and VT8237 (`RESUME_EARLY` open). Credentials/routes, VFS, registry/`krealloc`, and SMP gates remain open; see `PLAN.md`.

```sh
python3 tools/tests/context.py smp drivers/acpi/acpica/exoparg2.c:365-415 rust/drivers/acpi/acpi-parse/src/exec.rs:1200-1275 rust/drivers/tty/src/serial8250_port.rs:340-395
```

Jobs: docs/engineering/job-delivery.md.
