# Current state

**Incomplete.** Pin `d88db0afbbce4f1e9d73fcd16ec4ed872b6a5bc5`.
Active obligation: `smp` (`recheck`); SLUB `97ad55df`, E820 `2d870ff8`;
other repairs remain open.

E820, SLUB, creation, and standard-I/O matrices passed; prior failures are
retained. NPROC remains 8028/7881 DIFF-FAIL; SMP/RCU/scheduler work is open.
Details: `nproc-current-42f79b20`.

Memblock node identity: explicit `nid`, pinned defaults, `set_node`, dummy-NUMA
and reserved-page relabeling have growth/failure regressions. Reserve-end
`ff4b9466` adds the aligned boundary; image+brk merge to `0x520000`. Build/verify,
2777-test debug/release gates, and matrix retry 20/20 pass. NPROC remains
8028/7881 DIFF-FAIL; geometry is 37/39 regions. Next: kernel-image, per-CPU,
and metadata producers, without tuning. Evidence: `nproc-node-identity-20270102/`.

```sh
python3 tools/tests/context.py smp arch/x86/kernel/setup.c:633-664 rust/kernel/resource/src/standard_io.rs:89-163 rust/kernel/resource/tests/standard_io_tests.rs:1-120
```

Earlier snapshots: Git history and docs/evidence/; no closure claimed.
