# Native init read/write O_ACCMODE mode derivation

Use bash run.sh with a fresh absolute output directory followed by
reference and candidate from the repository root. The reference is
d88db0afbbce4f1e9d73fcd16ec4ed872b6a5bc5 defconfig on qemu64 Q35
(pinned QEMU 11.1.4). Two initial foreground runs (a765a98da6d7 and
c1df6f672b00, preserved in timeout-attempt*.tar.gz) timed out under
inherited non-null stdin before closing stdin in run.sh. Job
64f5e862f3cd observed ACC=BBBBB1BB111 on Linux and ACC=10FBB1BB111 on
cc6fca26. Job 8d41844dda50 observed ACC=BBBBB1BB111 on candidate image
17be87393a82943df6bd00fc9bfd3161a203938d2f7dacf5a7dc8902c5a5b651.
All complete runs used identical init ELF
f496979d230ce10d201078065a2c814f8821363280989e150353e3e84bf9f72b and
exited 42 with QEMU status 0.

The probe opens /data ("abc") with flags=3 (O_ACCMODE) and checks
read(fd, buf, 1), read(fd, 0, 0), read(fd, -1, 1), write(fd, buf, 1),
and write(fd, -1, 1), followed by neighboring controls for O_RDONLY
(0), O_WRONLY (1), and O_RDWR (2). Linux derives f_mode via
OPEN_FMODE(flag) = ((flag + 1) & O_ACCMODE) (include/linux/fs.h:3579,
fs/file_table.c:203), giving f_mode == 0 for mode 3 so vfs_read and
vfs_write both return -EBADF before access_ok. Pre-fix Ferrinux only
rejected O_WRONLY in InitSyscallSink::read, returning 1, 0, and
-EFAULT on the three mode-3 reads.

Both InitSyscallSink::read and InitSyscallSink::write now call
fs_core::open::fmode_from_acc_mode(open.flags) and test FMODE_READ
and FMODE_WRITE respectively.

cargo fmt --check (fs-core and kernel-x86-64) and fs-core Clippy
(-D warnings) passed. Four fs-core open tests passed in debug and
release profiles. Workspace job 4863bf86995f passed 2602 tests with
0 failed and 0 ignored. Q35 job d1cb6404cf12 passed 20/20 with eight
exits of 99 and no retries. Full struct file f_mode lifetime,
O_PATH, partial fault copies, and concurrent fd ownership remain open.
