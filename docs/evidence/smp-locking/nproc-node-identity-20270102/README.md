# Node-identity memblock investigation — 2027-01-02

## Current candidate

The current reserved-node candidate is image
`ff4b94669ff66c3485400344d330f2212ceb075f82d7f06f74c0de06601b7a77`.
Its identity-checked build and verification records are in `reserve-end/build/`.
Debug and release workspace gates each passed 2,777 tests with matching staged
inputs. The full Q35 matrix retry passed all 20 comparisons with all eight boots
on attempt 1; see `reserve-end/matrix-final/` and the final workspace logs.

The implementation carries explicit node identity through memblock insertion,
uses `MAX_NUMNODES` for E820 memory and `NUMA_NO_NODE` for plain/kernel
reservations, implements `set_node` with shared isolation/merge and grower
retry, applies the pinned dummy-NUMA assignment, and relabels reserved ranges
from memory regions during `memmap_init_reserved_pages`. Nonfatal per-region
errors are reported after the complete walk, matching the pinned caller's
continue behavior. A separate page-aligned `ferrinux_kernel_reserve_end`
matches pinned `__end_of_kernel_reserve` and meets `__brk_base`, so the early
image and used-brk reservations merge instead of leaving a gap.

## Open differentials

Fresh matched NPROC probes remain **DIFF-FAIL**: candidate `CUR=MAX=8028`,
reference `CUR=MAX=7881`; `RC=0`, `BADRC=-22`, and `NULLRC=-14` match. See
`reserve-end/nproc/differential.json` and the raw logs.

The reserved-page pass now assigns node 0 to in-DRAM reserved regions, leaving
only the two outside-DRAM regions at `NUMA_NO_NODE`. The image+brk reservation
merges to `0x520000`; the candidate has 37 reserved regions versus 39 in the
reference, with unchanged NPROC pages. See `reserve-end/geometry/differential.json`
and the raw GDB inventories. The geometry captures intentionally killed their
paused guests after dumping the snapshot; their exit-4 receipts are diagnostics,
not passing boots.

The remaining kernel-image, per-CPU, and metadata producer differences are
still open. No NPROC value, reservation extent, or reference geometry was
synthesized, copied, or tuned. The `smp` obligation remains `recheck`.

## Diagnostic history

`diagnostic-build/`, `final-build/`, `final2/`, `geometry/`, `nproc/`,
`reserved-nodes-diagnostic/`, and `reserve-end/matrix-failed/` preserve earlier
attempts, including a build whose live inputs changed during compilation and a
transient truncated flag2048 matrix capture. Those earlier images and captures
are not final verification. The pre-fix private-pass probe observed node 0
instead of -1; the final public regressions cover distinct adjacent node
identities, boundary splits/remerging, DRAM bounds, growth success, and growth
failure atomicity/continuation. The focused flag2048 reproduction passed both
affected checkers before the successful matrix retry.
