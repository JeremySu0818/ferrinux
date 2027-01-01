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
//! - `clock_nanosleep` (230): clock lookup and sleep-capability checks precede
//!   the sink's validated `timespec64` import and clock-specific sleep path.
//! - `clock_gettime` (228): clock lookup precedes the sink's live timespec
//!   read and checked user output copy.
//! - `clock_getres` (229): clock lookup precedes the resolution callback;
//!   a null output pointer is accepted after that callback succeeds.
//! - `getcpu` (309): writes the current CPU and then its node to optional
//!   user pointers, preserving partial writes when either copy faults.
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
//! - `reboot` (169): `CAP_SYS_BOOT` check, narrowed 32-bit magic1/magic2/cmd
//!   validation (`MAGIC2`/`2A`/`2B`/`2C`), `CAD_ON`/`CAD_OFF`,
//!   `LINUX_REBOOT_CMD_POWER_OFF` orderly shutdown, and
//!   `LINUX_REBOOT_CMD_RESTART` hardware reset.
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
pub const EOPNOTSUPP: i32 = 95;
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

/// Validate the `prlimit64` target PID and resource order from
/// `SYSCALL_DEFINE4(prlimit64)` (`kernel/sys.c:1753-1782`) and `do_prlimit`
/// (`kernel/sys.c:1507-1510`): task lookup (`-ESRCH`) runs after importing
/// `new_rlim` (`-EFAULT`) and precedes `resource >= RLIM_NLIMITS` (`-EINVAL`)
/// and per-resource dispatch (`-ENOSYS` for unmodeled resources).
pub fn prlimit64_validate_target(pid: i32, current_pid: i32, resource: u32) -> Result<(), i64> {
    if pid != 0 && pid != current_pid {
        return Err(-(ESRCH as i64));
    }
    if resource >= RLIM_NLIMITS {
        return Err(-(EINVAL as i64));
    }
    if resource != RLIMIT_NPROC {
        return Err(-(ENOSYS as i64));
    }
    Ok(())
}

pub const SYS_READ: u64 = 0;
pub const SYS_WRITE: u64 = 1;
pub const SYS_OPEN: u64 = 2;
pub const SYS_CLOSE: u64 = 3;
pub const SYS_STAT: u64 = 4;
pub const SYS_RT_SIGPROCMASK: u64 = 14;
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
pub const SYS_RT_SIGPENDING: u64 = 127;
pub const SYS_IOPL: u64 = 172;
pub const SYS_IOPERM: u64 = 173;
pub const SYS_EXIT: u64 = 60;
pub const SYS_EXIT_GROUP: u64 = 231;
pub const SYS_CLOCK_NANOSLEEP: u64 = 230;
pub const SYS_CLOCK_GETTIME: u64 = 228;
pub const SYS_CLOCK_GETRES: u64 = 229;
pub const SYS_TIMER_CREATE: u64 = 222;
pub const SYS_TIMER_SETTIME: u64 = 223;
pub const SYS_TIMER_GETTIME: u64 = 224;
pub const SYS_TIMER_GETOVERRUN: u64 = 225;
pub const SYS_TIMER_DELETE: u64 = 226;
pub const SYS_GETUID: u64 = 102;
pub const SYS_SETUID: u64 = 105;
pub const SYS_SETGID: u64 = 106;
pub const SYS_SETRESUID: u64 = 117;
pub const SYS_GETRESUID: u64 = 118;
pub const SYS_GETRLIMIT: u64 = 97;
pub const SYS_SETRLIMIT: u64 = 160;
pub const SYS_PRLIMIT64: u64 = 302;
pub const SYS_GETCPU: u64 = 309;
pub const RLIMIT_NPROC: u32 = 6;
pub const RLIM_NLIMITS: u32 = 16;

/// Native x86-64 `sigset_t`: one 64-bit word for `_NSIG == 64`.
pub const SIGSET_SIZE: usize = 8;

/// `CLOCK_*` from `include/uapi/linux/time.h`.
pub const CLOCK_REALTIME: i32 = 0;
pub const CLOCK_MONOTONIC: i32 = 1;
pub const CLOCK_PROCESS_CPUTIME_ID: i32 = 2;
pub const CLOCK_THREAD_CPUTIME_ID: i32 = 3;
pub const CLOCK_MONOTONIC_RAW: i32 = 4;
pub const CLOCK_REALTIME_COARSE: i32 = 5;
pub const CLOCK_MONOTONIC_COARSE: i32 = 6;
pub const CLOCK_BOOTTIME: i32 = 7;
pub const CLOCK_REALTIME_ALARM: i32 = 8;
pub const CLOCK_BOOTTIME_ALARM: i32 = 9;
pub const CLOCK_SGI_CYCLE: i32 = 10;
pub const CLOCK_TAI: i32 = 11;
pub const TIMER_ABSTIME: i32 = 1;

/// The callback-capable classes of `clock_nanosleep` after the pinned clock
/// lookup. `ProcessCpu` and `Cpu` still require their CPU-timer producers;
/// `Alarm` still requires the alarmtimer/RTC producer.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ClockNanosleepClass {
    Common,
    Alarm,
    ProcessCpu,
    Cpu,
}

/// `clockid_to_kclock` plus the `kc->nsleep` check in
/// `SYSCALL_DEFINE4(clock_nanosleep)`. Invalid IDs and known clocks without an
/// `nsleep` callback fail before the user timespec is copied.
pub fn clock_nanosleep_precheck(which_clock: i32) -> Result<ClockNanosleepClass, i64> {
    match which_clock {
        CLOCK_REALTIME | CLOCK_MONOTONIC | CLOCK_BOOTTIME | CLOCK_TAI => {
            Ok(ClockNanosleepClass::Common)
        }
        CLOCK_PROCESS_CPUTIME_ID => Ok(ClockNanosleepClass::ProcessCpu),
        CLOCK_REALTIME_ALARM | CLOCK_BOOTTIME_ALARM => Ok(ClockNanosleepClass::Alarm),
        CLOCK_THREAD_CPUTIME_ID
        | CLOCK_MONOTONIC_RAW
        | CLOCK_REALTIME_COARSE
        | CLOCK_MONOTONIC_COARSE => Err(-i64::from(EOPNOTSUPP)),
        _ if which_clock < 0 && (which_clock & 7) == 3 => {
            // CLOCKFD dynamic clocks have no nsleep callback.
            Err(-i64::from(EOPNOTSUPP))
        }
        _ if which_clock < 0 => Ok(ClockNanosleepClass::Cpu),
        _ => Err(-i64::from(EINVAL)),
    }
}

/// `clockid_to_kclock` validation for `clock_gettime` in the pinned
/// configuration. AUX clocks are disabled; index 10 is a hole and larger
/// positive IDs are outside `posix_clocks`. Negative IDs reach their dynamic
/// or CPU-clock callbacks for target-specific validation.
pub fn clock_gettime_precheck(which_clock: i32) -> Result<(), i64> {
    if which_clock >= 0 && (which_clock == CLOCK_SGI_CYCLE || which_clock > CLOCK_TAI) {
        Err(-i64::from(EINVAL))
    } else {
        Ok(())
    }
}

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

// include/uapi/linux/reboot.h:9-36 (pinned v7.3.9).
pub const LINUX_REBOOT_MAGIC1: u32 = 0xfee1_dead;
pub const LINUX_REBOOT_MAGIC2: u32 = 672_274_793; // 0x28121969
pub const LINUX_REBOOT_MAGIC2A: u32 = 85_072_278; // 0x05121996
pub const LINUX_REBOOT_MAGIC2B: u32 = 369_367_448; // 0x16041998
pub const LINUX_REBOOT_MAGIC2C: u32 = 537_993_216; // 0x20112000

pub const LINUX_REBOOT_CMD_RESTART: u32 = 0x0123_4567;
pub const LINUX_REBOOT_CMD_HALT: u32 = 0xcdef_0123;
pub const LINUX_REBOOT_CMD_CAD_ON: u32 = 0x89ab_cdef;
pub const LINUX_REBOOT_CMD_CAD_OFF: u32 = 0x0000_0000;
pub const LINUX_REBOOT_CMD_POWER_OFF: u32 = 0x4321_fedc;
pub const LINUX_REBOOT_CMD_RESTART2: u32 = 0xa1b2_c3d4;
pub const LINUX_REBOOT_CMD_SW_SUSPEND: u32 = 0xd000_fce2;
pub const LINUX_REBOOT_CMD_KEXEC: u32 = 0x4558_4543;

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
    /// Write the current CPU and then its node to optional user pointers.
    fn getcpu(&mut self, _cpup: *mut u8, _nodep: *mut u8) -> i64 {
        -(ENOSYS as i64)
    }
    /// Import one native signal set from a checked user pointer.  The default
    /// preserves the unimplemented-input boundary for host fixtures.
    fn user_read(&mut self, _ptr: *const u8, _out: &mut [u8]) -> i64 {
        -(ENOSYS as i64)
    }
    /// Return `(blocked_pending, blocked)` from the current task.  The default
    /// keeps signal-mask syscalls unimplemented for sinks without task state.
    fn signal_masks(&mut self) -> Result<(u64, u64), i64> {
        Err(-(ENOSYS as i64))
    }
    /// Apply `SIG_BLOCK`, `SIG_UNBLOCK`, or `SIG_SETMASK` to the current task.
    fn change_signal_mask(&mut self, _how: i32, _set: u64) -> Result<(), i64> {
        Err(-(ENOSYS as i64))
    }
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
    /// Sleep on a validated clock-specific `timespec64`. The default keeps
    /// callback-capable but unimplemented clock families at -ENOSYS.
    fn clock_nanosleep(
        &mut self,
        _which_clock: i32,
        _flags: i32,
        _req: *const u8,
        _rem: *mut u8,
    ) -> i64 {
        -(ENOSYS as i64)
    }
    /// Read a clock into a user `timespec64`. The default preserves the
    /// unimplemented-clock boundary for host fixtures.
    fn clock_gettime(&mut self, _which_clock: i32, _tp: *mut u8) -> i64 {
        -(ENOSYS as i64)
    }
    /// Read a clock resolution. The default preserves the unimplemented-clock
    /// boundary for host fixtures.
    fn clock_getres(&mut self, _which_clock: i32, _tp: *mut u8) -> i64 {
        -(ENOSYS as i64)
    }
    /// Create a POSIX timer. The default preserves the unimplemented boundary.
    fn timer_create(&mut self, _which_clock: i32, _event: *const u8, _created_id: *mut u8) -> i64 {
        -(ENOSYS as i64)
    }
    /// Set a POSIX timer and optionally return its previous settings.
    fn timer_settime(
        &mut self,
        _timer_id: i32,
        _flags: i32,
        _new_setting: *const u8,
        _old_setting: *mut u8,
    ) -> i64 {
        -(ENOSYS as i64)
    }
    /// Read a POSIX timer's interval and remaining value.
    fn timer_gettime(&mut self, _timer_id: i32, _setting: *mut u8) -> i64 {
        -(ENOSYS as i64)
    }
    /// Read the last delivered timer overrun count.
    fn timer_getoverrun(&mut self, _timer_id: i32) -> i64 {
        -(ENOSYS as i64)
    }
    /// Delete a POSIX timer by ID.
    fn timer_delete(&mut self, _timer_id: i32) -> i64 {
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
    /// `getsid(pid)` (`kernel/sys.c:1232-1257`): narrowed `pid_t` lookup.
    /// Defaults to single-init PID 1 inheriting `init_struct_pid` (0).
    fn getsid(&self, pid: i32) -> i64 {
        if pid == 0 || pid == 1 {
            0
        } else {
            -(ESRCH as i64)
        }
    }
    /// `getpgid(pid)` (`kernel/sys.c:1194-1221`): narrowed `pid_t` lookup.
    /// Defaults to single-init PID 1 inheriting `init_struct_pid` (0).
    fn getpgid(&self, pid: i32) -> i64 {
        if pid == 0 || pid == 1 {
            0
        } else {
            -(ESRCH as i64)
        }
    }

    /// Whether the current task holds `CAP_SYS_BOOT` (`kernel/reboot.c:746`).
    /// Defaults to `true` for root-only host fixtures; the payload checks the
    /// live task credential.
    fn can_reboot(&self) -> bool {
        true
    }
    /// Update the Ctrl-Alt-Del reboot flag (`C_A_D`, `kernel/reboot.c:780-786`).
    fn set_cad(&mut self, _enabled: bool) {}
    /// Orderly power off (`LINUX_REBOOT_CMD_POWER_OFF`).
    fn shutdown(&mut self) -> !;
    /// System restart (`LINUX_REBOOT_CMD_RESTART`).
    fn restart(&mut self) -> ! {
        self.shutdown()
    }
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
        SYS_GETCPU => sink.getcpu(args[0] as *mut u8, args[1] as *mut u8),
        SYS_RT_SIGPENDING => {
            if args[1] > SIGSET_SIZE as u64 {
                return -(EINVAL as i64);
            }
            let pending = match sink.signal_masks() {
                Ok((pending, _)) => pending,
                Err(rc) => return rc,
            };
            let bytes = pending.to_le_bytes();
            user_write(args[0] as *mut u8, &bytes[..args[1] as usize])
        }
        SYS_RT_SIGPROCMASK => {
            if args[3] != SIGSET_SIZE as u64 {
                return -(EINVAL as i64);
            }
            // The old mask is sampled before importing nset.  In particular,
            // a null nset does not validate how, while a non-null nset does so
            // only after a successful user copy.
            let old = match sink.signal_masks() {
                Ok((_, blocked)) => blocked,
                Err(rc) => return rc,
            };
            if args[1] != 0 {
                let mut new_bytes = [0u8; SIGSET_SIZE];
                let rc = sink.user_read(args[1] as *const u8, &mut new_bytes);
                if rc != 0 {
                    return rc;
                }
                let new_set = u64::from_le_bytes(new_bytes);
                if let Err(rc) = sink.change_signal_mask(args[0] as i32, new_set) {
                    return rc;
                }
            }
            if args[2] != 0 {
                user_write(args[2] as *mut u8, &old.to_le_bytes())
            } else {
                0
            }
        }
        SYS_NANOSLEEP => sink.nanosleep(args[0] as *const u8, args[1] as *mut u8),
        SYS_CLOCK_GETRES => {
            let which_clock = args[0] as i32;
            match clock_gettime_precheck(which_clock) {
                Ok(()) => sink.clock_getres(which_clock, args[1] as *mut u8),
                Err(rc) => rc,
            }
        }
        SYS_CLOCK_GETTIME => {
            let which_clock = args[0] as i32;
            match clock_gettime_precheck(which_clock) {
                Ok(()) => sink.clock_gettime(which_clock, args[1] as *mut u8),
                Err(rc) => rc,
            }
        }
        SYS_CLOCK_NANOSLEEP => {
            let which_clock = args[0] as i32;
            match clock_nanosleep_precheck(which_clock) {
                Ok(_) => sink.clock_nanosleep(
                    which_clock,
                    args[1] as i32,
                    args[2] as *const u8,
                    args[3] as *mut u8,
                ),
                Err(rc) => rc,
            }
        }
        SYS_TIMER_CREATE => {
            sink.timer_create(args[0] as i32, args[1] as *const u8, args[2] as *mut u8)
        }
        SYS_TIMER_SETTIME => sink.timer_settime(
            args[0] as i32,
            args[1] as i32,
            args[2] as *const u8,
            args[3] as *mut u8,
        ),
        SYS_TIMER_GETTIME => sink.timer_gettime(args[0] as i32, args[1] as *mut u8),
        SYS_TIMER_GETOVERRUN => sink.timer_getoverrun(args[0] as i32),
        SYS_TIMER_DELETE => sink.timer_delete(args[0] as i32),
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
                return -(EFAULT as i64);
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
        SYS_GETSID => sink.getsid(args[0] as i32),
        SYS_GETPGID => sink.getpgid(args[0] as i32),
        SYS_EXIT => sink.exit(args[0]),
        SYS_EXIT_GROUP => sink.exit_group(args[0]),
        // ioport.c declares unsigned int level and int turn_on. Only
        // from and num consume the full unsigned long register.
        SYS_IOPL => sink.iopl(u64::from(args[0] as u32), iopl_out),
        SYS_IOPERM => sink.ioperm(args[0], args[1], u64::from(args[2] as u32)),
        SYS_REBOOT => {
            // kernel/reboot.c:738-826: CAP_SYS_BOOT precedes magic and command checks.
            if !sink.can_reboot() {
                return -(EPERM as i64);
            }
            let magic1 = args[0] as u32;
            let magic2 = args[1] as u32;
            let cmd = args[2] as u32;
            if magic1 != LINUX_REBOOT_MAGIC1
                || !matches!(
                    magic2,
                    LINUX_REBOOT_MAGIC2
                        | LINUX_REBOOT_MAGIC2A
                        | LINUX_REBOOT_MAGIC2B
                        | LINUX_REBOOT_MAGIC2C
                )
            {
                return -(EINVAL as i64);
            }
            match cmd {
                LINUX_REBOOT_CMD_CAD_ON => {
                    sink.set_cad(true);
                    0
                }
                LINUX_REBOOT_CMD_CAD_OFF => {
                    sink.set_cad(false);
                    0
                }
                LINUX_REBOOT_CMD_POWER_OFF => sink.shutdown(),
                LINUX_REBOOT_CMD_RESTART => sink.restart(),
                LINUX_REBOOT_CMD_HALT
                | LINUX_REBOOT_CMD_RESTART2
                | LINUX_REBOOT_CMD_SW_SUSPEND
                | LINUX_REBOOT_CMD_KEXEC => -(ENOSYS as i64),
                _ => -(EINVAL as i64),
            }
        }
        _ => -(ENOSYS as i64),
    }
}
