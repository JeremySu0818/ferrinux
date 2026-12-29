# Timerfd creation rollback — bounded repair

Status: the fd/file allocation transaction and its failure cleanup are implemented
and host-verified. This is not closure of the `files` obligation, of timerfd
arming/expiry semantics, or of the payload's anonymous-inode model.

## Pinned operation and counterexamples

Pinned `timerfd_create` (`fs/timerfd.c:424-470`) allocates and initializes the
context before evaluating `FD_ADD`. `FD_ADD` first reserves an unused fd and
only then evaluates `anon_inode_getfile_fmode` (`include/linux/file.h:195-253`).
The `fd_prepare` destructor releases a reserved fd before dropping a file on
preparation failure (`include/linux/file.h:162-168`); the context's automatic
`kfree` remains the owner until successful publication. `alloc_file_pseudo`
allocates a lookup-less pseudo-dentry and returns `-ENOMEM` when path or file
allocation fails (`fs/file_table.c:402-438`). The published file's release
callback eventually frees the context with `kfree_rcu` (`fs/timerfd.c:270-281`).

The old Rust operation allocated the context, inode, dentry, and file before
reserving the fd, collapsed inode/dentry errors to `-ENFILE`, and returned
without unwinding those allocations. The smallest distinguishing input is an
otherwise empty world with `fds.nofile = 0`: pinned behavior is `-EMFILE` with
no per-operation inode/dentry/file retained, while the old Rust result retained
the context, inode, dentry, and file. Inode and dentry exhaustion also returned
`-ENFILE` instead of the allocation operation's `-ENOMEM`; file exhaustion left
the earlier context/inode/dentry allocations behind. The disposable `HEAD`
archive with only the new tests is retained as `baseline.log.gz` in
`docs/evidence/timerfd-fd-rollback-20261230/`.

## Implementation and ownership

`TimerfdCreation` records each handle immediately after its successful
allocation. The operation reserves the fd before creating the inode, pseudo-
dentry, and file. On an error, cleanup releases the reserved or defensively
installed fd, drops the file, pseudo-dentry, and inode, and finally removes the
unpublished context. Cleanup failures are assertions because all handles were
just allocated under exclusive table borrows; they are not silently ignored.
`FdTable::put_unused_fd` rejects installed or invalid handles. Allocation errors
are propagated rather than collapsed to `-ENFILE`. Successful publication
transfers the fd and file to their tables and leaves the context alive.

The public `timerfd_create` signature is unchanged. `TimerfdTable::free` is the
model's explicit removal operation for an unpublished context; arbitrary live
context destruction and ID reuse are not claimed.

## Verification

See `docs/evidence/timerfd-fd-rollback-20261230/README.md` for the exact commands,
baseline/fixed results, workspace identity, payload verification, and QEMU
receipts. The regression covers fd, inode, dentry, and file exhaustion plus
retry after each failure.

## Remaining boundaries

The existing model still allocates a fresh inode for each timerfd. Pinned
`anon_inode_getfile` instead uses the singleton `anon_inode_inode` with `ihold`,
and stores the timerfd context in `file->private_data`; anonymous inode mode,
`next_ino`, file operations, and release-driven context lifetime therefore
differ. A failed later allocation can advance the model's `next_ino` even after
its temporary inode slot is released. Those are separate representation changes,
not hidden by this rollback repair. No payload syscall producer for timerfd was
found in this unit. The fixed-capacity context registry, dynamic storage,
destruction/ID reuse, timer semantics, and live VFS integration
have not been closed.
