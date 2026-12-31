# Native init write validation

Use bash run.sh with a fresh absolute output directory followed by
reference and candidate from the repository root. The reference is
d88db0afbbce4f1e9d73fcd16ec4ed872b6a5bc5 defconfig on qemu64 Q35.
The initial reference capture in partial.tar.gz lost the serial tail at
panic. The probe now sleeps 100 ms after output. Job 6013c9fe0983
observed 0FBBF0F0B0FFF11 on Linux and BBBB000BBBB0F11 on 789b0cf1.
Job 9473d48f5f4f observed the Linux sequence on image 454234c5.
All three complete runs used identical init ELF bytes and exited 42
with QEMU status 0. B denotes EBADF, F denotes EFAULT, digits denote
the transfer length. Any other return fails the probe.

In order the probe covers console null empty and nonempty writes,
two invalid descriptors, empty ranges at -1, USER_PTR_MAX and its
successor, high fd bits, read-only mode, then a read-write file with
null empty and nonempty writes, an invalid empty range and a wrapping
range. The final write and read on that descriptor each transfer one
byte. Reading b from abc checks the offset after failure and retry.

The old host test assigned EBADF to a null buffer on fd 3 immediately
after accepting that fd. The new sink records dispatch and only copies
from its own static message. Its pre-fix failure is in before.tar.gz.
The live BSP sink checks descriptor mode, then the full address sum,
then caps the copy. Empty writes never form a slice. Nonempty copies
require readable present user pages before supervisor alias access.
The stopped task owns its fd throughout. The archive write advances
the slot only on success. Linux tty buffering and folio writeback,
partial transfers across faults, notifications, accounting and shared
descriptor lifetimes remain open. No full VFS or SMP claim follows.

Both fmt checks and syscall Clippy passed. Target Clippy matched the
38 baseline diagnostics by code and message. All 21 syscall tests passed
in each profile. Workspace job 9acf23f89bab passed 2602 without skips.
Q35 job 3f394a760796 passed 20/20 with eight exits of 99 and no retries.
