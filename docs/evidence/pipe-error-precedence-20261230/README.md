# Pipe creation error precedence — 2026-12-30

Base scratch HEAD: `00001207df15687e9222a9b3c3d4e8015104f563`
Linux pin: `d88db0afbbce4f1e9d73fcd16ec4ed872b6a5bc5`

This is a bounded `create_pipe_files` error-precedence repair. The source-derived
contract and remaining representation gaps are in
`docs/design/pipe-error-precedence.md`.

## Contract and counterexample

Pinned Linux returns `-ENFILE` only when `get_pipe_inode()` fails
(`fs/pipe.c:1011-1016`). A later `alloc_file_pseudo` failure returns its actual
error, including `-ENOMEM` for dentry allocation failure (`fs/pipe.c:1027-1044`).
`__do_pipe_flags` then reserves the two fds and performs the existing cleanup
(`fs/pipe.c:1065-1097`).

The old Rust operation mapped both inode and dentry allocation errors to
`-ENFILE`. With all dentry slots occupied, it returned `-ENFILE` instead of
`-ENOMEM`. The existing `PipeCreation` guard already released the partial pipe
state, but the error precedence was wrong. The disposable baseline passes **5/6**
tests and fails the new dentry regression (`baseline.log.gz`). The second-file and
inode controls pass, confirming that the guard and the inode `-ENFILE` special
case were already correct.

The fix propagates the `d_alloc_pseudo` error with `?` and leaves the inode
mapping unchanged. New regressions cover dentry exhaustion and retry, failure of
the second file after the first file was allocated, and inode exhaustion as a
neighboring control.

## Completed verification

- Fixed focused result: **6 passed, 0 failed, 0 ignored** in debug and release
  (`focused-debug.log.gz`, `focused-release.log.gz`).
- Complete `fs-core`: **217 passed, 0 failed, 0 ignored** in debug and release
  (`debug.log.gz`, `release.log.gz`).
- Official staged workspace exercise: **2141 passed, 0 failed, 0 ignored**, exit
  0, with the staged pipe blob identities in the log header
  (`workspace-debug.log.gz`).
- Touched-file rustfmt check and `cargo clippy --locked -p fs-core --all-targets`
  passed (`rustfmt.log.gz`, `clippy.log.gz`).
- External old/new probes are preserved as `probe-baseline.log.gz` and
  `probe-fixed.log.gz`; they show the old dentry `-ENFILE` and the fixed
  `-ENOMEM`, while retaining the inode `-ENFILE` control.
- Payload build and `xtask verify` passed. Image SHA-256:
  `a332a286dd5ec90e91b86ac699d21c251050f4f5eb3efa31cdca1980eddcf19e`
  (`payload-build.log.gz`, `payload-verify.log.gz`, `build-record.json`).

## QEMU verification

Tracked job `43701bbc972f` completed with exit 0 and **20/20** comparisons
(`pass=20 fail=0`) using the separately preserved image at
`/tmp/opencode/pipe-image-a332a286dd5ec90e91b86ac699d21c251050f4f5eb3efa31cdca1980eddcf19e.bin`.
All eight final serial logs reach the model, and every final metadata record names
the same image SHA-256 above. All boots completed on their first attempts. The
independent input review reports no failures and checks raw-log copies, completion,
image identity, and QEMU/machine/CPU/memory/SMP/initramfs/append conditions for
every boot (`qemu-input-review.log.gz`). The runner summary is `qemu.log.gz`;
explicit regular-boot condition-equivalence receipts are under `conditions/`.
The job was ACKed after this evidence was preserved. The matrix used a distinct
path rather than the shared `dist/` path.

## Remaining gates

This repairs pipe dentry error precedence only. `O_NOTIFICATION_PIPE` watch-queue
initialization, shared pipe inode lifetime, a payload syscall caller, dynamic
registry storage/destruction/ID reuse, pool release and stale handles, the full
149-test SLUB SMP Miri group, and live SMP/IRQ/hotplug remain open. No fresh Miri
result is claimed. The scratch `check_docs.py` invocation remains blocked by the
12 KiB startup limit; no documentation-index pass is claimed.
