//! Syscall dispatch subset for the init task (pinned
//! v7.3.9, x86_64 syscall numbers from
//! `arch/x86/entry/syscalls/syscall_64.tbl`):
//!
//! - `read` (0), `open` (2), and `stat` (4): route to the sink's bounded
//!   initramfs file producer; unimplemented sinks retain -ENOSYS.
//! - `write` (1): the sink selects the console or an open initramfs file
//!   and checks the descriptor before validating the user buffer.
//! - `nanosleep` (35): validated `timespec` sleep through the sink's live
//!   timer seam; unimplemented sinks retain -ENOSYS.
//! - `close` (3), `socket` (41), `connect` (42), `sendto` (44), `recvfrom` (45), `sendmsg` (46), `recvmsg`
//!   (47), `bind` (49), `getsockname` (51), `getpeername` (52), and
//!   `setsockopt` (54), `getsockopt` (55): route to the sink's bounded netlink
//!   runtime; unimplemented sinks retain -ENOSYS.
//! - `uname` (63): fills the `struct utsname` (6 × 65
//!   bytes) from the pinned release identity.
//! - `getpid` (39): the init task's pid is 1.
//! - `iopl` (172): per-thread old-level and `CAP_SYS_RAWIO` raise checks;
//!   success returns 0 and the caller updates the TSS I/O bitmap from the
//!   explicit output level (syscall_dispatch_struct); RFLAGS is unchanged.
//! - `reboot` (169): magic1/magic2/cmd validation;
//!   `LINUX_REBOOT_CMD_RESTART` triggers the sink's
//!   orderly shutdown (the payload exits QEMU through
//!   the isa-debug-exit port, as the reference boot
//!   does).
//!
//! Anything else → -ENOSYS. The `syscall_entry` assembly
//! stub (payload) switches to a kernel stack, calls
//! `dispatch`, and returns with `sysretq`.

#![no_std]

pub const EINVAL: i32 = 22;
pub const EBADF: i32 = 9;
pub const EFAULT: i32 = 14;
pub const ENOENT: i32 = 2;
pub const ENAMETOOLONG: i32 = 36;
pub const EMFILE: i32 = 24;
pub const EIO: i32 = 5;
pub const ENOSYS: i32 = 38;
pub const ESRCH: i32 = 3;
pub const EPERM: i32 = 1;
pub const ENOMEM: i32 = 12;
pub const EAGAIN: i32 = 11;

/// Decision portion of `sys_iopl`: validate the requested and old levels,
/// preserve same-level/lowering requests without a capability check, and
/// require `CAP_SYS_RAWIO` only when raising privilege. `Ok` contains the new
/// level for the entry stub's TSS I/O bitmap update; `Err` is the negative
/// syscall status and leaves that update untouched.
pub fn iopl_transition(level: u64, old: u32, rawio_capable: bool) -> Result<u32, i64> {
    if level > 3 || old > 3 {
        return Err(-(EINVAL as i64));
    }
    let level = level as u32;
    if level <= old {
        return Ok(level);
    }
    if !rawio_capable {
        return Err(-(EPERM as i64));
    }
    Ok(level)
}

pub const SYS_READ: u64 = 0;
pub const SYS_WRITE: u64 = 1;
pub const SYS_OPEN: u64 = 2;
pub const SYS_CLOSE: u64 = 3;
pub const SYS_STAT: u64 = 4;
pub const SYS_NANOSLEEP: u64 = 35;
pub const SYS_SOCKET: u64 = 41;
pub const SYS_CONNECT: u64 = 42;
pub const SYS_SENDTO: u64 = 44;
pub const SYS_RECVFROM: u64 = 45;
pub const SYS_SENDMSG: u64 = 46;
pub const SYS_RECVMSG: u64 = 47;
pub const SYS_BIND: u64 = 49;
pub const SYS_GETSOCKNAME: u64 = 51;
pub const SYS_GETPEERNAME: u64 = 52;
pub const SYS_SETSOCKOPT: u64 = 54;
pub const SYS_GETSOCKOPT: u64 = 55;
pub const SYS_UNAME: u64 = 63;
pub const SYS_REBOOT: u64 = 169;
pub const SYS_GETPID: u64 = 39;
pub const SYS_IOPL: u64 = 172;
pub const SYS_IOPERM: u64 = 173;
pub const SYS_EXIT: u64 = 60;
pub const SYS_EXIT_GROUP: u64 = 231;
pub const SYS_GETUID: u64 = 102;
pub const SYS_SETUID: u64 = 105;
pub const SYS_SETGID: u64 = 106;
pub const SYS_SETRESUID: u64 = 117;
pub const SYS_GETRESUID: u64 = 118;
pub const SYS_GETRLIMIT: u64 = 97;
pub const SYS_SETRLIMIT: u64 = 160;
pub const SYS_PRLIMIT64: u64 = 302;
pub const RLIMIT_NPROC: u32 = 6;
pub const RLIM_NLIMITS: u32 = 16;
pub const RLIM_INFINITY: u64 = u64::MAX;
pub const SYS_SETRESGID: u64 = 119;
pub const SYS_GETRESGID: u64 = 120;
pub const SYS_SETREUID: u64 = 113;
pub const SYS_SETREGID: u64 = 114;
pub const SYS_SETFSUID: u64 = 122;
pub const SYS_SETFSGID: u64 = 123;
pub const SYS_GETGID: u64 = 104;
pub const SYS_GETPPID: u64 = 110;
pub const SYS_GETTID: u64 = 186;
pub const SYS_GETEUID: u64 = 107;
pub const SYS_GETEGID: u64 = 108;
pub const SYS_GETSID: u64 = 124;
pub const SYS_GETPGID: u64 = 121;

pub const LINUX_REBOOT_MAGIC1: u64 = 0xfee1dead;
pub const LINUX_REBOOT_MAGIC2: u64 = 0x28121969;
pub const LINUX_REBOOT_CMD_RESTART: u64 = 0x4321fedc;
pub const LINUX_REBOOT_CMD_POWER_OFF: u64 = 0x4321fedc | 0x1000; // not used by fixture

/// `struct utsname` (6 × 65 bytes).
pub const UTSNAME_SIZE: usize = 6 * 65;

/// x86-64 `struct stat` from `arch/x86/include/uapi/asm/stat.h`.
/// All fields, including explicit padding and reserved words, are initialized
/// by `zeroed` before the structure is copied to userspace.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct UserStat {
    pub dev: u64,
    pub ino: u64,
    pub nlink: u64,
    pub mode: u32,
    pub uid: u32,
    pub gid: u32,
    pub pad0: u32,
    pub rdev: u64,
    pub size: i64,
    pub blksize: i64,
    pub blocks: i64,
    pub atim: [u64; 2],
    pub mtim: [u64; 2],
    pub ctim: [u64; 2],
    pub reserved: [u64; 3],
}

impl UserStat {
    pub const fn zeroed() -> Self {
        Self {
            dev: 0,
            ino: 0,
            nlink: 0,
            mode: 0,
            uid: 0,
            gid: 0,
            pad0: 0,
            rdev: 0,
            size: 0,
            blksize: 0,
            blocks: 0,
            atim: [0; 2],
            mtim: [0; 2],
            ctim: [0; 2],
            reserved: [0; 3],
        }
    }
}

pub const USER_STAT_SIZE: usize = core::mem::size_of::<UserStat>();
const _: () = assert!(USER_STAT_SIZE == 144);

/// `simple_getattr` block accounting: one 512-byte block unit per page-cache
/// page, with a 4096-byte page on the pinned x86-64 configuration.
pub fn simple_getattr_blocks(len: usize) -> u64 {
    let len = len as u64;
    let pages = len / 4096 + if len.is_multiple_of(4096) { 0 } else { 1 };
    pages * 8
}

/// The pinned release identity (utsrelease.h / golden
/// banner): sysname Linux, release 7.3.9, machine
/// x86_64.
pub fn build_utsname(out: &mut [u8; UTSNAME_SIZE]) {
    out.fill(0);
    let fields: [&[u8]; 6] = [
        b"Linux",
        b"(none)",
        b"7.3.9",
        b"#1 SMP PREEMPT_DYNAMIC",
        b"x86_64",
        b"(none)",
    ];
    for (i, f) in fields.iter().enumerate() {
        out[i * 65..i * 65 + f.len()].copy_from_slice(f);
    }
}

/// Host-side sink for syscall effects.
pub trait SyscallSink {
    /// Write `count` bytes from user `buf` to fd. The address is unchecked,
    /// including for zero-length writes. Validate it after resolving fd.
    fn write(&mut self, fd: u64, buf: *const u8, count: usize) -> i64;
    /// Read a regular file into a user buffer and advance its file position.
    fn read(&mut self, _fd: u64, _buf: *mut u8, _count: usize) -> i64 {
        -(ENOSYS as i64)
    }
    /// Open a user path with the supplied flags and mode.
    fn open(&mut self, _path: *const u8, _flags: u64, _mode: u64) -> i64 {
        -(ENOSYS as i64)
    }
    /// Resolve a user path and copy its x86-64 `struct stat` to `out`.
    fn stat(&mut self, _path: *const u8, _out: *mut u8) -> i64 {
        -(ENOSYS as i64)
    }
    /// Sleep for a user `timespec`, with an optional remainder pointer.
    /// The default preserves the unimplemented-syscall boundary for hosts.
    fn nanosleep(&mut self, _req: *const u8, _rem: *mut u8) -> i64 {
        -(ENOSYS as i64)
    }
    /// Create a socket.  The default preserves the old explicit ENOSYS
    /// boundary for sinks which have not implemented the socket runtime.
    fn socket(&mut self, _family: u64, _kind: u64, _protocol: u64) -> i64 {
        -(ENOSYS as i64)
    }
    /// Bind a socket to a user `sockaddr` buffer.
    fn bind(&mut self, _fd: u64, _address: *const u8, _address_len: u64) -> i64 {
        -(ENOSYS as i64)
    }
    /// Return the local socket address through a user `sockaddr` buffer.
    fn getsockname(&mut self, _fd: u64, _address: *mut u8, _address_len: *mut i32) -> i64 {
        -(ENOSYS as i64)
    }
    /// Return the saved peer address through a user `sockaddr` buffer.
    fn getpeername(&mut self, _fd: u64, _address: *mut u8, _address_len: *mut i32) -> i64 {
        -(ENOSYS as i64)
    }
    /// Set a socket option from a user value buffer.
    fn setsockopt(
        &mut self,
        _fd: u64,
        _level: u32,
        _optname: u32,
        _optval: *const u32,
        _optlen: i32,
    ) -> i64 {
        -(ENOSYS as i64)
    }
    /// Read a socket option into a user value buffer and update its length.
    fn getsockopt(
        &mut self,
        _fd: u64,
        _level: u32,
        _optname: u32,
        _optval: *mut u8,
        _optlen: *mut i32,
    ) -> i64 {
        -(ENOSYS as i64)
    }
    /// Connect a socket to a user `sockaddr` buffer.
    fn connect(&mut self, _fd: u64, _address: *const u8, _address_len: u64) -> i64 {
        -(ENOSYS as i64)
    }
    /// Send a user `msghdr` buffer.
    fn sendmsg(&mut self, _fd: u64, _message: *const u8, _flags: u64) -> i64 {
        -(ENOSYS as i64)
    }
    /// Send one user buffer to an optional socket address.
    fn sendto(
        &mut self,
        _fd: u64,
        _buff: *const u8,
        _len: usize,
        _flags: u64,
        _addr: *const u8,
        _addr_len: i32,
    ) -> i64 {
        -(ENOSYS as i64)
    }
    /// Receive one user buffer and an optional source address.
    fn recvfrom(
        &mut self,
        _fd: u64,
        _buff: *mut u8,
        _len: usize,
        _flags: u64,
        _addr: *mut u8,
        _addr_len: *mut i32,
    ) -> i64 {
        -(ENOSYS as i64)
    }
    /// Receive a user `msghdr` buffer.
    fn recvmsg(&mut self, _fd: u64, _message: *const u8, _flags: u64) -> i64 {
        -(ENOSYS as i64)
    }
    /// Close a descriptor owned by the socket runtime.
    fn close(&mut self, _fd: u64) -> i64 {
        -(ENOSYS as i64)
    }
    /// Credential transition entry points.  The default preserves the
    /// unimplemented-syscall boundary for host fixtures.
    fn setuid(&mut self, _uid: u32) -> i64 {
        -(ENOSYS as i64)
    }
    fn setgid(&mut self, _gid: u32) -> i64 {
        -(ENOSYS as i64)
    }
    fn setresuid(&mut self, _ruid: u32, _euid: u32, _suid: u32) -> i64 {
        -(ENOSYS as i64)
    }
    fn setresgid(&mut self, _rgid: u32, _egid: u32, _sgid: u32) -> i64 {
        -(ENOSYS as i64)
    }
    fn setfsuid(&mut self, _uid: u32) -> i64 {
        -(ENOSYS as i64)
    }
    fn setfsgid(&mut self, _gid: u32) -> i64 {
        -(ENOSYS as i64)
    }
    fn setreuid(&mut self, _ruid: u32, _euid: u32) -> i64 {
        -(ENOSYS as i64)
    }
    fn setregid(&mut self, _rgid: u32, _egid: u32) -> i64 {
        -(ENOSYS as i64)
    }

    /// Read one resource limit as its native little-endian `rlimit` pair.
    /// The default keeps every resource except an explicitly implemented one
    /// on the unimplemented-syscall boundary.
    fn getrlimit(&mut self, _resource: u32) -> Result<[u64; 2], i64> {
        Err(-(ENOSYS as i64))
    }

    /// Set one resource limit from a native user `rlimit` pointer.
    fn setrlimit(&mut self, _resource: u32, _new: *const u8) -> i64 {
        -(ENOSYS as i64)
    }

    /// Get and optionally set one resource limit through `prlimit64` pointers.
    fn prlimit64(&mut self, _pid: i32, _resource: u32, _new: *const u8, _old: *mut u8) -> i64 {
        -(ENOSYS as i64)
    }

    /// Current real/effective IDs supplied by the task credential producer.
    /// Defaults preserve the init-only host fixtures; the payload overrides them.
    fn uid(&self) -> u32 {
        0
    }
    fn gid(&self) -> u32 {
        0
    }
    fn euid(&self) -> u32 {
        0
    }
    fn egid(&self) -> u32 {
        0
    }
    fn suid(&self) -> u32 {
        0
    }
    fn sgid(&self) -> u32 {
        0
    }

    /// Orderly shutdown (reboot RESTART / POWER_OFF).
    fn shutdown(&mut self) -> !;
    /// `iopl(level)` (arch/x86/kernel/ioport.c:179-202): return the pinned
    /// syscall status and, on success, write the new per-thread IOPL level to
    /// `iopl_out`. On failure `iopl_out` remains `u32::MAX`, so the entry stub
    /// cannot accidentally grant or change the TSS I/O permission bitmap.
    fn iopl(&mut self, level: u64, iopl_out: &mut u32) -> i64;
    /// `ioperm(from, num, turn_on)` (arch/x86/kernel/ioport.c:71-160).
    /// The default preserves the unimplemented-syscall boundary for host
    /// fixtures; the payload supplies the owned bitmap transition.
    fn ioperm(&mut self, _from: u64, _num: u64, _turn_on: u64) -> i64 {
        -(ENOSYS as i64)
    }
    /// `exit(code)` (kernel/exit.c): the init task
    /// cannot exit; the sink panics / halts.
    fn exit(&mut self, code: u64) -> !;

    /// A single-thread sink may share the final exit decision.
    fn exit_group(&mut self, code: u64) -> ! {
        self.exit(code)
    }
}

/// Dispatch one syscall. `user_mem` writes uname data
/// into the (identity-mapped) user buffer. `iopl_out`
/// receives the new IOPL level (0..=3) when an `iopl`
/// succeeds, so the entry stub's caller can update the TSS I/O bitmap;
/// `u32::MAX` means "no change". The saved user RFLAGS IOPL bits are not
/// modified under CONFIG_X86_IOPL_IOPERM.
pub fn dispatch(
    nr: u64,
    args: [u64; 6],
    sink: &mut dyn SyscallSink,
    user_write: &mut dyn FnMut(*mut u8, &[u8]),
    iopl_out: &mut u32,
) -> i64 {
    let mut adapter = |ptr: *mut u8, bytes: &[u8]| -> i64 {
        user_write(ptr, bytes);
        0
    };
    dispatch_with_fallible_user_write(nr, args, sink, &mut adapter, iopl_out)
}

/// Write a real/effective/saved ID triplet in order, stopping at the first
/// callback fault so earlier user writes remain visible.
fn write_id_triplet(
    args: &[u64; 6],
    values: [u32; 3],
    user_write: &mut dyn FnMut(*mut u8, &[u8]) -> i64,
) -> i64 {
    for (index, value) in values.into_iter().enumerate() {
        let rc = user_write(args[index] as *mut u8, &value.to_le_bytes());
        if rc != 0 {
            return rc;
        }
    }
    0
}

/// Dispatch with a fallible user-copy callback.  A nonzero callback result is
/// returned immediately, preserving the ordered partial-write contract.
pub fn dispatch_with_fallible_user_write(
    nr: u64,
    args: [u64; 6],
    sink: &mut dyn SyscallSink,
    user_write: &mut dyn FnMut(*mut u8, &[u8]) -> i64,
    iopl_out: &mut u32,
) -> i64 {
    // entry_SYSCALL_64 sign extends eax before do_syscall_64.
    match nr as i32 as u64 {
        SYS_READ => sink.read(
            u64::from(args[0] as u32),
            args[1] as *mut u8,
            args[2] as usize,
        ),
        SYS_OPEN => sink.open(args[0] as *const u8, args[1], args[2]),
        SYS_STAT => sink.stat(args[0] as *const u8, args[1] as *mut u8),
        SYS_WRITE => sink.write(
            u64::from(args[0] as u32),
            args[1] as *const u8,
            args[2] as usize,
        ),
        SYS_NANOSLEEP => sink.nanosleep(args[0] as *const u8, args[1] as *mut u8),
        SYS_CLOSE => sink.close(args[0]),
        SYS_SOCKET => sink.socket(args[0], args[1], args[2]),
        SYS_SENDTO => sink.sendto(
            args[0],
            args[1] as *const u8,
            args[2] as usize,
            args[3],
            args[4] as *const u8,
            args[5] as i32,
        ),
        SYS_RECVFROM => sink.recvfrom(
            args[0],
            args[1] as *mut u8,
            args[2] as usize,
            args[3],
            args[4] as *mut u8,
            args[5] as *mut i32,
        ),
        SYS_SENDMSG => sink.sendmsg(args[0], args[1] as *const u8, args[2]),
        SYS_RECVMSG => sink.recvmsg(args[0], args[1] as *const u8, args[2]),
        SYS_BIND => sink.bind(args[0], args[1] as *const u8, args[2]),
        SYS_GETSOCKNAME => sink.getsockname(args[0], args[1] as *mut u8, args[2] as *mut i32),
        SYS_GETPEERNAME => sink.getpeername(args[0], args[1] as *mut u8, args[2] as *mut i32),
        SYS_SETSOCKOPT => sink.setsockopt(
            args[0],
            args[1] as u32,
            args[2] as u32,
            args[3] as *const u32,
            args[4] as i32,
        ),
        SYS_GETSOCKOPT => sink.getsockopt(
            args[0],
            args[1] as u32,
            args[2] as u32,
            args[3] as *mut u8,
            args[4] as *mut i32,
        ),
        SYS_CONNECT => sink.connect(args[0], args[1] as *const u8, args[2]),
        SYS_UNAME => {
            if args[0] == 0 {
                return -(EINVAL as i64);
            }
            let mut uts = [0u8; UTSNAME_SIZE];
            build_utsname(&mut uts);
            let rc = user_write(args[0] as *mut u8, &uts);
            if rc != 0 {
                return rc;
            }
            0
        }
        SYS_GETPID => 1,
        SYS_GETTID => 1,
        SYS_SETUID => sink.setuid(args[0] as u32),
        SYS_SETGID => sink.setgid(args[0] as u32),
        SYS_SETRESUID => sink.setresuid(args[0] as u32, args[1] as u32, args[2] as u32),
        SYS_SETRESGID => sink.setresgid(args[0] as u32, args[1] as u32, args[2] as u32),
        SYS_SETFSUID => sink.setfsuid(args[0] as u32),
        SYS_SETFSGID => sink.setfsgid(args[0] as u32),
        SYS_SETREUID => sink.setreuid(args[0] as u32, args[1] as u32),
        SYS_SETREGID => sink.setregid(args[0] as u32, args[1] as u32),
        SYS_GETRLIMIT => {
            let resource = args[0] as u32;
            if resource >= RLIM_NLIMITS {
                return -(EINVAL as i64);
            }
            match sink.getrlimit(resource) {
                Ok(value) => {
                    let mut bytes = [0u8; 16];
                    bytes[..8].copy_from_slice(&value[0].to_le_bytes());
                    bytes[8..].copy_from_slice(&value[1].to_le_bytes());
                    user_write(args[1] as *mut u8, &bytes)
                }
                Err(error) => error,
            }
        }
        SYS_SETRLIMIT => sink.setrlimit(args[0] as u32, args[1] as *const u8),
        SYS_PRLIMIT64 => sink.prlimit64(
            args[0] as i32,
            args[1] as u32,
            args[2] as *const u8,
            args[3] as *mut u8,
        ),
        SYS_GETUID => sink.uid() as i64,
        SYS_GETGID => sink.gid() as i64,
        // The init task has no parent.
        SYS_GETPPID => 0,
        // Effective IDs come from the same credential producer.
        SYS_GETEUID => sink.euid() as i64,
        SYS_GETEGID => sink.egid() as i64,
        SYS_GETRESUID => {
            write_id_triplet(&args, [sink.uid(), sink.euid(), sink.suid()], user_write)
        }
        SYS_GETRESGID => {
            write_id_triplet(&args, [sink.gid(), sink.egid(), sink.sgid()], user_write)
        }
        SYS_GETSID | SYS_GETPGID => 1,
        SYS_EXIT => sink.exit(args[0]),
        SYS_EXIT_GROUP => sink.exit_group(args[0]),
        // ioport.c declares unsigned int level and int turn_on. Only
        // from and num consume the full unsigned long register.
        SYS_IOPL => sink.iopl(u64::from(args[0] as u32), iopl_out),
        SYS_IOPERM => sink.ioperm(args[0], args[1], u64::from(args[2] as u32)),
        SYS_REBOOT => {
            if args[0] != LINUX_REBOOT_MAGIC1 || args[1] != LINUX_REBOOT_MAGIC2 {
                return -(EINVAL as i64);
            }
            match args[2] {
                LINUX_REBOOT_CMD_RESTART => sink.shutdown(),
                _ => -(EPERM as i64),
            }
        }
        _ => -(ENOSYS as i64),
    }
}
