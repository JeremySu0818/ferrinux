# VMA split failure ownership

Status: partially addressed in the combined recovery candidate on `35b9db26`; live promotion,
remaining failure injection, and the related `replace_all` gap stay open. The
unmodified `slab_mm_tests` baseline passes 8/8; see
`docs/evidence/allocator-recovery-20261228/vma-slab-mm-tests.log.gz`.

Pinned `__split_vma` (`mm/vma.c:553-637`) duplicates and preallocates the new
VMA, policy, and iterator before changing the original at `:612-617`. Failure
before `vma_complete` frees the new allocation and leaves the original VMA
unchanged. Rust `SlabMmStruct::split_vma` instead calls `set(idx, ...)` to shorten
the left record and then calls the fallible `insert(right)` without checking the
`set` result (or rolling back the left record).

Required cases:

1. A left-record write failure returns an error with the original VMA, slot
   order, map count, and backing object unchanged; no right VMA is inserted.
2. A right-allocation or right-record write failure restores the original left
   VMA exactly, including `vm_end`, `vm_pgoff`, and accounting, and releases any
   temporary right object exactly once. The existing `insert` error path also
   ignores a failed `pool.free`; that cleanup failure must not leak the temporary
   object or hide the original write error.
3. Successful split preserves sorted order, the right VMA's start/pgoff and
   flags, map count, and pool recycling; repeated split/teardown does not
   double-free.
4. Capacity and invalid-address failures retain the original VMA and do not
   consume a pool object. Use a one-object pool cache to force the right
   allocation to fail after the left `set`, proving that the original left VMA
   and all slots are restored rather than left truncated.
5. Compare the failure transition and final observations against the pinned
   `__split_vma` path through a real `VmaStore` consumer, not only a helper.

Do not silently ignore `set` failure or leave a truncated left VMA after a failed
right insertion. The repair must preserve the existing `VmaStore` interface and
old-record ownership on every error. A compatible implementation can allocate
and write the right record before modifying the left record, then free that
temporary right object if the left write fails; the ordinary `insert` path must
also check its cleanup free instead of discarding the error.

## Scratch repair and remaining boundaries

The candidate changes `SlabMmStruct::split_vma` to prepare and write the right
record through `alloc_record` before changing the left record. `alloc_record`
uses the new `BackedObjectPool::alloc_write` transaction, and the sorted slot
commit is a separate infallible step. This follows the pinned preparation
before the original VMA mutation at `mm/vma.c:568-617`; it is not a claim that
all Rust-only failure paths are now proven.

The regressions `split_right_allocation_failure_preserves_left` and
`split_preserves_order_pgoff_and_recycling` cover the reproduced allocation
failure, ordering, flags, left/right `vm_pgoff`, map count, and recycling. The
base trace is
`docs/evidence/allocator-recovery-20261228/recovery-candidate/vma-split-before.log.gz`;
the fixed candidate result is in
`docs/evidence/allocator-recovery-20261228/live-combined-workspace.log.gz`.

Still open:

- A left-record `set` failure after right preparation needs a forcing fixture;
  cleanup of the private right object can itself fail, and the dual-error
  ownership/retry contract is not proven.
- Invalid-address, capacity, left-write, and cleanup-failure cases still need
  independent failure-injection evidence through a real `VmaStore` caller.
- `SlabMmStruct::replace_all` now preflights old records/accounting and allocates
  fresh records before mutation. The permanent
  `replace_all_preflight_failures_preserve_original` regression covers insufficient
  `pool.inuse` and a short backing window, returning `-ENOMEM` with the original
  record and map count unchanged; `replace-all-preflight-probe.log.gz` preserves
  the scratch probes and `replace-preflight-focused.log.gz` the permanent result.
  Native lib/integration debug and release suites and Clippy pass. Debug workspace
  job `06e0b84419a8` passed 1,954 tests with zero failures or ignores and matching
  staged Rust inputs; its raw log is `replace-preflight-workspace.log.gz`. Full
  release workspace and affected Miri remain open. Post-preflight write/free fault
  injection, rollback of reused records after an unexpected failure, and
  retry/dual-error ownership remain open; the post-preflight `expect` calls are
  not evidence that those failures cannot occur. Full release workspace job
  `5529cd483792` passed 1,954 tests at committed revision `b148add7` with a
  clean source tree; its raw log is `replace-preflight-release-workspace.log.gz`.
  Affected Miri remains open. No safe post-preflight fault-injection hook was
  found in the current pool/model APIs. No in-tree production caller beyond
  tests was found.

## Subsequent candidate

The following candidate supersedes the earlier replace_all status. Verification remains open.

### Directional munmap repair

The pre-repair batch implementation built all survivors and called one batch
`replace_all`. In the pinned `vms_gather_munmap_vmas` (`mm/vma.c:1507-1642`), a
successful start split can remain committed when a later end split fails;
`end_split_failed` reattaches detached VMAs but does not undo that earlier split.
The disposable two-VMA/one-free-object probe
(`docs/evidence/replace-all-caller-20261228/multisplit-probe.log.gz`) recorded the
old Rust result `Ok(())` with two survivors where the pinned sequence fails the
second split allocation after committing the first. That log is baseline evidence,
not a passing test of the new implementation.

The working tree now performs directional splits in Linux order:

- `split_vma_below` allocates and writes a new left record before changing the
  original object or sorted index; the original object remains on the right.
- `split_vma_above` retains the existing right-split entry point for other
  callers while providing temporary storage for `do_munmap`.
- `VMA_STORAGE_CAP = MAX_VMAS + 2` provides temporary storage for both boundary
  splits. `MAX_VMAS` remains the logical limit for new mappings; it was not
  increased. Completed splits can therefore survive a later failure without
  fixed-array overflow.
- `do_munmap` marks target records without freeing them, validates every marked
  object, removes targets in address order with index adjustment, and applies
  `locked_vm` only after successful release. Failed later splits leave completed
  splits and all marked objects attached. Existing right-split recovery and
  `replace_all` tests remain present.
- New trait methods have compatibility defaults for external stores. Both
  in-tree stores (`MmStruct` and `SlabMmStruct`) have been migrated; the default
  start-split operation fails explicitly with `-ENOSYS` rather than simulating
  an unsupported operation. `try_get` and direct checked reads in the new
  `do_munmap` and directional split paths prevent backing read failures from
  being hidden; an explicit lib regression covers the short-window case. Older
  callers using the compatibility `get` API remain a separate audit item. The
  `do_mremap` initial lookup and subsequent record reads now use `try_get` and
  have a short-window regression; other lookup paths, including fixed-target
  intersection and area selection, remain subject to that audit.

The permanent matrix covers A/1, A/2, A/3, AB/2, AB/3, and AB/4 with the expected
return values, ranges, and page offsets. Additional tests cover backing object
identity, full-capacity temporary storage in both stores, inline `MmStruct`, and
retry/recycling after a later split failure. Native debug and release mmap suites
and Clippy pass in the working tree; their raw logs are being preserved under
`docs/evidence/directional-munmap-20261228/`.

Still open:

- A runtime C differential with independent `vm_area_dup` fault injection is not
  available in the repository. The pinned source expectations and Rust before/
  after probes do not substitute for that differential.
- Maple Tree, page-table, userfaultfd, and `MAP_FIXED` abort behavior remain
  unimplemented or unverified; no hardware-effect success is claimed.
- Original-record write failure, release failure, dual-error cleanup ownership,
  and direct pool-inuse observation still need dedicated failure-injection
  evidence. Post-release partial failure must not be described as rollback.
- Full workspace, affected Miri, payload/QEMU, and live SMP/IRQ/scheduler/CPU-
  hotplug/direct-C verification remain open. This working tree is not promoted.

## Read-error caller audit (open)

The `do_mremap` initial lookup and subsequent record reads were migrated to
`try_get` in commit `6b4afb74`, with a short-window regression. The remaining
read-error audit is explicitly scoped as follows:

- `do_mprotect`: the initial lookup, pre-mutation record preflight, coverage and
  post-split reads, `set`, and successful-path merge now use checked operations.
  Early coverage/permission errors skip merge when no prior write occurred and
  use checked range-scoped merge after a successful write. Unrelated records
  outside the modified coverage are not coalesced. Three-scenario, partial-merge,
  and outside-record regressions cover preservation and recovery; prior
  split/write failure atomicity and rollback/dual-error ownership remain open.
- `do_brk`: checked preflight, initial lookup, grow iteration, extend reads/`set`,
  and `[base, newbrk)` intersection now reject overlap or backing read failure
  with `oldbrk` before mutation. Extension requires the represented flags, file,
  and pgoff merge attributes to match; otherwise a new data VMA is allocated.
  The unrelated post-extension global merge is removed. `VM_MAYBE_GUARD`, policy,
  userfaultfd, and anonymous-VMA attributes and write failure atomicity remain
  open; represented `VM_SOFTDIRTY` sticky merge handling is covered separately.
- `do_mlock`: preflight, checked iteration and post-split reads, checked `set`,
  accounting after a successful write, and range-scoped successful-path merge
  are implemented; unrelated records outside the range are preserved, while
  split/write/merge failure atomicity remains open.
- `do_madvise`: the coverage walk, subsequent record reads, `set`, and final
  range-scoped merge now use checked operations with pre-mutation read
  validation; unrelated records outside the range are preserved, while original
  record write/release failure injection remains open.
- `mmap_region` / `do_mmap_inner` / `do_mremap`: fixed-target and region
  intersection calls now use `try_find_vma_intersection`. Grow-in-place
  `do_mremap` checks `set` before updating `locked_vm`; post-copy source cleanup
  follows the pinned best-effort result, while later failure ownership and
  `VM_ACCOUNT` accounting remain open.
- Address selection (`get_unmapped_area`, `get_unmapped_area_32bit`): checked
  lookup and iteration return `None` on backing read failure; production callers
  map that failure to `-ENOMEM`.
- `remap_file_pages`: checked source and contiguous-range iteration now returns
  `-ENOMEM` on backing read failure; missing sources, holes, and file/flag
  mismatches retain `-EINVAL`.
- Merge recovery (`try_merge_adjacent` / `insert_region`): failed removal now
  restores the current left record; earlier completed merges may persist.
  Production merge callers use checked or range-scoped operations; external
  compatibility defaults, rollback failure, and dual-error ownership remain open.
- `SlabMmStruct` compatibility `get`, `find_vma`, and `find_vma_intersection`
  methods still convert backing read failures to `None`; checked variants or an
  explicit error contract are required before those paths can be called
  failure-complete.

A temporary `do_madvise` probe (`docs/evidence/directional-munmap-20261228/madvise-read-before.log.gz`)
confirmed that an unreadable first VMA did not prevent a later VMA from being
modified: the call returned `-ENOMEM` after changing the second VMA’s flags from
`1` to `131073`. The fixture was restored. The candidate now preflights every
record with `try_get` before coverage or flag updates, checks subsequent reads
and `set`, and uses checked slab merging. The fixed regression passes in
`madvise-read-after.log.gz`; debug workspace job `acb01680759f` passed 1,954
tests with matching staged inputs. Full release workspace job `0a9e86906143`
also passed 1,954 tests at revision `9d2e2db7`; affected Miri remains open.

A disposable-export `MAP_FIXED_NOREPLACE` probe
(`docs/evidence/directional-munmap-20261228/mmap-noreplace-read-before.log.gz`)
showed a readable control returning `-EEXIST`, while an unreadable second VMA
returned `Ok(8192)` after extending the readable predecessor over it. The
candidate now checks region/fixed-target intersections and preflights every slab
record before `insert_region` merge decisions, while checking update and remove
results. The fixed regression covers both the real caller and direct insertion
in `mmap-noreplace-read-after.log.gz`. Merge write/remove failure atomicity and
remap_file_pages compatibility iteration stay open. Debug workspace job
`526ac18881ba` and full release workspace job `463a068dcd87` passed 1,954 tests
at revision `ab6d23a9`; Miri verification remains open.

A disposable-export `do_mprotect` probe
(`docs/evidence/directional-munmap-20261228/mprotect-read-before.log.gz`)
showed a short-window call returning `-ENOMEM` after changing A’s flags from
`113` to `114`; the readable control changed both VMAs. The candidate now
preflights records before coverage, checks initial/coverage/post-split reads and
`set`, and checks the successful-path merge. The fixed regression is in
`mprotect-read-after.log.gz`; `remap_file_pages` read-error paths stay open. Debug workspace job
`57cb771a8612` and full release workspace job `23c9ee417096` passed 1,954 tests
at revision `1fb5cc09`; Miri verification remains open.

A disposable-export `do_brk` probe
(`docs/evidence/directional-munmap-20261228/brk-read-before.log.gz`) showed a
readable following VMA inside the guard gap returning `oldbrk`, while the
unreadable record returned `0x3000` and extended A. The candidate now checks
all records before shrink/grow mutation, uses checked lookup and iteration, and
checks the extend-path `set`. The fixed regression is in `brk-read-after.log.gz`;
`remap_file_pages` read-error paths stay open. Debug workspace job `ba2659389355` and full release workspace job
`4dea0b82cd1f` passed 1,954 tests at revision `dbacdff0`; Miri verification
remains open.

A disposable-export `do_mlock` probe
(`docs/evidence/directional-munmap-20261228/mlock-read-before.log.gz`) showed a
short-window call returning `Ok(())` after locking A and setting `locked_vm` to
`1`; the readable control locked both and produced `locked_vm = 2`. The candidate
now preflights records, checks iteration and post-split reads and `set`, accounts
only after a successful write, and checks the successful-path merge. The fixed
regression is in `mlock-read-after.log.gz`; `remap_file_pages` read-error paths stay open. Debug workspace job
`06efe6d72c36` and full release workspace job `398c12dd0730` passed 1,954 tests
at revision `2e63310b`; Miri verification remains open.

A disposable-export address-selection probe
(`docs/evidence/directional-munmap-20261228/area-read-before.log.gz`) showed a
readable control choosing a high gap while the unreadable case returned `0x1000`,
the unreadable VMA’s own start. The candidate now uses checked lookup and
iteration in normal, top-down, and 32-bit selection and returns `None` on backing
read failure. The fixed regression covers both public selectors in
`area-read-after.log.gz`; `remap_file_pages` compatibility iteration stays open.
Debug workspace job `0ec04deb0ddc` and full release workspace job `dc2d00cc6a34`
passed 1,954 tests at revision `8967f706`; Miri verification remains open.

A disposable-export `remap_file_pages` probe
(`docs/evidence/directional-munmap-20261228/remap-read-before.log.gz`) showed a
readable shared-file control succeeding and merging, while an unreadable
contiguous successor returned `-EINVAL` with both records intact. The candidate
now uses checked source and contiguous-range iteration and returns `-ENOMEM` on
backing read failure. The fixed regression is in `remap-read-after.log.gz`.
Debug workspace job `9ff22d407b13` and full release workspace job `9237f92f700c`
passed 1,954 tests at revision `c202b3ba`; Miri verification remains open.

A disposable-export merge probe
(`docs/evidence/directional-munmap-20261228/merge-remove-read-bug.log.gz`) forced
`pool.inuse = 0`, causing `remove_at` to fail after a successful merge write and
leaving A extended over B. The candidate now restores the current left record on
remove failure in both merge paths. The fixed regressions in
`merge-remove-read-after.log.gz` cover `do_madvise` and `mmap_region` with
successful controls. Debug workspace job `c6d746e7201c` and full release workspace
job `b9b85fbcab7a` passed 1,954 tests at revision `97348e22`; `do_brk` and early
`do_mprotect` compatibility merge calls, rollback failure and dual-error ownership,
and Miri verification remain open.

A disposable-export `do_brk` overlap probe
(`docs/evidence/directional-munmap-20261228/brk-overlap-read-before.log.gz`)
showed an overlapping grow returning `0x3000` with A extended over B. The
candidate now checks `[base, newbrk)` with the checked intersection API and
returns `oldbrk` on overlap or backing read failure. The fixed regression is in
`brk-overlap-read-after.log.gz`. Debug workspace job `1f211c36941e` and full
release workspace job `eba843ae0cef` each passed 1,954 tests with zero failures
or ignores; the release job ran at committed revision `370e7a12` with a clean
source tree. The earlier overlap candidate's affected Miri verification remains open.

A disposable-export brk attribute/merge probe
(`docs/evidence/directional-munmap-20261228/brk-attributes-read-before.log.gz`)
showed a read-only brk VMA being extended in place. The candidate now checks the
represented flags, file, and pgoff attributes and allocates a new data VMA on
mismatch. `brk-global-merge-before.log.gz` also showed the old global merge
coalescing P/A and leaving them overlapping after a forced free failure. The
fixed logs cover compatible and incompatible extension and verify that only A is
extended without a global merge. Native lib/integration debug and release suites
and Clippy pass. Debug workspace job `6db9564e0522` passed 1,954 tests with zero
failures or ignores and matching staged Rust inputs; its raw log is
`brk-attributes-workspace.log.gz`. Full release workspace job `e3d4ca3e1972`
passed 1,954 tests at committed revision `90defe0f` with a clean source tree;
its raw log is `brk-attributes-release-workspace.log.gz`. Affected Miri
verification remains open. `VM_MAYBE_GUARD`/policy/uffd/anon merge attributes,
prior brk write failure atomicity, and live differential verification remain open;
represented `VM_SOFTDIRTY` handling is covered separately.

A disposable-export `do_mprotect` scope probe
(`docs/evidence/directional-munmap-20261228/scope-read-before.log.gz`) showed an
early error coalescing unrelated C/D records outside the requested range. The
candidate adds `try_merge_adjacent_range` and limits early and successful merges
to pairs touching the modified coverage. `scope-read-after.log.gz` and
`scope-slab-candidate.log.gz` verify C/D remain unchanged; the slab case also
checks legitimate A/B merging and forced-free rollback. Native lib/integration
debug and release suites and Clippy pass. Debug workspace job `bcfcca4a90d9`
passed 1,954 tests with zero failures or ignores and matching staged Rust inputs;
its raw log is `scope-workspace.log.gz`. Full release workspace and affected Miri
remain open. Full release workspace job `a0f93b2454c0` passed 1,954 tests at
committed revision `1031522f` with a clean source tree; its raw log is
`scope-release-workspace.log.gz`. Affected Miri remains open. The `do_madvise`
and `do_mlock` callers now use the same scoped operation.

A disposable-export sibling scope probe
(`docs/evidence/directional-munmap-20261228/sibling-read-before.log.gz`) showed
A-only `do_madvise` and `do_mlock` calls coalescing unrelated C/D records. The
candidate switches both final merge calls to `try_merge_adjacent_range`;
`sibling-read-after.log.gz` verifies C/D remain unchanged. Inline and slab
normal and forced-free regressions pass, along with native lib/integration debug
and release suites and Clippy. Debug workspace job `a844d30f75b9` passed 1,954
tests with zero failures or ignores and matching staged Rust inputs; its raw log
is `sibling-workspace.log.gz`. Full release workspace job `116a65d153d8` passed 1,954 tests at
committed revision `468207f9` with a clean source tree; its raw log is
`sibling-release-workspace.log.gz`. Affected Miri remains open. No production
global merge callers remain; compatibility defaults are retained for external
stores.

A disposable-export `do_mremap` set-failure probe
(`docs/evidence/directional-munmap-20261228/mremap-set-read-before.log.gz`)
showed grow-in-place returning success and increasing `locked_vm` despite a
failed `set`. The candidate checks `set` before updating locked accounting;
`mremap-set-read-after.log.gz` verifies `-ENOMEM` with the original VMA and
`locked_vm` unchanged. The permanent regression and native lib/integration debug
and release suites and Clippy pass. Debug workspace job `05438f4a0936` passed
1,954 tests with zero failures or ignores and matching staged Rust inputs; its
raw log is `mremap-set-workspace.log.gz`. Full release workspace job `18542ca7b029` passed 1,954 tests at
committed revision `31c3b632` with a clean source tree; its raw log is
`mremap-set-release-workspace.log.gz`. Affected Miri remains open. The move
path’s partial failure after target creation remains open. A scratch
`FailRemoveStore` probe (`mremap-move-unmap-retry.log.gz`) returns `-ENOMEM`
with source and target present. Pinned `unmap_source_vma` is best effort and
returns no error to the caller, so this is an unresolved differential conflict,
not an approved cleanup rule; a runtime C differential is required before
changing it.

A disposable-export sticky merge probe
(`docs/evidence/directional-munmap-20261228/sticky-read-before.log.gz`) showed
`mmap_region` leaving two records and dropping `VM_SOFTDIRTY` when adjacent VMAs
differed only by that flag. Pinned `VMA_IGNORE_MERGE_FLAGS` ignores sticky flags
for compatibility and propagates them to the merged VMA. The candidate applies
the represented sticky mask and union in inline/slab insertion, adjacent merge,
and brk paths. `sticky-focused.log.gz` covers previous-only, next-only, two-sided,
`do_madvise`, and forced-free rollback cases; native lib/integration debug and
release suites and Clippy pass. Debug workspace job `f5b9d08ab411` passed 1,954
tests with zero failures or ignores and matching staged Rust inputs; its raw log
is `sticky-workspace.log.gz`. Full release workspace job `880bc7188ac8` passed
1,954 tests at committed revision `c45f216d` with a clean source tree; its raw
log is `sticky-release-workspace.log.gz`. Affected Miri remains open.
`VM_MAYBE_GUARD`, policy, userfaultfd, and anonymous-VMA attributes remain
unmodeled.

A disposable-export early-`do_mprotect` probe
(`docs/evidence/directional-munmap-20261228/mprotect-early-read-before.log.gz`)
showed a normal control merging A/B on an early gap error and a forced-free case
leaving A extended over B with C attached. Pinned `do_mprotect_pkey` does not
run a global merge on those early exits. The final candidate tracks successful
access-flag writes: no-change early errors skip merging, while later errors use
checked merge so legitimate partial merges survive. The three-scenario and
partial regressions cover normal and forced-free controls; the latter restores
the current left record without losing the earlier flag update. Native
lib/integration debug and release suites and Clippy pass. Debug workspace job
`6941379d4545` passed 1,954 tests with zero failures or ignores and matching
final staged Rust inputs; its raw log is `mprotect-checked-workspace.log.gz`.
The intermediate removal-only job `b5d9fbee019b` is superseded. Full release
workspace job `01814f563120` passed 1,954 tests at committed revision `478a63ce`
with a clean source tree; its raw log is `mprotect-checked-release-workspace.log.gz`.
Affected Miri verification remains open. The `do_brk` merge caller and prior
mprotect write/split/merge rollback remain open.

The remap target-validation correction matches pinned `vrm_implies_new_addr()`
(`MREMAP_FIXED | MREMAP_DONTUNMAP`), requires `MREMAP_MAYMOVE` for every
target-implying request, and uses a hint for target selection only in that
case, matching `vrm_set_new_addr()`. Five `mmap_tests.rs` regressions cover
`DONTUNMAP` without `MAYMOVE`, null-target `DONTUNMAP` copying, wrapped `old_len`
resize rejection, the non-resize hint no-op, and blocked-growth hint ignoring.
Native debug/release pass 26 lib and 51 integration tests each, Clippy passes,
and final debug/release workspace logs
`remap-target-final-workspace.log.gz`/`remap-target-final-release-workspace.log.gz`
each pass 1,959 tests at base `89f31c4f`. Earlier `remap-target-*` 1,958-test
runs are intermediate and superseded. The broader `check_prep_vma`/remap audit,
source-overlap behavior, runtime C differential, and affected Miri remain open;
the move-path partial failure is unchanged.

The follow-up `check_prep_vma` correction skips the range bound for non-target
shrink/no-resize operations, uses the shrink-adjusted length for target remaps,
and returns `-EFAULT` for missing VMAs and reached bounds failures. Four
scenarios cover no-resize and shrink beyond the VMA, expansion errno, and a
missing VMA; the existing shrink-past-end assertion was corrected to the pinned
successful trim. Native debug/release pass 26 lib and 52 integration tests each,
Clippy passes, and `checkprep-workspace.log.gz`/`checkprep-release-workspace.log.gz`
each pass 1,960 tests at base `4860dbcc`. The broader remap audit, source-overlap
behavior, runtime C differential, and affected Miri remain open.

The `vrm_overlaps` follow-up adds the pinned wrapping range-overlap check before
source lookup. Three scenarios cover an overlapping missing source (`-EINVAL`),
a disjoint missing source (`-EFAULT`), and an existing-source overlap with no
mutation. Native debug/release pass 26 lib and 53 integration tests each, Clippy
passes, and `overlap-workspace.log.gz`/`overlap-release-workspace.log.gz` each
pass 1,961 tests at base `ea1edbf2`. Fixed-target replacement behavior, the
broader remap audit, runtime C differential, and affected Miri remain open.

The fixed-target follow-up unmaps the fixed destination before copying and
revalidates the source. Its success regression verifies the source flags and
`pgoff`; its removal-failure regression verifies `-ENOMEM` with both original
records intact and no target published. Native debug/release pass 27 lib and 54
integration tests each, Clippy passes, and
`fixed-target-workspace.log.gz`/`fixed-target-release-workspace.log.gz` each
pass 1,962 tests at base `8b646d6a`. The separate source-unmap best-effort
conflict, broader remap audit, runtime C differential, and affected Miri remain
open.

The guarded multi-VMA follow-up implements segment-wise fixed equal-length moves
with gap offsets, per-segment destination unmap and full source-segment coverage
revalidation, attribute and `pgoff` preservation, and source unmap unless
`DONTUNMAP` is set. Three regressions cover adjacent VMAs, preserved gaps, and
interior boundaries. Native debug/release pass 27 lib and 57 integration tests
each, Clippy passes, and
`multi-vma-guard-workspace.log.gz`/`multi-vma-guard-release-workspace.log.gz`
each pass 1,965 tests at base `786b76c4`. Earlier unguarded multi-VMA workspace
runs are intermediate. File-specific multi-move restrictions, capacity preflight,
later failure ownership, the source-unmap conflict, runtime C differential, and
affected Miri remain open.

The zero-length follow-up rejects private `old_len == 0` duplication before
mutation and skips the zero-length source unmap for shared/`MAYSHARE` mappings,
matching best-effort cleanup. Four regressions cover shared/private, fixed and
non-fixed wrapped-zero requests. Native debug/release pass 27 lib and 58
integration tests each, Clippy passes, and
`zero-old-len-workspace-retry.log.gz`/`zero-old-len-release-workspace.log.gz`
each pass 1,966 tests at base `b8c216e2`. The initial unrelated `llist::del_all`
failure and passing candidate/base checks are preserved. File-specific
restrictions, capacity preflight, later failure ownership, the source-unmap
conflict, runtime C differential, and affected Miri remain open.

The earlier map-count preflight used an incorrect normal headroom of
`+2` (corrected below) and `+5` with `DONTUNMAP`,
before destination unmap. Regressions cover 62/63/64 and 59/60 boundaries with
rejected records unchanged. Native debug/release pass 27 lib and 59 integration
tests each, Clippy is clean (the earlier warning is retained), and
`capacity-workspace.log.gz`/`capacity-release-workspace.log.gz` each pass 1,967
tests at base `3a71ed78`. Live `max_map_count` sysctl mapping, file-specific
restrictions, later failure ownership, the source-unmap conflict, runtime C
differential, and affected Miri remain open.

The `DONTUNMAP` lock-accounting follow-up clears `VM_LOCKED | VM_LOCKONFAULT`
on the old VMA after copying and subtracts copied locked pages only after a
successful clear, preserving the destination lock and initial `locked_vm`.
Regressions cover locked and unlocked sources. Native debug/release pass 27 lib
and 60 integration tests each, Clippy passes, and
`locked-workspace.log.gz`/`locked-release-workspace.log.gz` each pass 1,968
tests at base `71be1f51`. Self-merge behavior, live `max_map_count` sysctl
mapping, file-specific restrictions, later failure ownership, the source-unmap
conflict, runtime C differential, and affected Miri remain open.

A scratch `FailSetStore` probe (`lock-clear-failure-probe.log.gz`) shows that a
locked `DONTUNMAP` move whose source lock-clear write fails returns `-ENOMEM`
with source and target present and `locked_vm = 2`. Pinned flag clearing is
infallible under the mmap write lock; rollback and dual-error ownership remain
open, and no cleanup rule was changed.

The [heap and protection probes](../../evidence/directional-munmap-20261228/brk-protect/README.md)
supersede the intermediate 1,969-test brk-align logs. Heap failures return
the raw break. Growth distinguishes ordinary neighbors from downward stacks.
Protection changes merge only immediate neighbors of a changed record before
splitting. The slab test follows survivor addresses, failed release and reuse.
Advice and lock changes share this operation. Advice continues after gaps,
locking stops, and unlocking bypasses lock admission. Two-sided merge
preflight rejects insufficient release counts before changing either owner.
Both workspace profiles include 29 mmap unit tests and pass 2,013 tests.
Verify failures after preflight, rollback, live limits and syscall behavior,
the C differential and affected Miri before closure.

The [pinned VMA comparison](../../evidence/directional-munmap-20261228/brk-protect/README.md)
matches six directional unmap cases, twelve early limit checks (+4 or +5)
and three post-copy cleanup states. The [move-cleanup follow-up](../../evidence/directional-munmap-20261228/move-cleanup-20261229/README.md)
also runs pinned `move_vma` with both source-split allocation failures and
matches the destination return, surviving ranges, offsets, total pages and
locked pages. Rust now uses best-effort source cleanup without rolling back
the destination or double-charging it; a same-object retry and teardown
control passes. The earlier source-unmap return conflict is resolved only for
the represented VMA/locked-accounting path. Fixed shrink removes the tail
before copying, and fixed/hinted DONTUNMAP isolate locked subranges, clear
the old lock mask and avoid double charging. `VM_ACCOUNT` memory accounting,
file and huge-page constraints, real page-table moves, live syscall behavior
and affected Miri remain open.

Fresh private anonymous mappings and new heap VMAs now carry explicit
unfaulted state in both stores. Six pinned copy_vma cases match on object
identity, range and offset, including retained adjacent sources. Imported
records do not imply this state. Fault attachment, lineage, fork and
unlink remain open. MAP_FIXED admission errors preserve the old mapping.
Four pinned __mmap_region cases match after gathering and clearing. A
new object competes for space before target release. Allocation failure
leaves a gap and charges only surviving locked pages. Pre-clear charge
denial, actual PTE teardown, callbacks and dual-error cleanup remain open.

Miri job `fb1867c92eb6` predates the `do_mremap`, `do_madvise`, intersection,
`mprotect`, `brk`, `mlock`, address-selection, `remap_file_pages`, merge-recovery,
and brk-overlap fixes and has `matches_index: false`. It failed with target
SIGKILL after 17 completed tests, one started-but-unfinished test, and one
unreached test; its raw artifacts are under
`docs/evidence/directional-munmap-20261228/miri-fb1867c92eb6/`. Its result must
not be used for the latest inputs. A fresh Miri snapshot is required after
memory admission becomes available.

## Fixed replacement and file removal audit

The backed store now checks permanent slot capacity after discounting
detached records. The 64-entry bound still differs from Linux. Keep the
Maple Tree and page-table gates open. MADV_REMOVE no longer unmaps VMAs.
File-backed punches use an explicit file resolver and the VFS fallocate
path. The real mmap lock drop, userfaultfd removal, live file identities,
shared anonymous shmem backing and filesystem integration remain open.
See [the regression evidence](../../evidence/mm-audit-20261229/README.md).
