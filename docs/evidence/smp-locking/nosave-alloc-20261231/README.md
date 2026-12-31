# Real nosave-region allocation milestone

Candidate image: `09ba408d04fc1c45dc1e12443651c9b47a39c87c3e847c0fe653b34015f64bf3`.
Base Ferrinux revision: `0a9c3ef258e22ab5cea844fe063fdb397233fb66`.
Reference pin: `d88db0afbbce4f1e9d73fcd16ec4ed872b6a5bc5`.

## Bounded operation

Pinned `register_nosave_region` allocates a 32-byte `struct nosave_region` with
`memblock_alloc_or_panic(..., SMP_CACHE_BYTES)` only when a new, non-adjacent
region is added. Rust previously changed its tuple list without performing that
allocation.

The Rust `f16d1_register_nosave_region` path now:

- allocates through the existing live `memblock::alloc::alloc_range` producer
  with 64-byte alignment and the current memblock limit;
- zeroes and initializes the allocated node before publishing it;
- maintains a real self-linked intrusive list, including adjacent-region
  extension without another allocation; and
- remains fail-loud on allocation failure without changing the list or count.

The existing `memory` and `reserved` references are passed through the caller
chain rather than re-borrowing the boot statics. The node layout is checked at
compile time as 32 bytes with 8-byte alignment on x86_64.

## Verification

- Target build job `ef9ef577ce91` and `xtask verify` pass on the immutable image
  above; see `build-job.log`, `build-record.json`, and `verify.log`.
- Workspace job `716de328b4f7`: **2,532 passed**, zero failed, zero ignored,
  across 412 result groups. The original log embeds the exact staged Rust diff.
- Q35 matrix job `3b8183f43399`: **20/20 DIFF-PASS**. All eight boots reached
  the model on attempt 1, with no retries and no model panic sentinel. Complete
  comparisons, metadata, attempts, and raw logs are under `matrix/`.
- Target Clippy completes with the crate's existing warnings and no diagnostics
  in the new nosave code. The host-only check retains the known `no_std`
  panic-strategy limitation.

## Live witness and open boundary

The NPROC probe completed on both sides with matching `RC=0`, `BADRC=-22`,
`NULLRC=-14`, and two nosave lines. Initial values remain reference `7881` versus
Rust `8029`; this is still a **DIFF-FAIL**, not a parity claim. See
`nproc-probe/differential.json` and its raw logs.

The controlled `geometry-rust/` dump confirms two allocated nodes in list order
and a `0x40` increase in reserved-kernel bytes from the prior candidate. The
NPROC page estimate remains `0x7d779` because the increase does not cross a page
boundary. The diagnostic job `75b4eb6299dc` was an intentional GDB kill with
exit `4`, not a passing boot.

`reference-traces/` preserves the pinned producer analysis used to identify the
missing allocation. The allocation-failure branch was source-reviewed but not
induced in Q35; full panic-trace parity, other early allocation producers,
exact NPROC/reservation geometry, VT8237 RESUME_EARLY, and general VFS/SMP gates
remain open. No synthetic reservation or hard-coded NPROC result is used.
