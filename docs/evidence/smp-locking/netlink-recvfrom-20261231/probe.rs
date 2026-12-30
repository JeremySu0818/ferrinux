#![no_std]
#![no_main]

use core::arch::asm;

const AF_NETLINK: u16 = 16;
const NETLINK_KOBJECT_UEVENT: u32 = 15;
const SYS_WRITE: u64 = 1;
const SYS_CLOSE: u64 = 3;
const SYS_SOCKET: u64 = 41;
const SYS_CONNECT: u64 = 42;
const SYS_SENDTO: u64 = 44;
const SYS_RECVFROM: u64 = 45;
const SYS_SENDMSG: u64 = 46;
const SYS_RECVMSG: u64 = 47;
const SYS_BIND: u64 = 49;
const SYS_REBOOT: u64 = 169;
const SYS_IOPL: u64 = 172;
const MSG_DONTWAIT: i32 = 0x40;
const MSG_TRUNC: i32 = 0x20;
const RESTART: u64 = 0x4321fedc;

#[repr(C)]
struct SockAddrNl {
    family: u16,
    pad: u16,
    pid: u32,
    groups: u32,
}

#[repr(C)]
struct NlMsgHdr {
    len: u32,
    kind: u16,
    flags: u16,
    seq: u32,
    pid: u32,
}

#[repr(C)]
struct Iovec {
    base: *mut u8,
    len: usize,
}

#[repr(C)]
struct MsgHdr {
    name: *mut u8,
    namelen: u32,
    iov: *mut Iovec,
    iovlen: usize,
    control: *mut u8,
    controllen: usize,
    flags: i32,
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

unsafe fn sendto(fd: u64, buff: *const u8, len: usize, flags: u64, addr: *const u8, addr_len: i32) -> i64 {
    syscall6(SYS_SENDTO, fd, buff as u64, len as u64, flags, addr as u64, addr_len as i64 as u64)
}

unsafe fn recvfrom(fd: u64, buff: *mut u8, len: usize, flags: u64, addr: *mut u8, addr_len: *mut i32) -> i64 {
    syscall6(SYS_RECVFROM, fd, buff as u64, len as u64, flags, addr as u64, addr_len as u64)
}

fn queue_and_recv(
    sender: u64,
    receiver: u64,
    message: *mut MsgHdr,
    buff: *mut u8,
    capacity: usize,
    flags: u64,
    addr: *mut u8,
    addr_len: *mut i32,
) -> (i64, i64) {
    let queued = unsafe { syscall6(SYS_SENDMSG, sender, message as u64, 0, 0, 0, 0) };
    let received = if queued == 49 {
        unsafe { recvfrom(receiver, buff, capacity, flags, addr, addr_len) }
    } else {
        queued
    };
    (queued, received)
}

fn print_field(name: &str, value: i64) {
    write_str(name);
    print_i64(value);
    write_str("\n");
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

fn shutdown() -> ! {
    unsafe { syscall1(SYS_IOPL, 3); }
    unsafe { syscall6(SYS_REBOOT, 0xfee1dead, 0x28121969, RESTART, 0, 0, 0); }
    loop { unsafe { asm!("cli", "hlt", options(noreturn)); } }
}

#[no_mangle]
pub extern "C" fn _start() -> ! {
    write_str("NETLINK-PROBE:start\n");
    let fd = unsafe { syscall6(SYS_SOCKET, AF_NETLINK as u64, 3, NETLINK_KOBJECT_UEVENT as u64, 0, 0, 0) };
    write_str("SOCKET=");
    print_i64(fd);
    write_str("\n");
    if fd < 0 {
        write_str("NETLINK-PROBE:unsupported\n");
        shutdown();
    }

    let mut local = SockAddrNl { family: AF_NETLINK, pad: 0, pid: 100, groups: 1 };
    let rc = unsafe { syscall6(SYS_BIND, fd as u64, &mut local as *mut _ as u64, core::mem::size_of::<SockAddrNl>() as u64, 0, 0, 0) };
    write_str("BIND=");
    print_i64(rc);
    write_str("\n");

    let payload = b"probe@devices/test\0ACTION=change\0";
    let mut packet = [0u8; 128];
    let header = NlMsgHdr { len: (16 + payload.len()) as u32, kind: 0x10, flags: 1, seq: 0x1234, pid: 0 };
    let header_bytes = unsafe { core::slice::from_raw_parts(&header as *const _ as *const u8, core::mem::size_of::<NlMsgHdr>()) };
    packet[..header_bytes.len()].copy_from_slice(header_bytes);
    packet[16..16 + payload.len()].copy_from_slice(payload);
    let packet_len = 16 + payload.len();

    let mut destination = SockAddrNl { family: AF_NETLINK, pad: 0, pid: 0, groups: 0 };
    let mut iovs = [
        Iovec { base: packet.as_mut_ptr(), len: 7 },
        Iovec { base: unsafe { packet.as_mut_ptr().add(7) }, len: packet_len - 7 },
    ];
    let mut message = MsgHdr {
        name: &mut destination as *mut _ as *mut u8,
        namelen: core::mem::size_of::<SockAddrNl>() as u32,
        iov: iovs.as_mut_ptr(),
        iovlen: 2,
        control: core::ptr::null_mut(),
        controllen: 0,
        flags: 0,
    };
    let rc = unsafe { syscall6(SYS_SENDMSG, fd as u64, &mut message as *mut _ as u64, 0, 0, 0, 0) };
    write_str("SEND=");
    print_i64(rc);
    write_str("\n");

    let mut received = [0u8; 512];
    let mut source = SockAddrNl { family: 0, pad: 0, pid: 0, groups: 0 };
    let mut inputs = [
        Iovec { base: received.as_mut_ptr(), len: 7 },
        Iovec { base: unsafe { received.as_mut_ptr().add(7) }, len: received.len() - 7 },
    ];
    let mut incoming = MsgHdr {
        name: &mut source as *mut _ as *mut u8,
        namelen: core::mem::size_of::<SockAddrNl>() as u32,
        iov: inputs.as_mut_ptr(),
        iovlen: 2,
        control: core::ptr::null_mut(),
        controllen: 0,
        flags: 0,
    };
    let rc = unsafe { syscall6(SYS_RECVMSG, fd as u64, &mut incoming as *mut _ as u64, MSG_DONTWAIT as u64, 0, 0, 0) };
    write_str("RECV=");
    print_i64(rc);
    write_str("\n");
    if rc > 0 {
        write_str("SOURCE_FAMILY=");
        print_i64(source.family as i64);
        write_str(" SOURCE_PID=");
        print_i64(source.pid as i64);
        write_str(" SOURCE_GROUPS=");
        print_i64(source.groups as i64);
        write_str("\nRECV_DATA_BEGIN\n");
        write_bytes(&received[..rc as usize]);
        write_str("\nRECV_DATA_END\n");
    }
    let rc2 = unsafe { syscall6(SYS_SENDMSG, fd as u64, &mut message as *mut _ as u64, 0, 0, 0, 0) };
    write_str("SEND2=");
    print_i64(rc2);
    write_str("\n");
    let rc3 = unsafe { syscall6(SYS_RECVMSG, fd as u64, &mut incoming as *mut _ as u64, MSG_DONTWAIT as u64, 0, 0, 0) };
    write_str("RECV2=");
    print_i64(rc3);
    write_str("\n");
    if rc3 > 0 {
        write_str("RECV2_DATA_BEGIN\n");
        write_bytes(&received[..rc3 as usize]);
        write_str("\nRECV2_DATA_END\n");
    }
    let fd2 = unsafe { syscall6(SYS_SOCKET, AF_NETLINK as u64, 3, NETLINK_KOBJECT_UEVENT as u64, 0, 0, 0) };
    write_str("SOCKET2=");
    print_i64(fd2);
    write_str("\n");
    let mut local2 = SockAddrNl { family: AF_NETLINK, pad: 0, pid: 200, groups: 0 };
    let rc_bind2 = unsafe { syscall6(SYS_BIND, fd2 as u64, &mut local2 as *mut _ as u64, core::mem::size_of::<SockAddrNl>() as u64, 0, 0, 0) };
    write_str("BIND2=");
    print_i64(rc_bind2);
    write_str("\n");

    let fd3 = unsafe { syscall6(SYS_SOCKET, AF_NETLINK as u64, 3, NETLINK_KOBJECT_UEVENT as u64, 0, 0, 0) };
    let mut local3 = SockAddrNl { family: AF_NETLINK, pad: 0, pid: 0, groups: 0 };
    let rc_autobind_first = unsafe { syscall6(SYS_BIND, fd3 as u64, &mut local3 as *mut _ as u64, core::mem::size_of::<SockAddrNl>() as u64, 0, 0, 0) };
    write_str("AUTOBIND_FIRST=");
    print_i64(rc_autobind_first);
    write_str("\n");
    let fd4 = unsafe { syscall6(SYS_SOCKET, AF_NETLINK as u64, 3, NETLINK_KOBJECT_UEVENT as u64, 0, 0, 0) };
    let mut local4 = SockAddrNl { family: AF_NETLINK, pad: 0, pid: 0, groups: 0 };
    let rc_autobind_second = unsafe { syscall6(SYS_BIND, fd4 as u64, &mut local4 as *mut _ as u64, core::mem::size_of::<SockAddrNl>() as u64, 0, 0, 0) };
    write_str("AUTOBIND_SECOND=");
    print_i64(rc_autobind_second);
    write_str("\n");

    let mut unicast_destination = SockAddrNl { family: AF_NETLINK, pad: 0, pid: 100, groups: 0 };
    message.name = &mut unicast_destination as *mut _ as *mut u8;
    message.namelen = core::mem::size_of::<SockAddrNl>() as u32;
    message.iov = iovs.as_mut_ptr();
    message.iovlen = 2;
    let rc_unicast = unsafe { syscall6(SYS_SENDMSG, fd2 as u64, &mut message as *mut _ as u64, 0, 0, 0, 0) };
    write_str("UNICAST_SEND=");
    print_i64(rc_unicast);
    write_str("\n");
    let rc_unicast_recv = unsafe { syscall6(SYS_RECVMSG, fd as u64, &mut incoming as *mut _ as u64, MSG_DONTWAIT as u64, 0, 0, 0) };
    write_str("UNICAST_RECV=");
    print_i64(rc_unicast_recv);
    write_str("\n");
    if rc_unicast_recv > 0 {
        write_str("UNICAST_DATA_BEGIN\n");
        write_bytes(&received[..rc_unicast_recv as usize]);
        write_str("\nUNICAST_DATA_END\n");
    }
    let rc_close2 = unsafe { syscall6(SYS_CLOSE, fd2 as u64, 0, 0, 0, 0, 0) };
    write_str("UNICAST_CLOSE=");
    print_i64(rc_close2);
    write_str("\n");
    message.name = &mut destination as *mut _ as *mut u8;

    message.iov = iovs.as_mut_ptr();
    message.iovlen = 1025;
    let rc_bad_count = unsafe { syscall6(SYS_SENDMSG, fd as u64, &mut message as *mut _ as u64, 0, 0, 0, 0) };
    write_str("BAD_COUNT=");
    print_i64(rc_bad_count);
    write_str("\n");

    let mut bad_iovs = [
        Iovec { base: 1 as *mut u8, len: 16 },
        Iovec { base: packet.as_mut_ptr(), len: usize::MAX },
    ];
    message.iov = bad_iovs.as_mut_ptr();
    message.iovlen = 2;
    let rc_bad_len = unsafe { syscall6(SYS_SENDMSG, fd as u64, &mut message as *mut _ as u64, 0, 0, 0, 0) };
    write_str("BAD_LEN=");
    print_i64(rc_bad_len);
    write_str("\n");

    bad_iovs[1].len = packet_len;
    assert_eq!(bad_iovs[1].len, packet_len);
    let rc_bad_addr = unsafe { syscall6(SYS_SENDMSG, fd as u64, &mut message as *mut _ as u64, 0, 0, 0, 0) };
    write_str("BAD_ADDR=");
    print_i64(rc_bad_addr);
    write_str("\n");

    message.iov = core::ptr::null_mut();
    message.iovlen = 0;
    let rc_zero = unsafe { syscall6(SYS_SENDMSG, fd as u64, &mut message as *mut _ as u64, 0, 0, 0, 0) };
    write_str("ZERO=");
    print_i64(rc_zero);
    write_str("\n");

    let sendto_receiver = unsafe { syscall6(SYS_SOCKET, AF_NETLINK as u64, 3, NETLINK_KOBJECT_UEVENT as u64, 0, 0, 0) };
    print_field("SENDTO_RECEIVER_SOCKET=", sendto_receiver);
    let mut sendto_local = SockAddrNl { family: AF_NETLINK, pad: 0, pid: 400, groups: 0 };
    let sendto_bind_rc = unsafe { syscall6(SYS_BIND, sendto_receiver as u64, &mut sendto_local as *mut _ as u64, core::mem::size_of::<SockAddrNl>() as u64, 0, 0, 0) };
    print_field("SENDTO_RECEIVER_BIND=", sendto_bind_rc);
    let mut sendto_destination = SockAddrNl { family: AF_NETLINK, pad: 0, pid: 400, groups: 0 };
    let sendto_connect_rc = unsafe { syscall6(SYS_CONNECT, fd3 as u64, &mut sendto_destination as *mut _ as u64, core::mem::size_of::<SockAddrNl>() as u64, 0, 0, 0) };
    print_field("SENDTO_CONNECT=", sendto_connect_rc);
    incoming.iov = inputs.as_mut_ptr();
    incoming.iovlen = 2;
    incoming.control = core::ptr::null_mut();
    incoming.controllen = 0;

    let sendto_null_rc = unsafe { sendto(fd3 as u64, packet.as_ptr(), packet_len, 0, core::ptr::null(), 0) };
    print_field("SENDTO_NULL_RC=", sendto_null_rc);
    let sendto_null_recv_rc = unsafe { syscall6(SYS_RECVMSG, sendto_receiver as u64, &mut incoming as *mut _ as u64, MSG_DONTWAIT as u64, 0, 0, 0) };
    print_field("SENDTO_NULL_RECV_POSITIVE=", (sendto_null_recv_rc > 0) as i64);

    let sendto_explicit_rc = unsafe { sendto(fd3 as u64, packet.as_ptr(), packet_len, 0, &mut sendto_destination as *mut _ as *const u8, 12) };
    print_field("SENDTO_EXPLICIT_RC=", sendto_explicit_rc);
    let sendto_explicit_recv_rc = unsafe { syscall6(SYS_RECVMSG, sendto_receiver as u64, &mut incoming as *mut _ as u64, MSG_DONTWAIT as u64, 0, 0, 0) };
    print_field("SENDTO_EXPLICIT_RECV_POSITIVE=", (sendto_explicit_recv_rc > 0) as i64);

    let sendto_null_negative_rc = unsafe { sendto(fd3 as u64, packet.as_ptr(), packet_len, 0, core::ptr::null(), -1) };
    print_field("SENDTO_NULL_NEGATIVE_LEN_RC=", sendto_null_negative_rc);
    let sendto_null_negative_recv_rc = unsafe { syscall6(SYS_RECVMSG, sendto_receiver as u64, &mut incoming as *mut _ as u64, MSG_DONTWAIT as u64, 0, 0, 0) };
    print_field("SENDTO_NULL_NEGATIVE_RECV_POSITIVE=", (sendto_null_negative_recv_rc > 0) as i64);

    let sendto_zero_addr_len_rc = unsafe { sendto(fd3 as u64, packet.as_ptr(), packet_len, 0, &mut sendto_destination as *mut _ as *const u8, 0) };
    print_field("SENDTO_ZERO_ADDR_LEN_RC=", sendto_zero_addr_len_rc);
    let sendto_zero_addr_len_recv_rc = unsafe { syscall6(SYS_RECVMSG, sendto_receiver as u64, &mut incoming as *mut _ as u64, MSG_DONTWAIT as u64, 0, 0, 0) };
    print_field("SENDTO_ZERO_ADDR_LEN_RECV_POSITIVE=", (sendto_zero_addr_len_recv_rc > 0) as i64);

    let sendto_short_addr_rc = unsafe { sendto(fd3 as u64, packet.as_ptr(), packet_len, 0, &mut sendto_destination as *mut _ as *const u8, 4) };
    print_field("SENDTO_SHORT_ADDR_RC=", sendto_short_addr_rc);
    let sendto_long_addr_rc = unsafe { sendto(fd3 as u64, packet.as_ptr(), packet_len, 0, &mut sendto_destination as *mut _ as *const u8, 129) };
    print_field("SENDTO_LONG_ADDR_RC=", sendto_long_addr_rc);

    let sendto_bad_buffer_rc = unsafe { sendto(999, 1 as *const u8, 16, 0, core::ptr::null(), 0) };
    print_field("SENDTO_BAD_BUFFER_BAD_FD=", sendto_bad_buffer_rc);
    let sendto_bad_fd_rc = unsafe { sendto(999, packet.as_ptr(), packet_len, 0, core::ptr::null(), 0) };
    print_field("SENDTO_BAD_FD=", sendto_bad_fd_rc);
    let sendto_zero_len_rc = unsafe { sendto(fd3 as u64, packet.as_ptr(), 0, 0, &mut sendto_destination as *mut _ as *const u8, 12) };
    print_field("SENDTO_ZERO_LEN=", sendto_zero_len_rc);
    let sendto_bad_destination_rc = unsafe { sendto(fd3 as u64, packet.as_ptr(), packet_len, 0, 1 as *const u8, 12) };
    print_field("SENDTO_BAD_DESTINATION=", sendto_bad_destination_rc);

    let mut recv_source = SockAddrNl { family: 0, pad: 0, pid: 0, groups: 0 };
    let mut recv_source_len = 12i32;
    let mut recv_short = [0xaau8; 12];
    message.name = &mut sendto_destination as *mut _ as *mut u8;
    message.iov = iovs.as_mut_ptr();
    message.iovlen = 2;

    let (queue_rc, rc) = queue_and_recv(fd3 as u64, sendto_receiver as u64, &mut message as *mut _ as *mut MsgHdr, received.as_mut_ptr(), received.len(), MSG_DONTWAIT as u64, &mut recv_source as *mut _ as *mut u8, &mut recv_source_len);
    print_field("RECVFROM_NORMAL_QUEUE=", queue_rc);
    print_field("RECVFROM_NORMAL_RC=", rc);
    print_field("RECVFROM_NORMAL_FAMILY=", recv_source.family as i64);
    print_field("RECVFROM_NORMAL_PID=", recv_source.pid as i64);
    print_field("RECVFROM_NORMAL_GROUPS=", recv_source.groups as i64);
    print_field("RECVFROM_NORMAL_LEN=", recv_source_len as i64);

    recv_source_len = 4;
    let (queue_rc, rc) = queue_and_recv(fd3 as u64, sendto_receiver as u64, &mut message as *mut _ as *mut MsgHdr, received.as_mut_ptr(), received.len(), MSG_DONTWAIT as u64, recv_short.as_mut_ptr(), &mut recv_source_len);
    print_field("RECVFROM_SHORT_QUEUE=", queue_rc);
    print_field("RECVFROM_SHORT_RC=", rc);
    print_field("RECVFROM_SHORT_LEN=", recv_source_len as i64);
    print_field("RECVFROM_SHORT_BYTE0=", recv_short[0] as i64);
    print_field("RECVFROM_SHORT_BYTE1=", recv_short[1] as i64);
    print_field("RECVFROM_SHORT_BYTE4=", recv_short[4] as i64);
    print_field("RECVFROM_SHORT_BYTE11=", recv_short[11] as i64);

    recv_short = [0xaau8; 12];
    recv_source_len = 0;
    let (queue_rc, rc) = queue_and_recv(fd3 as u64, sendto_receiver as u64, &mut message as *mut _ as *mut MsgHdr, received.as_mut_ptr(), received.len(), MSG_DONTWAIT as u64, recv_short.as_mut_ptr(), &mut recv_source_len);
    print_field("RECVFROM_ZERO_ADDR_QUEUE=", queue_rc);
    print_field("RECVFROM_ZERO_ADDR_RC=", rc);
    print_field("RECVFROM_ZERO_ADDR_LEN=", recv_source_len as i64);
    print_field("RECVFROM_ZERO_ADDR_BYTE0=", recv_short[0] as i64);
    print_field("RECVFROM_ZERO_ADDR_BYTE11=", recv_short[11] as i64);

    recv_source_len = -1;
    let (queue_rc, rc) = queue_and_recv(fd3 as u64, sendto_receiver as u64, &mut message as *mut _ as *mut MsgHdr, received.as_mut_ptr(), received.len(), MSG_DONTWAIT as u64, core::ptr::null_mut(), &mut recv_source_len);
    print_field("RECVFROM_NULL_NEGATIVE_QUEUE=", queue_rc);
    print_field("RECVFROM_NULL_NEGATIVE_RC=", rc);

    recv_source_len = -1;
    let (queue_rc, rc) = queue_and_recv(fd3 as u64, sendto_receiver as u64, &mut message as *mut _ as *mut MsgHdr, received.as_mut_ptr(), received.len(), MSG_DONTWAIT as u64, recv_short.as_mut_ptr(), &mut recv_source_len);
    print_field("RECVFROM_NEGATIVE_QUEUE=", queue_rc);
    print_field("RECVFROM_NEGATIVE_RC=", rc);
    let next_rc = unsafe { recvfrom(sendto_receiver as u64, received.as_mut_ptr(), received.len(), MSG_DONTWAIT as u64, core::ptr::null_mut(), &mut recv_source_len) };
    print_field("RECVFROM_NEGATIVE_NEXT_RC=", next_rc);

    recv_source_len = 12;
    let (queue_rc, rc) = queue_and_recv(fd3 as u64, sendto_receiver as u64, &mut message as *mut _ as *mut MsgHdr, received.as_mut_ptr(), received.len(), MSG_DONTWAIT as u64, recv_short.as_mut_ptr(), 1 as *mut i32);
    print_field("RECVFROM_BAD_ADDR_LEN_QUEUE=", queue_rc);
    print_field("RECVFROM_BAD_ADDR_LEN_RC=", rc);
    let next_rc = unsafe { recvfrom(sendto_receiver as u64, received.as_mut_ptr(), received.len(), MSG_DONTWAIT as u64, core::ptr::null_mut(), &mut recv_source_len) };
    print_field("RECVFROM_BAD_ADDR_LEN_NEXT_RC=", next_rc);

    recv_source_len = 12;
    let (queue_rc, rc) = queue_and_recv(fd3 as u64, sendto_receiver as u64, &mut message as *mut _ as *mut MsgHdr, 1 as *mut u8, 16, MSG_DONTWAIT as u64, recv_short.as_mut_ptr(), &mut recv_source_len);
    print_field("RECVFROM_BAD_BUFFER_QUEUE=", queue_rc);
    print_field("RECVFROM_BAD_BUFFER_RC=", rc);
    let next_rc = unsafe { recvfrom(sendto_receiver as u64, received.as_mut_ptr(), received.len(), MSG_DONTWAIT as u64, core::ptr::null_mut(), &mut recv_source_len) };
    print_field("RECVFROM_BAD_BUFFER_NEXT_RC=", next_rc);

    recv_source_len = 12;
    let rc = unsafe { recvfrom(999, received.as_mut_ptr(), received.len(), MSG_DONTWAIT as u64, recv_short.as_mut_ptr(), &mut recv_source_len) };
    print_field("RECVFROM_BAD_FD_RC=", rc);

    recv_source = SockAddrNl { family: 0, pad: 0, pid: 0, groups: 0 };
    recv_source_len = 12;
    let (queue_rc, rc) = queue_and_recv(fd3 as u64, sendto_receiver as u64, &mut message as *mut _ as *mut MsgHdr, received.as_mut_ptr(), 2, (MSG_DONTWAIT | MSG_TRUNC) as u64, &mut recv_source as *mut _ as *mut u8, &mut recv_source_len);
    print_field("RECVFROM_TRUNC_QUEUE=", queue_rc);
    print_field("RECVFROM_TRUNC_RC=", rc);
    print_field("RECVFROM_TRUNC_LEN=", recv_source_len as i64);
    print_field("RECVFROM_TRUNC_PID=", recv_source.pid as i64);
    print_field("RECVFROM_TRUNC_BYTE0=", received[0] as i64);
    print_field("RECVFROM_TRUNC_BYTE1=", received[1] as i64);

    write_str("NETLINK-PROBE:done\n");
    shutdown()
}

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! { shutdown() }
