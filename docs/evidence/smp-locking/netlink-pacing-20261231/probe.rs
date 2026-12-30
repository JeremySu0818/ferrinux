#![no_std]
#![no_main]

use core::arch::asm;

const AF_NETLINK: u16 = 16;
const NETLINK_KOBJECT_UEVENT: u32 = 15;
const SYS_WRITE: u64 = 1;
const SYS_CLOSE: u64 = 3;
const SYS_SOCKET: u64 = 41;
const SYS_SENDTO: u64 = 44;
const SYS_RECVFROM: u64 = 45;
const SYS_BIND: u64 = 49;
const SYS_GETSOCKOPT: u64 = 55;
const SYS_SETSOCKOPT: u64 = 54;
const SOL_SOCKET: u64 = 1;
const SO_ERROR: u32 = 4;
const SO_SNDBUF: u32 = 7;
const SO_PEEK_OFF: u32 = 42;
const SO_ACCEPTCONN: u32 = 30;
const SO_PASSCRED: u32 = 16;
const SO_PASSPIDFD: u32 = 76;
const SO_PASSRIGHTS: u32 = 83;
const SO_MAX_PACING_RATE: u32 = 47;
const SO_TYPE: u32 = 3;
const SO_PROTOCOL: u32 = 38;
const SO_DOMAIN: u32 = 39;
const SO_OOBINLINE: u32 = 10;
const SO_REUSEADDR: u32 = 2;
const SO_REUSEPORT: u32 = 15;
const SO_LINGER: u32 = 13;
const SO_BROADCAST: u32 = 6;
const SO_KEEPALIVE: u32 = 9;
const SO_RCVLOWAT: u32 = 18;
const SO_SNDLOWAT: u32 = 19;
const SO_NO_CHECK: u32 = 11;
const SO_DONTROUTE: u32 = 5;
const SO_BSDCOMPAT: u32 = 14;
const SYS_REBOOT: u64 = 169;
const SYS_IOPL: u64 = 172;
const MSG_DONTWAIT: i32 = 0x40;
const RESTART: u64 = 0x4321fedc;
const LEN: usize = 4096;
const LIMIT_LEN: usize = 8192;

#[repr(C)]
struct SockAddrNl {
    family: u16,
    pad: u16,
    pid: u32,
    groups: u32,
}

#[inline(never)]
unsafe fn syscall1(nr: u64, a1: u64) -> i64 {
    let ret: i64;
    asm!("syscall", inlateout("rax") nr as i64 => ret, in("rdi") a1, lateout("rcx") _, lateout("r11") _, options(nostack));
    ret
}

#[inline(never)]
unsafe fn syscall3(nr: u64, a1: u64, a2: u64, a3: u64) -> i64 {
    let ret: i64;
    asm!("syscall", inlateout("rax") nr as i64 => ret, in("rdi") a1, in("rsi") a2, in("rdx") a3, lateout("rcx") _, lateout("r11") _, options(nostack));
    ret
}

#[inline(never)]
unsafe fn syscall6(nr: u64, a1: u64, a2: u64, a3: u64, a4: u64, a5: u64, a6: u64) -> i64 {
    let ret: i64;
    asm!("syscall", inlateout("rax") nr as i64 => ret, in("rdi") a1, in("rsi") a2, in("rdx") a3, in("r10") a4, in("r8") a5, in("r9") a6, lateout("rcx") _, lateout("r11") _, options(nostack));
    ret
}

fn write_bytes(bytes: &[u8]) {
    let mut off = 0;
    while off < bytes.len() {
        let n = unsafe { syscall3(SYS_WRITE, 1, bytes.as_ptr().add(off) as u64, (bytes.len() - off) as u64) };
        if n <= 0 { break; }
        off += n as usize;
    }
}

fn write_str(s: &str) { write_bytes(s.as_bytes()); }

fn print_i64(value: i64) {
    let mut buf = [0u8; 32];
    let mut n = 0;
    let mut v = value;
    if v < 0 {
        buf[n] = b'-';
        n += 1;
        v = -v;
    }
    let mut digits = [0u8; 24];
    let mut d = 0;
    loop {
        digits[d] = b'0' + (v % 10) as u8;
        d += 1;
        v /= 10;
        if v == 0 { break; }
    }
    while d != 0 {
        d -= 1;
        buf[n] = digits[d];
        n += 1;
    }
    write_bytes(&buf[..n]);
}

fn field(name: &str, value: i64) {
    write_str(name);
    print_i64(value);
    write_str("\n");
}

fn print_u64(mut value: u64) {
    let mut buf = [0u8; 32];
    let mut n = 0;
    let mut digits = [0u8; 24];
    let mut d = 0;
    loop {
        digits[d] = b'0' + (value % 10) as u8;
        d += 1;
        value /= 10;
        if value == 0 {
            break;
        }
    }
    while d != 0 {
        d -= 1;
        buf[n] = digits[d];
        n += 1;
    }
    write_bytes(&buf[..n]);
}

unsafe fn get_option8(fd: i64, optname: u32, value: &mut [u8; 8], len: &mut i32) -> i64 {
    unsafe {
        syscall6(
            SYS_GETSOCKOPT,
            fd as u64,
            SOL_SOCKET,
            optname as u64,
            value.as_mut_ptr() as u64,
            len as *mut _ as u64,
            0,
        )
    }
}

unsafe fn set_option8(fd: i64, optname: u32, value: &[u8; 8], len: i32) -> i64 {
    unsafe {
        syscall6(
            SYS_SETSOCKOPT,
            fd as u64,
            SOL_SOCKET,
            optname as u64,
            value.as_ptr() as u64,
            len as u64,
            0,
        )
    }
}

unsafe fn get_option(fd: i64, optname: u32, value: &mut [u8; 4], len: &mut i32) -> i64 {
    unsafe {
        syscall6(
            SYS_GETSOCKOPT,
            fd as u64,
            SOL_SOCKET,
            optname as u64,
            value.as_mut_ptr() as u64,
            len as *mut _ as u64,
            0,
        )
    }
}

unsafe fn set_option(fd: i64, optname: u32, value: &[u8; 4], len: i32) -> i64 {
    unsafe {
        syscall6(
            SYS_SETSOCKOPT,
            fd as u64,
            SOL_SOCKET,
            optname as u64,
            value.as_ptr() as u64,
            len as u64,
            0,
        )
    }
}

unsafe fn get_bytes8(fd: i64, value: &mut [u8; 8], len: &mut i32) -> i64 {
    unsafe {
        syscall6(
            SYS_GETSOCKOPT,
            fd as u64,
            SOL_SOCKET,
            SO_LINGER as u64,
            value.as_mut_ptr() as u64,
            len as *mut _ as u64,
            0,
        )
    }
}

unsafe fn set_bytes8(fd: i64, value: &[u8; 8], len: i32) -> i64 {
    unsafe {
        syscall6(
            SYS_SETSOCKOPT,
            fd as u64,
            SOL_SOCKET,
            SO_LINGER as u64,
            value.as_ptr() as u64,
            len as u64,
            0,
        )
    }
}

fn linger_bytes(onoff: i32, time: i32) -> [u8; 8] {
    let mut bytes = [0u8; 8];
    bytes[..4].copy_from_slice(&onoff.to_le_bytes());
    bytes[4..].copy_from_slice(&time.to_le_bytes());
    bytes
}

fn linger_field(name: &str, rc: i64, value: &[u8; 8], len: i32) {
    let onoff = i32::from_le_bytes([value[0], value[1], value[2], value[3]]);
    let time = i32::from_le_bytes([value[4], value[5], value[6], value[7]]);
    write_str(name);
    write_str("_RC=");
    print_i64(rc);
    write_str("\n");
    write_str(name);
    write_str("_ONOFF=");
    print_i64(onoff as i64);
    write_str("\n");
    write_str(name);
    write_str("_TIME=");
    print_i64(time as i64);
    write_str("\n");
    write_str(name);
    write_str("_LEN=");
    print_i64(len as i64);
    write_str("\n");
}

macro_rules! get_field {
    ($name:expr, $opt:expr, $fd:expr, $value:expr, $len:expr) => {{
        let rc = unsafe { get_option($fd, $opt, $value, $len) };
        field(concat!($name, "_RC="), rc);
        field(concat!($name, "_VALUE="), i32::from_le_bytes(*$value) as i64);
        field(concat!($name, "_LEN="), *$len as i64);
    }};
}

fn misc_get_field(prefix: &str, suffix: &str, fd: i64, opt: u32, value: &mut [u8; 4], len: &mut i32) {
    let rc = unsafe { get_option(fd, opt, value, len) };
    write_str(prefix);
    write_str(suffix);
    write_str("_RC=");
    print_i64(rc);
    write_str("\n");
    write_str(prefix);
    write_str(suffix);
    write_str("_VALUE=");
    print_i64(i32::from_le_bytes(*value) as i64);
    write_str("\n");
    write_str(prefix);
    write_str(suffix);
    write_str("_LEN=");
    print_i64(*len as i64);
    write_str("\n");
}

fn misc_set_field(prefix: &str, suffix: &str, rc: i64) {
    write_str(prefix);
    write_str(suffix);
    write_str("_RC=");
    print_i64(rc);
    write_str("\n");
}

fn misc_option_tests(prefix: &str, fd: i64, opt: u32) {
    let mut value = [0u8; 4];
    let mut len = 4;
    misc_get_field(prefix, "_INITIAL", fd, opt, &mut value, &mut len);
    value = 1i32.to_le_bytes();
    misc_set_field(prefix, "_SET", unsafe { set_option(fd, opt, &value, 4) });
    value = [0u8; 4];
    len = 4;
    misc_get_field(prefix, "_ENABLED", fd, opt, &mut value, &mut len);
    value = 0i32.to_le_bytes();
    misc_set_field(prefix, "_CLEAR", unsafe { set_option(fd, opt, &value, 4) });
    value = [0u8; 4];
    len = 4;
    misc_get_field(prefix, "_CLEARED", fd, opt, &mut value, &mut len);
    value = 2i32.to_le_bytes();
    misc_set_field(prefix, "_NONZERO_SET", unsafe { set_option(fd, opt, &value, 4) });
    value = [0u8; 4];
    len = 4;
    misc_get_field(prefix, "_NONZERO", fd, opt, &mut value, &mut len);
    value = (-1i32).to_le_bytes();
    misc_set_field(prefix, "_NEGATIVE_SET", unsafe { set_option(fd, opt, &value, 4) });
    value = [0u8; 4];
    len = 4;
    misc_get_field(prefix, "_NEGATIVE", fd, opt, &mut value, &mut len);
    len = 3;
    misc_set_field(prefix, "_SHORT", unsafe { set_option(fd, opt, &value, 3) });
    misc_set_field(prefix, "_BAD_VALUE", unsafe { syscall6(SYS_SETSOCKOPT, fd as u64, SOL_SOCKET, opt as u64, 1, 4, 0) });
    value = [0u8; 4];
    len = 4;
    misc_get_field(prefix, "_AFTER_FAULT", fd, opt, &mut value, &mut len);
}

fn bsdcompat_set_get(fd: i64, value: i32, set_name: &str, get_name: &str) {
    let bytes = value.to_le_bytes();
    misc_set_field(
        "BSDCOMPAT",
        set_name,
        unsafe { set_option(fd, SO_BSDCOMPAT, &bytes, 4) },
    );
    let mut result = [0u8; 4];
    let mut len = 4;
    misc_get_field(
        "BSDCOMPAT",
        get_name,
        fd,
        SO_BSDCOMPAT,
        &mut result,
        &mut len,
    );
}

fn bsdcompat_option_tests(fd: i64) {
    let mut value = [0xffu8; 4];
    let mut len = 4;
    misc_get_field(
        "BSDCOMPAT",
        "_INITIAL",
        fd,
        SO_BSDCOMPAT,
        &mut value,
        &mut len,
    );
    bsdcompat_set_get(fd, 0, "_ZERO_SET", "_ZERO");
    bsdcompat_set_get(fd, 1, "_ONE_SET", "_ONE");
    bsdcompat_set_get(fd, 2, "_NONZERO_SET", "_NONZERO");
    bsdcompat_set_get(fd, -1, "_NEGATIVE_SET", "_NEGATIVE");
    bsdcompat_set_get(fd, i32::MIN, "_MIN_SET", "_MIN");
    bsdcompat_set_get(fd, i32::MAX, "_MAX_SET", "_MAX");

    value = 1i32.to_le_bytes();
    misc_set_field(
        "BSDCOMPAT",
        "_SHORT",
        unsafe { set_option(fd, SO_BSDCOMPAT, &value, 3) },
    );
    misc_set_field(
        "BSDCOMPAT",
        "_BAD_VALUE",
        unsafe {
            syscall6(
                SYS_SETSOCKOPT,
                fd as u64,
                SOL_SOCKET,
                SO_BSDCOMPAT as u64,
                1,
                4,
                0,
            )
        },
    );
    value = [0u8; 4];
    len = 4;
    misc_get_field(
        "BSDCOMPAT",
        "_AFTER_FAULT",
        fd,
        SO_BSDCOMPAT,
        &mut value,
        &mut len,
    );
    value = [0xffu8; 4];
    len = 2;
    misc_get_field(
        "BSDCOMPAT",
        "_SHORT_GET",
        fd,
        SO_BSDCOMPAT,
        &mut value,
        &mut len,
    );
    misc_set_field(
        "BSDCOMPAT",
        "_BAD_LEN",
        unsafe {
            syscall6(
                SYS_GETSOCKOPT,
                fd as u64,
                SOL_SOCKET,
                SO_BSDCOMPAT as u64,
                value.as_mut_ptr() as u64,
                1,
                0,
            )
        },
    );
}

fn sndbuf_set_get(fd: i64, value: i32, set_name: &str, get_name: &str) {
    let bytes = value.to_le_bytes();
    misc_set_field(
        "SNDBUF",
        set_name,
        unsafe { set_option(fd, SO_SNDBUF, &bytes, 4) },
    );
    let mut result = [0u8; 4];
    let mut len = 4;
    misc_get_field(
        "SNDBUF",
        get_name,
        fd,
        SO_SNDBUF,
        &mut result,
        &mut len,
    );
}

fn sndbuf_option_tests(sender: i64, receiver: i64) {
    let mut value = [0u8; 4];
    let mut len = 4;
    misc_get_field(
        "SNDBUF",
        "_INITIAL",
        sender,
        SO_SNDBUF,
        &mut value,
        &mut len,
    );
    sndbuf_set_get(sender, 0, "_ZERO_SET", "_ZERO");

    let mut packet = [0u8; LIMIT_LEN];
    for (i, byte) in packet.iter_mut().enumerate() {
        *byte = (i % 251) as u8;
    }
    let mut destination = SockAddrNl {
        family: AF_NETLINK,
        pad: 0,
        pid: 100,
        groups: 0,
    };
    field(
        "SNDBUF_LIMIT_SMALL_SEND=",
        unsafe {
            syscall6(
                SYS_SENDTO,
                sender as u64,
                packet.as_ptr() as u64,
                LIMIT_LEN as u64,
                0,
                &mut destination as *mut _ as u64,
                12,
            )
        },
    );

    sndbuf_set_get(sender, 8192, "_EIGHTK_SET", "_EIGHTK");
    field(
        "SNDBUF_LIMIT_LARGE_SEND=",
        unsafe {
            syscall6(
                SYS_SENDTO,
                sender as u64,
                packet.as_ptr() as u64,
                LIMIT_LEN as u64,
                0,
                &mut destination as *mut _ as u64,
                12,
            )
        },
    );
    let mut received = [0u8; LIMIT_LEN];
    let mut source = SockAddrNl {
        family: 0,
        pad: 0,
        pid: 0,
        groups: 0,
    };
    let mut source_len: i32 = 12;
    let receive_rc = unsafe {
        syscall6(
            SYS_RECVFROM,
            receiver as u64,
            received.as_mut_ptr() as u64,
            LIMIT_LEN as u64,
            MSG_DONTWAIT as u64,
            &mut source as *mut _ as u64,
            &mut source_len as *mut _ as u64,
        )
    };
    field("SNDBUF_LIMIT_RECV=", receive_rc);
    let mut matches = receive_rc == LIMIT_LEN as i64;
    for i in 0..LIMIT_LEN {
        matches &= received[i] == packet[i];
    }
    field("SNDBUF_LIMIT_MATCH=", matches as i64);
    field("SNDBUF_LIMIT_SOURCE_PID=", source.pid as i64);
    field("SNDBUF_LIMIT_SOURCE_LEN=", source_len as i64);

    sndbuf_set_get(sender, 1, "_ONE_SET", "_ONE");
    sndbuf_set_get(sender, 2305, "_TWO305_SET", "_TWO305");
    sndbuf_set_get(sender, 4096, "_FOURK_SET", "_FOURK");
    sndbuf_set_get(sender, 4194304, "_MAXCLAMP_SET", "_MAXCLAMP");
    sndbuf_set_get(sender, 4194305, "_OVERCLAMP_SET", "_OVERCLAMP");
    sndbuf_set_get(sender, -1, "_NEGATIVE_SET", "_NEGATIVE");
    sndbuf_set_get(sender, i32::MIN, "_MIN_SET", "_MIN");
    sndbuf_set_get(sender, i32::MAX, "_MAX_SET", "_MAX");

    value = 1i32.to_le_bytes();
    misc_set_field(
        "SNDBUF",
        "_SHORT",
        unsafe { set_option(sender, SO_SNDBUF, &value, 3) },
    );
    misc_set_field(
        "SNDBUF",
        "_BAD_VALUE",
        unsafe {
            syscall6(
                SYS_SETSOCKOPT,
                sender as u64,
                SOL_SOCKET,
                SO_SNDBUF as u64,
                1,
                4,
                0,
            )
        },
    );
    value = [0u8; 4];
    len = 4;
    misc_get_field(
        "SNDBUF",
        "_AFTER_FAULT",
        sender,
        SO_SNDBUF,
        &mut value,
        &mut len,
    );
}

fn peekoff_option_tests(fd: i64) {
    let mut value = [0x5au8; 4];
    let mut len = 4;
    misc_get_field(
        "PEEKOFF",
        "_GET",
        fd,
        SO_PEEK_OFF,
        &mut value,
        &mut len,
    );
    value = 0i32.to_le_bytes();
    misc_set_field(
        "PEEKOFF",
        "_SET_ZERO",
        unsafe { set_option(fd, SO_PEEK_OFF, &value, 4) },
    );
    value = [0x5au8; 4];
    len = 4;
    misc_get_field(
        "PEEKOFF",
        "_AFTER_ZERO",
        fd,
        SO_PEEK_OFF,
        &mut value,
        &mut len,
    );
    value = (-1i32).to_le_bytes();
    misc_set_field(
        "PEEKOFF",
        "_SET_NEGATIVE",
        unsafe { set_option(fd, SO_PEEK_OFF, &value, 4) },
    );
    value = [0x5au8; 4];
    len = 4;
    misc_get_field(
        "PEEKOFF",
        "_AFTER_NEGATIVE",
        fd,
        SO_PEEK_OFF,
        &mut value,
        &mut len,
    );

    value = 1i32.to_le_bytes();
    misc_set_field(
        "PEEKOFF",
        "_SHORT",
        unsafe { set_option(fd, SO_PEEK_OFF, &value, 3) },
    );
    misc_set_field(
        "PEEKOFF",
        "_BAD_VALUE",
        unsafe {
            syscall6(
                SYS_SETSOCKOPT,
                fd as u64,
                SOL_SOCKET,
                SO_PEEK_OFF as u64,
                1,
                4,
                0,
            )
        },
    );
    value = [0x5au8; 4];
    len = 2;
    misc_get_field(
        "PEEKOFF",
        "_SHORT_GET",
        fd,
        SO_PEEK_OFF,
        &mut value,
        &mut len,
    );
    misc_set_field(
        "PEEKOFF",
        "_BAD_LEN",
        unsafe {
            syscall6(
                SYS_GETSOCKOPT,
                fd as u64,
                SOL_SOCKET,
                SO_PEEK_OFF as u64,
                value.as_mut_ptr() as u64,
                1,
                0,
            )
        },
    );
    value = [0x5au8; 4];
    len = 4;
    misc_get_field(
        "PEEKOFF",
        "_AFTER_FAULT",
        fd,
        SO_PEEK_OFF,
        &mut value,
        &mut len,
    );
}

fn acceptconn_option_tests(fd: i64) {
    let mut value = [0x5au8; 4];
    let mut len = 4;
    misc_get_field(
        "ACCEPTCONN",
        "_GET",
        fd,
        SO_ACCEPTCONN,
        &mut value,
        &mut len,
    );
    value = 1i32.to_le_bytes();
    misc_set_field(
        "ACCEPTCONN",
        "_SET_ONE",
        unsafe { set_option(fd, SO_ACCEPTCONN, &value, 4) },
    );
    misc_set_field(
        "ACCEPTCONN",
        "_SHORT",
        unsafe { set_option(fd, SO_ACCEPTCONN, &value, 3) },
    );
    misc_set_field(
        "ACCEPTCONN",
        "_BAD_VALUE",
        unsafe {
            syscall6(
                SYS_SETSOCKOPT,
                fd as u64,
                SOL_SOCKET,
                SO_ACCEPTCONN as u64,
                1,
                4,
                0,
            )
        },
    );
    value = [0x5au8; 4];
    len = 2;
    misc_get_field(
        "ACCEPTCONN",
        "_SHORT_GET",
        fd,
        SO_ACCEPTCONN,
        &mut value,
        &mut len,
    );
    misc_set_field(
        "ACCEPTCONN",
        "_BAD_LEN",
        unsafe {
            syscall6(
                SYS_GETSOCKOPT,
                fd as u64,
                SOL_SOCKET,
                SO_ACCEPTCONN as u64,
                value.as_mut_ptr() as u64,
                1,
                0,
            )
        },
    );
    value = [0x5au8; 4];
    len = 4;
    misc_get_field(
        "ACCEPTCONN",
        "_AFTER_FAULT",
        fd,
        SO_ACCEPTCONN,
        &mut value,
        &mut len,
    );
}

fn unsupported_scm_option_tests(prefix: &str, opt: u32, fd: i64) {
    let mut value = [0x5au8; 4];
    let mut len = 4;
    misc_get_field(prefix, "_GET", fd, opt, &mut value, &mut len);
    value = 1i32.to_le_bytes();
    misc_set_field(
        prefix,
        "_SET",
        unsafe { set_option(fd, opt, &value, 4) },
    );
    misc_set_field(
        prefix,
        "_SHORT",
        unsafe { set_option(fd, opt, &value, 3) },
    );
    misc_set_field(
        prefix,
        "_BAD_VALUE",
        unsafe {
            syscall6(
                SYS_SETSOCKOPT,
                fd as u64,
                SOL_SOCKET,
                opt as u64,
                1,
                4,
                0,
            )
        },
    );
    value = [0x5au8; 4];
    len = 2;
    misc_get_field(prefix, "_SHORT_GET", fd, opt, &mut value, &mut len);
    misc_set_field(
        prefix,
        "_BAD_LEN",
        unsafe {
            syscall6(
                SYS_GETSOCKOPT,
                fd as u64,
                SOL_SOCKET,
                opt as u64,
                value.as_mut_ptr() as u64,
                1,
                0,
            )
        },
    );
}

fn scm_option_tests(fd: i64) {
    misc_option_tests("PASSCRED", fd, SO_PASSCRED);
    unsupported_scm_option_tests("PIDFD", SO_PASSPIDFD, fd);
    unsupported_scm_option_tests("RIGHTS", SO_PASSRIGHTS, fd);
}

fn pacing_get(prefix: &str, suffix: &str, fd: i64, len: i32) {
    let mut value = [0u8; 8];
    let mut option_len = len;
    let rc = unsafe { get_option8(fd, SO_MAX_PACING_RATE, &mut value, &mut option_len) };
    write_str(prefix);
    write_str(suffix);
    write_str("_RC=");
    print_i64(rc);
    write_str("\n");
    write_str(prefix);
    write_str(suffix);
    write_str("_VALUE=");
    print_u64(u64::from_le_bytes(value));
    write_str("\n");
    write_str(prefix);
    write_str(suffix);
    write_str("_LEN=");
    print_i64(option_len as i64);
    write_str("\n");
}

fn pacing_set64(prefix: &str, suffix: &str, fd: i64, value: u64, len: i32) {
    let bytes = value.to_le_bytes();
    misc_set_field(
        prefix,
        suffix,
        unsafe { set_option8(fd, SO_MAX_PACING_RATE, &bytes, len) },
    );
}

fn pacing_set32(prefix: &str, suffix: &str, fd: i64, value: i32) {
    let bytes = value.to_le_bytes();
    misc_set_field(
        prefix,
        suffix,
        unsafe { set_option(fd, SO_MAX_PACING_RATE, &bytes, 4) },
    );
}

fn pacing_option_tests(fd: i64) {
    pacing_get("PACING", "_INITIAL8", fd, 8);
    pacing_get("PACING", "_INITIAL4", fd, 4);
    pacing_set64("PACING", "_SET1000", fd, 1000, 8);
    pacing_get("PACING", "_GET1000", fd, 8);
    pacing_set64("PACING", "_SETMAX", fd, u64::MAX, 8);
    pacing_get("PACING", "_GETMAX", fd, 8);
    pacing_set32("PACING", "_SETNEG1", fd, -1);
    pacing_get("PACING", "_GETNEG1", fd, 8);
    pacing_set32("PACING", "_SETNEG2", fd, -2);
    pacing_get("PACING", "_GETNEG2", fd, 8);
    pacing_set64("PACING", "_SET64BIT", fd, 0x0000000100000000, 8);
    pacing_get("PACING", "_GET64BIT", fd, 8);
    pacing_get("PACING", "_GET64BIT32", fd, 4);
    pacing_set64("PACING", "_SET1234", fd, 1234, 8);
    pacing_set64("PACING", "_SHORT", fd, 1234, 3);
    misc_set_field(
        "PACING",
        "_BAD_VALUE4",
        unsafe {
            syscall6(
                SYS_SETSOCKOPT,
                fd as u64,
                SOL_SOCKET,
                SO_MAX_PACING_RATE as u64,
                1,
                4,
                0,
            )
        },
    );
    misc_set_field(
        "PACING",
        "_BAD_VALUE8",
        unsafe {
            syscall6(
                SYS_SETSOCKOPT,
                fd as u64,
                SOL_SOCKET,
                SO_MAX_PACING_RATE as u64,
                1,
                8,
                0,
            )
        },
    );
    pacing_get("PACING", "_AFTER_FAULT", fd, 8);
    pacing_get("PACING", "_SHORT_GET", fd, 2);
    misc_set_field(
        "PACING",
        "_BAD_LEN",
        unsafe {
            syscall6(
                SYS_GETSOCKOPT,
                fd as u64,
                SOL_SOCKET,
                SO_MAX_PACING_RATE as u64,
                1,
                1,
                0,
            )
        },
    );
    pacing_get("PACING", "_NEGATIVE_LEN", fd, -1);
    pacing_set64("PACING", "_SETZERO", fd, 0, 8);
    pacing_get("PACING", "_GETZERO", fd, 8);
}

fn shutdown() -> ! {
    unsafe { syscall1(SYS_IOPL, 3); }
    unsafe { syscall6(SYS_REBOOT, 0xfee1dead, 0x28121969, RESTART, 0, 0, 0); }
    loop { unsafe { asm!("cli", "hlt", options(noreturn)); } }
}

#[no_mangle]
pub extern "C" fn _start() -> ! {
    write_str("NETLINK-MISC:start\n");
    let mut receiver = unsafe { syscall6(SYS_SOCKET, AF_NETLINK as u64, 3, NETLINK_KOBJECT_UEVENT as u64, 0, 0, 0) };
    let sender = unsafe { syscall6(SYS_SOCKET, AF_NETLINK as u64, 3, NETLINK_KOBJECT_UEVENT as u64, 0, 0, 0) };
    field("RECEIVER_SOCKET=", receiver);
    field("SENDER_SOCKET=", sender);
    if receiver < 0 || sender < 0 { shutdown(); }

    let mut receiver_addr = SockAddrNl { family: AF_NETLINK, pad: 0, pid: 100, groups: 1 };
    let mut sender_addr = SockAddrNl { family: AF_NETLINK, pad: 0, pid: 200, groups: 0 };
    field("RECEIVER_BIND=", unsafe { syscall6(SYS_BIND, receiver as u64, &mut receiver_addr as *mut _ as u64, 12, 0, 0, 0) });
    field("SENDER_BIND=", unsafe { syscall6(SYS_BIND, sender as u64, &mut sender_addr as *mut _ as u64, 12, 0, 0, 0) });

    let mut option_value = [0u8; 4];
    let mut option_len: i32 = 4;
    let type_rc = unsafe { syscall6(SYS_GETSOCKOPT, receiver as u64, SOL_SOCKET, SO_TYPE as u64, option_value.as_mut_ptr() as u64, &mut option_len as *mut _ as u64, 0) };
    field("SO_TYPE_RC=", type_rc);
    field("SO_TYPE_VALUE=", i32::from_le_bytes(option_value) as i64);
    field("SO_TYPE_LEN=", option_len as i64);
    option_value = [0u8; 4];
    option_len = 4;
    let protocol_rc = unsafe { syscall6(SYS_GETSOCKOPT, receiver as u64, SOL_SOCKET, SO_PROTOCOL as u64, option_value.as_mut_ptr() as u64, &mut option_len as *mut _ as u64, 0) };
    field("SO_PROTOCOL_RC=", protocol_rc);
    field("SO_PROTOCOL_VALUE=", i32::from_le_bytes(option_value) as i64);
    field("SO_PROTOCOL_LEN=", option_len as i64);
    option_value = [0u8; 4];
    option_len = 4;
    let domain_rc = unsafe { syscall6(SYS_GETSOCKOPT, receiver as u64, SOL_SOCKET, SO_DOMAIN as u64, option_value.as_mut_ptr() as u64, &mut option_len as *mut _ as u64, 0) };
    field("SO_DOMAIN_RC=", domain_rc);
    field("SO_DOMAIN_VALUE=", i32::from_le_bytes(option_value) as i64);
    field("SO_DOMAIN_LEN=", option_len as i64);
    option_value = [0u8; 4];
    option_len = 4;
    let oob_initial_rc = unsafe { syscall6(SYS_GETSOCKOPT, receiver as u64, SOL_SOCKET, SO_OOBINLINE as u64, option_value.as_mut_ptr() as u64, &mut option_len as *mut _ as u64, 0) };
    field("OOB_INITIAL_RC=", oob_initial_rc);
    field("OOB_INITIAL_VALUE=", i32::from_le_bytes(option_value) as i64);
    field("OOB_INITIAL_LEN=", option_len as i64);
    option_value[0] = 1;
    let oob_set_rc = unsafe { syscall6(SYS_SETSOCKOPT, receiver as u64, SOL_SOCKET, SO_OOBINLINE as u64, option_value.as_mut_ptr() as u64, 4, 0) };
    field("OOB_SET_RC=", oob_set_rc);
    option_value = [0u8; 4];
    option_len = 4;
    let oob_enabled_rc = unsafe { syscall6(SYS_GETSOCKOPT, receiver as u64, SOL_SOCKET, SO_OOBINLINE as u64, option_value.as_mut_ptr() as u64, &mut option_len as *mut _ as u64, 0) };
    field("OOB_ENABLED_RC=", oob_enabled_rc);
    field("OOB_ENABLED_VALUE=", i32::from_le_bytes(option_value) as i64);
    option_value[0] = 0;
    let oob_clear_rc = unsafe { syscall6(SYS_SETSOCKOPT, receiver as u64, SOL_SOCKET, SO_OOBINLINE as u64, option_value.as_mut_ptr() as u64, 4, 0) };
    field("OOB_CLEAR_RC=", oob_clear_rc);
    option_value = [0u8; 4];
    option_len = 4;
    let oob_cleared_rc = unsafe { syscall6(SYS_GETSOCKOPT, receiver as u64, SOL_SOCKET, SO_OOBINLINE as u64, option_value.as_mut_ptr() as u64, &mut option_len as *mut _ as u64, 0) };
    field("OOB_CLEARED_VALUE=", i32::from_le_bytes(option_value) as i64);
    option_value[0] = 2;
    let oob_nonzero_rc = unsafe { syscall6(SYS_SETSOCKOPT, receiver as u64, SOL_SOCKET, SO_OOBINLINE as u64, option_value.as_mut_ptr() as u64, 4, 0) };
    field("OOB_NONZERO_SET_RC=", oob_nonzero_rc);
    option_value = [0u8; 4];
    option_len = 4;
    let oob_nonzero_get_rc = unsafe { syscall6(SYS_GETSOCKOPT, receiver as u64, SOL_SOCKET, SO_OOBINLINE as u64, option_value.as_mut_ptr() as u64, &mut option_len as *mut _ as u64, 0) };
    field("OOB_NONZERO_GET_RC=", oob_nonzero_get_rc);
    field("OOB_NONZERO_VALUE=", i32::from_le_bytes(option_value) as i64);
    option_len = 3;
    let oob_short_rc = unsafe { syscall6(SYS_SETSOCKOPT, receiver as u64, SOL_SOCKET, SO_OOBINLINE as u64, option_value.as_mut_ptr() as u64, 3, 0) };
    field("OOB_SHORT_RC=", oob_short_rc);
    let oob_bad_value_rc = unsafe { syscall6(SYS_SETSOCKOPT, receiver as u64, SOL_SOCKET, SO_OOBINLINE as u64, 1, 4, 0) };
    field("OOB_BAD_VALUE_RC=", oob_bad_value_rc);

    option_value = [0u8; 4];
    option_len = 4;
    get_field!("REUSEADDR_INITIAL", SO_REUSEADDR, receiver, &mut option_value, &mut option_len);
    option_value = 1i32.to_le_bytes();
    field("REUSEADDR_SET_RC=", unsafe { set_option(receiver, SO_REUSEADDR, &option_value, 4) });
    option_value = [0u8; 4];
    option_len = 4;
    get_field!("REUSEADDR_ENABLED", SO_REUSEADDR, receiver, &mut option_value, &mut option_len);
    option_value = 0i32.to_le_bytes();
    field("REUSEADDR_CLEAR_RC=", unsafe { set_option(receiver, SO_REUSEADDR, &option_value, 4) });
    option_value = [0u8; 4];
    option_len = 4;
    get_field!("REUSEADDR_CLEARED", SO_REUSEADDR, receiver, &mut option_value, &mut option_len);
    option_value = 2i32.to_le_bytes();
    field("REUSEADDR_NONZERO_SET_RC=", unsafe { set_option(receiver, SO_REUSEADDR, &option_value, 4) });
    option_value = [0u8; 4];
    option_len = 4;
    get_field!("REUSEADDR_NONZERO", SO_REUSEADDR, receiver, &mut option_value, &mut option_len);
    option_value = (-1i32).to_le_bytes();
    field("REUSEADDR_NEGATIVE_SET_RC=", unsafe { set_option(receiver, SO_REUSEADDR, &option_value, 4) });
    option_value = [0u8; 4];
    option_len = 4;
    get_field!("REUSEADDR_NEGATIVE", SO_REUSEADDR, receiver, &mut option_value, &mut option_len);
    option_len = 3;
    field("REUSEADDR_SHORT_RC=", unsafe { set_option(receiver, SO_REUSEADDR, &option_value, 3) });
    field("REUSEADDR_BAD_VALUE_RC=", unsafe { syscall6(SYS_SETSOCKOPT, receiver as u64, SOL_SOCKET, SO_REUSEADDR as u64, 1, 4, 0) });
    option_value = [0u8; 4];
    option_len = 4;
    get_field!("REUSEADDR_AFTER_FAULT", SO_REUSEADDR, receiver, &mut option_value, &mut option_len);

    get_field!("REUSEPORT_INITIAL", SO_REUSEPORT, receiver, &mut option_value, &mut option_len);
    option_value = 1i32.to_le_bytes();
    field("REUSEPORT_SET_RC=", unsafe { set_option(receiver, SO_REUSEPORT, &option_value, 4) });
    option_value = [0u8; 4];
    option_len = 4;
    get_field!("REUSEPORT_AFTER_SET", SO_REUSEPORT, receiver, &mut option_value, &mut option_len);
    option_value = (-1i32).to_le_bytes();
    field("REUSEPORT_NEGATIVE_RC=", unsafe { set_option(receiver, SO_REUSEPORT, &option_value, 4) });
    option_value = 0i32.to_le_bytes();
    field("REUSEPORT_CLEAR_RC=", unsafe { set_option(receiver, SO_REUSEPORT, &option_value, 4) });
    option_value = [0u8; 4];
    option_len = 4;
    get_field!("REUSEPORT_CLEARED", SO_REUSEPORT, receiver, &mut option_value, &mut option_len);
    option_len = 3;
    field("REUSEPORT_SHORT_RC=", unsafe { set_option(receiver, SO_REUSEPORT, &option_value, 3) });
    field("REUSEPORT_BAD_VALUE_RC=", unsafe { syscall6(SYS_SETSOCKOPT, receiver as u64, SOL_SOCKET, SO_REUSEPORT as u64, 1, 4, 0) });
    option_value = [0u8; 4];
    option_len = 4;
    get_field!("REUSEPORT_AFTER_FAULT", SO_REUSEPORT, receiver, &mut option_value, &mut option_len);

    let collision = unsafe { syscall6(SYS_SOCKET, AF_NETLINK as u64, 3, NETLINK_KOBJECT_UEVENT as u64, 0, 0, 0) };
    field("REUSEADDR_COLLISION_SOCKET=", collision);
    option_value = 1i32.to_le_bytes();
    field("REUSEADDR_COLLISION_SET_RC=", unsafe { set_option(collision, SO_REUSEADDR, &option_value, 4) });
    let mut collision_addr = SockAddrNl { family: AF_NETLINK, pad: 0, pid: 200, groups: 0 };
    field("REUSEADDR_COLLISION_BIND=", unsafe { syscall6(SYS_BIND, collision as u64, &mut collision_addr as *mut _ as u64, 12, 0, 0, 0) });
    field("REUSEADDR_COLLISION_CLOSE=", unsafe { syscall6(SYS_CLOSE, collision as u64, 0, 0, 0, 0, 0) });

    let mut linger_value = [0u8; 8];
    let mut linger_len: i32 = 8;
    let linger_rc = unsafe { get_bytes8(receiver, &mut linger_value, &mut linger_len) };
    linger_field("LINGER_INITIAL", linger_rc, &linger_value, linger_len);
    let linger_set = linger_bytes(1, 5);
    field("LINGER_SET_RC=", unsafe { set_bytes8(receiver, &linger_set, 8) });
    linger_value = [0u8; 8];
    linger_len = 8;
    let linger_rc = unsafe { get_bytes8(receiver, &mut linger_value, &mut linger_len) };
    linger_field("LINGER_ENABLED", linger_rc, &linger_value, linger_len);
    let linger_clear = linger_bytes(0, 0);
    field("LINGER_CLEAR_RC=", unsafe { set_bytes8(receiver, &linger_clear, 8) });
    linger_value = [0u8; 8];
    linger_len = 8;
    let linger_rc = unsafe { get_bytes8(receiver, &mut linger_value, &mut linger_len) };
    linger_field("LINGER_DISABLED", linger_rc, &linger_value, linger_len);
    let linger_negative = linger_bytes(2, -1);
    field("LINGER_NEGATIVE_SET_RC=", unsafe { set_bytes8(receiver, &linger_negative, 8) });
    linger_value = [0u8; 8];
    linger_len = 8;
    let linger_rc = unsafe { get_bytes8(receiver, &mut linger_value, &mut linger_len) };
    linger_field("LINGER_NEGATIVE", linger_rc, &linger_value, linger_len);
    field("LINGER_SHORT3_RC=", unsafe { set_bytes8(receiver, &linger_set, 3) });
    field("LINGER_BAD3_RC=", unsafe { syscall6(SYS_SETSOCKOPT, receiver as u64, SOL_SOCKET, SO_LINGER as u64, 1, 3, 0) });
    field("LINGER_SHORT4_RC=", unsafe { set_bytes8(receiver, &linger_set, 4) });
    field("LINGER_BAD4_RC=", unsafe { syscall6(SYS_SETSOCKOPT, receiver as u64, SOL_SOCKET, SO_LINGER as u64, 1, 4, 0) });
    field("LINGER_SHORT7_RC=", unsafe { set_bytes8(receiver, &linger_set, 7) });
    field("LINGER_BAD8_RC=", unsafe { syscall6(SYS_SETSOCKOPT, receiver as u64, SOL_SOCKET, SO_LINGER as u64, 1, 8, 0) });
    linger_value = [0u8; 8];
    linger_len = 8;
    let linger_rc = unsafe { get_bytes8(receiver, &mut linger_value, &mut linger_len) };
    linger_field("LINGER_AFTER_FAULT", linger_rc, &linger_value, linger_len);
    let linger_long = linger_bytes(1, 11);
    field("LINGER_LONG_SET_RC=", unsafe { set_bytes8(receiver, &linger_long, 12) });
    linger_value = [0u8; 8];
    linger_len = 8;
    let linger_rc = unsafe { get_bytes8(receiver, &mut linger_value, &mut linger_len) };
    linger_field("LINGER_LONG_VALUE", linger_rc, &linger_value, linger_len);
    linger_value = [0xaa; 8];
    linger_len = 3;
    let linger_rc = unsafe { get_bytes8(receiver, &mut linger_value, &mut linger_len) };
    linger_field("LINGER_SHORT_GET", linger_rc, &linger_value, linger_len);
    linger_value = [0u8; 8];
    linger_len = 9;
    let linger_rc = unsafe { get_bytes8(receiver, &mut linger_value, &mut linger_len) };
    linger_field("LINGER_LONG_GET", linger_rc, &linger_value, linger_len);
    linger_len = 8;
    let linger_rc = unsafe { syscall6(SYS_GETSOCKOPT, receiver as u64, SOL_SOCKET, SO_LINGER as u64, 1, &mut linger_len as *mut _ as u64, 0) };
    field("LINGER_BAD_GET_RC=", linger_rc);
    field("LINGER_BAD_GET_LEN=", linger_len as i64);

    option_value = [0u8; 4];
    option_len = 4;
    get_field!("BROADCAST_INITIAL", SO_BROADCAST, receiver, &mut option_value, &mut option_len);
    option_value = 1i32.to_le_bytes();
    field("BROADCAST_SET_RC=", unsafe { set_option(receiver, SO_BROADCAST, &option_value, 4) });
    option_value = [0u8; 4];
    option_len = 4;
    get_field!("BROADCAST_ENABLED", SO_BROADCAST, receiver, &mut option_value, &mut option_len);
    option_value = 0i32.to_le_bytes();
    field("BROADCAST_CLEAR_RC=", unsafe { set_option(receiver, SO_BROADCAST, &option_value, 4) });
    option_value = [0u8; 4];
    option_len = 4;
    get_field!("BROADCAST_CLEARED", SO_BROADCAST, receiver, &mut option_value, &mut option_len);
    option_value = 2i32.to_le_bytes();
    field("BROADCAST_NONZERO_SET_RC=", unsafe { set_option(receiver, SO_BROADCAST, &option_value, 4) });
    option_value = [0u8; 4];
    option_len = 4;
    get_field!("BROADCAST_NONZERO", SO_BROADCAST, receiver, &mut option_value, &mut option_len);
    option_value = (-1i32).to_le_bytes();
    field("BROADCAST_NEGATIVE_SET_RC=", unsafe { set_option(receiver, SO_BROADCAST, &option_value, 4) });
    option_value = [0u8; 4];
    option_len = 4;
    get_field!("BROADCAST_NEGATIVE", SO_BROADCAST, receiver, &mut option_value, &mut option_len);
    option_len = 3;
    field("BROADCAST_SHORT_RC=", unsafe { set_option(receiver, SO_BROADCAST, &option_value, 3) });
    field("BROADCAST_BAD_VALUE_RC=", unsafe { syscall6(SYS_SETSOCKOPT, receiver as u64, SOL_SOCKET, SO_BROADCAST as u64, 1, 4, 0) });
    option_value = [0u8; 4];
    option_len = 4;
    get_field!("BROADCAST_AFTER_FAULT", SO_BROADCAST, receiver, &mut option_value, &mut option_len);

    get_field!("KEEPALIVE_INITIAL", SO_KEEPALIVE, receiver, &mut option_value, &mut option_len);
    option_value = 1i32.to_le_bytes();
    field("KEEPALIVE_SET_RC=", unsafe { set_option(receiver, SO_KEEPALIVE, &option_value, 4) });
    option_value = [0u8; 4];
    option_len = 4;
    get_field!("KEEPALIVE_ENABLED", SO_KEEPALIVE, receiver, &mut option_value, &mut option_len);
    option_value = 0i32.to_le_bytes();
    field("KEEPALIVE_CLEAR_RC=", unsafe { set_option(receiver, SO_KEEPALIVE, &option_value, 4) });
    option_value = [0u8; 4];
    option_len = 4;
    get_field!("KEEPALIVE_CLEARED", SO_KEEPALIVE, receiver, &mut option_value, &mut option_len);
    option_value = 2i32.to_le_bytes();
    field("KEEPALIVE_NONZERO_SET_RC=", unsafe { set_option(receiver, SO_KEEPALIVE, &option_value, 4) });
    option_value = [0u8; 4];
    option_len = 4;
    get_field!("KEEPALIVE_NONZERO", SO_KEEPALIVE, receiver, &mut option_value, &mut option_len);
    option_value = (-1i32).to_le_bytes();
    field("KEEPALIVE_NEGATIVE_SET_RC=", unsafe { set_option(receiver, SO_KEEPALIVE, &option_value, 4) });
    option_value = [0u8; 4];
    option_len = 4;
    get_field!("KEEPALIVE_NEGATIVE", SO_KEEPALIVE, receiver, &mut option_value, &mut option_len);
    option_len = 3;
    field("KEEPALIVE_SHORT_RC=", unsafe { set_option(receiver, SO_KEEPALIVE, &option_value, 3) });
    field("KEEPALIVE_BAD_VALUE_RC=", unsafe { syscall6(SYS_SETSOCKOPT, receiver as u64, SOL_SOCKET, SO_KEEPALIVE as u64, 1, 4, 0) });
    option_value = [0u8; 4];
    option_len = 4;
    get_field!("KEEPALIVE_AFTER_FAULT", SO_KEEPALIVE, receiver, &mut option_value, &mut option_len);

    get_field!("RCVLOWAT_INITIAL", SO_RCVLOWAT, receiver, &mut option_value, &mut option_len);
    get_field!("SNDLOWAT_INITIAL", SO_SNDLOWAT, receiver, &mut option_value, &mut option_len);
    option_value = 0i32.to_le_bytes();
    field("RCVLOWAT_ZERO_SET_RC=", unsafe { set_option(receiver, SO_RCVLOWAT, &option_value, 4) });
    option_value = [0u8; 4];
    option_len = 4;
    get_field!("RCVLOWAT_ZERO", SO_RCVLOWAT, receiver, &mut option_value, &mut option_len);
    option_value = 7i32.to_le_bytes();
    field("RCVLOWAT_SEVEN_SET_RC=", unsafe { set_option(receiver, SO_RCVLOWAT, &option_value, 4) });
    option_value = [0u8; 4];
    option_len = 4;
    get_field!("RCVLOWAT_SEVEN", SO_RCVLOWAT, receiver, &mut option_value, &mut option_len);
    option_value = (-1i32).to_le_bytes();
    field("RCVLOWAT_NEGATIVE_SET_RC=", unsafe { set_option(receiver, SO_RCVLOWAT, &option_value, 4) });
    option_value = [0u8; 4];
    option_len = 4;
    get_field!("RCVLOWAT_NEGATIVE", SO_RCVLOWAT, receiver, &mut option_value, &mut option_len);
    option_value = 2i32.to_le_bytes();
    field("RCVLOWAT_TWO_SET_RC=", unsafe { set_option(receiver, SO_RCVLOWAT, &option_value, 4) });
    option_value = [0u8; 4];
    option_len = 4;
    get_field!("RCVLOWAT_TWO", SO_RCVLOWAT, receiver, &mut option_value, &mut option_len);
    option_len = 3;
    field("RCVLOWAT_SHORT_RC=", unsafe { set_option(receiver, SO_RCVLOWAT, &option_value, 3) });
    field("RCVLOWAT_BAD_VALUE_RC=", unsafe { syscall6(SYS_SETSOCKOPT, receiver as u64, SOL_SOCKET, SO_RCVLOWAT as u64, 1, 4, 0) });
    option_value = [0u8; 4];
    option_len = 4;
    get_field!("RCVLOWAT_AFTER_FAULT", SO_RCVLOWAT, receiver, &mut option_value, &mut option_len);

    option_value = 1i32.to_le_bytes();
    field("SNDLOWAT_SET_RC=", unsafe { set_option(receiver, SO_SNDLOWAT, &option_value, 4) });
    option_value = 0i32.to_le_bytes();
    field("SNDLOWAT_ZERO_SET_RC=", unsafe { set_option(receiver, SO_SNDLOWAT, &option_value, 4) });
    option_value = (-1i32).to_le_bytes();
    field("SNDLOWAT_NEGATIVE_SET_RC=", unsafe { set_option(receiver, SO_SNDLOWAT, &option_value, 4) });
    option_len = 3;
    field("SNDLOWAT_SHORT_RC=", unsafe { set_option(receiver, SO_SNDLOWAT, &option_value, 3) });
    field("SNDLOWAT_BAD_VALUE_RC=", unsafe { syscall6(SYS_SETSOCKOPT, receiver as u64, SOL_SOCKET, SO_SNDLOWAT as u64, 1, 4, 0) });
    option_value = [0u8; 4];
    option_len = 4;
    get_field!("SNDLOWAT_AFTER_FAULT", SO_SNDLOWAT, receiver, &mut option_value, &mut option_len);

    misc_option_tests("NO_CHECK", receiver, SO_NO_CHECK);
    misc_option_tests("DONTROUTE", receiver, SO_DONTROUTE);
    bsdcompat_option_tests(receiver);
    sndbuf_option_tests(sender, receiver);
    peekoff_option_tests(receiver);
    acceptconn_option_tests(receiver);
    scm_option_tests(receiver);
    pacing_option_tests(receiver);

    option_value = [0u8; 4];
    option_len = 4;
    let option_rc = unsafe { syscall6(SYS_GETSOCKOPT, receiver as u64, SOL_SOCKET, SO_ERROR as u64, option_value.as_mut_ptr() as u64, &mut option_len as *mut _ as u64, 0) };
    field("SO_ERROR_RC=", option_rc);
    field("SO_ERROR_VALUE=", i32::from_le_bytes(option_value) as i64);
    field("SO_ERROR_LEN=", option_len as i64);
    option_len = -1;
    let negative_len_rc = unsafe { syscall6(SYS_GETSOCKOPT, receiver as u64, SOL_SOCKET, SO_ERROR as u64, option_value.as_mut_ptr() as u64, &mut option_len as *mut _ as u64, 0) };
    field("SO_ERROR_NEGATIVE_RC=", negative_len_rc);
    field("SO_ERROR_NEGATIVE_LEN=", option_len as i64);
    let bad_len_rc = unsafe { syscall6(SYS_GETSOCKOPT, receiver as u64, SOL_SOCKET, SO_ERROR as u64, option_value.as_mut_ptr() as u64, 1, 0) };
    field("SO_ERROR_BAD_LEN_RC=", bad_len_rc);

    let mut packet = [0u8; LEN];
    let mut received = [0u8; LEN];
    for (i, byte) in packet.iter_mut().enumerate() { *byte = (i % 251) as u8; }
    let mut destination = SockAddrNl { family: AF_NETLINK, pad: 0, pid: 100, groups: 0 };
    let sent = unsafe { syscall6(SYS_SENDTO, sender as u64, packet.as_ptr() as u64, LEN as u64, 0, &mut destination as *mut _ as u64, 12) };
    field("LARGE_SEND=", sent);

    let mut source = SockAddrNl { family: 0, pad: 0, pid: 0, groups: 0 };
    let mut source_len: i32 = 12;
    let received_rc = unsafe { syscall6(SYS_RECVFROM, receiver as u64, received.as_mut_ptr() as u64, LEN as u64, MSG_DONTWAIT as u64, &mut source as *mut _ as u64, &mut source_len as *mut _ as u64) };
    field("LARGE_RECV=", received_rc);
    field("LARGE_SOURCE_FAMILY=", source.family as i64);
    field("LARGE_SOURCE_PID=", source.pid as i64);
    field("LARGE_SOURCE_GROUPS=", source.groups as i64);
    field("LARGE_SOURCE_LEN=", source_len as i64);
    field("LARGE_FIRST=", received[0] as i64);
    field("LARGE_LAST=", received[LEN - 1] as i64);
    let mut matches = received_rc == LEN as i64;
    for i in 0..LEN { matches &= received[i] == packet[i]; }
    field("LARGE_MATCH=", matches as i64);

    packet[0..4].copy_from_slice(&(1024u32).to_le_bytes());
    packet[4..6].copy_from_slice(&0x10u16.to_le_bytes());
    packet[6..8].copy_from_slice(&1u16.to_le_bytes());
    packet[8..12].copy_from_slice(&0x1234u32.to_le_bytes());
    let mut kernel_destination = SockAddrNl { family: AF_NETLINK, pad: 0, pid: 0, groups: 0 };
    for _ in 0..512 {
        let _ = unsafe { syscall6(SYS_SENDTO, sender as u64, packet.as_ptr() as u64, 1024, MSG_DONTWAIT as u64, &mut kernel_destination as *mut _ as u64, 12) };
    }
    option_value = [0u8; 4];
    option_len = 4;
    let overflow_rc = unsafe { syscall6(SYS_GETSOCKOPT, receiver as u64, SOL_SOCKET, SO_ERROR as u64, option_value.as_mut_ptr() as u64, &mut option_len as *mut _ as u64, 0) };
    field("SO_ERROR_OVERFLOW_RC=", overflow_rc);
    field("SO_ERROR_OVERFLOW_VALUE=", i32::from_le_bytes(option_value) as i64);
    field("SO_ERROR_OVERFLOW_LEN=", option_len as i64);
    option_value = [0u8; 4];
    option_len = 4;
    let cleared_rc = unsafe { syscall6(SYS_GETSOCKOPT, receiver as u64, SOL_SOCKET, SO_ERROR as u64, option_value.as_mut_ptr() as u64, &mut option_len as *mut _ as u64, 0) };
    field("SO_ERROR_CLEARED_RC=", cleared_rc);
    field("SO_ERROR_CLEARED_VALUE=", i32::from_le_bytes(option_value) as i64);
    field("SO_ERROR_CLEARED_LEN=", option_len as i64);
    let drain_rc = unsafe { syscall6(SYS_RECVFROM, receiver as u64, received.as_mut_ptr() as u64, LEN as u64, MSG_DONTWAIT as u64, 0, 0) };
    field("DRAIN_AFTER_CLEAR=", (drain_rc > 0) as i64);

    let close_rc = unsafe { syscall6(SYS_CLOSE, receiver as u64, 0, 0, 0, 0, 0) };
    field("CLOSE_OLD_RC=", close_rc);
    receiver = unsafe { syscall6(SYS_SOCKET, AF_NETLINK as u64, 3, NETLINK_KOBJECT_UEVENT as u64, 0, 0, 0) };
    field("SHORT_SOCKET=", receiver);
    let mut short_addr = SockAddrNl { family: AF_NETLINK, pad: 0, pid: 101, groups: 1 };
    let short_bind_rc = unsafe { syscall6(SYS_BIND, receiver as u64, &mut short_addr as *mut _ as u64, 12, 0, 0, 0) };
    field("SHORT_BIND_RC=", short_bind_rc);

    for _ in 0..512 {
        let _ = unsafe { syscall6(SYS_SENDTO, sender as u64, packet.as_ptr() as u64, 1024, MSG_DONTWAIT as u64, &mut kernel_destination as *mut _ as u64, 12) };
    }
    option_value = [0xau8; 4];
    option_len = 2;
    let short_rc = unsafe { syscall6(SYS_GETSOCKOPT, receiver as u64, SOL_SOCKET, SO_ERROR as u64, option_value.as_mut_ptr() as u64, &mut option_len as *mut _ as u64, 0) };
    field("SO_ERROR_SHORT_RC=", short_rc);
    field("SO_ERROR_SHORT_VALUE=", u32::from_le_bytes(option_value) as i64);
    field("SO_ERROR_SHORT_LEN=", option_len as i64);

    let close_short_rc = unsafe { syscall6(SYS_CLOSE, receiver as u64, 0, 0, 0, 0, 0) };
    field("CLOSE_SHORT_RC=", close_short_rc);
    receiver = unsafe { syscall6(SYS_SOCKET, AF_NETLINK as u64, 3, NETLINK_KOBJECT_UEVENT as u64, 0, 0, 0) };
    let mut fault_addr = SockAddrNl { family: AF_NETLINK, pad: 0, pid: 102, groups: 1 };
    let fault_bind_rc = unsafe { syscall6(SYS_BIND, receiver as u64, &mut fault_addr as *mut _ as u64, 12, 0, 0, 0) };
    field("FAULT_BIND_RC=", fault_bind_rc);
    for _ in 0..512 {
        let _ = unsafe { syscall6(SYS_SENDTO, sender as u64, packet.as_ptr() as u64, 1024, MSG_DONTWAIT as u64, &mut kernel_destination as *mut _ as u64, 12) };
    }
    option_len = 4;
    let bad_value_rc = unsafe { syscall6(SYS_GETSOCKOPT, receiver as u64, SOL_SOCKET, SO_ERROR as u64, 1, &mut option_len as *mut _ as u64, 0) };
    field("SO_ERROR_BAD_VALUE_RC=", bad_value_rc);
    field("SO_ERROR_BAD_VALUE_LEN=", option_len as i64);
    option_value = [0u8; 4];
    option_len = 4;
    let after_fault_rc = unsafe { syscall6(SYS_GETSOCKOPT, receiver as u64, SOL_SOCKET, SO_ERROR as u64, option_value.as_mut_ptr() as u64, &mut option_len as *mut _ as u64, 0) };
    field("SO_ERROR_AFTER_FAULT_RC=", after_fault_rc);
    field("SO_ERROR_AFTER_FAULT_VALUE=", i32::from_le_bytes(option_value) as i64);
    field("SO_ERROR_AFTER_FAULT_LEN=", option_len as i64);
    write_str("NETLINK-MISC:done\n");
    shutdown()
}

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! { shutdown() }
