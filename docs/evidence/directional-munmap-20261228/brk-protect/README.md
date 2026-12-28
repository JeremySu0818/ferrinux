# Heap boundaries and per-VMA protection changes

Base `15c48a06898459e80621bb5fdf4150e93415f6db`, Linux v7.3.9
`d88db0afbbce4f1e9d73fcd16ec4ed872b6a5bc5`. Host model only.
Logs below use the suffix `.log.gz`. Commands run in rust/ unless noted.

- `before` runs `cargo test --locked -p mmap --test mmap_tests brk` on the
  intermediate brk-align code. Five failures expose two returns of 0x2000
  for a raw break of 0x1800, a same-page minimum violation, refusal to
  unmap across a hole and an ordinary mapping treated like a stack.
  `wrap-before` adds an empty-store request of u64::MAX that aligned to zero.
  Follow mm/mmap.c:117-216 and include/linux/mm.h:4426-4446. Compare the
  raw minimum and task limit before equality, use aligned range endpoints,
  publish before unmap and restore the exact break on failure. The existing
  stack test now maps a downward stack. An ordinary mapping one page above
  the requested end is tested separately and permits expansion.
- `protect-before` runs the same command with filter mprotect before the
  per-record fix. A denied second mapping left three records instead of four,
  a no-op coalesced mappings, and a partial change at capacity returned
  -ENOMEM. mm/mprotect.c:772-778,951-1015 and mm/vma.c:919-1097,1789-1822
  restrict each change to its immediate neighbors before trying splits.
  A right-only merge extends the right object. A two-sided merge keeps the
  left object. The walk resumes after the surviving mapping.
- `identity-before` and `identity-after` run
  `cargo test --locked -p mmap --lib mprotect_partial_merge_checked_recovery`.
  After fixing the merge, the start split still replaced the upper object.
  With new_below=1 its address survives. The same test checks pool counts,
  a left merge, teardown and injected release failure.
- `discovery-before` and `discovery-after` use
  `cargo test --locked -p mmap -- --list`. Removing the lib test opt-out adds
  28 unit cases. Three integration regressions were also added between lists.

## Intermediate verification

`debug` and `release` record `cargo test --locked -p mmap` with and without
`--release`, each 28 unit and 69 integration tests. `clippy` records
`cargo clippy --locked -p mmap --all-targets`. The crate was formatted with
`cargo fmt -p mmap`, including the twelve inherited formatting differences.
`cargo fmt --check -p mmap` passed. Workspace results on the staged inputs
were 2,005 passed per profile, zero failed, ignored or filtered. Both raw
logs include the 28 unit tests. Job `d4c9ea26cc08` ran the repository
`context.py --exercise` gate (`workspace`). Job `ba4091bdafa8` ran
`cargo test --workspace --release --locked` (`release-workspace`).
Its third line matches the SHA-256 of `git ls-files -s -- rust tools tests`
before launch and after completion.

These comparisons use pinned source, not a running C differential. No live
syscall, TLB, Maple Tree, rlimit, compat brk, shadow stack, security hook
or missing merge attribute coverage is implied. The model retains an earlier
flag change on failed release. A failure after two-sided merge preflight
and a failed restoration after a failed write still need ownership probes.
The Miri runner reported 3,353 MiB available against its default 13,312 MiB
admission threshold. No new Miri run was started.

## Shared flag changes

- The Linux `vma_complete` removal loop (mm/vma.c:427-453) releases the
  middle before the next mapping. The Rust backing pool can reject a free.
  `two-before` and `two-after` use `cargo test --locked -p mmap --lib mprotect_two_releases`
  with three owned objects and an injected in-use count of one. Previously
  one record disappeared before the error. Validation now preserves all
  three and the original flags. Restoring the count allows retry, sticky
  flag propagation, ordered removal, teardown and reuse. `lock-retry`
  extends the same test with a failed right merge, checking both addresses,
  charge, flags, successful retry and final unmap.
- `flags-before` uses `cargo test --locked -p mmap --test mmap_tests -- madvise mlock munlock`.
  Five failures distinguish whole-record advice, missed split exhaustion,
  skipped holes, spurious splits and an invalid permission check on unlock.
  `flags-after` runs `cargo test --locked -p mmap --no-fail-fast` on the
  intermediate repair. mm/madvise.c:151-192,1393-1465,1685-1757 changes
  just the intersection, continues across gaps and maps allocation failure
  to EAGAIN. Model-only backing failures outside split keep their existing
  errors. MADV_REMOVE still uses the existing unmap approximation. Page
  behavior, file hole punching and VM_DROPPABLE remain open.
- `limit-before` and `limit-after` run the mmap_tests target with filter
  `mlock_`. mm/mlock.c:467-566,578-605,619-655,685-703 and mm/internal.h:1158-1167
  distinguish the lock-only limit check from range validation. Holes stop
  this walk. Only changed pages affect the charge. Unlock clears both lock
  bits. Secret memory, DAX, gate mappings and population remain open.

The shared implementation passed 29 unit and 76 integration tests per
profile (`final-debug`, `final-release`) and the same formatting and lint
checks (`final-clippy`). Debug gate `a79e68b7933e` (`flags-workspace`) and
optimized job `4125bd14a73a` (`flags-release-workspace`) used the commands
above and passed 2,013 tests per profile including all 29 unit tests.
Zero failures, ignores or filtered tests. The optimized log's staged index
digest matched before and after the jobs.

## Remap preparation and Linux comparison

Run `python3 tools/oracle/vma/compare.py` from the root with a 64-bit
Linux C toolchain, make, liburcu, ASan and UBSan. The script checks the
reference HEAD, exports only pinned sources to temporary storage, builds
and runs the unmodified upstream tools/testing/vma suite (26/26), then
adds the probe to the userland driver. No kernel installation is involved.
`c-reference` records the build, injection sites, raw C and Rust rows and
comparison. `compare1` and `compare2` are intermediate runs. `c-negative`
records deliberate wrong offsets, missing cases, changed admission or
cleanup state and a failed child process. All were rejected.

- `do_vmi_munmap` in mm/vma.c ran with its real Maple Tree walk. Within
  mm/vma_init.c only, the test driver intercepts kmem_cache_alloc in
  vm_area_dup on the first or second call. All other allocations delegate
  to the upstream test allocator. The A and AB fixtures use the same inputs
  as `do_munmap_directional_capacity_matrix`. All six cases match on errno,
  count, ordered ranges, page offsets, mapped pages and locked pages (zero).
  Rust derives mapped pages from surviving records. The Linux harness
  maintains total_vm. Rust capacity simulates the failure point only.
- The early check in mm/mremap.c:1025-1110 reserves two slots for early
  unmaps **and** two for moving, plus one for DONTUNMAP. The C helper with
  a limit of 64 and the Rust fixed move agree at 59 through 64 with and
  without DONTUNMAP. This corrects the previous expectation at 62. The C
  late-check column is diagnostic only. Rust rechecks at each actual move.
- `copy_vma` followed by the pinned `unmap_source_vma` helper and Rust
  `mremap_copy_then_source_split_matrix` match on surviving ranges, count,
  mapped pages and offsets for both split failures and success. The helper
  invalidates its iterator on all three paths. Its return type is void.
  The follow-up `../move-cleanup-20261229/README.md` runs the pinned
  `move_vma` body with allocation failures and matches the destination
  return and locked accounting after the Rust best-effort cleanup repair.
  That userspace probe does not run real page-table moves, `vm_acct_memory`
  or a syscall; those accounting and runtime effects remain open.

`remap-before` and `remap-after` use `cargo test --locked -p mmap --no-fail-fast mremap`.
The four failures cover a published destination before failed shrink,
missing restrictions, pgoff overflow and stale source locks on hinted moves.
`early-before` runs `cargo test --locked -p mmap --test mmap_tests mremap`
with corrected limits and locked subranges. `early-after` runs the whole
crate with --no-fail-fast. Follow mm/mremap.c:1115-1166,1360-1446,1455-1542,
1781-1868. Isolating a locked subrange keeps both outer locks intact.

`move-debug`, `move-release` and `move-clippy` use the same crate commands
above. Both profiles pass 30 unit and 81 integration tests, fmt and
Clippy pass. Jobs `0b6ac8baca3a` and `a1e5cf098a11` passed 2,019 workspace
tests each, zero failed, ignored or filtered. `move-workspace` and
`move-release-workspace` retain the raw logs. The optimized input digest
matches the staged rust, tools and tests before and after execution.

## Admission and anonymous copies

In mm/mmap.c:338-558, fixed address alignment, NOREPLACE overlap and
file or anonymous admission precede overlap removal. A rejected mapping
used to discard the locked original. See `fixed-before`. Read-only shared
swap mappings pass the write-specific check. Noexec also limits MAYEXEC.
Late allocation abort and MAP_SHARED_VALIDATE or MAP_DROPPABLE semantics
remain open.

Private anonymous mappings use address-derived offsets. File offset tests
now exercise actual file records, with anonymous controls and distinct
protections where fixtures need separate neighbors. See `anon-intermediate`
for seven incompatible expectations. The 64-byte backing record uses byte
41 for known unfaulted private anonymous state. Old zero padding decodes
as unknown. Rust VmArea remains 48 bytes on the tested x86-64 host.
Rust struct literals and VmaStore implementors must supply the new field
and insert_mapping method respectively. Split copies preserve the field.
Merges require both inputs to be known unfaulted to keep it.

Job `977d6732d607` ran the comparison command above. See `anon-c` for
26/26 upstream tests and 27 matching comparisons. Six new cases in
mm/vma.c:2001-2093 exercise a fresh anonymous page with destinations on
either side and at a distance, with and without source retention. The
SLUB test compares backing identity, bounds and page offset before source
cleanup, then checks teardown. Changed identity and a missing row both
fail comparison in `anon-negative`. The same crate commands pass 115 tests
per profile and lint checks in `anon-debug`, `anon-release`, `anon-clippy`.

Jobs `b0615c942cc4` and `34e47b3c0488` passed 2,023 workspace tests each
with zero failures, ignored or filtered tests. The staged rust, tools and
tests digest matches the optimized log before and after both jobs.

## Fixed replacement after clearing

The two earlier replacement probes (`replace-before`, `replace-full-before`)
show premature backing reuse on success and false success at exhaustion.
In mm/vma.c:2547-2567,2599-2665,2723-2758,2927-3005 the distinction is
whether clear_ptes is still set. Setup calls vms_clean_up_area before
vm_area_alloc. By allocation time the old mappings have been closed.
On failure the operation leaves a gap. Earlier admission failures retain
the original. The Rust slab path allocates while all targets are live,
then releases them in address order. Mergeable neighbors avoid the new
allocation. Lock charges follow each successful removal.

The first harness attempt (`fixed-c1`, job `45bc9f62697f`) was terminated
after reproducing a single-thread mutex deadlock at mtree_destroy in
cleanup_mm under GDB (`fixed-gdb`). The fixed fixture now uses MM_MT_FLAGS
from include/linux/mm_types.h and kernel/fork.c with serialized access
and __mt_destroy. In `fixed-c2` job `37769ff1fed6` the stock userspace
vma_supports_mlock always returned false. This run only compared the
previous 27 cases. The final fixture supplies a locked VMA directly via
alloc_and_link_vma, with matching total_vm and locked_vm. Job `2cdc0a38f7ca`
(`fixed-c3`) demonstrated the Rust identity mismatch. The interceptor
in mm/vma_init.c also fails one vm_area_alloc when requested.

Job `be91e93dffdb` (`fixed-c`) passes 26/26 stock tests and 31 matching
comparisons. Four new rows cover complete and middle-page replacement,
with successful allocation and ENOMEM. Compare result, count, lock charge,
ordered bounds, offsets, retained object identity and lock state. Wrong
charge and omitted case are rejected in `fixed-negative`. Rust additionally
tests retry, object reuse and merging at exhaustion. The intermediate
`fixed4` run exposed a two-object remap_file_pages control relying on
premature reuse. Retain the two-object exhaustion and short-read cases
alongside a three-object success control. The crate commands above pass
116 tests per profile, fmt and Clippy (`fixed-debug`, `fixed-release`,
`fixed-clippy`). Page tables, callbacks, charge admission and secondary
cleanup errors require separate verification.

Jobs `a6a2b29697e5` and `a8fbffcdf5d0` passed 2,024 workspace tests each
with zero failures, ignored or filtered tests. The staged source digest
matched before and after both jobs. See `fixed-workspace` and
`fixed-release-workspace`.

## In-place expansion

Pinned mm/mremap.c:1545-1609 and mm/vma.c:1898-1924 permit expansion
of a suffix. When the gap is filled, vma_merge_extend also absorbs a
compatible right neighbor. The old Rust path updated the left end alone.
`grow-before` ran cargo test --locked -p mmap --lib remap_growth_matrix
-- --nocapture and exposed success despite injected release failure.
`grow-c1` captured the four C observations and rejected an absent Rust
test while it was being added. Job `e18b6b8c42db` in `grow-c` passes
26/26 stock tests and all 35 comparisons. The four new rows compare
expand_vma_in_place to slab do_mremap on count, lock charge, left object
identity, end and offset with a partial or filled gap and differing or
matching write permission. Rust additionally checks rollback, retry and
pool reuse. `grow-debug`, `grow-release` and `grow-clippy` cover 117 tests
per profile and lint checks. The accounting helpers run in the upstream
userspace harness, without kernel memory pressure or actual page tables.

Final jobs `80dde94633f6` and `7c3444b6aea5` passed 2,025 workspace tests
each with zero failures, ignored or filtered tests. Both included 33 mmap
unit tests. The staged input digest matched before and after both jobs.
See `grow-workspace` and `grow-release-workspace`.
