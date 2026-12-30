#![no_std]
#![no_main]

use core::arch::asm;

const AF_NETLINK: u16 = 16;
const NETLINK_KOBJECT_UEVENT: u32 = 15;
const SYS_WRITE: u64 = 1;
const SYS_CLOSE: u64 = 3;
const SYS_SOCKET: u64 = 41;
const SYS_SENDMSG: u64 = 46;
const SYS_RECVMSG: u64 = 47;
const SYS_BIND: u64 = 49;
const SYS_GETSOCKNAME: u64 = 51;
const SYS_SETSOCKOPT: u64 = 54;
const SOL_NETLINK: u64 = 270;
const NETLINK_ADD_MEMBERSHIP: u64 = 1;
const NETLINK_DROP_MEMBERSHIP: u64 = 2;
const SYS_REBOOT: u64 = 169;
const SYS_IOPL: u64 = 172;
const MSG_DONTWAIT: i32 = 0x40;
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
    asm!("syscall", inlateout("rax") nr as i64 => ret, in("rdi") a1, in("rsi") a2, in("rdx") a3, inlateout("rcx") a4 => _, in("r8") a5, in("r9") a6, lateout("r11") _, options(nostack));
    ret
}

unsafe fn setsockopt(fd: u64, level: u64, optname: u64, optval: *mut u32, optlen: i32) -> i64 {
    syscall6(SYS_SETSOCKOPT, fd, level, optname, optval as u64, optlen as i64 as u64, 0)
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

    let rc_member_close_old = unsafe { syscall6(SYS_CLOSE, fd4 as u64, 0, 0, 0, 0, 0) };
    print_field("MEMBER_CLOSE_OLD=", rc_member_close_old);
    let member_fd = unsafe { syscall6(SYS_SOCKET, AF_NETLINK as u64, 3, NETLINK_KOBJECT_UEVENT as u64, 0, 0, 0) };
    print_field("MEMBER_SOCKET=", member_fd);
    let mut member_group = 1u32;
    let mut member_rc = unsafe { setsockopt(member_fd as u64, SOL_NETLINK, NETLINK_ADD_MEMBERSHIP, &mut member_group, 4) };
    print_field("MEMBER_UNBOUND_ADD=", member_rc);
    let mut member_name = SockAddrNl { family: 0, pad: 0, pid: 0, groups: 0 };
    let mut member_name_len = 12i32;
    let member_name_rc = unsafe { syscall6(SYS_GETSOCKNAME, member_fd as u64, &mut member_name as *mut _ as u64, &mut member_name_len as *mut i32 as u64, 0, 0, 0) };
    print_field("MEMBER_UNBOUND_NAME_RC=", member_name_rc);
    print_field("MEMBER_UNBOUND_GROUPS=", member_name.groups as i64);
    let mut member_local = SockAddrNl { family: AF_NETLINK, pad: 0, pid: 300, groups: 0 };
    let member_bind_rc = unsafe { syscall6(SYS_BIND, member_fd as u64, &mut member_local as *mut _ as u64, core::mem::size_of::<SockAddrNl>() as u64, 0, 0, 0) };
    print_field("MEMBER_BIND=", member_bind_rc);
    member_name_len = 12;
    let member_bound_name_rc = unsafe { syscall6(SYS_GETSOCKNAME, member_fd as u64, &mut member_name as *mut _ as u64, &mut member_name_len as *mut i32 as u64, 0, 0, 0) };
    print_field("MEMBER_BOUND_NAME_RC=", member_bound_name_rc);
    print_field("MEMBER_BOUND_GROUPS=", member_name.groups as i64);

    member_group = 1;
    member_rc = unsafe { setsockopt(member_fd as u64, SOL_NETLINK, NETLINK_ADD_MEMBERSHIP, &mut member_group, 4) };
    print_field("MEMBER_ADD=", member_rc);
    member_rc = unsafe { setsockopt(member_fd as u64, SOL_NETLINK, NETLINK_ADD_MEMBERSHIP, &mut member_group, 4) };
    print_field("MEMBER_ADD_AGAIN=", member_rc);
    member_name_len = 12;
    let member_add_name_rc = unsafe { syscall6(SYS_GETSOCKNAME, member_fd as u64, &mut member_name as *mut _ as u64, &mut member_name_len as *mut i32 as u64, 0, 0, 0) };
    print_field("MEMBER_ADD_NAME_RC=", member_add_name_rc);
    print_field("MEMBER_ADD_GROUPS=", member_name.groups as i64);

    message.name = &mut destination as *mut _ as *mut u8;
    message.iov = iovs.as_mut_ptr();
    message.iovlen = 2;
    incoming.iov = inputs.as_mut_ptr();
    incoming.iovlen = 2;
    incoming.control = core::ptr::null_mut();
    incoming.controllen = 0;
    let member_add_send_rc = unsafe { syscall6(SYS_SENDMSG, fd as u64, &mut message as *mut _ as u64, 0, 0, 0, 0) };
    print_field("MEMBER_ADD_SEND=", member_add_send_rc);
    let member_add_recv_rc = unsafe { syscall6(SYS_RECVMSG, member_fd as u64, &mut incoming as *mut _ as u64, MSG_DONTWAIT as u64, 0, 0, 0) };
    print_field("MEMBER_ADD_RECV_POSITIVE=", (member_add_recv_rc > 0) as i64);

    member_rc = unsafe { setsockopt(member_fd as u64, SOL_NETLINK, NETLINK_DROP_MEMBERSHIP, &mut member_group, 4) };
    print_field("MEMBER_DROP=", member_rc);
    member_rc = unsafe { setsockopt(member_fd as u64, SOL_NETLINK, NETLINK_DROP_MEMBERSHIP, &mut member_group, 4) };
    print_field("MEMBER_DROP_AGAIN=", member_rc);
    member_name_len = 12;
    let member_drop_name_rc = unsafe { syscall6(SYS_GETSOCKNAME, member_fd as u64, &mut member_name as *mut _ as u64, &mut member_name_len as *mut i32 as u64, 0, 0, 0) };
    print_field("MEMBER_DROP_NAME_RC=", member_drop_name_rc);
    print_field("MEMBER_DROP_GROUPS=", member_name.groups as i64);
    let member_drop_send_rc = unsafe { syscall6(SYS_SENDMSG, fd as u64, &mut message as *mut _ as u64, 0, 0, 0, 0) };
    print_field("MEMBER_DROP_SEND=", member_drop_send_rc);
    let member_drop_recv_rc = unsafe { syscall6(SYS_RECVMSG, member_fd as u64, &mut incoming as *mut _ as u64, MSG_DONTWAIT as u64, 0, 0, 0) };
    print_field("MEMBER_DROP_RECV=", member_drop_recv_rc);

    member_rc = unsafe { setsockopt(member_fd as u64, SOL_NETLINK, NETLINK_ADD_MEMBERSHIP, &mut member_group, 4) };
    print_field("MEMBER_READD=", member_rc);
    let member_readd_send_rc = unsafe { syscall6(SYS_SENDMSG, fd as u64, &mut message as *mut _ as u64, 0, 0, 0, 0) };
    print_field("MEMBER_READD_SEND=", member_readd_send_rc);
    let member_readd_recv_rc = unsafe { syscall6(SYS_RECVMSG, member_fd as u64, &mut incoming as *mut _ as u64, MSG_DONTWAIT as u64, 0, 0, 0) };
    print_field("MEMBER_READD_RECV_POSITIVE=", (member_readd_recv_rc > 0) as i64);

    member_group = 0;
    member_rc = unsafe { setsockopt(member_fd as u64, SOL_NETLINK, NETLINK_ADD_MEMBERSHIP, &mut member_group, 4) };
    print_field("MEMBER_GROUP0=", member_rc);
    member_group = 2;
    member_rc = unsafe { setsockopt(member_fd as u64, SOL_NETLINK, NETLINK_ADD_MEMBERSHIP, &mut member_group, 4) };
    print_field("MEMBER_GROUP2=", member_rc);
    member_group = 1;
    member_rc = unsafe { setsockopt(member_fd as u64, 0, NETLINK_ADD_MEMBERSHIP, &mut member_group, 4) };
    print_field("MEMBER_BAD_LEVEL=", member_rc);
    member_rc = unsafe { setsockopt(member_fd as u64, SOL_NETLINK, NETLINK_ADD_MEMBERSHIP, &mut member_group, 3) };
    print_field("MEMBER_SHORT=", member_rc);
    member_rc = unsafe { setsockopt(member_fd as u64, SOL_NETLINK, NETLINK_ADD_MEMBERSHIP, &mut member_group, -1) };
    print_field("MEMBER_NEGATIVE=", member_rc);
    member_rc = unsafe { setsockopt(member_fd as u64, SOL_NETLINK, NETLINK_ADD_MEMBERSHIP, 1 as *mut u32, 4) };
    print_field("MEMBER_BAD_PTR=", member_rc);
    member_rc = unsafe { setsockopt(999, SOL_NETLINK, NETLINK_ADD_MEMBERSHIP, &mut member_group, 4) };
    print_field("MEMBER_BAD_FD=", member_rc);

    member_local.groups = 2;
    let member_rebind_rc = unsafe { syscall6(SYS_BIND, member_fd as u64, &mut member_local as *mut _ as u64, core::mem::size_of::<SockAddrNl>() as u64, 0, 0, 0) };
    print_field("MEMBER_REBIND_GROUP2=", member_rebind_rc);
    member_name_len = 12;
    let member_rebind_name_rc = unsafe { syscall6(SYS_GETSOCKNAME, member_fd as u64, &mut member_name as *mut _ as u64, &mut member_name_len as *mut i32 as u64, 0, 0, 0) };
    print_field("MEMBER_REBIND_NAME_RC=", member_rebind_name_rc);
    print_field("MEMBER_REBIND_GROUPS=", member_name.groups as i64);
    destination.groups = 2;
    message.name = &mut destination as *mut _ as *mut u8;
    message.iov = iovs.as_mut_ptr();
    message.iovlen = 2;
    incoming.iov = inputs.as_mut_ptr();
    incoming.iovlen = 2;
    let member_group2_send_rc = unsafe { syscall6(SYS_SENDMSG, fd as u64, &mut message as *mut _ as u64, 0, 0, 0, 0) };
    print_field("MEMBER_GROUP2_SEND=", member_group2_send_rc);
    let member_group2_recv_rc = unsafe { syscall6(SYS_RECVMSG, member_fd as u64, &mut incoming as *mut _ as u64, MSG_DONTWAIT as u64, 0, 0, 0) };
    print_field("MEMBER_GROUP2_RECV_POSITIVE=", (member_group2_recv_rc > 0) as i64);

    member_rc = unsafe { setsockopt(member_fd as u64, 0, NETLINK_ADD_MEMBERSHIP, 1 as *mut u32, 4) };
    print_field("MEMBER_BAD_LEVEL_BAD_PTR=", member_rc);
    member_rc = unsafe { setsockopt(member_fd as u64, SOL_NETLINK, 99, 1 as *mut u32, 4) };
    print_field("MEMBER_BAD_OPTNAME_BAD_PTR=", member_rc);

    write_str("NETLINK-PROBE:done\n");
    shutdown()
}

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! { shutdown() }
