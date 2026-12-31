# Kobject sysfs link validation

Status: bounded parent/target and link-name handling is implemented and verified
on image `00220dc5…`. Dynamic sysfs link-name storage is implemented in the
current candidate on image `55bef9e2…`: it passes `xtask verify` and workspace
2463 tests (job `ca51111c9f04`); standard Q35 matrix job `6030086d8d00` is
passed 20/20 with all boots on attempt 1. General sysfs/VFS, arbitrary-length kobject/kernfs node names, a live
long-name producer, and the separate target-lifetime contract remain open.

## Implemented scope

`KobjectTable::sysfs_create_link` now resolves the parent before the target,
returns `-EFAULT` for a non-root parent without a live sysfs directory and
`-ENOENT` for a target without one, and preserves the root `NIL` control. Link
creation and removal share the C-string view of names. Names up to `NAME_MAX`
remain inline; longer names use fallible dynamic side storage with stable IDs,
full-length duplicate detection, removal, and slot reuse. `links_of` yields a
table-backed `LinkView`, so existing `name_bytes()` observation returns the
complete name rather than a truncated inline buffer. Allocation failure returns
`ENOMEM` without publishing a partial link.

This is dynamic storage for sysfs link names only. Kobject slot names and
arbitrary-length kernfs node names remain separate obligations, as do general
sysfs attribute show/store and VFS integration.

## Verification

- An isolated baseline export at HEAD `4c17017b…` with the new regressions fails
  **19 passed / 2 failed**, exit 101; raw evidence is in
  `docs/evidence/smp-locking/kobject-link-20261231/before/baseline.log`.
- Fixed focused kobject tests pass **21/21** in debug and release. All driver-base
  tests pass, including the real CPU/node and memory/node link-pair callers.
- The current dynamic-name candidate passes its two focused regressions in
  debug and release, including 300-byte names, duplicate/removal/reuse, and
  failure of either allocation stage. Workspace job `ca51111c9f04` passed
  **2,463 tests** with zero failures or ignored cases. Build job `03ffb2a5c4aa`
  produced image `55bef9e2…` and passed `xtask verify`; standard Q35 matrix job
  `6030086d8d00` passed 20/20 with all boots on attempt 1.
- Build job `0e344fff9d82` produced image `00220dc5…`; `xtask verify` and a
  standard Q35 boot passed. Workspace job `2d7d127d3d5c` passed **2,367 tests**
  with no failures or ignored cases. Matrix job `4546b4077d19` passed **20/20**
  with one attempt per boot.

## Remaining lifetime gap

`kernfs_create_link` acquires a target kernfs-node reference and `kernfs_put`
releases it during link destruction. `LinkRec` does not yet model that separate
kernfs lifetime. A direct `kobject_get`/`kobject_put` substitution would conflate
kobject and kernfs teardown, so target lifetime and final link cleanup remain
open. Kobject slot names also retain their fixed `NAME_MAX` representation;
arbitrary-length kernfs node names are not closed by the link side table.
The existing CPU/node and memory/node callers copy names into `NAME_MAX`
buffers, so they do not provide a live long-name producer. Host regressions
verify the operation; a running-kernel long-name differential remains open,
and no test-only syscall or fixture producer was added.

A heap-backed directory/link-node attempt was not retained. `PAYLOAD_ALLOC_READY`
is false during `f8a_ksysfs_init` and `f8b_driver_init`, including early node/CPU
link registration, and is published only by the later `f_kobject_uevent_init`.
Eager allocation therefore fails those boot paths, while lazy allocation would
drop early links. No fixed-capacity substitute, synthetic early allocator, or
boot-order change is used; the separate target-lifetime contract remains open.
The failing slot-reuse counterexample is preserved as `before/target-lifetime.log`
under the evidence directory below.

Evidence: `docs/evidence/smp-locking/kobject-link-20261231/`.
