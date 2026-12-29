# Eventfd creation rollback — 2026-12-30

Base scratch HEAD: `be03cf53ced55cbe251db15e98a4dede3f8b33eb`
Linux pin: `d88db0afbbce4f1e9d73fcd16ec4ed872b6a5bc5`

This is a bounded `do_eventfd` failure-atomicity repair. The source-derived
contract and remaining representation gaps are in
`docs/design/eventfd-creation-rollback.md`.

## Contract and counterexample

Pinned Linux allocates the eventfd context before `FD_PREPARE`, reserves the fd
before evaluating the anonymous file expression, and assigns the IDA identity
only after file preparation (`fs/eventfd.c:379-411`). `alloc_file_pseudo` uses a
lookup-less pseudo-dentry (`fs/file_table.c:402-438`). On preparation failure,
the reserved fd is released before file/path/context cleanup.

The old Rust operation allocated the context, inode, ordinary dentry, and file
before reserving the fd, collapsed inode/dentry errors to `-ENFILE`, and consumed
`next_id` during context allocation. With `fds.nofile = 0`, it returned `-EMFILE`
while retaining those objects and consuming an ID. Inode and dentry exhaustion
also returned `-ENFILE`, and file exhaustion left earlier allocations behind.
The disposable baseline failed **4/6** eventfd tests (`baseline.log.gz`);
`baseline-id.log.gz` additionally shows `next_id` changing from 0 to 1 on the
fd-failure path.

The fix introduces an owned `EventfdCreation` guard. It reserves the fd first,
tracks the context, inode, pseudo-dentry, file, and installation state, and on
error releases those resources in pinned order while preserving the original
errno. `EventfdTable::alloc` leaves the ID unassigned until file preparation,
so failed creation does not consume an ID. Successful publication leaves the
context and ID alive.

## Completed verification

- New regressions cover fd, inode, dentry, and file exhaustion, complete cleanup,
  unchanged `next_id` on failure, and successful retry with ID 0. Fixed focused
  result: **6 passed, 0 failed, 0 ignored** in debug and release
  (`focused-debug.log.gz`, `focused-release.log.gz`).
- Complete `fs-core`: **201 passed, 0 failed, 0 ignored** in debug and release
  (`debug.log.gz`, `release.log.gz`).
- Official staged workspace exercise: **2125 passed, 0 failed, 0 ignored**, exit
  0, with the staged eventfd blob identities in the log header
  (`workspace-debug-final2.log.gz`; the earlier receipt is retained as
  `workspace-debug.log.gz`).
- Touched-file rustfmt check and `cargo clippy --locked -p fs-core --all-targets`
  passed (`rustfmt.log.gz`, `clippy.log.gz`).
- Payload build and `xtask verify` passed. Image SHA-256:
  `ddecec7c399ddc499a4fb3f00820199d693914f868c83663d7bfb93716432450`
  (`payload-build.log.gz`, `payload-verify.log.gz`, `build-record.json`).

## QEMU status

Tracked job `d2c40015fdd6` exited **0** and reported **20/20 DIFF-PASS**. All
eight final serial logs reached the model; `flag256` succeeded on its third
attempt after the documented PIT retries. The comparison receipts and final
logs are in `matrix/`, with `qemu.log.gz` recording the summary. The image
SHA-256 remained
`ddecec7c399ddc499a4fb3f00820199d693914f868c83663d7bfb93716432450` in every
final per-boot metadata file. The matrix copied logs without `.meta`, so its
regular comparisons initially skipped condition equivalence. Supplementary
explicit metadata comparisons in `conditions/` pass every condition key for all
four regular boots. `qemu-input-review.log.gz` verifies byte-identical raw
copies, completion markers, the image hash, QEMU 11.1.4, initramfs,
machine/CPU/memory/SMP, and the expected flag instrumentation command line for
all eight boots. The job was ACKed only after these receipts were preserved.
This ACK binds the exact image artifact, not the unrelated main-checkout HEAD
or a committed eventfd source revision.

## Remaining gates

This repairs eventfd creation/fd-allocation unwind only. Singleton anonymous-
inode behavior, `next_ino`, file-private context ownership and release, IDA
exhaustion and arbitrary ID reuse/destruction, timer/event semantics, a payload
syscall caller, dynamic registry storage/destruction/ID reuse, pool release and
stale handles, the full 149-test SLUB SMP Miri group, and live SMP/IRQ/hotplug
remain open. No fresh Miri result is claimed. The scratch `check_docs.py`
invocation is blocked by `Startup exceeds 12 KiB (19857 bytes)`; no
documentation-index pass is claimed.
