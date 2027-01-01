# Failed reference census probe bc10de091b8c

- Exit status: 1; QEMU exited 0 during cleanup. No resource census or ACPI physical-node observation was produced.
- `gdb.log`: `target remote unix:/tmp/opencode/root-tree-gdb.sock` failed with `Servname not supported for ai_socktype` before any breakpoint ran.
- `reference.log` is empty; `qemu-stderr.log` records termination during probe cleanup.
- The failed attempt is preserved for diagnosis. The socket form was corrected to `target remote /tmp/opencode/root-tree-gdb.sock` for the fresh probe; no result from this attempt is used as evidence.
