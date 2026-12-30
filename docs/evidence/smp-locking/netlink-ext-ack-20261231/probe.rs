#![no_std]
#![no_main]

use core::arch::asm;

const AF_NETLINK: u64 = 16;
const NETLINK_KOBJECT_UEVENT: u64 = 15;
const SOL_NETLINK: u64 = 270;
const NETLINK_CAP_ACK: u64 = 10;
const NETLINK_EXT_ACK: u64 = 11;
const SYS_WRITE: u64 = 1;
const SYS_SOCKET: u64 = 41;
const SYS_SENDTO: u64 = 44;
const SYS_RECVFROM: u64 = 45;
const SYS_BIND: u64 = 49;
const SYS_SETSOCKOPT: u64 = 54;
const SYS_GETSOCKOPT: u64 = 55;
const SYS_IOPL: u64 = 172;
const SYS_REBOOT: u64 = 169;
const MSG_DONTWAIT: u64 = 0x40;
const NLM_F_REQUEST: u16 = 1;
const NLM_F_ACK: u16 = 4;
const NLM_F_CAPPED: u16 = 0x100;
const NLM_F_ACK_TLVS: u16 = 0x200;
const NLMSG_MIN_TYPE: u16 = 0x10;
const NLMSGERR_ATTR_MSG: u16 = 1;
const RESTART: u64 = 0x4321fedc;
const PAYLOAD: usize = 2024;
const REQUEST_LEN: usize = 16 + PAYLOAD;
const UNALIGNED_REQUEST_LEN: usize = 16 + 2025;
const EXT_MSG: &[u8] = b"uevent message too big\0";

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

fn read_u16(bytes: &[u8], offset: usize) -> u16 {
    u16::from_le_bytes([bytes[offset], bytes[offset + 1]])
}

fn read_u32(bytes: &[u8], offset: usize) -> u32 {
    u32::from_le_bytes([bytes[offset], bytes[offset + 1], bytes[offset + 2], bytes[offset + 3]])
}

fn read_i32(bytes: &[u8], offset: usize) -> i32 {
    i32::from_le_bytes([bytes[offset], bytes[offset + 1], bytes[offset + 2], bytes[offset + 3]])
}

unsafe fn set_option(fd: i64, option: u64, value: i32, len: i32) -> i64 {
    let bytes = value.to_le_bytes();
    unsafe { syscall6(SYS_SETSOCKOPT, fd as u64, SOL_NETLINK, option, bytes.as_ptr() as u64, len as u64, 0) }
}

unsafe fn get_option(fd: i64, option: u64, value: &mut [u8; 4], len: &mut i32) -> i64 {
    unsafe { syscall6(SYS_GETSOCKOPT, fd as u64, SOL_NETLINK, option, value.as_mut_ptr() as u64, len as *mut _ as u64, 0) }
}

fn option_get_field(name: &str, fd: i64, value: &mut [u8; 4], len: &mut i32) {
    let rc = unsafe { get_option(fd, NETLINK_EXT_ACK, value, len) };
    write_str(name);
    write_str("_RC=");
    print_i64(rc);
    write_str("\n");
    write_str(name);
    write_str("_VALUE=");
    print_i64(read_u32(value, 0) as i64);
    write_str("\n");
    write_str(name);
    write_str("_LEN=");
    print_i64(*len as i64);
    write_str("\n");
}

fn fill_request(packet: &mut [u8]) {
    let len = packet.len();
    packet[0..4].copy_from_slice(&(len as u32).to_le_bytes());
    packet[4..6].copy_from_slice(&NLMSG_MIN_TYPE.to_le_bytes());
    packet[6..8].copy_from_slice(&(NLM_F_REQUEST | NLM_F_ACK).to_le_bytes());
    packet[8..12].copy_from_slice(&0x1234u32.to_le_bytes());
    for byte in &mut packet[16..] {
        *byte = b'X';
    }
}

fn make_request() -> [u8; REQUEST_LEN] {
    let mut packet = [0u8; REQUEST_LEN];
    fill_request(&mut packet);
    packet
}

fn make_unaligned_request() -> [u8; UNALIGNED_REQUEST_LEN] {
    let mut packet = [0u8; UNALIGNED_REQUEST_LEN];
    fill_request(&mut packet);
    packet
}

fn send_error(fd: i64, request: &[u8]) -> i64 {
    let mut destination = SockAddrNl { family: AF_NETLINK as u16, pad: 0, pid: 0, groups: 0 };
    unsafe { syscall6(SYS_SENDTO, fd as u64, request.as_ptr() as u64, request.len() as u64, 0, &mut destination as *mut _ as u64, 12) }
}

fn receive_ack(fd: i64, request: &[u8], name: &str) {
    let mut buffer = [0u8; 4096];
    let rc = unsafe { syscall6(SYS_RECVFROM, fd as u64, buffer.as_mut_ptr() as u64, buffer.len() as u64, MSG_DONTWAIT, 0, 0) };
    write_str(name);
    write_str("_RC=");
    print_i64(rc);
    write_str("\n");
    if rc < 20 {
        return;
    }
    let len = rc as usize;
    let request_len = read_u32(request, 0) as usize;
    let flags = read_u16(&buffer, 6);
    let capped = flags & NLM_F_CAPPED != 0;
    field("ACK_LENGTH=", read_u32(&buffer, 0) as i64);
    field("ACK_FLAGS=", flags as i64);
    field("ACK_ERROR=", read_i32(&buffer, 16) as i64);
    field("ACK_SEQ=", read_u32(&buffer, 8) as i64);
    field("ACK_CAPPED=", capped as i64);
    field("ACK_TLVS=", (flags & NLM_F_ACK_TLVS != 0) as i64);
    field("ORIGINAL_PAYLOAD_LEN=", if capped { 0 } else { (request_len - 16) as i64 });
    if len >= 36 {
        let mut header_match = true;
        for i in 0..16 {
            header_match &= buffer[20 + i] == request[i];
        }
        field("ACK_HEADER_MATCH=", header_match as i64);
    }
    let tlv_offset = if capped { 36 } else { 20 + ((request_len + 3) & !3) };
    field("TLV_OFFSET=", tlv_offset as i64);
    let present = len >= tlv_offset + 4;
    field("TLV_PRESENT=", present as i64);
    if present {
        field("TLV_LEN=", read_u16(&buffer, tlv_offset) as i64);
        field("TLV_TYPE=", read_u16(&buffer, tlv_offset + 2) as i64);
        let mut string_match = len >= tlv_offset + 4 + EXT_MSG.len();
        if string_match {
            for i in 0..EXT_MSG.len() {
                string_match &= buffer[tlv_offset + 4 + i] == EXT_MSG[i];
            }
        }
        field("TLV_STRING_MATCH=", string_match as i64);
        field("TLV_TYPE_EXPECTED=", NLMSGERR_ATTR_MSG as i64);
        field("TLV_PAD=", if len > tlv_offset + 27 { buffer[tlv_offset + 27] as i64 } else { -1 });
    }
}

fn shutdown() -> ! {
    unsafe { syscall1(SYS_IOPL, 3); }
    unsafe { syscall6(SYS_REBOOT, 0xfee1dead, 0x28121969, RESTART, 0, 0, 0); }
    loop { unsafe { asm!("cli", "hlt", options(noreturn)); } }
}

#[no_mangle]
pub extern "C" fn _start() -> ! {
    write_str("NETLINK-EXT-ACK:start\n");
    let fd = unsafe { syscall6(SYS_SOCKET, AF_NETLINK, 3, NETLINK_KOBJECT_UEVENT, 0, 0, 0) };
    field("SOCKET=", fd);
    if fd < 0 { shutdown(); }
    let mut address = SockAddrNl { family: AF_NETLINK as u16, pad: 0, pid: 100, groups: 0 };
    field("BIND=", unsafe { syscall6(SYS_BIND, fd as u64, &mut address as *mut _ as u64, 12, 0, 0, 0) });

    let mut value = [0u8; 4];
    let mut len: i32 = 4;
    option_get_field("INITIAL", fd, &mut value, &mut len);
    field("SET_ONE=", unsafe { set_option(fd, NETLINK_EXT_ACK, 1, 4) });
    value = [0; 4]; len = 4;
    option_get_field("ENABLED", fd, &mut value, &mut len);
    field("SET_TWO=", unsafe { set_option(fd, NETLINK_EXT_ACK, 2, 4) });
    value = [0; 4]; len = 4;
    option_get_field("NONZERO", fd, &mut value, &mut len);
    field("SET_ZERO=", unsafe { set_option(fd, NETLINK_EXT_ACK, 0, 4) });
    value = [0; 4]; len = 4;
    option_get_field("CLEARED", fd, &mut value, &mut len);
    field("SET_NEGATIVE=", unsafe { set_option(fd, NETLINK_EXT_ACK, -1, 4) });
    value = [0; 4]; len = 4;
    option_get_field("NEGATIVE", fd, &mut value, &mut len);
    field("SET_SHORT=", unsafe { set_option(fd, NETLINK_EXT_ACK, 0, 3) });
    value = [0; 4]; len = 3;
    option_get_field("SHORT_GET", fd, &mut value, &mut len);
    len = 4;
    let rc = unsafe { syscall6(SYS_GETSOCKOPT, fd as u64, SOL_NETLINK, NETLINK_EXT_ACK, 1, &mut len as *mut _ as u64, 0) };
    field("BAD_GET_PTR=", rc);
    field("BAD_GET_PTR_LEN=", len as i64);
    len = -1;
    let rc = unsafe { get_option(fd, NETLINK_EXT_ACK, &mut value, &mut len) };
    field("NEGATIVE_LEN=", rc);
    field("NEGATIVE_LEN_VALUE=", len as i64);

    let request = make_request();
    field("SET_EXT_ERROR=", unsafe { set_option(fd, NETLINK_EXT_ACK, 1, 4) });
    field("SEND_EXT_ONLY=", send_error(fd, &request));
    receive_ack(fd, &request, "EXT_ONLY_ACK");

    field("SET_BOTH_CAP=", unsafe { set_option(fd, NETLINK_CAP_ACK, 1, 4) });
    field("SEND_BOTH=", send_error(fd, &request));
    receive_ack(fd, &request, "BOTH_ACK");

    field("CLEAR_EXT_ERROR=", unsafe { set_option(fd, NETLINK_EXT_ACK, 0, 4) });
    field("SEND_CAP_ONLY=", send_error(fd, &request));
    receive_ack(fd, &request, "CAP_ONLY_ACK");

    field("CLEAR_BOTH_CAP=", unsafe { set_option(fd, NETLINK_CAP_ACK, 0, 4) });
    field("SET_EXT_UNALIGNED=", unsafe { set_option(fd, NETLINK_EXT_ACK, 1, 4) });
    let unaligned = make_unaligned_request();
    field("SEND_UNALIGNED=", send_error(fd, &unaligned));
    receive_ack(fd, &unaligned, "UNALIGNED_ACK");

    write_str("NETLINK-EXT-ACK:done\n");
    shutdown()
}

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! { shutdown() }
