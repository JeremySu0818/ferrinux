# Final full-matrix result

Job `88aa06cad3aa` exited `0` with 20/20 comparisons `DIFF-PASS` on immutable
image `ba275871d345bef69e2b9dc9a561453ed0d5fd8100df1e44d5b55ccffb8fb711`.
All eight regular and meminfo boots completed on attempt 1. Independent raw-log
review found 391–399 lines per boot, with exactly one each of
`VFS: Finished mounting rootfs on nullfs`, `Run /init as init process`,
`FERRINUX-INIT: initramfs init started`, and the orderly-shutdown marker.

The run used pinned QEMU 11.1.4, q35/`qemu64`, four CPUs, the established memory
sizes and append arguments, and QEMU serial logs under
`/tmp/opencode/qemu-logs-retry1`. `matrix-final/` preserves every raw log,
metadata file, runner receipt, attempt ledger, and comparison.
`matrix-final-audit.log` independently replays all 20 comparisons byte-for-byte
and verifies original-log identity, late-boot completeness, image hash, and
source identity. The source snapshot is
`da01145bc464d3997bf75aeee0c6e3637161c47ee1634b723758ff9cb7b60076`, matching
the workspace release input and current index, with no unstaged or untracked
Rust/tool/test inputs.

The earlier job `0e7ca65e4ff2` is retained as a rejected capture in
`matrix-rejected.md` and `matrix-truncated/`; its truncated `reg-512` log is not
hidden or counted as a pass. This final result closes only the boot-matrix gate
for the SLUB creation-error candidate, not the broader SMP/RCU/scheduler, NPROC,
registry, legacy IO, or other subsystem obligations.
