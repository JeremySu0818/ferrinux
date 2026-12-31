# Adversarial review — krealloc ownership candidate

## Scope and contract

The changed contract is the public `krealloc` allocate/copy/distinct-old-free
sequence in `rust/mm/slub/src/kmalloc_api.rs`, its transient ownership metadata
in `sheaf.rs`, the model-only error variant in `slab.rs`, and the real allocator
fixtures in `kmalloc_api_tests.rs`. The pinned wrapper allocates, copies, and
then frees a distinct old object; it does not define a second fallible free
result. The Rust model does, so ownership must be explicit at every error.

## Wrong implementations challenged

1. **Free the replacement after every copy or old-free error.** Rejected by the
   source trace: `free_to_pcs` can transfer sheaf state and large free can enter
   PCP/buddy recovery before a later error. The entered-cleanup and entered-old-
   free regressions retain both identities and reject a blind retry.
2. **Retry the old free after any error.** Rejected for `OldFreeStarted` and
   `Cleanup { started: true }`: the commit point is not inferred from the final
   request. `take_pending_krealloc` requires deliberate recovery instead.
3. **Treat `preflight_kfree` as a complete atomicity proof.** Not claimed. It
   covers known preconditions only; post-preflight sheaf, freelist, RCU, PCP,
   and intrusive buddy recovery remains open.
4. **Assume the new metadata is layout-neutral.** Rejected by direct host
   probes: parent `SlubState` is `0x3a2f0`, candidate is `0x3a360`, delta `0x70`.
   `layout.txt` preserves the measurement; boot parity is left to the matrix.

## Observations and limits

The focused tests exercise real slab and large allocations, actual copy and
free paths, cleanup preflight failure, entered cleanup failure, entered old-free
failure, explicit recovery, and reuse. The complete SLUB debug/release suites
and staged workspace pass. The build and image verification pass on
`6804cef5…`; payload Clippy retains only the recorded pre-existing error.

The strongest surviving alternative is to add commit markers and automatic
recovery for pre-commit errors. That would be a broader allocator transaction
change and is not proven here. The current conservative recovery boundary is
intentional. `take_pending_krealloc` transfers the record and its recovery
responsibility to the caller; it is not a Drop guard or automatic cleanup, and
dropping it without resolving both identities would violate the API contract.
No production `krealloc` caller or live Linux differential was found, so this
is not a functional or runtime parity claim. The Q35 matrix result is recorded
separately below from these source-level observations.

## Sheaf accounting boundary

The pinned refill path detaches a slab's free chain with `inuse = objects` and
then fills the sheaf; `free_to_pcs` pushes without changing that count, and the
flush performs the later bulk free. Thus a valid object supplied by a sheaf does
not have `inuse == 0` merely because it is free. The cleanup preflight's zero-
inuse rejection is an invalid-model-state guard, not a rejection of ordinary
sheaf recycling (`docs/design/x86-memory-slice.md:2507-2527`).

## Matrix result

Job `d04bc98e677a` passed **20/20** comparisons on image `6804cef5…` with exit
0. `reg256`, `flag256`, and `flag2048` each reached the model on attempt 2 after
one PIT retry; every other boot used attempt 1. All eight final logs contain the
init completion sentinel and bind the same image hash in metadata. The three
PIT-flake attempt logs are preserved in `matrix-logs.tar.gz`; their time-0
sentinel matches retained known platform flakes and precedes SLUB initialization.
The 256/512 meminfo checks retain the expected 84K busy-managed delta. See
`matrix/README.md` for the complete result and input-identity checks. This is a
boot-matrix result, not a live `krealloc` differential or a closure of the
post-commit recovery gates.
