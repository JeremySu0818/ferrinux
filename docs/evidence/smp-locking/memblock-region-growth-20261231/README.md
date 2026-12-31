# Dynamic memblock region-array growth — evidence

Reference pin: `d88db0afbbce4f1e9d73fcd16ec4ed872b6a5bc5`.

## Baseline counterexample

The input is the preserved 64-empty-token `initcall_blacklist=` command line in
`baseline-candidate/input.append`. Each empty token needs a 24-byte node and a
one-byte string through the live memblock allocator. On the pre-growth Rust
image `72dae221…`, the reserved array reaches its fixed 128-entry boundary and
the boot stops with:

```
initcall_blacklist: Failed to allocate 0x0000000000000001 bytes
```

The candidate baseline job `758d96b844c5` exited 3 after the expected timeout;
its receipt, raw log, metadata, input and hashes are under `baseline-candidate/`.
The identical reference input job `9e1ece1cf2dd` reached orderly shutdown and
`NPROC:done`; its `CUR=7880` and `MAX=7880` are preserved under
`baseline-reference/`. These are different observations, not a normalized pass.

## Implementation boundary

The Rust implementation starts with the pinned 128-entry inline arrays and
installs a boot grower on `MB5C_MEMORY` and `MB5C_RESERVED`. The grow operation
performs the pinned size calculation, free-range search with pending-range
exclusion for the reserved array, replacement allocation, full-capacity copy,
tail zeroing, publication, old-reservation release and new-array reservation.
Bounded add/remove passes fail before mutation; the grower is called only after
that failure, and the operation is retried with freshly derived owner borrows.

The host tests in `rust/mm/memblock/tests/growth_tests.rs` use stable boxed
storage only as a test producer. They exercise the same production list and
grow algorithms, including 300 real `alloc_range` reservations, multiple
doublings, memory-array placement, removal growth, and allocation failure with
a successful retry.

## Verification results

- Payload build job `d15537b823b1` produced image
  `0e1dc6694e5d815fc9460332a8c8951b791c561d21d91d922dc07b8c77784589`;
  verification job `4d41622eafbf` and the 64-token probe job `93f755f1a078`
  pass at the harness level. The probe still reports `CUR=8029`/`MAX=8029`.
- Workspace job `550be4d7ca1c` passed **2,540 tests**, zero failed and zero
  ignored across 413 groups; the staged blob IDs match
  `workspace-final-inputs.txt` and the raw log.
- Q35 matrix job `c96ae2af549b` passed **20/20 DIFF-PASS**, with every boot on
  attempt 1 and no retries or model panic sentinel. Raw comparisons are in
  `matrix/`.
- Internal producer jobs `80a0c9b8e24d` (candidate) and `b9fae0b3d86c`
  (reference) are intentional-kill witnesses, not boot passes. Both enter
  growth at 128 entries with a one-byte pending reservation and finish at 256
  entries with the replacement extent covered by a kernel reservation. The
  candidate has an exact 0x2000-byte region at `0x7ffd1000`; the reference has
  a larger merged region covering its replacement. Their geometries differ.
- Candidate failure jobs `041617d7fdf5` and `64d45ca94c91` preserve the exact
  resize diagnostic and blacklist allocation failure, with the list unchanged
  at 128 entries. Reference failure-branch job `a9681c9770dc` preserves the
  same unchanged state. The separate reference log job `10c23bc0e3da` exited
  before serial output and is inconclusive; see `failure-gdb-reference/LOG-NOTE.md`.

## Open gates

- The initial NPROC geometry remains **DIFF-FAIL**: the 64-token reference run
  reports 7880 while the growth-candidate runs report 8029. Do not synthesize a
  reservation or value to close it.
- The slab-resident replacement-array path, post-buddy discard behavior, full
  NUMA/node assignment, general reservation geometry, and the reference serial
  failure diagnostic remain unimplemented or unverified. A successful 64-token
  boot and the Q35 matrix are not a full parity claim.
