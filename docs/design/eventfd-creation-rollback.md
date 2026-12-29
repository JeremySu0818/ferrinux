# Eventfd creation rollback — bounded repair

Status: the eventfd fd/file allocation transaction and its failure cleanup are
implemented and host-verified. This is not closure of the `files` obligation,
of eventfd read/write/poll semantics, or of the payload's anonymous-inode and
IDA models.

## Pinned operation and counterexamples

Pinned `do_eventfd` (`fs/eventfd.c:379-411`) allocates the context with
`__free(kfree)`, validates flags, and evaluates `FD_PREPARE`. The fd is reserved
before `anon_inode_getfile_fmode` creates the file. A preparation error returns
through the fd/file cleanup guard and the context's automatic `kfree`.
After file preparation succeeds, the pin assigns `ctx->id = ida_alloc(...)`,
retains the context, and publishes the fd. `alloc_file_pseudo` supplies the
lookup-less pseudo-dentry and `-ENOMEM` allocation errors
(`fs/file_table.c:402-438`). `eventfd_free_ctx` releases an ID only when it is
nonnegative (`fs/eventfd.c:82-87`).

The old Rust operation allocated the context, inode, ordinary dentry, and file
before reserving the fd, collapsed inode/dentry errors to `-ENFILE`, and assigned
and incremented `next_id` during context allocation. With `fds.nofile = 0`, the
old path retained all four object classes and consumed an ID despite returning
`-EMFILE`. Inode and dentry exhaustion returned `-ENFILE` instead of `-ENOMEM`;
file exhaustion left the earlier context/inode/dentry allocations behind. The
disposable baseline run failed all four new regressions (`baseline.log.gz`).

## Implementation and ownership

`EventfdCreation` records each handle immediately after successful allocation.
The operation reserves the fd before creating the inode, pseudo-dentry, and file.
`EventfdTable::alloc` creates an unpublished slot with an unassigned ID;
`assign_id` is called only after file preparation, before publication. On error,
cleanup releases the reserved or defensively installed fd, drops the file,
pseudo-dentry, and inode, and removes the unpublished context. Cleanup failures
are assertions because the handles were just allocated under exclusive table
borrows. Allocation errors are propagated instead of collapsed to `-ENFILE`.
Successful publication leaves the context, ID, file, and fd alive.

The public `do_eventfd` signature is unchanged. The regression covers fd,
inode, dentry, and file exhaustion, complete cleanup, unchanged `next_id` on
failure, and successful retry with ID 0.

## Verification

See `docs/evidence/eventfd-fd-rollback-20261230/README.md` for exact commands,
baseline/fixed results, complete fs-core suites, the official workspace receipt,
Clippy/rustfmt results, payload verification, and QEMU status.

## Remaining boundaries

The model still allocates a fresh inode for each eventfd. Pinned
`anon_inode_getfile` instead uses the singleton `anon_inode_inode` with `ihold`,
and stores the context in `file->private_data`; anonymous inode mode, `next_ino`,
file operations, and release-driven context lifetime therefore differ. The pin
also does not check the negative result of `ida_alloc` before publication; this
repair models successful ID assignment only and does not claim IDA-exhaustion
parity, arbitrary ID reuse, or destruction semantics. No payload syscall
producer for eventfd was found in this unit. Dynamic registry storage,
whole-slab pool release/stale handles, later buddy recovery, and live SMP/IRQ/hotplug remain open.
