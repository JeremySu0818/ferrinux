# Current state

**Incomplete.** Pin `d88db0afbbce4f1e9d73fcd16ec4ed872b6a5bc5`.
Active obligation: `smp` (`recheck`); SLUB `97ad55df`, E820 `2d870ff8`;
other repairs remain open.

E820 `2d870ff8`: gates/matrix passed.
SLUB `50ff8400`: failed 17/20, 18/20, 15/20; final `1e8bcb7a2b37` 20/20.
Creation `e97d82de`: SLUB 433/profile; workspace 2765/profile; matrix
`88aa06cad3aa` 20/20. `0e7ca65e4ff2` rejected (truncated reg-512). Evidence:
`docs/evidence/smp-locking/slab-create-panic-20270102/`.
Standard I/O: resource 65/profile; build/verify `16dbff6abbc9`/`560dabc7f96f`;
focused `0ac216835baf` DIFF-PASS. Workspace `12404086b936`/`c1369fe78104`
2770/profile, sets match; `42f79b20` clean `380f1d6fa6d3` 20/20; prior failures
retained. NPROC 8028/7881 DIFF-FAIL; SMP/RCU/scheduler open. Next: producers.
Details: `nproc-current-42f79b20`.

```sh
python3 tools/tests/context.py smp arch/x86/kernel/setup.c:633-664 rust/kernel/resource/src/standard_io.rs:89-163 rust/kernel/resource/tests/standard_io_tests.rs:1-120
```

Earlier snapshots: Git history and docs/evidence/; no closure claimed.
