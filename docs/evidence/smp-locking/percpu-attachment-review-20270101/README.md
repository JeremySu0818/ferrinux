# Per-CPU attachment review

Pin d88db0afbbce4f1e9d73fcd16ec4ed872b6a5bc5. In mm/percpu.c
lines 1807–1840 and 1900–1905 normal chunks rejoin the lists before
zeroing. Reserved chunks skip reintegration. In mm/slub.c lines
8864–8909 and 3095–3139 the first consumer needs one complete object
per possible CPU. Destruction visits initialized sheaves before release.

The previous attachment accepted a short area and read zero instead of
the inline value 17. After preflight alone, a failed backend free lost
the owner and the next transaction returned CacheIdOutOfRange. See
before.log.gz and retry-before.log.gz. The new checks cover short count,
short size, misalignment in a later slot, permuted offsets, NonZeroU64,
detach and reattach, reserved allocation and repeated cleanup failures
through the cache creation caller. Attachment requires Copy and initializes
every slot before exposing references. The unsafe allocator must supply
stable, disjoint, writable units and an immutable offset table through
release. The backend borrows the descriptor only for the call. A failed
release must leave the storage live. These failure injections test Rust
ownership, as Linux free_percpu has no corresponding error return.

The first candidate passed the workspace and Q35 but carried a redundant
96 bytes per cache. The final SlubState holds a single pending release
under serialized creation, drained before another descriptor insertion.
The host layout probe measured 265080 then 259040 bytes, a reduction of
6040 bytes. CacheSheaves returned to 192 bytes, with PerCpuSheaves still
32. The final image init_size is 3219456 bytes, unchanged from the
console build. The first candidate and layout output are in first.tar.gz.

Final image 9e6d606269fb76e524ae4ebda91cdb4e2b9cc146ff7a67eaf6b59e132a5ac932
passed workspace 2681, focused debug 40, optimized percpu and SLUB 458
including five explicit library tests, build, verify and Q35 20/20 with
first attempts throughout. Changed files pass rustfmt. Clippy retains two
unnecessary casts in the unchanged percpu_layout_tests.rs.

The first guest exited normally but GDB disconnected on exit. The retry
detached after the second observation and the guest completed. All four
binary captures agree byte for byte. The current 176-byte static extent
moves the first free bit from historical 36 to 44. Allocation changed
bits 44 through 51 and free bytes from 0x7f50 to 0x7f30. Each of four
slots at stride 524288 had a zero lock word, bootstrap main and absent
spare and RCU sentinels. These model sentinels differ from literal C
pointers. The probe assumes this build's x86-64 register calling convention
and four-CPU layout. It measures the Rust path. Full Linux static contents,
new chunks, live SMP and the earlier NPROC geometry discrepancy remain open.
