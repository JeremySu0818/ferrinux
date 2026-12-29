# Epoll creation rollback — bounded repair

Status: the fd/file allocation transaction and its failure cleanup are
implemented and host-verified. This is not closure of the `files` obligation,
of epoll watch-list semantics, or of the payload's anonymous-inode model.

## Pinned operation and counterexample

Pinned `do_epoll_create` (`fs/eventpoll.c:2509-2537`) allocates the eventpoll,
then uses `FD_PREPARE`: `get_unused_fd_flags` reserves the descriptor before
`anon_inode_getfile` creates the file. `fd_prepare`'s destructor releases a
reserved fd and then the file on error; `do_epoll_create` calls
`ep_clear_and_put` when preparation fails (`include/linux/file.h:162-233`).
`alloc_file_pseudo` allocates the lookup-less dentry and returns `-ENOMEM` on
its allocation failure (`fs/file_table.c:402-438`).

The old Rust operation allocated the epoll, inode, dentry, and file before
reserving the fd, collapsed inode/dentry errors to `-ENFILE`, and returned
without unwinding any of those allocations. The distinguishing input is an
otherwise empty world with `fds.nofile = 0`: pinned behavior is `-EMFILE` with
no per-operation allocations retained; the old Rust result was `-EMFILE` with
`[epoll, inode, dentry, file, fd] = [1, 1, 1, 1, 0]`. Inode, dentry, and file
exhaustion similarly left partial state and returned `-ENFILE` instead of
`-ENOMEM`. The pre-fix disposable-archive run is `before.log` in
`docs/evidence/epoll-creation-rollback-20261229/`.

## Implementation and ownership

`EpollCreation` records each handle immediately after its successful
allocation. On an error, cleanup runs in pin order: release the reserved (or
installed, defensively) fd, `fput` the file, `dput` the pseudo-dentry, `iput`
the inode, and remove the epoll slot. Cleanup failures are assertions because
all handles were just allocated under exclusive table borrows; they are not
silently ignored. `FdTable::put_unused_fd` rejects installed or invalid
handles. `DentryTable::d_alloc_pseudo` marks the lookup-less dentry so `dput`
can release it at zero count without changing the existing ordinary-positive
dentry lifecycle.

The allocation errors are propagated from the table operations, preserving
`-ENOMEM` for inode/dentry/file exhaustion and `-EMFILE` for fd exhaustion.
The public `do_epoll_create`/`epoll_create` signatures are unchanged.

## Verification

- Pre-fix disposable archive: 0/4 regression tests passed; all four failed
  with the predicted errors or retained slots (`before.log`).
- Fixed focused regression: 4/4 passed (`focused-after-final.log.gz`).
- Full `fs-core`: 191 passed in debug and 191 passed in release
  (`fs-core-debug-final.log.gz`, `fs-core-release-final.log.gz`).
- Staged workspace gate: 2,065 passed (`workspace-debug-final.log.gz`).
- `cargo clippy --locked -p fs-core --all-targets`: passed.

## Remaining boundaries

The existing model still allocates a fresh inode for each epoll and stores the
epoll index in `inode.i_private`. Pinned `anon_inode_getfile` instead uses the
singleton `anon_inode_inode` with `ihold`, and stores the eventpoll in
`file->private_data`; anonymous inode mode and `next_ino` behavior also differ.
A failed temporary inode allocation can therefore still advance the model's
`next_ino` even after its slot is released. Those are separate representation
changes, not hidden by this rollback repair. The watch-list remains a
creation-only placeholder, and no payload syscall producer for epoll was found
in this unit. `files`, `policy`, and `dispatch` remain `recheck`; pool/grace,
stale-handle, and live VFS integration requirements are unchanged.
