# Signalfd creation rollback — bounded repair

Status: the signalfd fd/file allocation transaction and its failure cleanup are
implemented and host-verified. This is not closure of the `files` obligation,
of signal delivery semantics, or of the payload's anonymous-inode model.

## Pinned operation and counterexamples

Pinned `do_signalfd4` (`fs/signalfd.c:267-295`) validates flags and sanitizes the
mask. For `ufd == -1`, it allocates a context with `__free(kfree)` and evaluates
`FD_ADD`. The fd is reserved before `anon_inode_getfile_fmode` creates the file;
on success the context is retained, and on preparation failure the fd/file
cleanup guard and the context's automatic `kfree` release the partial state.
`alloc_file_pseudo` supplies the lookup-less pseudo-dentry and `-ENOMEM`
allocation errors (`fs/file_table.c:402-438`). The existing-fd branch updates
the mask under the signal lock and is unchanged by this repair.

The old Rust creation branch allocated the context, inode, ordinary dentry, and
file before reserving the fd, collapsed inode/dentry errors to `-ENFILE`, and
returned without unwinding those allocations. With `fds.nofile = 0`, the old
path retained all four object classes despite returning `-EMFILE`. Inode and
dentry exhaustion returned `-ENFILE` instead of `-ENOMEM`; file exhaustion left
the earlier context/inode/dentry allocations behind. The disposable baseline
failed all four new regressions (`baseline.log.gz`).

## Implementation and ownership

`SignalfdCreation` records each handle immediately after successful allocation.
The operation reserves the fd before creating the inode, pseudo-dentry, and file.
On error, cleanup releases the reserved or defensively installed fd, drops the
file, pseudo-dentry, and inode, and removes the unpublished context. Cleanup
failures are assertions because the handles were just allocated under exclusive
table borrows. Allocation errors are propagated instead of collapsed to
`-ENFILE`. Successful publication leaves the context, file, and fd alive.

The public `do_signalfd4` signature and the existing-fd mask-update behavior are
unchanged. The regression covers fd, inode, dentry, and file exhaustion, complete
cleanup, and successful retry.

## Verification

See `docs/evidence/signalfd-fd-rollback-20261230/README.md` for exact commands,
baseline/fixed results, complete fs-core suites, the official workspace receipt,
Clippy/rustfmt results, payload verification, and QEMU status.

## Remaining boundaries

The model still allocates a fresh inode for each signalfd. Pinned
`anon_inode_getfile` instead uses the singleton `anon_inode_inode` with `ihold`,
and stores the context in `file->private_data`; anonymous inode mode, `next_ino`,
file operations, and release-driven context lifetime therefore differ. Signal
delivery, mask-update locking, and payload syscall integration are not closed by
this creation rollback. Dynamic registry storage/destruction/ID reuse, whole-slab
pool release/stale handles, later buddy recovery, and live SMP/IRQ/hotplug remain open.
