# Test plan — dynamic memblock region growth

## Discriminating inputs and expected transitions

1. **Capacity crossing through a real caller.** Issue 300 `alloc_range` requests
   of 24 bytes with 64-byte alignment. Each request reserves a distinct extent;
   the reserved array must double from 128 to at least 512 entries without
   losing flags, ordering, minimal merging, or `total_size` accounting.
2. **Replacement-array ownership.** Cross the memory-array boundary with 127
   small regions plus one large free region. The next disjoint add must copy the
   old 128 entries, allocate an 8 KiB replacement at `0x11fe000`, and reserve that
   extent in the reserved list.
3. **Pending-range exclusion.** Fill the reserved array with 128 entries outside
   a 64 KiB memory window. The next 24-byte allocation is `0x10ffc0`; the first
   growth search starts at `0x10ffd8` and cannot fit, so the fallback must place
   the 0x2000-byte replacement at `0x10d000`, below the pending range.
4. **Failure atomicity and retry.** Inject a null replacement allocation at the
   128-to-256 transition. The allocation caller returns zero, the error is
   `ResizeFailed { Reserved, 128, 256 }`, and every region, count, capacity and
   accounting field is unchanged. Retry with the same input and require progress.
5. **Removal growth.** At 128 entries, excise 0x40 bytes across a region boundary.
   Growth must happen before isolation; the replacement reservation (0x2000)
   and the 0x40 excision must both be reflected in `total_size`.
6. **Resize disabled.** Request growth with `can_resize=false`; require
   `ResizeDisabled`, zero allocation result, and an unchanged list.

## Executed evidence

- Baseline candidate job `758d96b844c5`: expected fixed-capacity failure on
  image `72dae221…`; raw log and input are in `baseline-candidate/`.
- Baseline reference job `9e1ece1cf2dd`: identical input reaches orderly
  shutdown with `CUR=7880`/`MAX=7880`; raw evidence is in `baseline-reference/`.
- Focused command: `cargo test -p memblock --test growth_tests` — six tests pass.
- Focused regression suites: `cargo test -p memblock` and
  `cargo test -p drivers-base --test system_tests` pass.
- Payload build job `d15537b823b1`: image `0e1dc6694e5d815fc9460332a8c8951b791c561d21d91d922dc07b8c77784589`;
  verification job `4d41622eafbf` and 64-token probe job `93f755f1a078` pass at
  the harness level. The probe still reports `CUR=8029`/`MAX=8029`, so NPROC
  remains DIFF-FAIL against the reference's 7880.

## Completed verification and remaining gates

- Full workspace exercise `550be4d7ca1c` passed 2,540 tests with zero failed
  and zero ignored; its staged identity is preserved in `workspace-final-inputs.txt`.
- Q35 matrix job `c96ae2af549b` passed 20/20 with no retries; raw evidence is
  in `matrix/`.
- Internal producer witnesses `80a0c9b8e24d` and `b9fae0b3d86c` confirm the
  actual replacement-array publication and reservation on both sides. They are
  intentional-kill diagnostics, not passing boot claims.
- Candidate failure state/log jobs `041617d7fdf5` and `64d45ca94c91` and the
  reference failure-branch job `a9681c9770dc` preserve unchanged-list failure
  behavior. The reference serial log attempt `10c23bc0e3da` is inconclusive;
  see `failure-gdb-reference/LOG-NOTE.md`.
- Keep slab-resident growth, post-buddy discard, full NUMA assignment, general
  reservation geometry, the reference serial failure diagnostic, and the NPROC
  DIFF-FAIL open.
