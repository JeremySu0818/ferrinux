# Directional `do_munmap` repair evidence — 2026-12-28

Base for the pre-repair probe: the consolidated resume patch from the local
handoff, combining the recovery lineage through `20a2cc28` with the directional
implementation in the main checkout. The staged `main` candidate is not promoted.

## Baseline and fixed matrix

`matrix-before.log.gz` records the old batch implementation. A/2, AB/2, and
AB/3 incorrectly returned `Ok(())` with final survivors instead of the pinned
partial/original states. A/1 preserved the original after `-ENOMEM`; A/3 and
AB/4 returned success with the expected values but did not prove split object
identity.

`matrix-after.log.gz` records the fixed run through the real `do_munmap` caller:

| case | return | ranges `(start,end,pgoff)` |
|---|---|---|
| A/1 | `-ENOMEM` | `[1,5)@0` |
| A/2 | `-ENOMEM` | `[1,3)@0 [3,5)@2` |
| A/3 | success | `[1,3)@0 [4,5)@3` |
| AB/2 | `-ENOMEM` | `[1,5)@0 [5,9)@0` |
| AB/3 | `-ENOMEM` | `[1,3)@0 [3,5)@2 [5,9)@0` |
| AB/4 | success | `[1,3)@0 [7,9)@2` |

Addresses in the table are in units of `0x1000`; ranges are half-open.

`identity.log.gz` checks actual backing slot identities: new left/right split
records survive successful splits, original detached records are released, and
a failed later split retains the completed start split and original objects.
`full-capacity.log.gz` covers 65-slot failure and 64-slot success with temporary
storage above the logical limit in both backed and inline stores.
`retry.log.gz` covers retry after a later split failure and recycling of the
neighboring object.

## Implemented contract

`VMA_STORAGE_CAP = MAX_VMAS + 2` is temporary storage for two boundary splits;
`MAX_VMAS` remains the logical new-mapping limit. `split_vma_below` allocates
and writes the new left record before changing the original or sorted index.
`split_vma_above` preserves the existing right-split entry point for other
callers while allowing temporary storage for `do_munmap`. Target records are
marked without being freed, validated, and removed in address order with index
adjustment. `locked_vm` is changed only after successful release. Existing
right-split and `replace_all` recovery code remains present.

New trait methods have compatibility defaults for external stores; both
in-tree stores are migrated. The default start-split operation returns
`-ENOSYS` rather than simulating an unsupported operation.

## Gates and remaining gaps

- `native-debug.log.gz` and `native-release.log.gz`: all 46 mmap tests pass in
  each profile (6 boundaries + 21 mmap + 19 slab tests).
- `clippy.log.gz`: `cargo clippy --locked -p mmap --all-targets -- -D warnings`
  passes.
- `main-workspace.log.gz`: job `298983c7ddc4` passed 1,954 tests with zero
  failures and zero ignores; all 10 staged Rust blob identities matched and the
  original log was reviewed and acknowledged.
- `checked-read.log.gz`: the explicit lib regression passes. It shortens the
  backing window after slab creation and verifies that `do_munmap` returns
  `-ENOMEM` instead of treating the unreadable VMA as absent, then preserves the
  original record and recycling path. Its Miri run remains pending.
- `mremap-read-before.log.gz` and `mremap-read-after.log.gz`: the older
  `do_mremap` lookup returned `-EINVAL` for a backing read failure; the checked
  caller now returns `-ENOMEM` and preserves the original VMA. The full mmap
  debug suite also passes after this caller fix. Its fresh workspace and Miri
  runs remain pending.
- `madvise-read-before.log.gz`: a temporary probe showed `do_madvise` returning
  `-ENOMEM` after changing the second VMA’s flags from `1` to `131073` when the
  first VMA’s read failed. The fixture was restored.
- `madvise-read-after.log.gz`: the checked preflight regression passes. The
  caller now validates every record before coverage or flag updates, uses
  checked coverage/subsequent reads and `set`, and propagates slab merge
  failures. `madvise-native-debug.log.gz` and `madvise-native-release.log.gz`
  each pass 46 integration tests; `madvise-clippy.log.gz` passes. The checked
  merge is scoped to `do_madvise`; unrelated `do_mprotect`, `do_mlock`, and
  `do_brk` merge behavior is unchanged. `madvise-workspace.log.gz` records job
  `acb01680759f`: exit 0, 1,954 passed tests in 351 result blocks, zero failed
  and zero ignored, with both staged Rust blob identities matching the index.
  `madvise-release-workspace.log.gz` records job `0a9e86906143` at revision
  `9d2e2db7`: `cd rust && cargo test --workspace --release --locked` exited 0
  with 1,954 passed tests, zero failed and zero ignored. Its raw SHA-256 is
  `dd89348b8bf39f3eb5b7dd4c6665633e294d495c3988b6c4defaa249125a1bfe`.
  Affected Miri and live integration verification remain pending.
- `madvise-fmt-base.log.gz` and `madvise-fmt-final.log.gz` record that
  `cargo fmt --check -p mmap` fails at both `HEAD` and the candidate because of
  pre-existing formatting in unchanged files. No formatting-only reformat is
  included.
- `mmap-noreplace-read-before.log.gz`: a disposable-export probe showed a
  readable `MAP_FIXED_NOREPLACE` control returning `-EEXIST`, while an unreadable
  second VMA returned `Ok(8192)` after extending the readable predecessor over
  it. `mmap-noreplace-read-after.log.gz` covers the fixed caller and direct
  `insert_region`: both short-window cases return `-ENOMEM` with both records
  unchanged, and the readable control remains `-EEXIST`.
  `mmap-intersection-native-debug.log.gz` and
  `mmap-intersection-native-release.log.gz` each pass 46 integration tests;
  `mmap-intersection-clippy.log.gz` passes. `mmap-intersection-fmt-base.log.gz`
  and `mmap-intersection-fmt-final.log.gz` preserve the same pre-existing fmt
  failure at the exact base and candidate. `mmap-intersection-workspace.log.gz`
  records job `526ac18881ba`: exit 0, 1,954 passed tests in 351 result blocks,
  zero failed and zero ignored, with both staged Rust blob identities matching
  the index. `mmap-intersection-release-workspace.log.gz` records job
  `463a068dcd87` at revision `ab6d23a9`: the full release workspace exited 0
  with 1,954 passed tests, zero failed and zero ignored. Its raw SHA-256 is
  `bbcb9e0ce8b886f31842ad0bf50f00f157e5517c170b29f2a29c9a60cf0979d6`.
  Affected Miri and live integration verification remain pending.
- `mprotect-read-before.log.gz`: a disposable-export probe showed `do_mprotect`
  returning `-ENOMEM` after changing A’s flags from `113` to `114` when B was
  unreadable; the readable control changed both VMAs. `mprotect-read-after.log.gz`
  verifies the fixed preflight leaves both records unchanged in the short-window
  case and preserves the readable control. `mprotect-native-debug.log.gz` and
  `mprotect-native-release.log.gz` each pass 46 integration tests;
  `mprotect-clippy.log.gz` passes. `mprotect-fmt-base.log.gz` and
  `mprotect-fmt-final.log.gz` preserve the pre-existing fmt failure at the exact
  base and candidate. `mprotect-workspace.log.gz` records job `57cb771a8612`:
  exit 0, 1,954 passed tests in 351 result blocks, zero failed and zero ignored,
  with both staged Rust blob identities matching the index. Miri runs for this
  caller remain pending.
  `mprotect-release-workspace.log.gz` records job `23c9ee417096` at revision
  `1fb5cc09`: the full release workspace exited 0 with 1,954 passed tests, zero
  failed and zero ignored. Its raw SHA-256 is
  `1dd991fa82ba6cac229237d5ba688a407eb7e99c7750b3163453fc56da6fa335`.
  Affected Miri and live integration verification remain pending.
- `brk-read-before.log.gz`: a disposable-export probe showed a readable
  following VMA inside the guard gap returning `oldbrk` (`0x2000`), while the
  unreadable record returned `0x3000` and extended A to `0x3000`.
  `brk-read-after.log.gz` verifies the fixed checked lookup/iteration returns
  `oldbrk` with A, B, and `brk` unchanged in the short-window case and preserves
  the readable control. `brk-native-debug.log.gz` and
  `brk-native-release.log.gz` each pass 46 integration tests;
  `brk-clippy.log.gz` passes. `brk-fmt-base.log.gz` and `brk-fmt-final.log.gz`
  preserve the pre-existing fmt failure at the exact base and candidate.
  `brk-workspace.log.gz` records job `ba2659389355`: exit 0, 1,954 passed tests
  in 351 result blocks, zero failed and zero ignored, with both staged Rust blob
  identities matching the index. `brk-release-workspace.log.gz` records job
  `4dea0b82cd1f` at revision `dbacdff0`: the full release workspace exited 0
  with 1,954 passed tests, zero failed and zero ignored. Its raw SHA-256 is
  `8be78c4fcab1858ade952bfc2b41b185dbee8bb78b5d2edf84c97fa95e43d71a`.
  Affected Miri and live integration verification remain pending.
- `mlock-read-before.log.gz`: a disposable-export probe showed `do_mlock`
  returning `Ok(())` after locking A and setting `locked_vm` to `1` when B was
  unreadable; the readable control locked both and produced `locked_vm = 2`.
  `mlock-read-after.log.gz` verifies the fixed preflight returns `-ENOMEM` with
  flags and `locked_vm` unchanged in the short-window case and preserves the
  readable control. `mlock-native-debug.log.gz` and
  `mlock-native-release.log.gz` each pass 46 integration tests;
  `mlock-clippy.log.gz` passes. `mlock-fmt-base.log.gz` and `mlock-fmt-final.log.gz`
  preserve the pre-existing fmt failure at the exact base and candidate.
  `mlock-workspace.log.gz` records job `06efe6d72c36`: exit 0, 1,954 passed tests
  in 351 result blocks, zero failed and zero ignored, with both staged Rust blob
  identities matching the index. `mlock-release-workspace.log.gz` records job
  `398c12dd0730` at revision `2e63310b`: the full release workspace exited 0
  with 1,954 passed tests, zero failed and zero ignored. Its raw SHA-256 is
  `7b1e47bb82731a229f4993d541eeb3e430ddb1abb7a1231a9312d08df6cb4bee`.
  Affected Miri and live integration verification remain pending.
- `area-read-before.log.gz`: a disposable-export probe showed a readable control
  choosing a high gap while the unreadable case returned `0x1000`, the unreadable
  VMA’s own start. `area-read-after.log.gz` verifies both public selectors return
  `None` for unreadable records in normal and 32-bit modes while preserving the
  readable controls. `area-native-debug.log.gz` and
  `area-native-release.log.gz` each pass 46 integration tests;
  `area-clippy.log.gz` passes. `area-fmt-base.log.gz` and `area-fmt-final.log.gz`
  preserve the pre-existing fmt failure at the exact base and candidate.
  `area-workspace.log.gz` records job `0ec04deb0ddc`: exit 0, 1,954 passed tests
  in 351 result blocks, zero failed and zero ignored, with both staged Rust blob
  identities matching the index. `area-release-workspace.log.gz` records job
  `dc2d00cc6a34` at revision `8967f706`: the full release workspace exited 0
  with 1,954 passed tests, zero failed and zero ignored. Its raw SHA-256 is
  `b134d02c2c4ea8d2d37d4a3246e409ecb9b3fc1a4dd17672775e031f30156bd8`.
  Affected Miri and live integration verification remain pending.
- `remap-read-before.log.gz`: a disposable-export probe showed a readable
  shared-file control succeeding and merging, while an unreadable contiguous
  successor returned `-EINVAL` with both records intact. `remap-read-after.log.gz`
  verifies the fixed checked iteration returns `-ENOMEM` with both records
  unchanged and preserves the readable control. `remap-native-debug.log.gz` and
  `remap-native-release.log.gz` each pass 46 integration tests;
  `remap-clippy.log.gz` passes. `remap-fmt-base.log.gz` and `remap-fmt-final.log.gz`
  preserve the pre-existing fmt failure at the exact base and candidate.
  `remap-workspace.log.gz` records job `9ff22d407b13`: exit 0, 1,954 passed tests
  in 351 result blocks, zero failed and zero ignored, with both staged Rust blob
  identities matching the index. `remap-release-workspace.log.gz` records job
  `9237f92f700c` at revision `c202b3ba`: the full release workspace exited 0
  with 1,954 passed tests, zero failed and zero ignored. Its raw SHA-256 is
  `637a557090f36e0e7c77508c76cf9efe5df9e8b5f6348d214121230a63466014`.
  Affected Miri and live integration verification remain pending.
- `merge-remove-read-before.log.gz` and `merge-remove-read-bug.log.gz`: forcing
  `pool.inuse = 0` made `remove_at` fail after a successful merge write, leaving
  A extended over B. `merge-remove-read-after.log.gz` verifies the fixed rollback
  restores the left record in both `do_madvise` and `mmap_region`, with successful
  merge controls. `merge-native-debug.log.gz` and `merge-native-release.log.gz`
  each pass 46 integration tests; `merge-clippy.log.gz` passes.
  `merge-fmt-base.log.gz` and `merge-fmt-final.log.gz` preserve the pre-existing
  fmt failure at the exact base and candidate. `merge-workspace.log.gz` records
  job `c6d746e7201c`: exit 0, 1,954 passed tests in 351 result blocks, zero failed
  and zero ignored, with the staged Rust blob identity matching the index. The
  full release workspace job `b9b85fbcab7a` at revision `97348e22` exited 0
  with 1,954 passed tests, zero failed and zero ignored. Its raw SHA-256 is
  `a468113a19d33eaa24df3657f6d93bb257b70e7d28894b7c07f5b5c227766ec2`.
  Affected Miri and live integration verification remain pending. `do_brk` and
  early `do_mprotect` compatibility merge calls remain follow-up work.
- `brk-overlap-read-before.log.gz`: a disposable-export probe showed an
  overlapping grow returning `0x3000` with A extended over B.
  `brk-overlap-read-after.log.gz` verifies the fixed intersection check returns
  `oldbrk` with both records unchanged and preserves the no-overlap control.
  `brk-overlap-native-debug.log.gz` and `brk-overlap-native-release.log.gz` each
  pass 46 integration tests; `brk-overlap-clippy.log.gz` passes.
  `brk-overlap-fmt-base.log.gz` and `brk-overlap-fmt-final.log.gz` preserve the
  pre-existing fmt failure at the exact base and candidate. `brk-overlap-workspace.log.gz`
  records debug workspace job `1f211c36941e`: exit 0, 1,954 passed tests in 351
  result blocks, zero failed and zero ignored, with both staged Rust blob identities
  matching the index. Its raw SHA-256 is
  `78f8a77cd13237d4f6899dee64e3f0589baed486c020369172b0991c4de62f28`.
  `brk-overlap-release-workspace.log.gz` records job `eba843ae0cef` at revision
  `370e7a12`: the full release workspace exited 0 with 1,954 passed tests, zero
  failed and zero ignored. Its raw SHA-256 is
  `935c19d1ce5bba8ac92d78068455185e6af91968761ea277ea231b7c191b2b9e`.
  Affected Miri remains pending. The workspace uses `mmap` with `test = false`;
  the focused `brk-overlap-read-after.log.gz` remains the regression evidence.
- `brk-attributes-read-before.log.gz` shows a read-only brk VMA being extended
  in place. The candidate checks the represented flags, file, and pgoff merge
  attributes and allocates a new data VMA on mismatch; `brk-attributes-read-after.log.gz`
  verifies the original record remains unchanged and the new record is inserted.
  `brk-global-merge-before.log.gz` shows the old post-extension global merge
  coalescing P/A normally and leaving them overlapping after a forced free
  failure. `brk-global-merge-after.log.gz` verifies P remains unchanged and only
  A is extended in both controls. The earlier overlap fixture was corrected to
  use compatible brk attributes. `brk-attributes-focused.log.gz` passes the four
  brk tests; `brk-attributes-lib-debug.log.gz` and `brk-attributes-lib-release.log.gz`
  each pass 16 lib tests; native debug and release each pass 46 integration tests;
  `brk-attributes-clippy.log.gz` passes. `brk-attributes-fmt-base.log.gz` and
  `brk-attributes-fmt-final.log.gz` preserve the pre-existing fmt failure.
  `brk-attributes-workspace.log.gz` records job `6db9564e0522`: exit 0, 1,954
  passed tests in 351 result blocks, zero failed and zero ignored, with both
  staged Rust blob identities matching the index. Its raw SHA-256 is
  `c2c3f4ce6f237b0e87eba2622ba7bac50c2e0cfa61e41ea6a2a1d5e23878ab50`.
  The workspace uses `mmap` with `test = false`; the focused brk logs remain the
  regression evidence. `brk-attributes-release-workspace.log.gz` records job
  `e3d4ca3e1972` at revision `90defe0f`: the full release workspace exited 0
  with 1,954 passed tests, zero failed and zero ignored. Its raw SHA-256 is
  `9630dce2660971a96aec6b1805f472c42236381129f61b1e08ccfeac7158a272`.
  Affected Miri remains pending. `VM_MAYBE_GUARD`/policy/uffd/anon merge
  attributes and live differential verification remain open; represented
  `VM_SOFTDIRTY` handling is covered below.
- `sticky-read-before.log.gz` shows `mmap_region` leaving two records and dropping
  `VM_SOFTDIRTY` when adjacent VMAs differ only by that sticky flag. The candidate
  ignores represented sticky flags for merge compatibility and unions them into
  the result; `sticky-read-after.log.gz` and `sticky-slab-candidate.log.gz` verify
  one merged record in inline and slab stores. `sticky-focused.log.gz` covers
  previous-only, next-only, two-sided, `do_madvise`, and forced-free rollback
  cases. `sticky-lib-debug.log.gz` and `sticky-lib-release.log.gz` each pass 20 lib
  tests; native debug and release each pass 46 integration tests;
  `sticky-clippy.log.gz` passes. `sticky-fmt-base.log.gz` and
  `sticky-fmt-final.log.gz` preserve the pre-existing fmt failure.
  `sticky-workspace.log.gz` records job `f5b9d08ab411`: exit 0, 1,954 passed tests
  in 351 result blocks, zero failed and zero ignored, with both staged Rust blob
  identities matching the index. Its raw SHA-256 is
  `d6f946d8b4f4af418286a849066667fdae911bfdd8cd4d07c7c41a4842ba2e29`.
  The workspace uses `mmap` with `test = false`; the focused sticky logs remain
  the regression evidence. `sticky-release-workspace.log.gz` records job
  `880bc7188ac8` at revision `c45f216d`: the full release workspace exited 0
  with 1,954 passed tests, zero failed and zero ignored. Its raw SHA-256 is
  `bbfc3512f309a12653a5d35c6d392cfb0d83474bb6f9495b3c26b1b2e43c4645`.
  Affected Miri remains pending. `VM_MAYBE_GUARD`, policy, userfaultfd, and
  anonymous-VMA attributes remain unmodeled.
- `scope-read-before.log.gz` shows `do_mprotect` merging unrelated C/D records
  outside the requested range after an earlier flag update. The candidate adds
  `try_merge_adjacent_range` and uses it for early-error and successful merges,
  preserving legitimate partial merges without coalescing unrelated VMAs.
  `scope-read-after.log.gz` and `scope-slab-candidate.log.gz` verify C/D remain
  unchanged; `scope-focused.log.gz` and `scope-inline-focused.log.gz` cover
  inline and slab normal and forced-free rollback cases. `scope-lib-debug.log.gz`
  and `scope-lib-release.log.gz` each pass 23 lib tests; native debug and release
  each pass 46 integration tests; `scope-clippy.log.gz` passes.
  `scope-fmt-base.log.gz` and `scope-fmt-final.log.gz` preserve the pre-existing
  fmt failure. `scope-workspace.log.gz` records job `bcfcca4a90d9`: exit 0,
  1,954 passed tests in 351 result blocks, zero failed and zero ignored, with
  both staged Rust blob identities matching the index. Its raw SHA-256 is
  `20ff700c16510e09906ea3b8ff0552ff904502083d311edc6d0f6665be7b7a12`.
  The workspace uses `mmap` with `test = false`; the focused scope logs remain
  the regression evidence. Full release workspace and affected Miri remain
  `scope-release-workspace.log.gz` records job `a0f93b2454c0` at revision
  `1031522f`: the full release workspace exited 0 with 1,954 passed tests, zero
  failed and zero ignored. Its raw SHA-256 is
  `1d6a32511af186091263762ae74da91b045b44e93ac2aa72c65ffee7bc8444f2`.
  Affected Miri remains pending. The `do_madvise` and `do_mlock` global merge
  callers remain follow-up.
- `sibling-read-before.log.gz` shows A-only `do_madvise` and `do_mlock` calls
  coalescing unrelated C/D records. The candidate switches both final merge
  calls to `try_merge_adjacent_range`; `sibling-read-after.log.gz` verifies C/D
  remain unchanged. `sibling-inline-focused.log.gz` and
  `sibling-slab-focused.log.gz` cover inline and slab normal and forced-free
  cases. `sibling-lib-debug.log.gz` and `sibling-lib-release.log.gz` each pass
  25 lib tests; native debug and release each pass 46 integration tests;
  `sibling-clippy.log.gz` passes. `sibling-fmt-base.log.gz` and
  `sibling-fmt-final.log.gz` preserve the pre-existing fmt failure.
  `sibling-workspace.log.gz` records job `a844d30f75b9`: exit 0, 1,954 passed
  tests in 351 result blocks, zero failed and zero ignored, with both staged
  Rust blob identities matching the index. Its raw SHA-256 is
  `2a8d66f8ddac9b511606d9f77ae9d7f2fb3879a82f26de6b99f4a8fcb41be59d`.
  The workspace uses `mmap` with `test = false`; the focused sibling logs remain
  the regression evidence. Full release workspace and affected Miri remain
  `sibling-release-workspace.log.gz` records job `116a65d153d8` at revision
  `468207f9`: the full release workspace exited 0 with 1,954 passed tests, zero
  failed and zero ignored. Its raw SHA-256 is
  `0a11f96daf658cbe8b6f24427e13bd7f9c6d1b92d08f451283fa727b942b684f`.
  Affected Miri remains pending. No production global merge callers remain;
  compatibility defaults are retained for external stores.
- `mremap-set-read-before.log.gz` shows a `FailSetStore` making grow-in-place
  `do_mremap` return success and increment `locked_vm` despite a failed write.
  The candidate checks `set` before updating locked accounting;
  `mremap-set-read-after.log.gz` verifies `-ENOMEM` with the original VMA and
  `locked_vm` unchanged. `mremap-set-focused.log.gz` preserves the permanent
  regression. `mremap-set-lib-debug.log.gz` and `mremap-set-lib-release.log.gz`
  each pass 26 lib tests; native debug and release each pass 46 integration
  tests; `mremap-set-clippy.log.gz` passes. `mremap-set-fmt-base.log.gz` and
  `mremap-set-fmt-final.log.gz` preserve the pre-existing fmt failure.
  `mremap-set-workspace.log.gz` records job `05438f4a0936`: exit 0, 1,954 passed
  tests in 351 result blocks, zero failed and zero ignored, with both staged
  Rust blob identities matching the index. Its raw SHA-256 is
  `20bff5105e246a972f0362d6cb97cf038a5b34ffdb10d95d121fc9f69db7fdbb`.
  The workspace uses `mmap` with `test = false`; the focused mremap log remains
  the regression evidence. Full release workspace and affected Miri remain
  `mremap-set-release-workspace.log.gz` records job `18542ca7b029` at revision
  `31c3b632`: the full release workspace exited 0 with 1,954 passed tests, zero
  failed and zero ignored. Its raw SHA-256 is
  `5b8f065c66380d2ccae9dca29574730ac4fd2e4550d83b3c2e5852ad3ef54dd7`.
  Affected Miri remains pending. The move path’s partial failure after target
  creation remains open.
- `mremap-move-unmap-before.log.gz` retains an initial invalid-flag attempt;
  `mremap-move-unmap-retry.log.gz` is the valid probe: Rust returns `-ENOMEM`
  with source and target present after source removal fails. Pinned
  `unmap_source_vma` is explicitly best effort and returns no error to the
  caller, so final source/target/accounting semantics require a runtime C
  differential. Do not silently ignore the error or roll back the target.
- `replace-all-preflight-probe.log.gz` verifies that insufficient `pool.inuse`
  and a shortened backing window each make `SlabMmStruct::replace_all` return
  `-ENOMEM` with the original record and map count unchanged. The permanent
  `replace_all_preflight_failures_preserve_original` regression covers both
  cases; `replace-preflight-focused.log.gz` passes it. `replace-preflight-lib-debug.log.gz`
  and `replace-preflight-lib-release.log.gz` each pass 21 lib tests; native debug
  and release each pass 46 integration tests; `replace-preflight-clippy.log.gz`
  passes. `replace-preflight-fmt-base.log.gz` and
  `replace-preflight-fmt-final.log.gz` preserve the pre-existing fmt failure.
  `replace-preflight-workspace.log.gz` records job `06e0b84419a8`: exit 0, 1,954
  passed tests in 351 result blocks, zero failed and zero ignored, with the
  staged Rust blob identity matching the index. Its raw SHA-256 is
  `f99778b13b4175db89f86c56302eab7a1327335882c150a79a13336c3fb075dd`.
  `replace-preflight-release-workspace.log.gz` records job `5529cd483792` at
  revision `b148add7`: the full release workspace exited 0 with 1,954 passed
  tests, zero failed and zero ignored. Its raw SHA-256 is
  `050141c40930e00b2dccd8ac508f7a88c296271399acf15390f8a7520dcca338`.
  Affected Miri remains pending. No safe post-preflight fault-injection hook
  was found in the current pool/model APIs; reused-record rollback after an
  unexpected failure and retry or dual-error ownership remain open. No in-tree
  production caller beyond tests was found.
- The `mprotect-early-*` artifacts record the intermediate removal-only candidate,
  superseded by the checked candidate below. `mprotect-early-probe-fixture-failure.log.gz` retains an initial scratch fixture
  with too few pool objects. `mprotect-early-read-before.log.gz` is the valid
  pre-fix probe: with mergeable A/B and a later gap, the normal control merged
  A/B on `Err(-12)`, while forced `pool.inuse = 0` left A extended over B with C
  attached. `mprotect-early-scratch-fixed.log.gz` and
  `mprotect-early-read-after.log.gz` verify all three early exits (no-VMA gap,
  later-VMA gap, and permission denial) return their original errors with records
  unchanged in normal and forced-free cases. `mprotect-early-lib-debug.log.gz`
  and `mprotect-early-lib-release.log.gz` each pass 13 lib tests; native debug and
  release each pass 46 integration tests; `mprotect-early-clippy.log.gz` passes.
  `mprotect-early-fmt-base.log.gz` and `mprotect-early-fmt-final.log.gz` preserve
  the pre-existing fmt failure. `mprotect-early-workspace.log.gz` records job
  `b5d9fbee019b`: exit 0, 1,954 passed tests in 351 result blocks, zero failed
  and zero ignored, with both staged Rust blob identities matching the index.
  Its raw SHA-256 is `ed0dddbab015bfe898078963a4423605d29e73c20c61e6ffe004a5b3868a64f6`.
  The workspace uses `mmap` with `test = false`; the focused
  `mprotect-early-read-after.log.gz` remains the regression evidence. Affected
  Miri remains pending. The `do_brk` compatibility merge caller, prior mprotect
  write/split atomicity, rollback failure, and dual-error ownership remain open.
- `mprotect-checked-read-after.log.gz` verifies the final checked candidate:
  no-change early errors do not merge, while a successful earlier flag update
  retains the legitimate partial merge through checked recovery. The partial
  regression also verifies forced removal failure restores the current left
  record without losing the earlier flag update. `mprotect-checked-lib-debug.log.gz`
  and `mprotect-checked-lib-release.log.gz` each pass 14 lib tests; native debug
  and release each pass 46 integration tests; `mprotect-checked-clippy.log.gz`
  passes. `mprotect-checked-fmt-base.log.gz` and `mprotect-checked-fmt-final.log.gz`
  preserve the pre-existing fmt failure. `mprotect-checked-workspace.log.gz`
  records job `6941379d4545`: exit 0, 1,954 passed tests in 351 result blocks,
  zero failed and zero ignored, with both final staged Rust blob identities
  matching the index. Its raw SHA-256 is
  `bb44452add675c672ca90ad105e4ffe6b2ec6903ac6565979c61a083486ff0e5`.
  The workspace uses `mmap` with `test = false`; the focused checked logs remain
  the regression evidence. `mprotect-checked-release-workspace.log.gz` records
  job `01814f563120` at revision `478a63ce`: the full release workspace exited 0
  with 1,954 passed tests, zero failed and zero ignored. Its raw SHA-256 is
  `66dc45277b488d618ec81ec2e958cd570fb09ddc8628318e2c9fa1ae8dfc083e`.
  Affected Miri remains pending. The `do_brk` compatibility merge caller, prior
  split/write failure, rollback failure, and dual-error ownership remain open.
- [Heap and protection follow-up](brk-protect/README.md) supersedes the
  intermediate alignment results below. Three failure exits still returned
  aligned addresses, and permission changes could merge unvisited records.
- Intermediate `do_brk` alignment work separates the original break from
  `oldbrk`: `brk-align-before.log.gz` shows an unaligned grow incorrectly
  rejected by overlap detection; `brk-align-after-scratch.log.gz` passes growth
  and the aligned-request control; `brk-align-failure-after-scratch.log.gz`
  verifies failure returns the original unaligned `brk`; and
  `brk-align-existing-after.log.gz` is the full scratch crate pass. This candidate
  used `page_align(orig_brk)` for range calculations and `orig_brk` for shrink
  comparisons and some failure returns. `brk-align-focused-debug.log.gz` and
  `brk-align-focused-release.log.gz` each pass 36 `mmap_tests` tests;
  `brk-align-integration-debug.log.gz` and
  `brk-align-integration-release.log.gz` each pass 61 integration tests;
  `brk-align-lib-debug.log.gz` and `brk-align-lib-release.log.gz` each pass 28
  lib tests; `brk-align-clippy.log.gz` passes. `brk-align-workspace.log.gz`
  (debug) and `brk-align-release-workspace.log.gz` (release) each pass 1,969
  tests with zero failures and zero ignores; their raw SHA-256 values are
  `f64aa7152e252b620e5aded4c1a9b9de8f8744e16908e2e8304bcf353b97cc03` and
  `183b57c48247464c8d6a297d4f6ba1310ba79977215b0a46eb2b95d30cc386e1`.
  `brk-align-fmt-base.log.gz` and `brk-align-fmt-candidate.log.gz` have the same
  12 normalized pre-existing diff blocks. Live brk/rlimit and failure-injection
  coverage remain open.
- `DONTUNMAP` lock-accounting follow-up (superseded by the `do_brk` alignment
  follow-up above) clears lock bits on the old VMA after
  copying and undoes the destination locked-page charge when the old VMA was
  locked: `locked-before.log.gz` shows the source still locked with
  `locked_vm = 2`; `locked-after-scratch.log.gz` passes locked and unlocked
  probes; `locked-existing-after.log.gz` is the full scratch crate pass.
  Production clears `VM_LOCKED | VM_LOCKONFAULT` on the source and subtracts the
  copied locked pages only after a successful clear. `locked-focused-debug.log.gz`
  and `locked-focused-release.log.gz` each pass 35 `mmap_tests` tests;
  `locked-integration-debug.log.gz` and `locked-integration-release.log.gz` each
  pass 60 integration tests; `locked-lib-debug.log.gz` and
  `locked-lib-release.log.gz` each pass 27 lib tests; `locked-clippy.log.gz`
  passes. `locked-workspace.log.gz` (debug) and
  `locked-release-workspace.log.gz` (release) each pass 1,968 tests with zero
  failures and zero ignores; their raw SHA-256 values are
  `8b5a7d0ad5e3db8c5e724b51d8859b8891e584d523fbeb632b04ce4f6559990d` and
  `495075004109614e3dd1d5a48c933c8bb5082b7b6047ea78ce91048f88944234`.
  `locked-fmt-base.log.gz` and `locked-fmt-candidate.log.gz` have the same 12
  normalized pre-existing diff blocks. Self-merge behavior, later failure
  ownership, the source-unmap conflict, runtime C differential, and affected
  Miri remain open.
- Map-count preflight follow-up (superseded by the lock-accounting follow-up above)
  adds the pinned early headroom arithmetic before
  destination unmap, using the model's `MAX_VMAS` limit: `capacity-before.log.gz`
  shows a count-63 move succeeding after unmap instead of returning `-ENOMEM`;
  `capacity-after-scratch-2.log.gz` passes the `+2` boundaries 62/63/64 and the
  `DONTUNMAP +5` boundaries 59/60, with rejected records unchanged;
  `capacity-existing-after.log.gz` is the full scratch crate pass. Production
  requires `map_count + 2` headroom, or `map_count + 5` with `DONTUNMAP`, before
  mutation. `capacity-focused-debug.log.gz` and
  `capacity-focused-release.log.gz` each pass 34 `mmap_tests` tests;
  `capacity-integration-debug.log.gz` and `capacity-integration-release.log.gz`
  each pass 59 integration tests; `capacity-lib-debug.log.gz` and
  `capacity-lib-release.log.gz` each pass 27 lib tests. `capacity-clippy.log.gz`
  is clean; the earlier warning is retained in `capacity-clippy-warning.log.gz`.
  `capacity-workspace.log.gz` (debug) and `capacity-release-workspace.log.gz`
  (release) each pass 1,967 tests with zero failures and zero ignores; their raw
  SHA-256 values are `83ba61d5de79732720eade8b1fcc5e9f205f0e9386429321227d343063e6f951`
  and `9ec7cd5a93e8f04f7f2701fbdee265203274aa391c8a4e3f6916abb5892e522b`.
  `capacity-fmt-base.log.gz` and `capacity-fmt-candidate.log.gz` have the same 12
  normalized pre-existing diff blocks. File-specific restrictions, live
  `max_map_count` sysctl verification, later failure ownership, the source-unmap
  conflict, runtime C differential, and affected Miri remain open.
- Zero-length remap follow-up (superseded by the capacity follow-up above)
  rejects private wrapped-zero duplication before
  mutation and allows shared duplication with best-effort source cleanup:
  `zero-old-len-before.log.gz` records four divergences, while
  `zero-old-len-after-scratch.log.gz` passes all four and
  `zero-old-len-existing-after.log.gz` is the full scratch crate pass. Production
  checks `old_len == 0` and shared/`MAYSHARE` flags before target changes and
  skips only the zero-length source unmap. `zero-old-len-focused-debug.log.gz`
  and `zero-old-len-focused-release.log.gz` each pass 33 `mmap_tests` tests;
  `zero-old-len-integration-debug.log.gz` and
  `zero-old-len-integration-release.log.gz` each pass 58 integration tests;
  `zero-old-len-lib-debug.log.gz` and `zero-old-len-lib-release.log.gz` each pass
  27 lib tests; `zero-old-len-clippy.log.gz` passes.
  `zero-old-len-workspace-retry.log.gz` (debug) and
  `zero-old-len-release-workspace.log.gz` (release) each pass 1,966 tests with
  zero failures and zero ignores; their raw SHA-256 values are
  `563ba7e9d8e476f2b62d68db4d2e1860bc806e38acc03037b062793cf6b89d7c` and
  `3b3b0a4a46033d3f8ab6a91e9557f8107e7843d61a97e39587c1cd3fe6b01782`.
  The initial debug workspace failure `zero-old-len-workspace.log.gz` was an
  unrelated `llist::del_all` failure; `zero-old-len-llist-candidate.log.gz` and
  `zero-old-len-llist-base.log.gz` each pass all 9 `llist_tests` tests. The
  formatting base and candidate have the same 12 normalized pre-existing diff
  blocks. File-specific restrictions, capacity preflight, later failure
  ownership, the source-unmap conflict, runtime C differential, and affected
  Miri remain open.
- Guarded multi-VMA fixed-move follow-up (superseded by the zero-length
  follow-up above) adds full source-segment coverage
  validation after each destination unmap. `multi-vma-guard-focused-debug.log.gz`
  and `multi-vma-guard-focused-release.log.gz` each pass 32 `mmap_tests` tests;
  `multi-vma-guard-integration-debug.log.gz` and
  `multi-vma-guard-integration-release.log.gz` each pass 57 integration tests;
  `multi-vma-guard-lib-debug.log.gz` and `multi-vma-guard-lib-release.log.gz`
  each pass 27 lib tests; `multi-vma-guard-clippy.log.gz` passes.
  `multi-vma-guard-workspace.log.gz` (debug) and
  `multi-vma-guard-release-workspace.log.gz` (release) each pass 1,965 tests with
  zero failures and zero ignores; their raw SHA-256 values are
  `7132378217c252f6a7b6f6da2a66831a9edf6900ce6b7952f46a89cab51550f1` and
  `a1272509b434b316f9c07a1839228d38c54de0df3ea6a271c6ff06e3c60bead1`.
  `multi-vma-fmt-base.log.gz` and `multi-vma-guard-fmt-candidate.log.gz` have the
  same 12 normalized pre-existing diff blocks. The adjacent, gap, and interior
  differential probes are in `multi-vma-after-scratch-2.log.gz`. File-specific
  multi-move restrictions, capacity preflight, later failure ownership, the
  source-unmap conflict, runtime C differential, and affected Miri remain open.
- Intermediate multi-VMA fixed-move follow-up (superseded by the guarded
  follow-up above) implements segment-wise `remap_move` behavior:
  `multi-vma-before.log.gz` shows an adjacent two-VMA request returning
  `-EFAULT`, while `multi-vma-after-scratch-2.log.gz` passes adjacent, gap, and
  interior-boundary probes; `multi-vma-existing-after-2.log.gz` is the full
  scratch crate pass. The production path collects source segments and gap
  offsets, unmaps each fixed destination, revalidates the source, preserves
  flags and `pgoff`, and unmaps sources unless `DONTUNMAP` is set.
  `multi-vma-focused-debug.log.gz` and `multi-vma-focused-release.log.gz` each
  pass 32 `mmap_tests` tests; `multi-vma-integration-debug.log.gz` and
  `multi-vma-integration-release.log.gz` each pass 57 integration tests;
  `multi-vma-lib-debug.log.gz` and `multi-vma-lib-release.log.gz` each pass 27
  lib tests; `multi-vma-clippy.log.gz` passes. `multi-vma-workspace.log.gz`
  (debug) and `multi-vma-release-workspace.log.gz` (release) each pass 1,965
  tests with zero failures and zero ignores; their raw SHA-256 values are
  `9a787d10bd5e8fbee5d7dbc0ada3db7086028caa69515c4438bddfd32a3c99c9` and
  `4ec594cd9785911a32bf69de39ea3524c12fe72393d880433bf1297c9f98ab75`.
  `multi-vma-fmt-base.log.gz` and `multi-vma-fmt-candidate.log.gz` have the same
  12 normalized pre-existing diff blocks. File-specific multi-move restrictions,
  capacity preflight, later failure ownership, the source-unmap conflict, runtime
  C differential, and affected Miri remain open.
- Fixed-target replacement follow-up (superseded by the multi-VMA follow-up above)
  unmaps the fixed destination before
  copying and revalidates the source: `fixed-target-before.log.gz` shows
  `-EINVAL` with both records intact, while `fixed-target-after-scratch.log.gz`
  verifies successful replacement with the source flags and `pgoff`.
  `fixed-target-existing-after.log.gz` and `fixed-target-existing-after-2.log.gz`
  retain the old assertion and fixture failures; `fixed-target-existing-after-3.log.gz`
  is the corrected full scratch pass. `fixed-target-remove-failure-invalid.log.gz`
  retains a zero-test invocation; the valid `fixed-target-remove-failure.log.gz`
  verifies `-ENOMEM` with both original records intact and no target published.
  `fixed-target-focused-debug.log.gz` and `fixed-target-focused-release.log.gz`
  each pass 29 `mmap_tests` tests; `fixed-target-integration-debug.log.gz` and
  `fixed-target-integration-release.log.gz` each pass 54 integration tests;
  `fixed-target-lib-debug.log.gz` and `fixed-target-lib-release.log.gz` each pass
  27 lib tests; `fixed-target-clippy.log.gz` passes. `fixed-target-workspace.log.gz`
  (debug) and `fixed-target-release-workspace.log.gz` (release) each pass 1,962
  tests with zero failures and zero ignores; their raw SHA-256 values are
  `996b08f49e79e4f5ae19ed8d34df6dc23a12af52dd10668e92c8901468135dd3` and
  `5088d8280dc1a75b256965d72b173f0068b90512ab7fce03e896aff7e4976976`.
  `fixed-target-fmt-base.log.gz` and `fixed-target-fmt-candidate.log.gz` have the
  same 12 normalized pre-existing diff blocks. The separate source-unmap
  best-effort conflict, broader remap audit, runtime C differential, and affected
  Miri remain open.
- `vrm_overlaps` follow-up (superseded by the fixed-target follow-up above) adds
  pinned wrapping source/target rejection before
  source lookup: `overlap-before.log.gz` shows a missing-source overlap returning
  `-EFAULT` instead of `-EINVAL`, with disjoint and existing-source controls
  passing; `overlap-after.log.gz` passes all three probes and
  `overlap-existing-after.log.gz` the full scratch crate. The production check
  uses `wrapping_add` for both range ends during target-implying parameter
  validation. `overlap-focused-debug.log.gz` and
  `overlap-focused-release.log.gz` each pass 28 `mmap_tests` tests;
  `overlap-integration-debug.log.gz` and `overlap-integration-release.log.gz`
  each pass 53 integration tests; `overlap-lib-debug.log.gz` and
  `overlap-lib-release.log.gz` each pass 26 lib tests; `overlap-clippy.log.gz`
  passes. `overlap-workspace.log.gz` (debug) and
  `overlap-release-workspace.log.gz` (release) each pass 1,961 tests with zero
  failures and zero ignores; their raw SHA-256 values are
  `a1341828836e31a4bab7262fb10b56d9f2d075f3bfeb674ed03b3a9db70c692b` and
  `a0c0ec2892171a4c0a38733c4c810dd568cddd4d917bf74d8fbe3e4c49162111`.
  `overlap-fmt-base.log.gz` and `overlap-fmt-candidate.log.gz` have the same 12
  normalized pre-existing diff blocks. The broader remap audit, fixed-target
  replacement behavior, runtime C differential, and affected Miri remain open.
- `check_prep_vma` follow-up (superseded by the `vrm_overlaps` follow-up above)
  corrects range validation and errno behavior:
  `checkprep-before-4.log.gz` records four divergences (missing VMA, no-resize
  and shrink beyond the VMA, and expansion errno), while
  `checkprep-after.log.gz` passes all four. `checkprep-existing-after.log.gz`
  retains the old assertion failure and `checkprep-existing-after-2.log.gz`
  the corrected full scratch pass. The production patch skips the bounds check
  for non-target shrink/no-resize operations, uses the shrink-adjusted length
  for target remaps, and returns `-EFAULT` for missing VMAs and reached bounds
  failures. `checkprep-focused-debug.log.gz` and
  `checkprep-focused-release.log.gz` each pass 27 `mmap_tests` tests;
  `checkprep-integration-debug.log.gz` and
  `checkprep-integration-release.log.gz` each pass 52 integration tests;
  `checkprep-lib-debug.log.gz` and `checkprep-lib-release.log.gz` each pass 26
  lib tests; `checkprep-clippy.log.gz` passes. `checkprep-workspace.log.gz`
  (debug) and `checkprep-release-workspace.log.gz` (release) each pass 1,960
  tests with zero failures and zero ignores; their raw SHA-256 values are
  `bb1fb589abaa9de93764bc9a1b872635b2a2fd905e64756cad24ca0211aaa78b` and
  `f367e407b8bbea45d6be65c9aa45f2a4030c04d8b97aea373b6b1d6508b67206`.
  `checkprep-fmt-base.log.gz` and `checkprep-fmt-candidate.log.gz` have the same
  12 normalized pre-existing diff blocks. The broader remap audit, source-overlap
  behavior, runtime C differential, and affected Miri remain open.
- Remap target-validation candidate (five regressions; superseded by the
  `check_prep_vma` follow-up above) also ignores a
  MAYMOVE-only hint when choosing a move target, matching `vrm_set_new_addr()`;
  `remap-target-final-hint-before.log.gz` shows the pre-fix hint allocation,
  `remap-target-final-hint-fixture.log.gz` retains the incorrect expected-address
  fixture, and `remap-target-final-scratch-after.log.gz` passes all six probes.
  `remap-target-final-lib-debug.log.gz` and `remap-target-final-lib-release.log.gz`
  each pass 26 lib tests; `remap-target-final-focused-debug.log.gz` and
  `remap-target-final-focused-release.log.gz` each pass 26 `mmap_tests` tests;
  `remap-target-final-integration-debug.log.gz` and
  `remap-target-final-integration-release.log.gz` each pass 51 integration tests;
  `remap-target-final-clippy.log.gz` passes. `remap-target-final-workspace.log.gz`
  (debug) and `remap-target-final-release-workspace.log.gz` (release) each pass
  1,959 tests with zero failures and zero ignores; their raw SHA-256 values are
  `8e71a9cdf01f4c9a450572ea265f1a430f26d1e6e9392cef7b163ef7b87f50a7` and
  `df63483be2520e27f6e490899be8b940f7f3bfe364ee633511c02ea325a9d332`.
  `remap-target-final-fmt-candidate.log.gz` and `remap-target-fmt-base.log.gz`
  have the same 12 normalized pre-existing diff blocks. The broader check_prep/remap
  audit, source-overlap behavior, runtime C differential, and affected Miri
  remain open; the move-path partial failure is unchanged.
- Intermediate remap target validation (superseded by the final candidate above)
  matched pinned `vrm_implies_new_addr()`
  (`MREMAP_FIXED | MREMAP_DONTUNMAP`) and required `MREMAP_MAYMOVE` for every
  target-implying request. `remap-target-before.log.gz` is the valid pre-fix
  probe: four pinned behaviors diverge and the fixed-move control passes;
  `remap-target-fixture-before.log.gz` retains the initial invalid `find_vma`
  fixture. `remap-target-partial-candidate.log.gz` records the insufficient
  one-line correction, and `remap-target-scratch-after.log.gz` passes all five
  probes after the second validation fix. The intermediate candidate had four
  regressions in `mmap_tests.rs`. `remap-target-lib-debug.log.gz` and
  `remap-target-lib-release.log.gz` each pass 26 lib tests;
  `remap-target-integration-debug.log.gz` and
  `remap-target-integration-release.log.gz` each pass 50 integration tests;
  `remap-target-clippy.log.gz` passes. Debug workspace
  `remap-target-workspace.log.gz` and release workspace
  `remap-target-release-workspace.log.gz` each pass 1,958 tests with zero
  failures and zero ignores; their raw SHA-256 values are
  `e3305e008ff0be611fe0ccbfd4fe48687667069fb548a1dde38d0dcde65b7811` and
  `35ca48fe46540ae66f2c1c9585e2f609a53f048a99d8460a8f1a39aa2e1551d4`.
  `remap-target-fmt-base.log.gz` and `remap-target-fmt-candidate.log.gz` have
  the same 12 normalized pre-existing diff blocks. The broader check_prep/remap
  audit, source-overlap behavior, runtime C differential, and affected Miri
  remain open; the move-path partial failure is unchanged.
- `miri-fb1867c92eb6/` preserves the failed stale Miri job's raw runner, build,
  list, target, JSON, and summary streams. The target was SIGKILLed after 17
  completed `ok` tests, one started-but-unfinished test, and one unreached
  test. Its recorded snapshot has `matches_index: false`; it is not current
  verification evidence. A fresh Miri snapshot remains required.
- Affected Miri, payload/QEMU, and live SMP/IRQ/scheduler/
  CPU-hotplug/direct-C verification remain pending.
- The later [pinned comparison](brk-protect/README.md) exercises
  vm_area_dup failure in the Linux userspace harness. Full kernel
  execution of the move path remains open.
- The [move-cleanup follow-up](move-cleanup-20261229/README.md) runs the pinned
  `move_vma` body with first and second source-split allocation failures. It
  matches the destination return, surviving ranges, offsets, total pages and
  locked pages for all three cases after Rust adopts best-effort source cleanup.
  The same-object retry and teardown control passes, as do 119 crate tests in
  both profiles, Clippy, fmt and the stock 35-comparison oracle. Actual
  page-table movement, `VM_ACCOUNT` memory accounting, live syscall execution
  and affected Miri remain open; the earlier source-unmap conflict is superseded
  only for the represented VMA/locked-accounting path.
- Maple Tree, page-table, userfaultfd, and `MAP_FIXED` abort behavior remain
  unimplemented or unverified. Original-record write failure, release failure,
  dual-error cleanup ownership, and direct pool-inuse observation also remain
  open. Post-release partial failure is not claimed to be rollback.
