# Pending descriptor cleanup recovery — 2026-12-30

Base: `7515fb1231e7057081fba5b76ba45e93c616fa8a`

Pinned Linux: `d88db0afbbce4f1e9d73fcd16ec4ed872b6a5bc5`

Status: a partial ownership repair. Dynamic registry storage, pool release,
live SMP/IRQ/hotplug, and the full Miri gate remain open. No Miri run is claimed.

## Counterexample

Pinned cache creation allocates a descriptor before publication and releases it
when creation fails. Rust `desc_zalloc` could allocate a descriptor, fail registry
insertion at `CACHE_CAP`, and then lose the only handle if descriptor cleanup
failed. The distinguishing fixture uses a sheaf-resident descriptor, a full
registry, and a slab cache-ID mismatch. Before the repair, the call returned
`ObjectCacheMismatch`, the sheaf size changed from 1 to 0, and the descriptor
remained allocated without a published handle (`before.log.gz`).

The mismatch is checked by `kmem_cache_free` before any slab mutation, so the
object identity can be retained safely for a later repair and retry.

## Implemented transition

- `SlubState` has model-only `pending_descriptor` metadata; it is not a C ABI
  field. The payload build and ABI checks were run to cover the layout change.
- Registry insertion failure records the charged descriptor before cleanup.
  A pre-mutation `ObjectCacheMismatch` leaves it pending; other cleanup
  failures are fail-loud rather than risking a double free.
- A later `desc_zalloc` retries pending cleanup before allocating again. After
  successful cleanup, a still-full registry returns `CacheRegistryOverflow`
  without consuming another object. Making room permits normal creation.

The regression checks the mismatch, restoration of the source sheaf, unchanged
inuse accounting, and successful creation after making room.

## Verification

- Init-chain debug target: **21 passed**, zero failed/ignored
  (`init-chain-debug.log.gz`).
- Complete SLUB native debug: **375 passed**, zero failed/ignored
  (`native-debug.log.gz`).
- Complete SLUB native release: **375 passed**, zero failed/ignored
  (`native-release.log.gz`). The release used `CARGO_PROFILE_RELEASE_LTO=false`
  and one build job to avoid the disk quota.
- Official staged workspace gate: **2111 passed**, exit 0
  (`workspace.log.gz`).
- `cargo clippy --locked -p slub --all-targets -- -D warnings`: clean
  (`clippy.log.gz`); `cargo fmt --check -p slub`: clean.
- Disposable payload build: passed (`payload-build-record.json`).
- `xtask verify`: passed (`payload-verify.log.gz`).
- QEMU boot matrix: **20/20 reached model**, with all comparison checks passing
  (`matrix/attempts.txt` and `matrix/cmp-*.txt`).
- `MB13E_SLUB_STATE` grew by **24 bytes** (`0x3a2d8` to `0x3a2f0`); the exact
  parent/candidate symbol sizes and delta are recorded in `layout.txt`.

The first workspace and release attempts encountered disk quota failures; the
successful runs used fresh external targets, no incremental artifacts, and one
build job. No failed attempt is counted as a passing result.

## Remaining boundaries

The full 149-test SLUB SMP Miri group remains unlaunched because available
memory is below 13,312 MiB. Dynamic registry storage and destruction, other
cleanup failure classes, pool release/stale-handle policy, live SMP/IRQ/hotplug,
and payload/QEMU promotion remain open. The active pool and RCU jobs are not
ACKed by this evidence.
