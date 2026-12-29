# Recycled descriptor zeroing — 2026-12-30

Base: `db3eb83804e09c927aee39cedf72896e5497e52f`

Pinned Linux: `d88db0afbbce4f1e9d73fcd16ec4ed872b6a5bc5`

Status: a partial follow-up to the allocation-zeroing repair. No Miri, payload,
QEMU, dynamic-registry, pool-release, or full-rewrite closure is claimed.

## Counterexample and repair

Pinned `kmem_cache_zalloc` zeroes the complete descriptor object before
`bootstrap` or cache creation copies and publishes it. Rust `desc_zalloc`
allocated the object but inserted only `KmemCache::new_zero()` into the registry;
the backing bytes could therefore retain a recycled object's contents.

The regression allocates one descriptor, stamps the next free descriptor with
`0xA5` while preserving its freepointer, and allocates the second descriptor.
The unmodified code returns with nonzero backing bytes (`before.log.gz`). The
first fixture attempt also corrupted the freepointer and was retained separately
as `fixture-before.log.gz`; it is not used as counterexample evidence.

`desc_zalloc` now calls the preflighted `slabmem::zero_bytes` operation for the
complete `object_size` before registry insertion. If that operation fails, the
private descriptor is returned to its source cache; cleanup failure is
fail-loud because no descriptor handle has been published. The short-window
regression checks the original `BackingOutOfRange`, unchanged bytes and inuse
accounting after cleanup, and a successful retry.

## Verification

- Init-chain debug target: **20 passed**, zero failed/ignored
  (`init-chain-debug.log.gz`).
- Complete SLUB native debug: **374 passed**, zero failed/ignored
  (`native-debug.log.gz`).
- Complete SLUB native release: **374 passed**, zero failed/ignored
  (`native-release.log.gz`). This run used `CARGO_PROFILE_RELEASE_LTO=false`,
  `CARGO_INCREMENTAL=0`, and one build job to avoid the disk quota.
- Official staged workspace gate: **2110 passed**, exit 0
  (`workspace.log.gz`). Its header records the base, pin, and both staged Rust
  blob identities.
- `cargo clippy --locked -p slub --all-targets -- -D warnings`: clean
  (`clippy.log.gz`).
- `cargo fmt --check -p slub`: clean.

An earlier release attempt exhausted the disk quota and did not produce a test
result; its partial log is retained as `release-quota.log.gz`. The successful
release and workspace runs used fresh external targets and no incremental
artifacts.

## Remaining boundaries

The full 149-test SLUB SMP Miri group remains unlaunched because available
memory is below 13,312 MiB. Large-object `krealloc` growth, other direct
low-level zeroing callers, dynamic registry storage/destruction, pool release,
live SMP/IRQ/hotplug, payload, and QEMU remain open. The active pool and RCU
jobs remain unACKed; this evidence does not alter their input identity.
