# Memfd creation rollback — bounded repair

Status: the memfd fd/file allocation transaction and its failure cleanup are
implemented and host-verified. This is not closure of the `files` obligation,
of memfd seal/shmem/hugetlb semantics, or of the payload's file representation.

## Pinned operation and counterexamples

Pinned `memfd_create` (`mm/memfd.c:513-530`) sanitizes flags and allocates the
name, then evaluates `FD_ADD(fd_flags, memfd_alloc_file(...))`. `FD_ADD` reserves
the fd before `memfd_alloc_file` creates the shmem or hugetlb file. On preparation
failure, the fd/file guard unwinds and the automatic name cleanup releases the
name. `memfd_alloc_file` chooses `shmem_file_setup` or `hugetlb_file_setup`, then
performs security, file-mode, and seal initialization (`mm/memfd.c:464-510`).
Both setup paths use pseudo-file allocation; `shmem_file_setup` is detailed at
`mm/shmem.c:5899-5935`.

The old Rust operation allocated the inode, ordinary dentry, file, and a
`MemfdTable` entry before reserving the fd, collapsed inode/dentry errors to
`-ENFILE`, and returned without unwinding those allocations. With an empty world
and `fds.nofile = 0`, it returned `-EMFILE` while retaining the new file, inode,
dentry, and entry. Inode and dentry exhaustion returned `-ENFILE` instead of
`-ENOMEM`; file exhaustion left the earlier inode and dentry behind. A full
64-entry `MemfdTable` also returned `Ok(0)` without storing the new entry, a
separate silent-publication bug. The disposable baseline passes the two
pre-existing tests and fails all five new regressions (`baseline.log.gz`).

## Implementation and ownership

`MemfdCreation` records each subsequently allocated handle. The operation reserves
the fd before creating the inode, pseudo-dentry, and file. After file preparation,
`MemfdTable::alloc_entry` allocates the private entry before fd installation; a
full registry returns `-ENOMEM` rather than publishing a partial file. On error,
cleanup releases the reserved or defensively installed fd, drops the file,
pseudo-dentry, and inode, and removes the unpublished entry in pinned order.
Cleanup failures are assertions because the handles were just allocated under
exclusive table borrows. The private entry-release helper prevents accidental
release of an allocated entry through the public API. Successful publication
leaves the entry, file, and fd alive.

The public `memfd_create` signature and flag/seal computation are unchanged. The
regressions cover fd, inode, dentry, file, and full-registry exhaustion, complete
cleanup, and successful retry.

## Verification

See `docs/evidence/memfd-creation-rollback-20261230/README.md` for exact commands,
baseline/fixed results, complete fs-core suites, the official workspace receipt,
Clippy/rustfmt results, payload verification, and QEMU status. External probes
also record the old and new allocation counts independently of the test oracle.

## Remaining boundaries

The model still creates a fresh regular inode and file for every memfd. Pinned
`memfd_alloc_file` selects shmem or hugetlb storage and stores seal state in
file-private data; the Rust model's fresh inode, `next_ino`, file operations,
seal/release lifetime, and lack of a real hugetlb path therefore differ. The fixed
64-entry `MemfdTable` now fails loudly at capacity but is not dynamic Linux
registry storage. Payload syscall integration, dynamic registry storage and ID
reuse, whole-slab pool release/stale handles, and live SMP/IRQ/hotplug remain open.
