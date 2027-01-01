use kernel_syscall::*;

static MESSAGE: &[u8] = b"hello\n";

struct Sink {
    out: Vec<u8>,
    fds: Vec<u64>,
}

impl SyscallSink for Sink {
    fn write(&mut self, fd: u64, buf: *const u8, count: usize) -> i64 {
        self.fds.push(fd);
        if fd > 3 {
            return -i64::from(EBADF);
        }
        if count == 0 {
            return 0;
        }
        let Some(bytes) = MESSAGE.get(..count).filter(|_| buf == MESSAGE.as_ptr()) else {
            return -i64::from(EFAULT);
        };
        self.out.extend_from_slice(bytes);
        count as i64
    }
    fn shutdown(&mut self) -> ! {
        panic!("shutdown requested");
    }
    fn iopl(&mut self, level: u64, iopl_out: &mut u32) -> i64 {
        if level > 3 {
            -(EINVAL as i64)
        } else {
            *iopl_out = level as u32;
            0
        }
    }
    fn exit(&mut self, code: u64) -> ! {
        panic!("exit requested: {code}");
    }
}

#[test]
fn init_identity_syscalls() {
    let mut iopl_out = u32::MAX;
    let mut sink = Sink {
        out: Vec::new(),
        fds: Vec::new(),
    };
    for (nr, want) in [
        (SYS_GETPID, 1),
        (SYS_GETTID, 1),
        (SYS_GETUID, 0),
        (SYS_GETGID, 0),
        (SYS_GETPPID, 0),
        (SYS_GETEUID, 0),
        (SYS_GETEGID, 0),
        (SYS_GETSID, 0),
        (SYS_GETPGID, 0),
    ] {
        assert_eq!(
            dispatch(nr, [0; 6], &mut sink, &mut |_, _| {}, &mut iopl_out),
            want
        );
    }
    for nr in [SYS_GETSID, SYS_GETPGID] {
        for (pid, want) in [
            (0u64, 0i64),
            (1, 0),
            (0x1_0000_0000, 0),
            (0x1_0000_0001, 0),
            (9999, -(ESRCH as i64)),
            (u64::MAX, -(ESRCH as i64)),
        ] {
            assert_eq!(
                dispatch(
                    nr,
                    [pid, 0, 0, 0, 0, 0],
                    &mut sink,
                    &mut |_, _| {},
                    &mut iopl_out
                ),
                want
            );
        }
    }
}

#[test]
#[should_panic(expected = "exit requested: 42")]
fn exit_panics_for_init() {
    let mut iopl_out = u32::MAX;
    let mut sink = Sink {
        out: Vec::new(),
        fds: Vec::new(),
    };
    dispatch(
        SYS_EXIT,
        [42, 0, 0, 0, 0, 0],
        &mut sink,
        &mut |_, _| {},
        &mut iopl_out,
    );
}

#[test]
fn write_routes_to_sink() {
    let mut iopl_out = u32::MAX;
    let mut sink = Sink {
        out: Vec::new(),
        fds: Vec::new(),
    };
    let msg = MESSAGE;
    let r = dispatch(
        SYS_WRITE,
        [1, msg.as_ptr() as u64, msg.len() as u64, 0, 0, 0],
        &mut sink,
        &mut |_, _| {},
        &mut iopl_out,
    );
    assert_eq!(r, 6);
    assert_eq!(sink.out, b"hello\n");
    assert_eq!(
        dispatch(
            SYS_WRITE,
            [3, msg.as_ptr() as u64, 1, 0, 0, 0],
            &mut sink,
            &mut |_, _| {},
            &mut iopl_out,
        ),
        1
    );
    assert_eq!(sink.fds, [1, 3]);
    for (fd, count, want) in [
        (3, 1, -i64::from(EFAULT)),
        (1, 0, 0),
        (0x1_0000_0002, 0, 0),
        (4, 0, -i64::from(EBADF)),
        (4, 1, -i64::from(EBADF)),
    ] {
        assert_eq!(
            dispatch(
                SYS_WRITE,
                [fd, 0, count, 0, 0, 0],
                &mut sink,
                &mut |_, _| {},
                &mut iopl_out,
            ),
            want
        );
    }
    assert_eq!(sink.fds, [1, 3, 3, 1, 2, 4, 4]);
    assert_eq!(sink.out, b"hello\nh");
}

#[test]
fn uname_fills_identity() {
    let mut iopl_out = u32::MAX;
    let mut sink = Sink {
        out: Vec::new(),
        fds: Vec::new(),
    };
    let mut buf = vec![0u8; UTSNAME_SIZE];
    let r = dispatch(
        SYS_UNAME,
        [buf.as_mut_ptr() as u64, 0, 0, 0, 0, 0],
        &mut sink,
        &mut |p, b| unsafe { core::ptr::copy_nonoverlapping(b.as_ptr(), p, b.len()) },
        &mut iopl_out,
    );
    assert_eq!(r, 0);
    assert_eq!(&buf[0..5], b"Linux");
    assert_eq!(&buf[2 * 65..2 * 65 + 5], b"7.3.9");
    assert_eq!(&buf[4 * 65..4 * 65 + 6], b"x86_64");
    assert_eq!(
        dispatch(
            SYS_UNAME,
            [0, 0, 0, 0, 0, 0],
            &mut sink,
            &mut |_, _| {},
            &mut iopl_out
        ),
        -(EFAULT as i64)
    );
}

#[test]
fn iopl_sets_iopl_out_and_validates_level() {
    let mut sink = Sink {
        out: Vec::new(),
        fds: Vec::new(),
    };
    let mut iopl_out = u32::MAX;
    assert_eq!(
        dispatch(
            SYS_IOPL,
            [3, 0, 0, 0, 0, 0],
            &mut sink,
            &mut |_, _| {},
            &mut iopl_out,
        ),
        0
    );
    assert_eq!(iopl_out, 3);
    assert_eq!(
        dispatch(
            SYS_IOPL,
            [1 << 32, 0, 0, 0, 0, 0],
            &mut sink,
            &mut |_, _| {},
            &mut iopl_out,
        ),
        0
    );
    assert_eq!(iopl_out, 0);
    iopl_out = u32::MAX;
    assert_eq!(
        dispatch(
            SYS_IOPL,
            [4, 0, 0, 0, 0, 0],
            &mut sink,
            &mut |_, _| {},
            &mut iopl_out,
        ),
        -22
    );
    assert_eq!(iopl_out, u32::MAX);
}

#[test]
fn iopl_transition_checks_only_privilege_raises() {
    assert_eq!(iopl_transition(3, 0, true), Ok(3));
    assert_eq!(iopl_transition(3, 0, false), Err(-(EPERM as i64)));
    assert_eq!(iopl_transition(0, 0, false), Ok(0));
    assert_eq!(iopl_transition(0, 3, false), Ok(0));
    assert_eq!(iopl_transition(3, 3, false), Ok(3));
    assert_eq!(iopl_transition(4, 0, true), Err(-(EINVAL as i64)));
    assert_eq!(iopl_transition(3, 4, true), Err(-(EINVAL as i64)));
}

#[test]
fn iopl_denial_leaves_the_bitmap_output_untouched() {
    struct DenyIopl;
    impl SyscallSink for DenyIopl {
        fn write(&mut self, _fd: u64, _buf: *const u8, _count: usize) -> i64 {
            0
        }
        fn shutdown(&mut self) -> ! {
            panic!("shutdown requested")
        }
        fn iopl(&mut self, _level: u64, _iopl_out: &mut u32) -> i64 {
            -(EPERM as i64)
        }
        fn exit(&mut self, _code: u64) -> ! {
            panic!("exit requested")
        }
    }

    let mut sink = DenyIopl;
    let mut iopl_out = 77;
    let rc = dispatch(
        SYS_IOPL,
        [3, 0, 0, 0, 0, 0],
        &mut sink,
        &mut |_, _| {},
        &mut iopl_out,
    );
    assert_eq!(rc, -(EPERM as i64));
    assert_eq!(iopl_out, 77);
}

#[test]
fn ioperm_dispatches_range_arguments() {
    struct IopermSink {
        seen: Option<(u64, u64, u64)>,
    }
    impl SyscallSink for IopermSink {
        fn write(&mut self, _fd: u64, _buf: *const u8, _count: usize) -> i64 {
            0
        }
        fn shutdown(&mut self) -> ! {
            panic!("shutdown requested")
        }
        fn iopl(&mut self, _level: u64, _iopl_out: &mut u32) -> i64 {
            -(ENOSYS as i64)
        }
        fn ioperm(&mut self, from: u64, num: u64, turn_on: u64) -> i64 {
            self.seen = Some((from, num, turn_on));
            0
        }
        fn exit(&mut self, _code: u64) -> ! {
            panic!("exit requested")
        }
    }

    let mut sink = IopermSink { seen: None };
    let mut iopl_out = u32::MAX;
    let rc = dispatch(
        SYS_IOPERM,
        [65_535, 1, 1, 0, 0, 0],
        &mut sink,
        &mut |_, _| {},
        &mut iopl_out,
    );
    assert_eq!(rc, 0);
    assert_eq!(sink.seen, Some((65_535, 1, 1)));
    assert_eq!(
        dispatch(
            SYS_IOPERM,
            [1 << 40, 1 << 41, 1 << 32, 0, 0, 0],
            &mut sink,
            &mut |_, _| {},
            &mut iopl_out,
        ),
        0
    );
    assert_eq!(sink.seen, Some((1 << 40, 1 << 41, 0)));
    assert_eq!(iopl_out, u32::MAX);
}

#[test]
fn getpid_and_unknown() {
    let mut iopl_out = u32::MAX;
    let mut sink = Sink {
        out: Vec::new(),
        fds: Vec::new(),
    };
    assert_eq!(
        dispatch(
            (1 << 32) | SYS_GETPID,
            [0; 6],
            &mut sink,
            &mut |_, _| {},
            &mut iopl_out
        ),
        1
    );
    assert_eq!(
        dispatch(
            SYS_GETPID,
            [0, 0, 0, 0, 0, 0],
            &mut sink,
            &mut |_, _| {},
            &mut iopl_out
        ),
        1
    );
    assert_eq!(
        dispatch(
            999,
            [0, 0, 0, 0, 0, 0],
            &mut sink,
            &mut |_, _| {},
            &mut iopl_out
        ),
        -38
    );
    assert_eq!(
        dispatch(
            SYS_GETSOCKNAME,
            [0; 6],
            &mut sink,
            &mut |_, _| {},
            &mut iopl_out
        ),
        -38
    );
    assert_eq!(
        dispatch(
            SYS_SETSOCKOPT,
            [0; 6],
            &mut sink,
            &mut |_, _| {},
            &mut iopl_out
        ),
        -38
    );
    assert_eq!(
        dispatch(SYS_SENDTO, [0; 6], &mut sink, &mut |_, _| {}, &mut iopl_out),
        -38
    );
    assert_eq!(
        dispatch(
            SYS_RECVFROM,
            [0; 6],
            &mut sink,
            &mut |_, _| {},
            &mut iopl_out
        ),
        -38
    );
    assert_eq!(
        dispatch(
            SYS_REBOOT,
            [
                0xdead,
                0xbeef,
                u64::from(LINUX_REBOOT_CMD_POWER_OFF),
                0,
                0,
                0
            ],
            &mut sink,
            &mut |_, _| {},
            &mut iopl_out,
        ),
        -22
    );
}

struct SocketSink;

impl SyscallSink for SocketSink {
    fn write(&mut self, _fd: u64, _buf: *const u8, count: usize) -> i64 {
        count as i64
    }
    fn shutdown(&mut self) -> ! {
        panic!("shutdown requested")
    }
    fn iopl(&mut self, level: u64, iopl_out: &mut u32) -> i64 {
        *iopl_out = level as u32;
        0
    }
    fn exit(&mut self, _code: u64) -> ! {
        panic!("exit requested")
    }
    fn socket(&mut self, family: u64, kind: u64, protocol: u64) -> i64 {
        assert_eq!((family, kind, protocol), (16, 3, 15));
        3
    }
    fn bind(&mut self, fd: u64, address: *const u8, address_len: u64) -> i64 {
        assert_eq!((fd, address_len), (3, 12));
        assert!(!address.is_null());
        0
    }
    fn getsockname(&mut self, fd: u64, address: *mut u8, address_len: *mut i32) -> i64 {
        assert_eq!(fd, 3);
        assert!(!address.is_null());
        assert!(!address_len.is_null());
        51
    }
    fn getpeername(&mut self, fd: u64, address: *mut u8, address_len: *mut i32) -> i64 {
        assert_eq!(fd, 3);
        assert!(!address.is_null());
        assert!(!address_len.is_null());
        52
    }
    fn setsockopt(
        &mut self,
        fd: u64,
        level: u32,
        optname: u32,
        optval: *const u32,
        optlen: i32,
    ) -> i64 {
        assert_eq!(fd, 3);
        assert_eq!((level, optname, optlen), (270, 1, 4));
        assert!(!optval.is_null());
        54
    }
    fn getsockopt(
        &mut self,
        fd: u64,
        level: u32,
        optname: u32,
        optval: *mut u8,
        optlen: *mut i32,
    ) -> i64 {
        assert_eq!(fd, 3);
        assert_eq!((level, optname), (1, 4));
        assert!(!optval.is_null());
        assert!(!optlen.is_null());
        55
    }
    fn sendmsg(&mut self, fd: u64, message: *const u8, flags: u64) -> i64 {
        assert_eq!((fd, flags), (3, 0));
        assert!(!message.is_null());
        49
    }
    fn sendto(
        &mut self,
        fd: u64,
        buff: *const u8,
        len: usize,
        flags: u64,
        addr: *const u8,
        addr_len: i32,
    ) -> i64 {
        assert_eq!(fd, 3);
        assert!(!buff.is_null());
        assert_eq!((len, flags, addr_len), (1, 0, 0));
        assert!(addr.is_null());
        44
    }
    fn recvfrom(
        &mut self,
        fd: u64,
        buff: *mut u8,
        len: usize,
        flags: u64,
        addr: *mut u8,
        addr_len: *mut i32,
    ) -> i64 {
        assert_eq!(fd, 3);
        assert!(!buff.is_null());
        assert_eq!((len, flags), (1, 0x40));
        assert!(!addr_len.is_null());
        assert!(!addr.is_null());
        45
    }
    fn recvmsg(&mut self, fd: u64, message: *const u8, flags: u64) -> i64 {
        assert_eq!((fd, flags), (3, 0x40));
        assert!(!message.is_null());
        45
    }
    fn close(&mut self, fd: u64) -> i64 {
        assert_eq!(fd, 3);
        0
    }
}

#[test]
fn socket_syscalls_route_to_the_runtime_sink() {
    let mut sink = SocketSink;
    let mut iopl_out = u32::MAX;
    let byte = 0u8;
    assert_eq!(
        dispatch(
            SYS_SOCKET,
            [16, 3, 15, 0, 0, 0],
            &mut sink,
            &mut |_, _| {},
            &mut iopl_out
        ),
        3
    );
    assert_eq!(
        dispatch(
            SYS_BIND,
            [3, &byte as *const u8 as u64, 12, 0, 0, 0],
            &mut sink,
            &mut |_, _| {},
            &mut iopl_out
        ),
        0
    );
    let mut address_len = 12i32;
    assert_eq!(
        dispatch(
            SYS_GETSOCKNAME,
            [
                3,
                &byte as *const u8 as u64,
                &mut address_len as *mut i32 as u64,
                0,
                0,
                0
            ],
            &mut sink,
            &mut |_, _| {},
            &mut iopl_out
        ),
        51
    );
    assert_eq!(
        dispatch(
            SYS_GETPEERNAME,
            [
                3,
                &byte as *const u8 as u64,
                &mut address_len as *mut i32 as u64,
                0,
                0,
                0
            ],
            &mut sink,
            &mut |_, _| {},
            &mut iopl_out
        ),
        52
    );
    let mut option = 1u32;
    assert_eq!(
        dispatch(
            SYS_SETSOCKOPT,
            [3, 270, 1, &mut option as *mut u32 as u64, 4, 0],
            &mut sink,
            &mut |_, _| {},
            &mut iopl_out
        ),
        54
    );
    assert_eq!(
        dispatch(
            SYS_GETSOCKOPT,
            [
                3,
                1,
                4,
                &byte as *const u8 as u64,
                &mut address_len as *mut i32 as u64,
                0,
            ],
            &mut sink,
            &mut |_, _| {},
            &mut iopl_out
        ),
        55
    );
    assert_eq!(
        dispatch(
            SYS_SENDTO,
            [3, &byte as *const u8 as u64, 1, 0, 0, 0],
            &mut sink,
            &mut |_, _| {},
            &mut iopl_out
        ),
        44
    );
    assert_eq!(
        dispatch(
            SYS_RECVFROM,
            [
                3,
                &byte as *const u8 as u64,
                1,
                0x40,
                &byte as *const u8 as u64,
                &mut address_len as *mut i32 as u64
            ],
            &mut sink,
            &mut |_, _| {},
            &mut iopl_out
        ),
        45
    );
    assert_eq!(
        dispatch(
            SYS_SENDMSG,
            [3, &byte as *const u8 as u64, 0, 0, 0, 0],
            &mut sink,
            &mut |_, _| {},
            &mut iopl_out
        ),
        49
    );
    assert_eq!(
        dispatch(
            SYS_RECVMSG,
            [3, &byte as *const u8 as u64, 0x40, 0, 0, 0],
            &mut sink,
            &mut |_, _| {},
            &mut iopl_out
        ),
        45
    );
    assert_eq!(
        dispatch(
            SYS_CLOSE,
            [3, 0, 0, 0, 0, 0],
            &mut sink,
            &mut |_, _| {},
            &mut iopl_out
        ),
        0
    );
}

struct NonzeroIds;

impl SyscallSink for NonzeroIds {
    fn write(&mut self, _fd: u64, _buf: *const u8, _count: usize) -> i64 {
        0
    }
    fn shutdown(&mut self) -> ! {
        panic!("shutdown requested")
    }
    fn iopl(&mut self, _level: u64, _iopl_out: &mut u32) -> i64 {
        0
    }
    fn exit(&mut self, _code: u64) -> ! {
        panic!("exit requested")
    }
    fn setuid(&mut self, uid: u32) -> i64 {
        uid as i64
    }
    fn setgid(&mut self, gid: u32) -> i64 {
        gid as i64
    }
    fn setresuid(&mut self, ruid: u32, euid: u32, suid: u32) -> i64 {
        ((ruid as i64) << 16) | ((euid as i64) << 8) | suid as i64
    }
    fn setresgid(&mut self, rgid: u32, egid: u32, sgid: u32) -> i64 {
        ((rgid as i64) << 16) | ((egid as i64) << 8) | sgid as i64
    }
    fn setfsuid(&mut self, uid: u32) -> i64 {
        uid as i64
    }
    fn setfsgid(&mut self, gid: u32) -> i64 {
        gid as i64
    }
    fn setregid(&mut self, rgid: u32, egid: u32) -> i64 {
        ((rgid as i64) << 8) | egid as i64
    }
    fn uid(&self) -> u32 {
        1000
    }
    fn gid(&self) -> u32 {
        1001
    }
    fn euid(&self) -> u32 {
        1002
    }
    fn egid(&self) -> u32 {
        1003
    }
    fn suid(&self) -> u32 {
        1004
    }
    fn sgid(&self) -> u32 {
        1005
    }
}

#[test]
fn id_syscalls_use_the_credential_producer() {
    let mut sink = NonzeroIds;
    let mut iopl_out = u32::MAX;
    for (nr, expected) in [
        (SYS_GETUID, 1000),
        (SYS_GETGID, 1001),
        (SYS_GETEUID, 1002),
        (SYS_GETEGID, 1003),
    ] {
        assert_eq!(
            dispatch(nr, [0; 6], &mut sink, &mut |_, _| {}, &mut iopl_out),
            expected
        );
    }
    assert_eq!(
        dispatch(
            SYS_SETUID,
            [1000, 0, 0, 0, 0, 0],
            &mut sink,
            &mut |_, _| {},
            &mut iopl_out
        ),
        1000
    );
    assert_eq!(
        dispatch(
            SYS_SETGID,
            [1001, 0, 0, 0, 0, 0],
            &mut sink,
            &mut |_, _| {},
            &mut iopl_out
        ),
        1001
    );
    assert_eq!(
        dispatch(
            SYS_SETRESUID,
            [1, 2, 3, 0, 0, 0],
            &mut sink,
            &mut |_, _| {},
            &mut iopl_out
        ),
        0x010203
    );
    assert_eq!(
        dispatch(
            SYS_SETRESGID,
            [4, 5, 6, 0, 0, 0],
            &mut sink,
            &mut |_, _| {},
            &mut iopl_out
        ),
        0x040506
    );
    assert_eq!(
        dispatch(
            SYS_SETFSUID,
            [1000, 0, 0, 0, 0, 0],
            &mut sink,
            &mut |_, _| {},
            &mut iopl_out
        ),
        1000
    );
    assert_eq!(
        dispatch(
            SYS_SETFSGID,
            [1001, 0, 0, 0, 0, 0],
            &mut sink,
            &mut |_, _| {},
            &mut iopl_out
        ),
        1001
    );
    assert_eq!(
        dispatch(
            SYS_SETREGID,
            [4, 5, 0, 0, 0, 0],
            &mut sink,
            &mut |_, _| {},
            &mut iopl_out
        ),
        0x0405
    );
}

fn word(bytes: &[u8]) -> u32 {
    u32::from_le_bytes(bytes.try_into().unwrap())
}

fn copy_user(destination: *mut u8, bytes: &[u8]) -> i64 {
    // SAFETY: the test passes pointers into its own initialized arrays.
    unsafe { core::ptr::copy_nonoverlapping(bytes.as_ptr(), destination, bytes.len()) };
    0
}

#[test]
fn getres_syscalls_write_current_ids() {
    let mut sink = NonzeroIds;
    let mut iopl_out = u32::MAX;
    let mut uid = [0u8; 12];
    let uid_ptrs = [0, 1, 2].map(|i| uid.as_mut_ptr().wrapping_add(i * 4) as u64);
    let rc = dispatch_with_fallible_user_write(
        SYS_GETRESUID,
        [uid_ptrs[0], uid_ptrs[1], uid_ptrs[2], 0, 0, 0],
        &mut sink,
        &mut |p, bytes| copy_user(p, bytes),
        &mut iopl_out,
    );
    assert_eq!(rc, 0);
    assert_eq!(
        [word(&uid[0..4]), word(&uid[4..8]), word(&uid[8..12])],
        [1000, 1002, 1004]
    );

    let mut gid = [0u8; 12];
    let gid_ptrs = [0, 1, 2].map(|i| gid.as_mut_ptr().wrapping_add(i * 4) as u64);
    let rc = dispatch_with_fallible_user_write(
        SYS_GETRESGID,
        [gid_ptrs[0], gid_ptrs[1], gid_ptrs[2], 0, 0, 0],
        &mut sink,
        &mut |p, bytes| copy_user(p, bytes),
        &mut iopl_out,
    );
    assert_eq!(rc, 0);
    assert_eq!(
        [word(&gid[0..4]), word(&gid[4..8]), word(&gid[8..12])],
        [1001, 1003, 1005]
    );
}

#[test]
fn getres_faults_preserve_order_and_partial_writes() {
    let mut sink = NonzeroIds;
    let mut iopl_out = u32::MAX;
    for (nr, expected) in [
        (SYS_GETRESUID, [1000, 1002, 1004]),
        (SYS_GETRESGID, [1001, 1003, 1005]),
    ] {
        for fail_index in 0..3 {
            let mut bytes = [0xaa_u8; 12];
            let ptrs = [0, 1, 2].map(|i| bytes.as_mut_ptr().wrapping_add(i * 4) as u64);
            let fail_ptr = ptrs[fail_index] as *mut u8;
            let rc = dispatch_with_fallible_user_write(
                nr,
                [ptrs[0], ptrs[1], ptrs[2], 0, 0, 0],
                &mut sink,
                &mut |p, data| {
                    if p == fail_ptr {
                        return -(EFAULT as i64);
                    }
                    copy_user(p, data)
                },
                &mut iopl_out,
            );
            assert_eq!(rc, -(EFAULT as i64));
            for i in 0..3 {
                let want = if i < fail_index {
                    expected[i]
                } else {
                    0xaaaaaaaa
                };
                assert_eq!(word(&bytes[i * 4..(i + 1) * 4]), want);
            }
        }
    }
}

struct SleepSink(bool);

impl SyscallSink for SleepSink {
    fn write(&mut self, _fd: u64, _buf: *const u8, _count: usize) -> i64 {
        0
    }

    fn nanosleep(&mut self, req: *const u8, rem: *mut u8) -> i64 {
        assert!(!req.is_null());
        assert!(!rem.is_null());
        self.0 = true;
        0
    }

    fn shutdown(&mut self) -> ! {
        panic!("shutdown requested");
    }

    fn iopl(&mut self, _level: u64, _iopl_out: &mut u32) -> i64 {
        0
    }

    fn exit(&mut self, _code: u64) -> ! {
        panic!("exit requested");
    }
}

#[test]
fn nanosleep_dispatches_the_user_timespec_pointers() {
    let request = [0u8; 16];
    let mut remainder = [0u8; 16];
    let mut sink = SleepSink(false);
    let mut iopl_out = u32::MAX;
    let rc = dispatch(
        SYS_NANOSLEEP,
        [
            request.as_ptr() as u64,
            remainder.as_mut_ptr() as u64,
            0,
            0,
            0,
            0,
        ],
        &mut sink,
        &mut |_, _| {},
        &mut iopl_out,
    );
    assert_eq!(rc, 0);
    assert!(sink.0);
}

struct ClockSleepSink {
    seen: Option<(i32, i32, usize, usize)>,
    get_seen: Option<(i32, usize)>,
    res_seen: Option<(i32, usize)>,
    getcpu_seen: Option<(usize, usize)>,
}

impl SyscallSink for ClockSleepSink {
    fn write(&mut self, _fd: u64, _buf: *const u8, _count: usize) -> i64 {
        0
    }

    fn clock_nanosleep(
        &mut self,
        which_clock: i32,
        flags: i32,
        req: *const u8,
        rem: *mut u8,
    ) -> i64 {
        self.seen = Some((which_clock, flags, req as usize, rem as usize));
        0
    }

    fn clock_gettime(&mut self, which_clock: i32, tp: *mut u8) -> i64 {
        self.get_seen = Some((which_clock, tp as usize));
        0
    }

    fn clock_getres(&mut self, which_clock: i32, tp: *mut u8) -> i64 {
        self.res_seen = Some((which_clock, tp as usize));
        0
    }

    fn getcpu(&mut self, cpup: *mut u8, nodep: *mut u8) -> i64 {
        self.getcpu_seen = Some((cpup as usize, nodep as usize));
        0
    }

    fn shutdown(&mut self) -> ! {
        panic!("shutdown requested");
    }

    fn iopl(&mut self, _level: u64, _iopl_out: &mut u32) -> i64 {
        0
    }

    fn exit(&mut self, _code: u64) -> ! {
        panic!("exit requested");
    }
}

#[test]
fn clock_nanosleep_narrows_arguments_and_prechecks_before_the_sink() {
    let request = [0u8; 16];
    let mut remainder = [0u8; 16];
    let mut sink = ClockSleepSink {
        seen: None,
        get_seen: None,
        res_seen: None,
        getcpu_seen: None,
    };
    let mut iopl_out = u32::MAX;
    let rc = dispatch(
        SYS_CLOCK_NANOSLEEP,
        [
            0x1_0000_0001,
            0x1_0000_0001,
            request.as_ptr() as u64,
            remainder.as_mut_ptr() as u64,
            0,
            0,
        ],
        &mut sink,
        &mut |_, _| {},
        &mut iopl_out,
    );
    assert_eq!(rc, 0);
    assert_eq!(
        sink.seen,
        Some((
            1,
            1,
            request.as_ptr() as usize,
            remainder.as_mut_ptr() as usize
        ))
    );
    assert_eq!(
        clock_nanosleep_precheck(CLOCK_REALTIME_ALARM),
        Ok(ClockNanosleepClass::Alarm)
    );
    assert_eq!(
        clock_nanosleep_precheck(CLOCK_PROCESS_CPUTIME_ID),
        Ok(ClockNanosleepClass::ProcessCpu)
    );
    assert_eq!(clock_nanosleep_precheck(-1), Ok(ClockNanosleepClass::Cpu));
    assert_eq!(clock_nanosleep_precheck(-5), Err(-i64::from(EOPNOTSUPP)));
    assert_eq!(clock_nanosleep_precheck(10), Err(-i64::from(EINVAL)));

    sink.seen = None;
    let rc = dispatch(
        SYS_CLOCK_NANOSLEEP,
        [999, 0, 0, 0, 0, 0],
        &mut sink,
        &mut |_, _| {},
        &mut iopl_out,
    );
    assert_eq!(rc, -(EINVAL as i64));
    assert_eq!(sink.seen, None);

    let rc = dispatch(
        SYS_CLOCK_NANOSLEEP,
        [CLOCK_MONOTONIC_RAW as u64, 0, 0, 0, 0, 0],
        &mut sink,
        &mut |_, _| {},
        &mut iopl_out,
    );
    assert_eq!(rc, -(EOPNOTSUPP as i64));
    assert_eq!(sink.seen, None);
}

#[test]
fn clock_gettime_narrows_arguments_and_prechecks_before_the_sink() {
    let mut output = [0u8; 16];
    let mut sink = ClockSleepSink {
        seen: None,
        get_seen: None,
        res_seen: None,
        getcpu_seen: None,
    };
    let mut iopl_out = u32::MAX;
    let rc = dispatch(
        SYS_CLOCK_GETTIME,
        [0x1_0000_0001, output.as_mut_ptr() as u64, 0, 0, 0, 0],
        &mut sink,
        &mut |_, _| {},
        &mut iopl_out,
    );
    assert_eq!(rc, 0);
    assert_eq!(sink.get_seen, Some((1, output.as_mut_ptr() as usize)));

    sink.get_seen = None;
    let rc = dispatch(
        SYS_CLOCK_GETTIME,
        [
            CLOCK_SGI_CYCLE as u64,
            output.as_mut_ptr() as u64,
            0,
            0,
            0,
            0,
        ],
        &mut sink,
        &mut |_, _| {},
        &mut iopl_out,
    );
    assert_eq!(rc, -(EINVAL as i64));
    assert_eq!(sink.get_seen, None);

    // Raw and coarse clocks are valid gettime inputs even though they do not
    // have a clock_nanosleep callback.
    let rc = dispatch(
        SYS_CLOCK_GETTIME,
        [
            CLOCK_MONOTONIC_RAW as u64,
            output.as_mut_ptr() as u64,
            0,
            0,
            0,
            0,
        ],
        &mut sink,
        &mut |_, _| {},
        &mut iopl_out,
    );
    assert_eq!(rc, 0);
    assert_eq!(
        sink.get_seen,
        Some((CLOCK_MONOTONIC_RAW, output.as_mut_ptr() as usize))
    );
}

#[test]
fn clock_getres_narrows_arguments_and_prechecks_before_the_sink() {
    let mut output = [0u8; 16];
    let mut sink = ClockSleepSink {
        seen: None,
        get_seen: None,
        res_seen: None,
        getcpu_seen: None,
    };
    let mut iopl_out = u32::MAX;
    let rc = dispatch(
        SYS_CLOCK_GETRES,
        [0x1_0000_0001, output.as_mut_ptr() as u64, 0, 0, 0, 0],
        &mut sink,
        &mut |_, _| {},
        &mut iopl_out,
    );
    assert_eq!(rc, 0);
    assert_eq!(sink.res_seen, Some((1, output.as_mut_ptr() as usize)));

    sink.res_seen = None;
    let rc = dispatch(
        SYS_CLOCK_GETRES,
        [
            CLOCK_SGI_CYCLE as u64,
            output.as_mut_ptr() as u64,
            0,
            0,
            0,
            0,
        ],
        &mut sink,
        &mut |_, _| {},
        &mut iopl_out,
    );
    assert_eq!(rc, -(EINVAL as i64));
    assert_eq!(sink.res_seen, None);

    let rc = dispatch(
        SYS_CLOCK_GETRES,
        [
            CLOCK_MONOTONIC_RAW as u64,
            output.as_mut_ptr() as u64,
            0,
            0,
            0,
            0,
        ],
        &mut sink,
        &mut |_, _| {},
        &mut iopl_out,
    );
    assert_eq!(rc, 0);
    assert_eq!(
        sink.res_seen,
        Some((CLOCK_MONOTONIC_RAW, output.as_mut_ptr() as usize))
    );
}

#[test]
fn getcpu_dispatches_optional_pointers_and_ignores_unused() {
    let mut cpu = 0u32;
    let mut node = 0u32;
    let mut sink = ClockSleepSink {
        seen: None,
        get_seen: None,
        res_seen: None,
        getcpu_seen: None,
    };
    let mut iopl_out = u32::MAX;
    let rc = dispatch(
        SYS_GETCPU,
        [
            (&mut cpu as *mut u32) as u64,
            (&mut node as *mut u32) as u64,
            0xdead_beef,
            0,
            0,
            0,
        ],
        &mut sink,
        &mut |_, _| {},
        &mut iopl_out,
    );
    assert_eq!(rc, 0);
    assert_eq!(
        sink.getcpu_seen,
        Some((
            (&mut cpu as *mut u32) as usize,
            (&mut node as *mut u32) as usize
        ))
    );

    let rc = dispatch(
        SYS_GETCPU,
        [0, 0, 0xdead_beef, 0, 0, 0],
        &mut sink,
        &mut |_, _| {},
        &mut iopl_out,
    );
    assert_eq!(rc, 0);
    assert_eq!(sink.getcpu_seen, Some((0, 0)));
}

struct ReuidSink(Option<(u32, u32)>);

impl SyscallSink for ReuidSink {
    fn write(&mut self, _fd: u64, _buf: *const u8, _count: usize) -> i64 {
        0
    }

    fn setreuid(&mut self, ruid: u32, euid: u32) -> i64 {
        self.0 = Some((ruid, euid));
        0
    }

    fn shutdown(&mut self) -> ! {
        panic!("shutdown requested");
    }

    fn iopl(&mut self, _level: u64, _iopl_out: &mut u32) -> i64 {
        0
    }

    fn exit(&mut self, _code: u64) -> ! {
        panic!("exit requested");
    }
}

#[test]
fn setreuid_dispatches_both_id_arguments() {
    let mut sink = ReuidSink(None);
    let mut iopl_out = u32::MAX;
    let rc = dispatch(
        SYS_SETREUID,
        [1000, 1001, 0, 0, 0, 0],
        &mut sink,
        &mut |_, _| {},
        &mut iopl_out,
    );
    assert_eq!(rc, 0);
    assert_eq!(sink.0, Some((1000, 1001)));
}

struct FileSink;

impl SyscallSink for FileSink {
    fn write(&mut self, _fd: u64, _buf: *const u8, _count: usize) -> i64 {
        0
    }

    fn read(&mut self, fd: u64, buf: *mut u8, count: usize) -> i64 {
        assert_eq!((fd, count), (7, 1));
        assert!(!buf.is_null());
        6
    }

    fn open(&mut self, path: *const u8, flags: u64, mode: u64) -> i64 {
        assert!(!path.is_null());
        assert_eq!((flags, mode), (0, 0));
        7
    }

    fn stat(&mut self, path: *const u8, out: *mut u8) -> i64 {
        assert!(!path.is_null());
        assert!(!out.is_null());
        0
    }

    fn close(&mut self, fd: u64) -> i64 {
        assert_eq!(fd, 7);
        0
    }

    fn shutdown(&mut self) -> ! {
        panic!("shutdown requested");
    }

    fn iopl(&mut self, _level: u64, _iopl_out: &mut u32) -> i64 {
        0
    }

    fn exit(&mut self, _code: u64) -> ! {
        panic!("exit requested");
    }
}

#[test]
fn file_syscalls_route_to_the_file_sink() {
    let path = b"/a\0";
    let mut stat = UserStat::zeroed();
    let mut byte = [0u8; 1];
    let mut sink = FileSink;
    let mut iopl_out = u32::MAX;
    assert_eq!(USER_STAT_SIZE, 144);
    assert_eq!(
        dispatch(
            SYS_STAT,
            [
                path.as_ptr() as u64,
                (&mut stat as *mut UserStat).cast::<u8>() as u64,
                0,
                0,
                0,
                0,
            ],
            &mut sink,
            &mut |_, _| {},
            &mut iopl_out,
        ),
        0
    );
    assert_eq!(
        dispatch(
            SYS_OPEN,
            [path.as_ptr() as u64, 0, 0, 0, 0, 0],
            &mut sink,
            &mut |_, _| {},
            &mut iopl_out,
        ),
        7
    );
    for fd in [7, 0x1_0000_0007] {
        assert_eq!(
            dispatch(
                SYS_READ,
                [fd, byte.as_mut_ptr() as u64, 1, 0, 0, 0],
                &mut sink,
                &mut |_, _| {},
                &mut iopl_out,
            ),
            6
        );
    }
    assert_eq!(
        dispatch(
            SYS_CLOSE,
            [7, 0, 0, 0, 0, 0],
            &mut sink,
            &mut |_, _| {},
            &mut iopl_out,
        ),
        0
    );
}

#[test]
fn simple_getattr_blocks_counts_page_cache_pages() {
    for (len, expected) in [(0, 0), (1, 8), (4096, 8), (4097, 16), (8192, 16)] {
        assert_eq!(simple_getattr_blocks(len), expected);
    }
}

#[test]
fn reboot_checks_capability_before_magics_and_narrows_arguments() {
    struct RebootSink {
        capable: bool,
        cad: bool,
    }
    impl SyscallSink for RebootSink {
        fn write(&mut self, _fd: u64, _buf: *const u8, _count: usize) -> i64 {
            -(ENOSYS as i64)
        }
        fn can_reboot(&self) -> bool {
            self.capable
        }
        fn set_cad(&mut self, enabled: bool) {
            self.cad = enabled;
        }
        fn shutdown(&mut self) -> ! {
            panic!("unexpected shutdown")
        }
        fn iopl(&mut self, _level: u64, _iopl_out: &mut u32) -> i64 {
            -(ENOSYS as i64)
        }
        fn exit(&mut self, _code: u64) -> ! {
            panic!("unexpected exit")
        }
    }

    let mut iopl_out = u32::MAX;
    let mut sink = RebootSink {
        capable: true,
        cad: true,
    };
    assert_eq!(LINUX_REBOOT_CMD_RESTART, 0x0123_4567);
    assert_eq!(LINUX_REBOOT_CMD_POWER_OFF, 0x4321_fedc);

    // Unknown command returns -EINVAL (kernel/reboot.c:821), not -EPERM.
    assert_eq!(
        dispatch(
            SYS_REBOOT,
            [
                u64::from(LINUX_REBOOT_MAGIC1),
                u64::from(LINUX_REBOOT_MAGIC2),
                0x1111_1111,
                0,
                0,
                0,
            ],
            &mut sink,
            &mut |_, _| {},
            &mut iopl_out,
        ),
        -(EINVAL as i64)
    );

    // All four MAGIC2 variants and high 32-bit argument bits succeed for CAD toggles.
    for (magic2, cmd, expected_cad) in [
        (LINUX_REBOOT_MAGIC2, LINUX_REBOOT_CMD_CAD_OFF, false),
        (LINUX_REBOOT_MAGIC2A, LINUX_REBOOT_CMD_CAD_ON, true),
        (LINUX_REBOOT_MAGIC2B, LINUX_REBOOT_CMD_CAD_OFF, false),
        (LINUX_REBOOT_MAGIC2C, LINUX_REBOOT_CMD_CAD_ON, true),
    ] {
        assert_eq!(
            dispatch(
                SYS_REBOOT,
                [
                    0x1_0000_0000 | u64::from(LINUX_REBOOT_MAGIC1),
                    0x2_0000_0000 | u64::from(magic2),
                    0x3_0000_0000 | u64::from(cmd),
                    0,
                    0,
                    0,
                ],
                &mut sink,
                &mut |_, _| {},
                &mut iopl_out,
            ),
            0
        );
        assert_eq!(sink.cad, expected_cad);
    }

    // Without CAP_SYS_BOOT, bad magics and POWER_OFF both return -EPERM without shutting down.
    sink.capable = false;
    assert_eq!(
        dispatch(
            SYS_REBOOT,
            [0, 0, 0, 0, 0, 0],
            &mut sink,
            &mut |_, _| {},
            &mut iopl_out,
        ),
        -(EPERM as i64)
    );
    assert_eq!(
        dispatch(
            SYS_REBOOT,
            [
                u64::from(LINUX_REBOOT_MAGIC1),
                u64::from(LINUX_REBOOT_MAGIC2),
                u64::from(LINUX_REBOOT_CMD_POWER_OFF),
                0,
                0,
                0,
            ],
            &mut sink,
            &mut |_, _| {},
            &mut iopl_out,
        ),
        -(EPERM as i64)
    );
}
