# Current state

**Incomplete.** Pin `d88db0afbbce4f1e9d73fcd16ec4ed872b6a5bc5`.
Active obligation: `smp` (`recheck`); SLUB `97ad55df`, E820 `2d870ff8`;
other repairs remain open.

E820 `2d870ff8`: gates and 20/20 matrix passed.
SLUB consumer `97ad55df`: prior gates and matrix passed. SMP cleanup formatted
SLUB/workspace gates and payload build/verify passed. Earlier matrices failed
17/20, 18/20, and 15/20; final matrix `1e8bcb7a2b37` passed 20/20 with all boots
on attempt 1 using temporary QEMU logs. Evidence:
`docs/evidence/smp-locking/smp-defer-cleanup-20270102/`. Local commit is next.
Other cache-creation variants, payload Clippy's known no-std error, NPROC
DIFF-FAIL (7881), real SMP/RCU/scheduler and other subsystems remain open.
Census: `root-window-census/`.

```sh
python3 tools/tests/context.py smp mm/slub.c:8864-8891 rust/mm/slub/src/init_chain.rs:311-347 rust/mm/percpu/src/dynamic.rs:149-210
```

Earlier snapshots: Git history and docs/evidence/; no closure claimed.
