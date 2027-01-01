# Current state

**Incomplete.** Pin `d88db0afbbce4f1e9d73fcd16ec4ed872b6a5bc5`.
Active obligation: `smp` (`recheck`); E820 milestone committed as `2d870ff8`;
other repairs remain open.

E820 `2d870ff8`: gates and 20/20 matrix passed.
SLUB consumer: debug `c9ba34332d66` and release `c5dd5d79c2ff` each passed
2759 tests on snapshot `2bd485a9…`; focused regressions, SLUB/per-CPU suites
and Clippy pass. Build `a2cc4fd2c3bd`, verification `8cce3bae0695`, and matrix
`357173c01ee3` passed (20/20, eight first-attempt boots). Evidence:
`docs/evidence/smp-locking/slab-geometry-20270102/consumer-final/`.
Other cache-creation variants, payload Clippy's known no-std error, NPROC
DIFF-FAIL (7881), real SMP/RCU/scheduler and other subsystems remain open.
Census: `root-window-census/`.

```sh
python3 tools/tests/context.py smp mm/slub.c:8864-8891 rust/mm/slub/src/init_chain.rs:311-347 rust/mm/percpu/src/dynamic.rs:149-210
```

Earlier snapshots: Git history and docs/evidence/; no closure claimed.
