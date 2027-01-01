# Node-identity memblock investigation — 2027-01-02

## Final candidate

The final reserved-node candidate is image
`dcc24b49c7c9189f5d12b0327f0fcd82680db006a9f147b82a5e2ce719c38b77`.
Its identity-checked build and verification records are in `final2/build/`.
Debug and release workspace gates each passed 2,777 tests with matching staged
inputs; see `workspace-reserved-final.log.gz` and
`workspace-reserved-final-release.log`.

The implementation carries explicit node identity through memblock insertion,
uses `MAX_NUMNODES` for E820 memory and `NUMA_NO_NODE` for plain/kernel
reservations, implements `set_node` with shared isolation/merge and grower
retry, applies the pinned dummy-NUMA assignment, and relabels reserved ranges
from memory regions during `memmap_init_reserved_pages`. Nonfatal per-region
errors are reported after the complete walk, matching the pinned caller's
continue behavior.

## Open differentials

Fresh matched NPROC probes remain **DIFF-FAIL**: candidate `CUR=MAX=8028`,
reference `CUR=MAX=7881`; `RC=0`, `BADRC=-22`, and `NULLRC=-14` match. See
`final2/nproc/differential.json` and the raw logs.

The reserved-page pass now assigns node 0 to in-DRAM reserved regions, leaving
only the two outside-DRAM regions at `NUMA_NO_NODE`. The candidate has 38
reserved regions versus 39 in the reference; reserved-byte and NPROC totals are
unchanged. See `final2/geometry/differential.json` and the raw GDB inventories.
The geometry captures intentionally killed their paused guests after dumping
the snapshot; their exit-4 receipts are diagnostics, not passing boots.

The remaining kernel-image, per-CPU, and metadata producer differences are
still open. No NPROC value, reservation extent, or reference geometry was
synthesized, copied, or tuned. The `smp` obligation remains `recheck`.

## Diagnostic history

`diagnostic-build/`, `final-build/`, `geometry/`, `nproc/`, and
`reserved-nodes-diagnostic/` preserve earlier attempts, including a build whose
live inputs changed during compilation. Those earlier images are not final
source-identity verification. The pre-fix private-pass probe observed node 0
instead of -1; the final public regressions cover distinct adjacent node
identities, boundary splits/remerging, DRAM bounds, growth success, and growth
failure atomicity/continuation.
