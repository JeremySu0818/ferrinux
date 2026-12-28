# SharedSlub lock recovery — 2026-12-28

Base: `03bff86162bad2da25ba136a8f58ee4062a314d0`; pinned Linux
`d88db0afbbce4f1e9d73fcd16ec4ed872b6a5bc5`.

## Failure and repair

The original `SharedLock` used separate reader, writer, and writer-pending
atomics. Reader admission could recheck stale flags while a writer published,
allowing a whole-state `&mut SlubState` retag to overlap an atomic sheaf-owner
unlock. The replacement uses one `AtomicUsize`: low bits count readers, a
pending bit blocks new readers during writer election, and a writer bit denotes
the exclusive guard. Reader admission and writer publication use CAS on that
complete state.

## Evidence

- `defer-before.log.gz`, `defer-before-summary.txt`, and
  `defer-before-results.json`: the full group run `0be734f1ad96` passed 149
  tests in nine targets but failed `defer_tests` with UB at `shared.rs:447`;
  three tests were not reached (149/192 expected).
- `focused-before.log.gz`: the exact
  `shared_slow_free_and_fast_allocation_preserve_ownership` reproducer failed
  with a data race between an atomic owner store and the whole-state retag.
- `focused-after.log.gz`: the same exact test passed 1/1 in 4.45 seconds with
  no UB after the lock repair.
- `defer-after.log.gz` and `defer-after-results.json`: complete `defer_tests`
  passed 43/43, with every expected test observed and no ignored or failed
  cases.
- `partial-after.log.gz` and `partial-after-results.json`: complete
  `smp_partial_collection` passed 3/3 with no UB.
- `sheaf-after.log.gz`: both `SharedSlub` cases in `sheaf_tests` passed 2/2
  with no UB.
- `../shared-lock-workspace.log.gz`: the lock-only staged workspace gate passed
  1,936 tests with the recorded staged blob identity.

Additional native checks on the lock-only change: full SLUB debug and release
suites each passed 324 tests; `defer_tests` passed 43/43; the focused native
race regression passed 25/25 repetitions. Clippy and `cargo fmt --check -p
slub` passed.

The complete final SLUB Miri group remains a verification gate. Real
SMP/IRQ/scheduler/CPU-hotplug execution and the other allocator recovery
obligations remain open; this evidence is not an SMP closure claim.
