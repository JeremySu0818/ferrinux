# Deferred queue completion ownership — 2026-12-30

Base: `c87da0abde2dbbb1aa747707c98abee929385e5b`. Pinned Linux:
`d88db0afbbce4f1e9d73fcd16ec4ed872b6a5bc5` (`v7.3.9`).

## Scope and mismatch

`DeferredWork` in `rust/mm/slub/src/defer.rs` owns detached object and sheaf
batches until each individual free or RCU handoff succeeds. The production
callers are `deferred_percpu_work_fn` and the shared per-CPU delivery paths.
A failed handoff must retain the current entry and every older entry for retry.

The public completion methods previously advanced their cursors without
establishing that an entry had been claimed. A safe caller could therefore
retire work without a successful handoff.

## Counterexample and repair

The object case detaches one entry and calls `finish_object_delivery` without
`take_object_for_delivery`. The sheaf case completes the first of two entries,
then calls `finish_sheaf_delivery` again without claiming the second. Before
the repair both cases report zero pending entries and `next=None`, silently
losing work.

The repair records a claim when `take_object_for_delivery` or
`take_sheaf_for_delivery` returns an entry. Completion now fails loud unless
that entry is currently claimed and its cursor or batch is valid. Repeated
peeks retain the same claim, empty slots are not claimed, and failed handoffs
retain the claim for the existing retry path. The regressions are in
`rust/mm/slub/tests/smp_defer_ownership.rs`.

## Evidence

- `before.log`: the new regressions against the unfixed code; both fail with
  `0 passed; 2 failed`, exit `101`.
- `workspace.log.gz`: the staged gate after the repair, bound to base
  `c87da0ab`, the Linux pin, `defer.rs`, and the new test target. It passes
  `2,145` tests with zero ignored cases or failures and ends in `Exit 0`.
- `debug-after.log` and `release-after.log`: complete SLUB runs, each passing
  `383` tests with zero ignored cases or failures.
- Payload build job `d9fc75e27a1b` exited `0`; `payload-build.log` and
  `payload-build-job.json` preserve the result. The image SHA256 is
  `fc615821a2268442bff93558282275a2e6b75b37bb84f5e4e55f325d3af9366d`, and
  `payload-verify.log` records a successful `xtask verify`. The payload has the
  same 19 warning lines as the prior baseline. Matrix job `390f65005742`
  exited `0` with `pass=20 fail=0`: all eight boots reached the model on the
  first attempt, all 20 comparisons are `DIFF-PASS`, and all eight metadata
  sidecars are present. `matrix-logs.tar.gz` preserves the 48-entry raw
  directory (SHA256
  `270fdcb61e15c6c7b7469723575382113ff8caa88688d673a336c499115263f0`).

## Remaining gates

The `smp` and `irq` obligations remain **recheck**. Real IRQ interleaving,
live SMP scheduling, CPU migration/hotplug, and the other dependent allocator
and RCU gates remain open. The pre-existing W+X parity gap documented in
`docs/evidence/initmem/` is unchanged. This increment does not close `flush`,
`workers`, `reclaim`, or any dependent obligation.
