# Current state

**Incomplete.** Pin `d88db0afbbce4f1e9d73fcd16ec4ed872b6a5bc5`; active `smp` is `recheck` and blocks `workers`.

NPROC DIFF-FAIL: reference 7880 versus candidate `0e1dc669…` 8029 on the 64-token probe; reservation geometry is unresolved.

Region growth `0e1dc669…`: focused tests, workspace, and Q35 pass. NPROC/general geometry and slab/post-buddy/failure diagnostics remain open. Evidence: `docs/evidence/smp-locking/memblock-region-growth-20261231/`.

Unknown boot options `2f1582ce…` (`80f8996b`): workspace and Q35 pass; overflow termination, initial stack argv/envp, and handler integration remain open. Evidence: `docs/evidence/smp-locking/unknown-bootoptions-20261231/`.

Early loglevel `91e07a19…`: build/verify, workspace 2,554, and Q35 20/20 pass. Quiet/state cases match; `loglevel=6` severity and debug-record parity remain open. Evidence: `docs/evidence/smp-locking/early-loglevel-20261231/`.

Other bounded milestones: command-line, initcall blacklist, init options, nosave/mem trim, and VT8237 (RESUME_EARLY open). Evidence: `docs/evidence/smp-locking/`.

Credentials/routes and the other recorded VFS, registry/`krealloc`, and SMP gates remain open; see `PLAN.md`.

```sh
python3 tools/tests/context.py smp drivers/acpi/acpica/exoparg2.c:365-415 rust/drivers/acpi/acpi-parse/src/exec.rs:1200-1275 rust/drivers/tty/src/serial8250_port.rs:340-395
```

Jobs: docs/engineering/job-delivery.md.
