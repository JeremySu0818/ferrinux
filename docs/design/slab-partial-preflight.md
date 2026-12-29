# SLUB fresh-slab partial-list preflight — bounded repair

Status: the fresh-slab allocation failure-atomicity repair is implemented and
host-verified. This is not closure of the `pool`, `files`, `smp`, dynamic
registry, or live-hotplug obligations.

## Pinned operation and counterexamples

Pinned `alloc_from_new_slab` (`mm/slub.c:4484-4529`) takes objects from a fresh
slab, runs constructors, sets `slab->inuse`, builds the remaining freelist, and
then adds a partially used slab to the node list under `n->list_lock`
(`mm/slub.c:3602-3617`). A valid Linux list insertion does not return an
allocation error. The Rust model additionally exposes lock-contention and
intrusive-list corruption errors, so those errors must not leave a half-built
slab behind.

The old Rust operation performed the take loop, constructor calls, `set_inuse`,
and `build_slab_freelist` before calling `add_partial`. Consequently a held list
lock returned `LocalLockContended` only after `inuse`, the output object, and
freelist links had changed. A poisoned partial-list head had the same late
failure shape with `ListCorrupt`. The distinguishing observations are the
new slab's `inuse == 1`, freelist head `1`, and nonzero output object after the
error; the required model behavior is the same error with all of those effects
still at their initial values.

The regressions are in `rust/mm/slub/tests/slab_tests.rs`:
`alloc_from_new_slab_lock_failure_is_atomic` holds the lock, checks complete
atomicity, unlocks, and retries successfully.
`alloc_from_new_slab_boundary_failure_is_atomic` poisons the head through the
public removal path, checks the same early error and unchanged fresh-slab
state, and does not claim a retry after that deliberately corrupted fixture.
The unmodified implementation failed both regressions at `inuse == 1`; the
fixed implementation passes them.

## Implementation and ownership

`NodeLists::validate_add_partial` now centralizes the existing new-slab and
boundary checks used by `list_add`. `NodeLists::preflight_add_partial` adds a
read-only lock-busy check and calls that same validation. `alloc_from_new_slab`
invokes it only when `needs_add_partial` is true, after the existing
backing-length check and before the take loop. Thus output-buffer error
precedence is unchanged, full takes do not acquire or validate the partial
list, and valid paths perform no additional lock or IRQ transitions. The
actual locked add still performs its validation immediately before mutation.

## Verification

See `docs/evidence/slab-partial-preflight-20261230/README.md` for the baseline
and fixed focused runs, complete SLUB debug/release suites, official staged
workspace receipt, Clippy/rustfmt results, payload verification, and QEMU
status.

## Remaining boundaries

This repair covers the fresh-slab partial-list lock/boundary preflight only. It
does not prove Linux returns errors for memory corruption, cover later buddy
recovery or map-changing merges, establish whole-slab release policy, migrate
stale handles, implement dynamic registry storage/destruction/ID reuse, prove
payload syscall reachability for this operation, or close live SMP/IRQ/hotplug
gates.
