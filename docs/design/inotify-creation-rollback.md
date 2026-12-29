# Inotify creation rollback — bounded repair

Status: the inotify fd/file allocation transaction and its failure cleanup are
implemented and host-verified. This is not closure of the `files` obligation,
of inotify watch/group lifetime semantics, or of the payload's anonymous-inode
model.

## Pinned operation and counterexamples

Pinned `do_inotify_init` (`fs/notify/inotify/inotify_user.c:682-704`) validates
flags, allocates an `fsnotify_group`, and calls `anon_inode_getfd`. The latter
is `FD_ADD(flags, __anon_inode_getfile(...))` (`fs/anon_inodes.c:275-305`):
the fd is reserved before the anonymous file is created. On preparation failure,
the fd/file guard releases its partial allocations and `do_inotify_init` destroys
the group. `alloc_file_pseudo` supplies the lookup-less pseudo-dentry and
`-ENOMEM` allocation errors (`fs/file_table.c:402-438`). Both `inotify_init1`
and the legacy `inotify_init` syscall call this shared `do_inotify_init` path
(`inotify_user.c:707-714`), so the repair covers both production entry points.

The old Rust operation allocated the group, inode, ordinary dentry, and file
before reserving the fd, collapsed inode/dentry errors to `-ENFILE`, and returned
without unwinding those allocations. With an empty world and `fds.nofile = 0`,
the old path returned `-EMFILE` while retaining the new file and the other
creation objects. Inode and dentry exhaustion returned `-ENFILE` instead of
`-ENOMEM`; file exhaustion left the earlier group/inode/dentry allocations behind.
The disposable baseline passes the three pre-existing tests and fails all four
new regressions (`baseline.log.gz`).

## Implementation and ownership

`InotifyCreation` records the group and each subsequently allocated handle. The
operation reserves the fd before creating the inode, pseudo-dentry, and file.
On error, cleanup releases the reserved or defensively installed fd, drops the
file, pseudo-dentry, and inode, and removes the unpublished group in pinned
order. Cleanup failures are assertions because the handles were just allocated
under exclusive table borrows. The private group-release helper also requires an
empty watch set, preventing accidental release of a watched group. Allocation
errors are propagated instead of collapsed to `-ENFILE`. Successful publication
leaves the group, file, and fd alive.

The public `do_inotify_init` signature and the existing watch/mask operations are
unchanged. The regressions cover fd, inode, dentry, and file exhaustion, complete
cleanup, and successful retry with a fresh group identity.

## Verification

See `docs/evidence/inotify-creation-rollback-20261230/README.md` for exact
commands, baseline/fixed results, complete fs-core suites, the official workspace
receipt, Clippy/rustfmt results, payload verification, and QEMU status.

## Remaining boundaries

The model still allocates a fresh inode for each inotify instance. Pinned
`anon_inode_getfd` instead uses the singleton `anon_inode_inode` with `ihold`,
and stores the group in `file->private_data`; anonymous inode mode, `next_ino`,
file operations, and release-driven group lifetime therefore differ. The fixed
16-group registry, signal/watch delivery, mask-update locking, and payload syscall
integration are not closed by this creation rollback. Dynamic registry storage,
whole-slab pool release/stale handles, and
live SMP/IRQ/hotplug remain open.
