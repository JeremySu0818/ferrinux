# Pipe creation error precedence — bounded repair

Status: the pipe dentry allocation error is propagated correctly and the existing
creation guard is covered by new regressions. This is not closure of the `files`
obligation, pipe notification/watch-queue semantics, or payload syscall integration.

## Pinned operation and counterexample

Pinned `create_pipe_files` (`fs/pipe.c:1009-1062`) returns `-ENFILE` specifically
when `get_pipe_inode()` fails (`fs/pipe.c:1011-1016`). A later `alloc_file_pseudo`
failure returns `PTR_ERR(f)`, so dentry allocation failure is `-ENOMEM`.
`__do_pipe_flags` then reserves the read and write fds and unwinds both files on
failure (`fs/pipe.c:1065-1097`).

The Rust `create_pipe_files` already had an owned `PipeCreation` guard, but it
mapped both `new_inode` and `d_alloc_pseudo` errors to `-ENFILE`. The inode mapping
is consistent with the pin; the dentry mapping is not. With all dentry slots
occupied, the old Rust path returned `-ENFILE` instead of `-ENOMEM`. The existing
fd-allocation tests did not distinguish this error-precedence case.

## Implementation and ownership

The production change is limited to propagating the `d_alloc_pseudo` error with
`?`, preserving the inode `-ENFILE` special case. The existing guard continues to
release the reserved or installed fds, both files, the pseudo-dentry, and the
inode on every later failure. No allocation order, public signature, flag mask,
or successful pipe identity is changed.

Regressions cover dentry exhaustion and retry, failure of the second file after
the first file was allocated, and inode exhaustion as a neighboring `-ENFILE`
control. External old/new probes independently record the error and allocation
counts.

## Verification

See `docs/evidence/pipe-error-precedence-20261230/README.md` for exact commands,
baseline/fixed results, complete fs-core suites, the official workspace receipt,
Clippy/rustfmt results, payload verification, and QEMU status.

## Remaining boundaries

The model still does not implement `O_NOTIFICATION_PIPE` watch-queue initialization,
the shared `pipe_inode_info` reader/writer lifecycle, or a payload syscall caller.
Dynamic registry storage and ID reuse, whole-slab pool release/stale handles, and live SMP/IRQ/hotplug remain open.
