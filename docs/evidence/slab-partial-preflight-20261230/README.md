# SLUB fresh-slab partial-list preflight — 2026-12-30

Base scratch HEAD: `9634dadbdbc727442524a2300c14e551839b3d23`
Linux pin: `d88db0afbbce4f1e9d73fcd16ec4ed872b6a5bc5`

This is a bounded `alloc_from_new_slab` failure-atomicity repair. The
source-derived contract and remaining boundaries are in
`docs/design/slab-partial-preflight.md`.

## Counterexample and implementation

The old operation took objects, ran constructors, set `inuse`, and built the
freelist before `add_partial` could report lock contention or a corrupt partial
boundary. A held list lock therefore returned `LocalLockContended` after the
fresh slab had changed; a poisoned head had the same late `ListCorrupt` shape.
The new read-only preflight checks lock ownership and the existing boundaries
before any of those effects, while the actual locked add still validates
immediately before mutation.

Two regressions cover lock contention with unlock/retry and a poisoned boundary
through the public removal path. The unmodified implementation failed both at
`inuse == 1`; the fixed implementation passes both (`baseline-2.log.gz`,
`focused.log.gz`).

## Completed verification

- Focused filter: **3 passed, 0 failed, 0 ignored** (`focused.log.gz`).
- Complete SLUB: **379 passed, 0 failed, 0 ignored** in debug and release
  (`debug.log.gz`, `release.log.gz`).
- Official staged workspace exercise: **2121 passed, 0 failed, 0 ignored**, exit
  0, with the staged SLUB blob identities in the log header
  (`workspace-debug.log.gz`).
- Touched-file rustfmt check and `cargo clippy --locked -p slub --all-targets`
  passed (`rustfmt.log.gz`, `clippy.log.gz`).
- Payload build and `xtask verify` passed. Image SHA-256:
  `c8167217eee1ad0cceafc6e07fddbfcdb2dba14216a552f51dc2907a8feff618`
  (`payload-build.log.gz`, `payload-verify.log.gz`, `build-record.json`).

## QEMU status

Tracked job `f542e6557784` exited **0** and reported **20/20 DIFF-PASS**. All
eight final serial logs reached the model; `flag256` required the harness's
second attempt after the documented PIT platform flake. The comparison receipts
and final logs are in `matrix/`, with `qemu.log.gz` recording the summary. The
image SHA-256 remained
`c8167217eee1ad0cceafc6e07fddbfcdb2dba14216a552f51dc2907a8feff618` in every
final per-boot metadata file. The matrix copied logs without `.meta`, so its
regular comparisons initially skipped condition equivalence. Supplementary
explicit metadata comparisons in `conditions/` pass every condition key for all
four regular boots. `qemu-input-review.log.gz` verifies byte-identical raw
copies, completion markers, the image hash, QEMU 11.1.4, initramfs,
machine/CPU/memory/SMP, and the expected flag instrumentation command line for
all eight boots. The job was ACKed only after these receipts were preserved.
This ACK binds the exact image artifact, not the unrelated main-checkout HEAD
or a committed SLUB source revision.

## Remaining gates

This does not close whole-slab release policy, stale-handle consumers, later
buddy/map-changing recovery, dynamic registry storage/destruction/ID reuse,
payload integration for this operation, the full 149-test SLUB SMP Miri group,
or live SMP/IRQ/hotplug. No fresh Miri result is claimed. The scratch
`check_docs.py` invocation is blocked by `Startup exceeds 12 KiB (18787 bytes)`;
no documentation-index pass is claimed.
