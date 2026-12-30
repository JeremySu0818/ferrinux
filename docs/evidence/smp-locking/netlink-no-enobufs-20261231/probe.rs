#![no_std]
#![no_main]

use core::arch::asm;

const AF_NETLINK: u64 = 16;
const NETLINK_KOBJECT_UEVENT: u64 = 15;
const SOL_SOCKET: u64 = 1;
const SOL_NETLINK: u64 = 270;
const SO_ERROR: u64 = 4;
const NETLINK_NO_ENOBUFS: u64 = 5;
const SYS_WRITE: u64 = 1;
const SYS_CLOSE: u64 = 3;
const SYS_SOCKET: u64 = 41;
const SYS_SENDTO: u64 = 44;
const SYS_RECVFROM: u64 = 45;
const SYS_BIND: u64 = 49;
const SYS_SETSOCKOPT: u64 = 54;
const SYS_GETSOCKOPT: u64 = 55;
const SYS_REBOOT: u64 = 169;
const SYS_IOPL: u64 = 172;
const MSG_DONTWAIT: u64 = 0x40;
const NLM_F_REQUEST: u16 = 1;
const NLMSG_MIN_TYPE: u16 = 0x10;
const RESTART: u64 = 0x4321fedc;
const PACKET_LEN: usize = 1024;
const FLOOD: usize = 512;
const DRAIN_LIMIT: usize = 4096;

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

fn read_u32(bytes: &[u8; 4]) -> u32 {
    u32::from_le_bytes(*bytes)
}

fn set_netlink(fd: i64, option: u64, value: i32, len: i32) -> i64 {
    let bytes = (value as u32).to_le_bytes();
    unsafe { syscall6(SYS_SETSOCKOPT, fd as u64, SOL_NETLINK, option, bytes.as_ptr() as u64, len as u64, 0) }
}

fn get_netlink(fd: i64, option: u64, value: &mut [u8; 4], len: &mut i32) -> i64 {
    unsafe { syscall6(SYS_GETSOCKOPT, fd as u64, SOL_NETLINK, option, value.as_mut_ptr() as u64, len as *mut _ as u64, 0) }
}

fn show_netlink(name: &str, fd: i64, option: u64) {
    let mut value = [0u8; 4];
    let mut len = 4;
    let rc = get_netlink(fd, option, &mut value, &mut len);
    field(name, rc);
    write_str(name);
    write_str("_VALUE=");
    print_i64(read_u32(&value) as i64);
    write_str("\n");
    write_str(name);
    write_str("_LEN=");
    print_i64(len as i64);
    write_str("\n");
}

fn show_error(name: &str, fd: i64) {
    let mut value = [0u8; 4];
    let mut len = 4;
    let rc = unsafe { syscall6(SYS_GETSOCKOPT, fd as u64, SOL_SOCKET, SO_ERROR, value.as_mut_ptr() as u64, &mut len as *mut i32 as u64, 0) };
    field(name, rc);
    write_str(name);
    write_str("_VALUE=");
    print_i64(i32::from_le_bytes(value) as i64);
    write_str("\n");
    write_str(name);
    write_str("_LEN=");
    print_i64(len as i64);
    write_str("\n");
}

fn bind(fd: i64, pid: u32, groups: u32) -> i64 {
    let mut address = SockAddrNl { family: AF_NETLINK as u16, pad: 0, pid, groups };
    unsafe { syscall6(SYS_BIND, fd as u64, &mut address as *mut _ as u64, 12, 0, 0, 0) }
}

fn make_packet() -> [u8; PACKET_LEN] {
    let mut packet = [0u8; PACKET_LEN];
    packet[0..4].copy_from_slice(&(PACKET_LEN as u32).to_le_bytes());
    packet[4..6].copy_from_slice(&NLMSG_MIN_TYPE.to_le_bytes());
    packet[6..8].copy_from_slice(&NLM_F_REQUEST.to_le_bytes());
    packet[8..12].copy_from_slice(&0x1234u32.to_le_bytes());
    for byte in &mut packet[16..] { *byte = b'X'; }
    packet
}

fn flood(sender: i64, packet: &[u8; PACKET_LEN]) {
    let mut destination = SockAddrNl { family: AF_NETLINK as u16, pad: 0, pid: 0, groups: 0 };
    for _ in 0..FLOOD {
        let _ = unsafe { syscall6(SYS_SENDTO, sender as u64, packet.as_ptr() as u64, PACKET_LEN as u64, MSG_DONTWAIT, &mut destination as *mut _ as u64, 12) };
    }
}

fn receive(fd: i64, buffer: &mut [u8; PACKET_LEN]) -> i64 {
    unsafe { syscall6(SYS_RECVFROM, fd as u64, buffer.as_mut_ptr() as u64, PACKET_LEN as u64, MSG_DONTWAIT, 0, 0) }
}

fn show_receive(name: &str, fd: i64, buffer: &mut [u8; PACKET_LEN]) {
    let rc = receive(fd, buffer);
    write_str(name);
    write_str("_POSITIVE=");
    print_i64(if rc >= 0 { 1 } else { 0 });
    write_str("\n");
    write_str(name);
    write_str("_ERROR=");
    print_i64(if rc >= 0 { 0 } else { rc });
    write_str("\n");
}

fn drain(fd: i64, buffer: &mut [u8; PACKET_LEN]) {
    for _ in 0..DRAIN_LIMIT {
        if receive(fd, buffer) < 0 { break; }
    }
}

fn close(fd: i64) -> i64 {
    unsafe { syscall3(SYS_CLOSE, fd as u64, 0, 0) }
}

fn shutdown() -> ! {
    unsafe { syscall1(SYS_IOPL, 3); }
    unsafe { syscall6(SYS_REBOOT, 0xfee1dead, 0x28121969, RESTART, 0, 0, 0); }
    loop { unsafe { asm!("cli", "hlt", options(noreturn)); } }
}

#[no_mangle]
pub extern "C" fn _start() -> ! {
    write_str("NETLINK-NO-ENOBUFS:start\n");
    let sender = unsafe { syscall6(SYS_SOCKET, AF_NETLINK, 3, NETLINK_KOBJECT_UEVENT, 0, 0, 0) };
    field("SENDER_SOCKET", sender);
    if sender < 0 { shutdown(); }
    field("SENDER_BIND", bind(sender, 200, 0));
    let packet = make_packet();
    let mut buffer = [0u8; PACKET_LEN];

    let receiver = unsafe { syscall6(SYS_SOCKET, AF_NETLINK, 3, NETLINK_KOBJECT_UEVENT, 0, 0, 0) };
    field("RECEIVER_SOCKET", receiver);
    if receiver < 0 { shutdown(); }
    field("RECEIVER_BIND", bind(receiver, 100, 1));

    show_netlink("OPTION_INITIAL", receiver, NETLINK_NO_ENOBUFS);
    field("SET_ONE", set_netlink(receiver, NETLINK_NO_ENOBUFS, 1, 4));
    show_netlink("ENABLED", receiver, NETLINK_NO_ENOBUFS);
    field("SET_TWO", set_netlink(receiver, NETLINK_NO_ENOBUFS, 2, 4));
    show_netlink("NONZERO", receiver, NETLINK_NO_ENOBUFS);
    field("SET_ZERO", set_netlink(receiver, NETLINK_NO_ENOBUFS, 0, 4));
    show_netlink("CLEARED", receiver, NETLINK_NO_ENOBUFS);
    field("SET_NEGATIVE", set_netlink(receiver, NETLINK_NO_ENOBUFS, -1, 4));
    show_netlink("NEGATIVE", receiver, NETLINK_NO_ENOBUFS);
    field("SET_SHORT", set_netlink(receiver, NETLINK_NO_ENOBUFS, 0, 3));
    show_netlink("SHORT_SET_RESULT", receiver, NETLINK_NO_ENOBUFS);
    let mut short_value = [0xaau8; 4];
    let mut short_len = 3;
    let short_rc = get_netlink(receiver, NETLINK_NO_ENOBUFS, &mut short_value, &mut short_len);
    field("SHORT_GET_RC", short_rc);
    field("SHORT_GET_VALUE", read_u32(&short_value) as i64);
    field("SHORT_GET_LEN", short_len as i64);
    let mut bad_len = 4;
    let bad_rc = unsafe { syscall6(SYS_GETSOCKOPT, receiver as u64, SOL_NETLINK, NETLINK_NO_ENOBUFS, 1, &mut bad_len as *mut _ as u64, 0) };
    field("BAD_GET_PTR", bad_rc);
    field("BAD_GET_PTR_LEN", bad_len as i64);
    let mut negative_len = -1;
    let negative_rc = get_netlink(receiver, NETLINK_NO_ENOBUFS, &mut short_value, &mut negative_len);
    field("NEGATIVE_LEN", negative_rc);
    field("NEGATIVE_LEN_VALUE", negative_len as i64);

    field("ENABLE_FOR_SUPPRESSED", set_netlink(receiver, NETLINK_NO_ENOBUFS, 1, 4));
    flood(sender, &packet);
    show_receive("SUPPRESSED_RECV_FIRST", receiver, &mut buffer);
    show_error("SUPPRESSED_ERROR_AFTER_RECV", receiver);
    flood(sender, &packet);
    show_error("SUPPRESSED_ERROR_SECOND", receiver);
    drain(receiver, &mut buffer);
    field("SUPPRESSED_CLOSE", close(receiver));

    let receiver = unsafe { syscall6(SYS_SOCKET, AF_NETLINK, 3, NETLINK_KOBJECT_UEVENT, 0, 0, 0) };
    field("CONGESTED_SOCKET", receiver);
    if receiver < 0 { shutdown(); }
    field("CONGESTED_BIND", bind(receiver, 101, 1));
    flood(sender, &packet);
    show_error("CONGESTED_FIRST", receiver);
    show_error("CONGESTED_CLEAR", receiver);
    flood(sender, &packet);
    show_error("CONGESTED_REPEAT", receiver);
    drain(receiver, &mut buffer);
    show_receive("EMPTY_RECEIVE", receiver, &mut buffer);
    flood(sender, &packet);
    show_error("CONGESTED_REARMED", receiver);
    field("CONGESTED_CLOSE", close(receiver));

    let receiver = unsafe { syscall6(SYS_SOCKET, AF_NETLINK, 3, NETLINK_KOBJECT_UEVENT, 0, 0, 0) };
    field("TRANSITION_SOCKET", receiver);
    if receiver < 0 { shutdown(); }
    field("TRANSITION_BIND", bind(receiver, 102, 1));
    flood(sender, &packet);
    show_error("TRANSITION_FIRST", receiver);
    show_error("TRANSITION_CLEAR", receiver);
    field("TRANSITION_ENABLE", set_netlink(receiver, NETLINK_NO_ENOBUFS, 1, 4));
    flood(sender, &packet);
    show_error("TRANSITION_ENABLED", receiver);
    field("TRANSITION_DISABLE", set_netlink(receiver, NETLINK_NO_ENOBUFS, 0, 4));
    flood(sender, &packet);
    show_error("TRANSITION_DISABLED", receiver);
    field("TRANSITION_CLOSE", close(receiver));
    field("SENDER_CLOSE", close(sender));
    write_str("NETLINK-NO-ENOBUFS:done\n");
    shutdown()
}

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! { shutdown() }
