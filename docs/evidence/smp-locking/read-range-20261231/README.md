# Native init read range validation

Use bash run.sh with a fresh absolute output directory followed by
reference and candidate from the repository root. The reference is
d88db0afbbce4f1e9d73fcd16ec4ed872b6a5bc5 defconfig on qemu64 Q35
(pinned QEMU 11.1.4). Job f0009410c749 observed BB0F0FF1110FF00 on
Linux and BB000F300000000 on bb2aa71c. Job ee56515b1ea3 observed
BB0F0FF1110FF00 on candidate image 51e1e97d626092bffc3b905e8200a9f84f300af3e7d8f7e96a9358f67abb4025.
All three runs used identical init ELF c625aa7c8c4054712290c87a491a61e6fadb4fa7000787ea3dc0eeddad2c248c
and exited 42 with QEMU status 0. B denotes EBADF, F denotes EFAULT,
digits denote the transfer length.

In order the probe covers an invalid fd, an O_WRONLY fd, then a
read-only fd with high 32-bit fd bits set: empty reads at 0, -1, and
USER_PTR_MAX, a 1-byte read at 0, a wrapping read of count -1 into a
stack buffer (which pre-fix truncated to 3 bytes and succeeded), three
1-byte reads consuming "abc", and five EOF reads at 0, -1,
USER_PTR_MAX, USER_PTR_MAX-1, and the stack buffer.

`dispatch_with_fallible_user_write` now narrows the SYS_READ descriptor
to u32 matching `ksys_read(unsigned int fd, ...)`. `InitSyscallSink::read`
validates `access_ok(buf, count)` before `count == 0` and before EOF
shortening, then validates mapped writable user pages before copying
through the supervisor alias. Mode 3 (`O_ACCMODE` where `OPEN_FMODE(3) == 0`),
partial transfers across faults, tty/console reads, notifications,
accounting, and concurrent fd ownership remain open.

Both fmt checks and syscall Clippy passed. Target Clippy matched the
38 baseline diagnostics. All 21 syscall tests passed in debug and
release profiles. Workspace job 084ef500d7c6 passed 2602 tests with
0 failed and 0 ignored. An initial matrix job 333ae548d108 mistakenly
invoked host QEMU 11.2.0 (preserved in hostqemu-attempt.tar.gz) and hit
`portprobe device-drift`. Re-run job f5fdeaac4221 with pinned QEMU
11.1.4 passed 20/20 with eight exits of 99 and no retries.
