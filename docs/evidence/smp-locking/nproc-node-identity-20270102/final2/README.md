# Final reserved-node candidate — 2027-01-02

The final candidate image is `dcc24b49c7c9189f5d12b0327f0fcd82680db006a9f147b82a5e2ce719c38b77`.
The build and verification records are in `build/`; input identity was unchanged before and after the build.

## Results

- Debug and release workspace gates each passed 2,777 tests with matching staged inputs.
- Fresh matched NPROC probes remain **DIFF-FAIL**: candidate `CUR=MAX=8028`, reference `CUR=MAX=7881`; `RC=0`, `BADRC=-22`, and `NULLRC=-14` match. See `nproc/differential.json` and the raw logs.
- The reserved-page node pass now assigns node 0 to in-DRAM reserved regions, leaving only the two outside-DRAM regions at `NUMA_NO_NODE`. The candidate has 38 reserved regions versus 39 in the reference; reserved-byte and NPROC totals are unchanged. See `geometry/differential.json` and the raw GDB inventories.
- The geometry captures intentionally killed their paused guests after dumping the snapshot. Their exit-4 receipts are diagnostics, not passing boots.

The remaining kernel-image, per-CPU, and metadata producer differences are still open. No NPROC value, reservation extent, or reference geometry was synthesized, copied, or tuned. The `smp` obligation remains `recheck`.
