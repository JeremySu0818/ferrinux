#![no_std]
#![no_main]

use core::arch::asm;

const AF_NETLINK: u16 = 16;
const NETLINK_KOBJECT_UEVENT: u32 = 15;
const SYS_WRITE: u64 = 1;
const SYS_SOCKET: u64 = 41;
const SYS_CONNECT: u64 = 42;
const SYS_BIND: u64 = 49;
const SYS_GETSOCKNAME: u64 = 51;
const SYS_GETPEERNAME: u64 = 52;
const SYS_REBOOT: u64 = 169;
const SYS_IOPL: u64 = 172;
const RESTART: u64 = 0x4321fedc;

#[repr(C)]
struct SockAddrNl {
    family: u16,
    pad: u16,
    pid: u32,
    groups: u32,
}

#[inline(never)]
unsafe fn syscall6(nr: u64, a1: u64, a2: u64, a3: u64, a4: u64, a5: u64, a6: u64) -> i64 {
    let ret: i64;
    asm!("syscall", inlateout("rax") nr as i64 => ret, in("rdi") a1, in("rsi") a2, in("rdx") a3, inlateout("rcx") a4 => _, in("r8") a5, in("r9") a6, lateout("r11") _, options(nostack));
    ret
}

fn write_bytes(bytes: &[u8]) {
    let mut off = 0;
    while off < bytes.len() {
        let n = unsafe { syscall6(SYS_WRITE, 1, bytes.as_ptr().add(off) as u64, (bytes.len() - off) as u64, 0, 0, 0) };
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
fn print_field(name: &str, value: i64) {
    write_str(name);
    print_i64(value);
    write_str("\n");
}
fn shutdown() -> ! {
    unsafe { syscall6(SYS_IOPL, 3, 0, 0, 0, 0, 0); }
    unsafe { syscall6(SYS_REBOOT, 0xfee1dead, 0x28121969, RESTART, 0, 0, 0); }
    loop { unsafe { asm!("cli", "hlt", options(noreturn)); } }
}
fn getname(nr: u64, fd: i64, out: *mut u8, len: &mut i32) -> i64 {
    unsafe { syscall6(nr, fd as u64, out as u64, len as *mut i32 as u64, 0, 0, 0) }
}
fn show(name: &str, rc: i64, out: &SockAddrNl, len: i32) {
    print_field(name, rc);
    let mut full = [0u8; 64];
    let mut n = 0;
    for byte in name.bytes() {
        full[n] = byte;
        n += 1;
    }
    full[n] = b'_'; n += 1;
    full[n] = b'F'; n += 1;
    full[n] = b'A'; n += 1;
    full[n] = b'M'; n += 1;
    full[n] = b'I'; n += 1;
    full[n] = b'L'; n += 1;
    full[n] = b'Y'; n += 1;
    full[n] = b'='; n += 1;
    write_bytes(&full[..n]);
    print_i64(out.family as i64);
    write_str(" PID=");
    print_i64(out.pid as i64);
    write_str(" GROUPS=");
    print_i64(out.groups as i64);
    write_str(" LEN=");
    print_i64(len as i64);
    write_str("\n");
}

#[no_mangle]
pub extern "C" fn _start() -> ! {
    write_str("GETNAME-PROBE:start\n");
    let fd = unsafe { syscall6(SYS_SOCKET, AF_NETLINK as u64, 3, NETLINK_KOBJECT_UEVENT as u64, 0, 0, 0) };
    print_field("SOCKET", fd);
    if fd < 0 { shutdown(); }
    let mut local = SockAddrNl { family: AF_NETLINK, pad: 0, pid: 100, groups: 1 };
    let rc = unsafe { syscall6(SYS_BIND, fd as u64, &mut local as *mut _ as u64, 12, 0, 0, 0) };
    print_field("BIND", rc);

    let mut out = SockAddrNl { family: 0, pad: 0, pid: 0, groups: 0 };
    let mut len = 12i32;
    let rc = getname(SYS_GETSOCKNAME, fd, &mut out as *mut _ as *mut u8, &mut len);
    show("LOCAL", rc, &out, len);

    out = SockAddrNl { family: 0, pad: 0, pid: 0, groups: 0 };
    len = 12;
    let rc = getname(SYS_GETPEERNAME, fd, &mut out as *mut _ as *mut u8, &mut len);
    show("PEER_UNCONNECTED", rc, &out, len);

    let mut destination = SockAddrNl { family: AF_NETLINK, pad: 0, pid: 200, groups: 2 };
    let rc = unsafe { syscall6(SYS_CONNECT, fd as u64, &mut destination as *mut _ as u64, 12, 0, 0, 0) };
    print_field("CONNECT", rc);
    out = SockAddrNl { family: 0, pad: 0, pid: 0, groups: 0 };
    len = 12;
    let rc = getname(SYS_GETPEERNAME, fd, &mut out as *mut _ as *mut u8, &mut len);
    show("PEER_CONNECTED", rc, &out, len);

    let mut short = [0xaau8; 12];
    len = 4;
    let rc = getname(SYS_GETSOCKNAME, fd, short.as_mut_ptr(), &mut len);
    print_field("SHORT_RC", rc);
    print_field("SHORT_LEN", len as i64);
    print_field("SHORT_FAMILY", short[0] as i64);
    print_field("SHORT_PAD", short[1] as i64);
    print_field("SHORT_BYTE4", short[4] as i64);
    print_field("SHORT_BYTE11", short[11] as i64);

    len = -1;
    let rc = getname(SYS_GETSOCKNAME, fd, short.as_mut_ptr(), &mut len);
    print_field("NEGATIVE_RC", rc);
    print_field("NEGATIVE_LEN", len as i64);

    len = 0;
    let rc = getname(SYS_GETSOCKNAME, fd, core::ptr::null_mut(), &mut len);
    print_field("ZERO_RC", rc);
    print_field("ZERO_LEN", len as i64);

    len = 12;
    let rc = getname(SYS_GETSOCKNAME, 999, short.as_mut_ptr(), &mut len);
    print_field("BAD_FD_RC", rc);
    write_str("GETNAME-PROBE:done\n");
    shutdown()
}

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! { shutdown() }
