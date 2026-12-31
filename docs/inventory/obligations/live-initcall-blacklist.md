# Initcall-blacklist allocation follow-up — 2026-12-31

For the pinned `initcall_blacklist=` path, Rust now performs the real per-token
operation instead of using an eight-entry static array. The post-echo parse
runs once before `setup_log_buf`; each comma token receives a zeroed 24-byte
C-layout node and a separate NUL-terminated string through the live memblock
producer, followed by circular-list head insertion. Both initcall walkers share
that persistent list, and lookup compares C bytes without a UTF-8 or fixed
entry-array bound.

Candidate image `29137e8c…` passes build/verify job `5084167086c9`, workspace
job `1fb507664a1e` (2,534 tests), and Q35 matrix job `a8e187bf245d` (20/20, one PIT retry:
`flag256` attempt 2). Direct reference and Rust GDB witnesses confirm the node/string
allocations and list links. The equal-length matched/control consumer pair
passes on both sides: `hpet_late_init` is suppressed only for the matching
value, while the nonmatching control retains the HPET late-init lines.

The original cross-image NPROC probe remains DIFF-FAIL (reference 7881 versus
Rust 8029); these probes do not close reservation geometry. A 64-empty-token
candidate attempt also exposed the existing fixed `RegionList` capacity and
failed loudly with `initcall_blacklist: Failed to allocate 0x1 bytes`. Bounded
dynamic region growth and the 64-token capacity case are verified on image
`0e1dc669…`; full valid-input coverage, complete failure-state parity, other
direct command-line consumers, VT8237 RESUME_EARLY, and general VFS/SMP gates
remain open. See `docs/evidence/smp-locking/memblock-region-growth-20261231/`.

Evidence: [initcall-blacklist milestone](../../evidence/smp-locking/initcall-blacklist-alloc-final-20261231/README.md).
