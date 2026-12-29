# Ctor in-place execution (alloc_from_new_slab)

Part of the `ctor` obligation (dependency register). The row's
work item — remove the 4096-byte scratch limit and match the
constructor ordering against the freelist commit — is implemented.
The formal acceptance proof is recorded in [Acceptance ctor](#acceptance-ctor).
Sections before that acceptance are historical implementation and recheck
notes; the current backing-owned page path and final consumer evidence are
described there. Registry and the other open obligations are separate.

## Upstream branch (pin v7.3.9)

`alloc_from_new_slab` (mm/slub.c:4484-4525) takes each object
through `next_slab_obj` (:4503-4506) — which runs
`setup_object` (:2796-2806), calling `s->ctor(object)` directly on
the object address — then sets `slab->inuse` and calls
`build_slab_freelist` (:4508). `build_slab_freelist`
(:3702-3722) visits each freelist object through `next_slab_obj`
(its ctor runs on visit) and only then `set_freepointer`s the
PREVIOUSLY visited object. Consequences: a ctor may overwrite its
whole object (any size, including its own `s->offset` slot) — each
chain link is written after the link's object finished its ctor.

## Reproduced mismatch (before)

`before-ctor-interleave.log`: the model built the whole freelist
first, then ran a scratch-buffered ctor (`[0u8; 4096]` copy-in/
copy-out per object). Two failures through the real
`alloc_from_new_slab` caller:

1. A full-stride ctor clobbered the already-written chain links —
   `get_freepointer` decoded `0xA5A5A5A5A5A5A5A5` →
   `ObjectOutOfRange` (freelist corruption upstream cannot
   produce).
2. A 4480-byte object (order-1 slab) failed loud with
   `CtorObjectTooLarge(4480)` — a model-only bound (upstream
   `s->ctor(void *)` has no size bound).

## Fix

- `SlabTable::chunks` is one flat `[u8; PAGE_SIZE *
  BACKING_PAGE_CAP]` array, so a slab's backing run is one
  contiguous slice; `SlabTable::object_bytes_mut(idx, obj)` hands
  out the object's whole stride in place (the `s->ctor(object)`
  window).
- `alloc_from_new_slab` runs each taken object's ctor at take time
  (mirroring the `next_slab_obj` loop) and passes `s.ctor` into
  `build_slab_freelist`, which runs each visited freelist object's
  ctor BEFORE writing the previous object's link — the exact
  upstream visit/link interleave.
- `SlabError::CtorObjectTooLarge` removed (no caller; the scratch
  buffer is gone). The preflight `out`-capacity and
  partial-capacity checks stay before any mutation (the row's
  failure-unwind requirement — no ctor failure path remains).
- Sheaf-refill coverage: `__refill_objects_node`-side takes and the
  bulk path (sheaf.rs:1804, :2223) go through the same
  `alloc_from_new_slab`, so refills construct through the identical
  path.

## Tests

`ctor_cannot_clobber_a_later_written_freepointer` (full-stride
ctor, `s.offset` inside the pattern: head 2→…→15→NULL intact,
pattern present outside the link slot) and
`ctor_above_4k_scratch_runs_in_place` (4480-byte object, order 1)
in `rust/mm/slub/tests/slab_tests.rs`; the pre-existing
`ctor_runs_over_fresh_slab_objects` gate re-passes unchanged.

Gates: `after-ctor-interleave-slub.log` (176) and
`after-ctor-interleave-workspace.log` (1721), fmt + clippy clean
(2026-12-23). The payload was not rebuilt for this change; the
slub payload matrix is separately pending (host-load portprobe
drift, see [reclaim](../reclaim/README.md)).

## Remaining boundaries

The `ctor` row is closed by the acceptance below. Registry dynamic cache
storage and pool/discard rechecks remain separate obligations; this document
does not close them or the SMP/IRQ/hotplug and Miri gates.

## Merge-gate finding and scratch repair

Pinned `slab_unmergeable` (`mm/slab_common.c:155-175`) rejects an existing
cache with `s->ctor`, but Rust omitted the `KmemCache::ctor` check even though
`calculate_sizes` stores `args.ctor`. The first live baseline build hit scratch
quota and ran no tests; a disposable export then reproduced the divergence.

The distinguishing case is an existing id-2 cache with `size = object_size = 64`,
`flags = 0`, `refcount = 1`, and `ctor = Some(dummy_ctor)`, followed by a new
64-byte request with `args.ctor = None`. Pinned `find_mergeable` skips id 2 and
returns no target; the current Rust walk can return id 2 and `__kmem_cache_alias`
increments its refcount. A neighboring constructor-free cache is the control and
must remain mergeable. The regression will exercise both `find_mergeable` and
`__kmem_cache_alias`, then add the pinned ctor rejection in `slab_unmergeable`.

Caller trace: `kmem_cache_create` calls `__kmem_cache_alias`, which calls
`find_mergeable`; each candidate passes through `slab_unmergeable`. On the
non-merge path, `create_cache` calls `calculate_sizes`, whose final step stores
`args.ctor` in the new `KmemCache` (`cache.rs:540-541`). Therefore the existing
cache can carry a constructor even though the new request has none, and the
missing candidate-side check is reachable through the production alias path.

## Scratch verification

`ctor-merge-before.log.gz` records `ctor-only=Some(2)`, `alias=Some(2)` and
refcounts `2,1`, followed by the expected assertion failure.
`ctor-merge-after.log.gz` records `ctor-only=None`, `alias=Some(3)` and
refcounts `1,2`, with the constructor-free control merging normally.
`ctor-merge-create-debug.log.gz` and `ctor-merge-create-release.log.gz` each
pass all 9 `create_tests`; `ctor-merge-fmt.log.gz` is empty after a successful
format check. The first full export omitted `tools/oracle/slub-init/scenarios.txt`;
`ctor-merge-full-debug-missing-input.log.gz` and
`ctor-merge-full-release-missing-input.log.gz` preserve that missing-input
failure and are not code-regression evidence. After adding the required scratch
input, `ctor-merge-full-debug.log.gz` and `ctor-merge-full-release.log.gz` each
pass 331 tests in 28 result blocks with zero failures or ignores.
`ctor-merge-clippy.log.gz` passes. `ctor-merge-scratch.patch.gz` contains the
scratch-only repair. The combined export with the staged mmap change initially
lacked `docs/evidence/vfs-range/reference.txt`; `combined-workspace-missing-input.log.gz`
preserves that attempt. After adding the input, `combined-workspace.log.gz`
passes 2,028 tests in 352 result blocks with zero failures or ignores;
`combined-workspace-exit.txt` records the foreground exit status without adding
a synthetic marker to the raw log. `combined-workspace-release-runner.log.gz`
records the combined release run: 2,028 tests in 352 result blocks, zero
failures or ignores, and `Exit 0`.

The allocator repair is now in the live tree. `live-focused.log.gz` passes the
discriminating regression, and `live-slub-debug.log.gz` and
`live-slub-release.log.gz` each pass 331 SLUB tests in 28 result blocks with
zero failures or ignores. `live-fmt.log.gz` and `live-clippy.log.gz` record the
successful format and lint checks. Combined debug job `2d185d3e5c25` passed
2,028 tests. The first post-change exercise failed in the linker and is
preserved as `live-workspace-exercise-failed.log.gz`; the fresh retry
`live-workspace-exercise-retry.log.gz` passed 2,028 tests. Single-job release
`269fd56d84ce` was interrupted and is preserved as
`live-workspace-release-single-job-interrupted.log.gz`; 24-job retry
`ade6bd37a355` passed 2,028 tests. `live-workspace-release-24.log.gz`
preserves its raw result before the allocator commit.

## Post-backing revalidation — 2026-12-29

At Ferrinux HEAD `6fce3ac543556b1ed682f20349326f6ec49ddad6`, with pinned Linux
`d88db0afbbce4f1e9d73fcd16ec4ed872b6a5bc5`, fresh checks produced:

- `cargo test --locked -p slub --test slab_tests ctor_`: 3 passed, 19 filtered
  by the intentional test-name filter (`post-backing-focused.log.gz`).
- `cargo test --locked -p slub --test create_tests ctor_`: 1 passed, 8 filtered
  by the intentional test-name filter (`post-backing-create.log.gz`).
- Full `cargo test --locked -p slub` and `--release -p slub`: 331 passed in 28
  result blocks in each profile, with zero failures, ignored tests, filtered
  tests, or count mismatches (`post-backing-slub-debug.log.gz`,
  `post-backing-slub-release.log.gz`).

These results revalidated the existing constructor implementation after the
`backing` row closed. They are historical recheck evidence, not the closure
proof. The registered acceptance proof and consumer review are recorded in
[Acceptance ctor](#acceptance-ctor) below; the earlier open-status statement
is superseded by that fresh proof.

## Acceptance ctor

Reference d88db0afbbce4f1e9d73fcd16ec4ed872b6a5bc5
Revision b7c74cc5403e4d86b278b5d98ccdd9eed9ee647a
Configuration x86-64 pinned defconfig; `tools/oracle/ctor/scenarios.txt` (three scenarios), frozen SLUB fragments and the Rust production mirror; 64-byte and 4480-byte ctor caches with explicit `freeptr_offset=0`.
Upstream mm/slub.c:3674-3722 next_slab_obj setup_object runs `s->ctor(object)` on every visited object; `build_slab_freelist` at 3711-3720 visits each free object before writing the previously visited object's link.
Implementation rust/mm/slub/src/slab.rs:1388-1458 alloc_from_new_slab constructs taken objects in the owned `BuddyObjModel.page_data` backing, sets `inuse`, and builds the freelist with the same visit/link order and owner.
Consumer rust/mm/slub/src/sheaf.rs:3479-3492 kmem_cache_alloc drives `slab_alloc_node` through `___slab_alloc`/`refill_objects` to `alloc_from_new_slab`; allocated identities and object bytes are observed through that production caller.
Counterexample `ctor-stamp` versus `ctor-control`: skipping the ctor or running it after the link was predicted to change taken-object bytes and/or clobber free-object links. The stamp run records `a5…` taken bytes and preserved links at log lines 46-48, while the no-op control has zero non-link bytes at lines 156-158; the Rust streams repeat them at lines 383-385 and 493-495.
Failure `ctor-large` exhausts the seven-object order-3 slab: `E` returns the NULL sentinel at log line 274, then the newly seeded PFN 4008 retry succeeds at lines 275-276. Final records at lines 294-295 show PFN 4000 full and PFN 4008 valid, with conservation checks passing and no partial failed-slab freelist committed.
Command tools/oracle/ctor/run.sh
Internal both sides read the same owned slab bytes through the allocated object's slab identity. Taken object zero is stamped; free object 60 links to 61 and 61 to 62 (`0xbbbf40`, `0xbbbf80`), and large free objects 4→5→6 (`0xfa5780`, `0xfa6900`), while bytes 8-15 retain the ctor stamp. Traces: log lines 46-48, 157-158, 265-267.
External the three scenarios produce matching allocation identities, the explicit `O E ctor-large -1` failure and successful retry, plus identical normalized byte observations. The 336-record C/Rust dumps are byte-identical and the separate Linux/Rust JSONL streams are equal; see log lines 717-733.
Constants No new production behavioral constants. The `0xA5` stamp, 16-byte observation, 64/4480-byte fixture sizes and seed PFNs are test-only inputs in `tools/oracle/ctor/scenarios.txt` and the oracle harness.
Result the pinned and Rust paths agree on ctor execution for taken and freelist objects, visit/link ordering, objects above 4096 bytes, allocation failure and retry through `kmem_cache_alloc` and sheaf refill. The `ctor` row is closed; registry dynamic storage, pool/discard, SMP/IRQ/hotplug and Miri remain separate open obligations.
Log docs/evidence/ctor-scratch/verify-ctor-closure-20261229.log
Gaps none
