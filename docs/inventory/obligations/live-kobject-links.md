# Kobject sysfs link validation

Status: bounded parent/target and link-name handling is implemented and verified
on image `00220dc5…`. General sysfs/VFS and arbitrary-length kernfs name storage
remain open.

## Implemented scope

`KobjectTable::sysfs_create_link` now resolves the parent before the target,
returns `-EFAULT` for a non-root parent without a live sysfs directory and
`-ENOENT` for a target without one, and preserves the root `NIL` control. Link
creation and removal share the C-string view of names. Names beyond the fixed
registry's recorded `NAME_MAX` capacity return `ENOMEM` instead of being silently
truncated into a different link identity.

The over-capacity behavior is a model capacity rule, not Linux parity for
arbitrary-length kernfs names. General sysfs attribute show/store, VFS
integration, and dynamic kernfs name storage remain separate obligations.

## Verification

- An isolated baseline export at HEAD `4c17017b…` with the new regressions fails
  **19 passed / 2 failed**, exit 101; raw evidence is in
  `docs/evidence/smp-locking/kobject-link-20261231/before/baseline.log`.
- Fixed focused kobject tests pass **21/21** in debug and release. All driver-base
  tests pass, including the real CPU/node and memory/node link-pair callers.
- Build job `0e344fff9d82` produced image `00220dc5…`; `xtask verify` and a
  standard Q35 boot passed. Workspace job `2d7d127d3d5c` passed **2,367 tests**
  with no failures or ignored cases. Matrix job `4546b4077d19` passed **20/20**
  with one attempt per boot.

## Remaining lifetime gap

`kernfs_create_link` acquires a target kernfs-node reference and `kernfs_put`
releases it during link destruction. `LinkRec` does not yet model that separate
kernfs lifetime. A direct `kobject_get`/`kobject_put` substitution would conflate
kobject and kernfs teardown, so target lifetime and final link cleanup remain
open.

Evidence: `docs/evidence/smp-locking/kobject-link-20261231/`.
