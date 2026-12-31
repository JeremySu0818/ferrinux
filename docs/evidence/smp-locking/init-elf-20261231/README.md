# Initial x86-64 ELF and page tables

Review range afc7defe133a14c4c2aa04cc6a88a64fc88ad02b through
e61fae4759f3000dedfaf11898deda1e8484b891, base 91c6d180f2185eb97f0102113cc22e4af7b19083.
Linux d88db0afbbce4f1e9d73fcd16ec4ed872b6a5bc5, x86-64 defconfig, Q35
qemu64 SMP 4. This is one part of the review of 162 changes.

## Observations

Copy ../syscall-frame-20261231/run.sh next to the two archives from
../syscall-frame-20261231/wide-elf in a temporary directory. From the
repository root invoke that script with bash, a fresh absolute log directory
and the side names. Job c6afa914fb89 ran before and reference. Both old
a24149de boots ended at the page fault prefix without executing the probe.
Linux reached STACK=OK, WIDTH=OK and wait status 00002a00 on both. The
original exit ELF has three loads at 200000, 401000 and 4020d8 hex.
The second needs executable code outside the old fixed PMD. A kernel
copy to the identity address could succeed while user fetch failed.

The pre archive also retains the three original header failures. The
truncation test now keeps p_filesz within the shortened file to isolate
the table check. The 56-byte stride and 65536-byte limit come from
load_elf_phdrs. AT_PHDR starts at zero and follows the last covering
load. The plan borrows the checked initramfs bytes for the exec call.
Linux allocates a copy of the header table.

Job 595cce34dfe7 failed to compile a filter after a Clippy edit. The
corrected probe build 91eba8959966 passed both exits on 874505e9.
The final image 502193cd783354c6d8b3680721cd99f9a4cb609247ae07bd73a56b517f2c8914
also passed both exits, build and verify in baa675f5d8a5. Run pages.sh
with bash, a fresh absolute path and arguments reference candidate.
Both kernels executed the same file prefix, data, zero tail, anonymous
BSS, two-page uname destination and EFAULT checks for text and a hole.
See verified.tar.gz for ELF headers, logs, native.sh and the exact
staged Rust objects. The 28 host cases passed in debug and release.
Clippy on the payload dropped from 45 to 38 diagnostics with no new
message or code. Workspace aa64d666da75 passed 2602, zero ignored.

Job e574dc5d6990 passed all 20 matrix checks, eight first attempts with
exit 99, then copies.sh with a fresh absolute directory. Both unchanged
netlink comparators passed against the retained Linux logs. Absolute
SEQNUM values 1015/1016 versus 89/90 account for lengths 45 versus 43.
The tests check increments, normalized bytes, errors and positive lengths.

## Ownership and limitations

The single BSP prepares tables with interrupts disabled. The low direct
map covers DMA32 frames. Each frame holds one buddy reference. Private
tables link only unique children. Supervisor PMDs are borrowed, never
descended during rollback. Host tests fail each of nine allocation steps,
retry, inspect replacement zeroing and walk the published PTEs. The
kernel root retains its low direct map and mirrors user children in its
upper half with supervisor and NX permissions. Copies validate every
original leaf before forming the alias. IRQ entries save the interrupted
user root across dispatch. The syscall return restores RDI after CR3.
No table reclamation races are possible in this single permanent task.

This eager implementation differs from Linux file VMAs and demand
faults. It preallocates before credential commit, rejects file overruns
early, reserves the low kernel image PMDs, and backs one initial stack
page plus the 128 KiB setup_arg_pages expansion. Dynamic loading,
post-commit failures, partial fault copies, COW, full PTI entry layout,
page-zero policy, stack growth, SMP migration and teardown remain open.
The tests observe program-visible contents and host private tables.
They do not trace the live Linux allocator or force a specific IRQ.
vmas and dispatch remain recheck.
