# Final full-matrix result

Job `1e8bcb7a2b37` exited `0` with 20/20 comparisons `DIFF-PASS` on immutable
image `05dd7a77fe775b551bb6b940d69c5def1a9b69183d9cd560800c0315591d139a`.
All eight regular and meminfo boots completed on attempt 1 with exactly one
`FERRINUX-INIT: done, requesting orderly shutdown` marker.

The run used the same pinned QEMU 11.1.4, q35/`qemu64`, four CPUs, memory sizes,
initramfs, and append arguments as the earlier matrix attempts. QEMU serial logs
were directed to `/tmp/opencode/qemu-logs`; `matrix-final/` preserves every raw
log, metadata file, runner receipt, attempt ledger, and comparison.
`matrix-final-audit.log` independently replays all 20 comparisons byte-for-byte
and verifies image and staged-source identity. Earlier failed and transient
attempts remain preserved under `matrix-failed/`, `matrix-retry-failed/`, and
`matrix-retry2-failed/`; they are not hidden or treated as passes.

This closes the full boot-matrix gate for the formatted deferred-cleanup candidate,
not the broader real SMP/RCU/scheduler, NPROC geometry, legacy IO, or other
subsystem obligations.
