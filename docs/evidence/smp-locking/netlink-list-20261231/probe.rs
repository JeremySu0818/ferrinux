#![no_std]
#![no_main]

use core::arch::asm;

const AF_NETLINK: u64 = 16;
const NETLINK_KOBJECT_UEVENT: u64 = 15;
const SOL_NETLINK: u64 = 270;
const NETLINK_ADD_MEMBERSHIP: u64 = 1;
const NETLINK_DROP_MEMBERSHIP: u64 = 2;
const NETLINK_LIST_MEMBERSHIPS: u64 = 9;
const SYS_WRITE: u64 = 1;
const SYS_SOCKET: u64 = 41;
const SYS_SETSOCKOPT: u64 = 54;
const SYS_GETSOCKOPT: u64 = 55;
const SYS_BIND: u64 = 49;
const SYS_IOPL: u64 = 172;
const SYS_REBOOT: u64 = 169;
const RESTART: u64 = 0x4321fedc;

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
unsafe fn syscall6(nr: u64, a1: u64, a2: u64, a3: u64, a4: u64, a5: u64, a6: u64) -> i64 {
    let ret: i64;
    asm!("syscall", inlateout("rax") nr as i64 => ret, in("rdi") a1, in("rsi") a2, in("rdx") a3, in("r10") a4, in("r8") a5, in("r9") a6, lateout("rcx") _, lateout("r11") _, options(nostack));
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

fn field(name: &str, value: i64) {
    write_str(name);
    print_i64(value);
    write_str("\n");
}

unsafe fn set_group(fd: i64, option: u64, group: u32) -> i64 {
    unsafe { syscall6(SYS_SETSOCKOPT, fd as u64, SOL_NETLINK, option, &group as *const _ as u64, 4, 0) }
}

unsafe fn list(fd: i64, value: *mut u8, len: *mut i32) -> i64 {
    unsafe { syscall6(SYS_GETSOCKOPT, fd as u64, SOL_NETLINK, NETLINK_LIST_MEMBERSHIPS, value as u64, len as u64, 0) }
}

fn list_field(name: &str, fd: i64, value: &mut [u8; 4], len: &mut i32) {
    let rc = unsafe { list(fd, value.as_mut_ptr(), len) };
    write_str(name);
    write_str("_RC=");
    print_i64(rc);
    write_str("\n");
    write_str(name);
    write_str("_VALUE=");
    print_i64(u32::from_le_bytes(*value) as i64);
    write_str("\n");
    write_str(name);
    write_str("_LEN=");
    print_i64(*len as i64);
    write_str("\n");
}

fn shutdown() -> ! {
    unsafe { syscall1(SYS_IOPL, 3); }
    unsafe { syscall6(SYS_REBOOT, 0xfee1dead, 0x28121969, RESTART, 0, 0, 0); }
    loop { unsafe { asm!("cli", "hlt", options(noreturn)); } }
}

#[no_mangle]
pub extern "C" fn _start() -> ! {
    write_str("NETLINK-LIST:start\n");
    let fd = unsafe { syscall6(SYS_SOCKET, AF_NETLINK, 3, NETLINK_KOBJECT_UEVENT, 0, 0, 0) };
    field("SOCKET=", fd);
    if fd < 0 { shutdown(); }

    let mut value = [0xaau8; 4];
    let mut len: i32 = 4;
    list_field("INITIAL", fd, &mut value, &mut len);

    let mut zero_addr = SockAddrNl { family: AF_NETLINK as u16, pad: 0, pid: 100, groups: 0 };
    field("BIND_ZERO=", unsafe { syscall6(SYS_BIND, fd as u64, &mut zero_addr as *mut _ as u64, 12, 0, 0, 0) });
    value = [0; 4];
    len = 4;
    list_field("ZERO_GROUP_BIND", fd, &mut value, &mut len);

    field("INVALID0=", unsafe { set_group(fd, NETLINK_ADD_MEMBERSHIP, 0) });
    value = [0; 4];
    len = 4;
    list_field("AFTER_INVALID0", fd, &mut value, &mut len);
    field("INVALID33=", unsafe { set_group(fd, NETLINK_ADD_MEMBERSHIP, 33) });
    value = [0; 4];
    len = 4;
    list_field("AFTER_INVALID33", fd, &mut value, &mut len);

    field("ADD1=", unsafe { set_group(fd, NETLINK_ADD_MEMBERSHIP, 1) });
    field("ADD3=", unsafe { set_group(fd, NETLINK_ADD_MEMBERSHIP, 3) });
    value = [0; 4];
    len = 4;
    list_field("GROUPS13", fd, &mut value, &mut len);

    field("DROP1=", unsafe { set_group(fd, NETLINK_DROP_MEMBERSHIP, 1) });
    value = [0; 4];
    len = 4;
    list_field("GROUP3", fd, &mut value, &mut len);

    field("ADD32=", unsafe { set_group(fd, NETLINK_ADD_MEMBERSHIP, 32) });
    value = [0; 4];
    len = 4;
    list_field("HIGHBIT", fd, &mut value, &mut len);

    value = [0xaau8; 4];
    len = 3;
    list_field("SHORT3", fd, &mut value, &mut len);
    value = [0xaau8; 4];
    len = 0;
    list_field("ZERO", fd, &mut value, &mut len);
    value = [0xaau8; 4];
    len = 2;
    let rc = unsafe { list(fd, 1 as *mut u8, &mut len) };
    field("SHORT2_BAD_PTR_RC=", rc);
    field("SHORT2_BAD_PTR_LEN=", len as i64);

    value = [0; 4];
    len = 4;
    let rc = unsafe { list(fd, 1 as *mut u8, &mut len) };
    field("BAD_PTR_RC=", rc);
    field("BAD_PTR_VALUE=", u32::from_le_bytes(value) as i64);
    field("BAD_PTR_LEN=", len as i64);

    len = -1;
    let rc = unsafe { list(fd, value.as_mut_ptr(), &mut len) };
    field("NEGATIVE_LEN_RC=", rc);
    field("NEGATIVE_LEN_VALUE=", len as i64);
    let rc = unsafe { syscall6(SYS_GETSOCKOPT, fd as u64, SOL_NETLINK, NETLINK_LIST_MEMBERSHIPS, value.as_mut_ptr() as u64, 1, 0) };
    field("BAD_LEN_PTR_RC=", rc);

    let mut addr = SockAddrNl { family: AF_NETLINK as u16, pad: 0, pid: 100, groups: 0x8000_0004 };
    field("BIND=", unsafe { syscall6(SYS_BIND, fd as u64, &mut addr as *mut _ as u64, 12, 0, 0, 0) });
    value = [0; 4];
    len = 4;
    list_field("BOUND", fd, &mut value, &mut len);

    write_str("NETLINK-LIST:done\n");
    shutdown()
}

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! { shutdown() }
