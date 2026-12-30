#![no_std]
#![no_main]

use core::arch::asm;

const AF_NETLINK: u16 = 16;
const NETLINK_KOBJECT_UEVENT: u32 = 15;
const SYS_WRITE: u64 = 1;
const SYS_SOCKET: u64 = 41;
const SYS_SENDTO: u64 = 44;
const SYS_RECVFROM: u64 = 45;
const SYS_BIND: u64 = 49;
const SYS_REBOOT: u64 = 169;
const SYS_IOPL: u64 = 172;
const MSG_DONTWAIT: i32 = 0x40;
const RESTART: u64 = 0x4321fedc;
const LEN: usize = 4096;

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

fn shutdown() -> ! {
    unsafe { syscall1(SYS_IOPL, 3); }
    unsafe { syscall6(SYS_REBOOT, 0xfee1dead, 0x28121969, RESTART, 0, 0, 0); }
    loop { unsafe { asm!("cli", "hlt", options(noreturn)); } }
}

#[no_mangle]
pub extern "C" fn _start() -> ! {
    write_str("NETLINK-LARGE:start\n");
    let receiver = unsafe { syscall6(SYS_SOCKET, AF_NETLINK as u64, 3, NETLINK_KOBJECT_UEVENT as u64, 0, 0, 0) };
    let sender = unsafe { syscall6(SYS_SOCKET, AF_NETLINK as u64, 3, NETLINK_KOBJECT_UEVENT as u64, 0, 0, 0) };
    field("RECEIVER_SOCKET=", receiver);
    field("SENDER_SOCKET=", sender);
    if receiver < 0 || sender < 0 { shutdown(); }

    let mut receiver_addr = SockAddrNl { family: AF_NETLINK, pad: 0, pid: 100, groups: 0 };
    let mut sender_addr = SockAddrNl { family: AF_NETLINK, pad: 0, pid: 200, groups: 0 };
    field("RECEIVER_BIND=", unsafe { syscall6(SYS_BIND, receiver as u64, &mut receiver_addr as *mut _ as u64, 12, 0, 0, 0) });
    field("SENDER_BIND=", unsafe { syscall6(SYS_BIND, sender as u64, &mut sender_addr as *mut _ as u64, 12, 0, 0, 0) });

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
    write_str("NETLINK-LARGE:done\n");
    shutdown()
}

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! { shutdown() }
