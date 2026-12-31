// SPDX-License-Identifier: GPL-2.0-only
use std::sync::Mutex;

use fs_core::permission::Cred;
use kobject::KobjectTable;
use net_core::families::NetlinkSockets;
use net_core::netlink::{
    SliceMessage, SockAddrNl, AF_NETLINK, MSG_DONTWAIT, NETLINK_ROUTE, NLMSG_ERROR, NLM_F_ACK,
    NLM_F_CAPPED, NLM_F_REQUEST, SOCK_RAW,
};
use net_core::ratelimit::NET_RATELIMIT_STATE;
use net_core::rtnetlink::{route_sendmsg_scattered_at, RouteEvent, ETH_ALEN, ETH_MTU, RTM_SETLINK};
use net_core::uevent::{EAGAIN, EINVAL, EPERM};

// The process-wide net_ratelimit state is shared by design.  Serialize only
// the tests which drive it; the other net-core tests use independent states.
static RATE_TEST_LOCK: Mutex<()> = Mutex::new(());

fn put16(bytes: &mut [u8], offset: usize, value: u16) {
    bytes[offset..offset + 2].copy_from_slice(&value.to_le_bytes());
}

fn put32(bytes: &mut [u8], offset: usize, value: u32) {
    bytes[offset..offset + 4].copy_from_slice(&value.to_le_bytes());
}

fn get16(bytes: &[u8], offset: usize) -> u16 {
    u16::from_le_bytes([bytes[offset], bytes[offset + 1]])
}

fn get32(bytes: &[u8], offset: usize) -> u32 {
    u32::from_le_bytes([
        bytes[offset],
        bytes[offset + 1],
        bytes[offset + 2],
        bytes[offset + 3],
    ])
}

fn make_request(seq: u32, mac: [u8; ETH_ALEN], xdp_flags: Option<u32>) -> Vec<u8> {
    let len = if xdp_flags.is_some() { 68 } else { 56 };
    let mut message = vec![0u8; len];
    put32(&mut message, 0, len as u32);
    put16(&mut message, 4, RTM_SETLINK);
    put16(&mut message, 6, NLM_F_REQUEST | NLM_F_ACK);
    put32(&mut message, 8, seq);
    // ifinfomsg remains zero: index zero selects IFLA_IFNAME below.
    put16(&mut message, 32, 9);
    put16(&mut message, 34, 3);
    message[36..41].copy_from_slice(b"eth0\0");
    put16(&mut message, 44, 10);
    put16(&mut message, 46, 1);
    message[48..54].copy_from_slice(&mac);
    if let Some(flags) = xdp_flags {
        put16(&mut message, 56, 12);
        put16(&mut message, 58, 43);
        put16(&mut message, 60, 8);
        put16(&mut message, 62, 3);
        put32(&mut message, 64, flags);
    }
    message
}

fn sockets() -> NetlinkSockets {
    let mut sockets = NetlinkSockets::new();
    sockets.devices.register_loopback().unwrap();
    sockets
        .devices
        .register_ethernet_with_mtu_range(&[2, 0, 0, 0, 0, 1], ETH_MTU, (68, 9212))
        .unwrap();
    sockets
}

fn route_socket(sockets: &mut NetlinkSockets) -> u32 {
    let fd = sockets
        .user_socket(AF_NETLINK, SOCK_RAW, NETLINK_ROUTE)
        .unwrap();
    sockets.user_bind(fd, SockAddrNl::kernel()).unwrap();
    fd
}

fn index(sockets: &NetlinkSockets, fd: u32) -> usize {
    sockets
        .user_sockets
        .iter()
        .position(|slot| slot.as_ref().is_some_and(|socket| socket.fd == fd))
        .unwrap()
}

fn send_at(
    sockets: &mut NetlinkSockets,
    fd: u32,
    bytes: &[u8],
    now: u64,
    cred: &Cred,
) -> Result<usize, i32> {
    let index = index(sockets, fd);
    let portid = sockets.user_sockets[index].unwrap().portid;
    let packet = net_core::uevent::UeventMessage::new_from(portid, 0, bytes).unwrap();
    route_sendmsg_scattered_at(sockets, index, &packet, cred, now)
}

fn reset_rate_limit() {
    NET_RATELIMIT_STATE.reset_interval(5 * time_timer::CONFIG_HZ as i32);
}

#[test]
fn mac_then_invalid_xdp_commits_warns_and_echoes_error_ack() {
    let _guard = RATE_TEST_LOCK.lock().unwrap();
    reset_rate_limit();
    let mut sockets = sockets();
    let fd = route_socket(&mut sockets);
    let mac = [2, 0, 0, 0, 0, 2];
    let request = make_request(1, mac, Some(0x8000_0000));
    assert_eq!(
        send_at(&mut sockets, fd, &request, 0, &Cred::root()),
        Ok(68)
    );

    let device = sockets.devices.device_by_name(b"eth0").unwrap();
    assert_eq!(device.address(), &mac);
    assert_eq!(sockets.route_events.len(), 1);
    assert!(matches!(
        &sockets.route_events[0],
        RouteEvent::LinkWarning { interface } if interface == b"eth0"
    ));

    let received = sockets.user_recvmsg(fd, 4096, MSG_DONTWAIT).unwrap();
    let ack = received.message.as_bytes();
    assert_eq!(ack.len(), 88);
    assert_eq!(get32(ack, 0), 88);
    assert_eq!(get16(ack, 4), NLMSG_ERROR);
    assert_eq!(get16(ack, 6), 0);
    assert_eq!(get32(ack, 8), 1);
    assert_eq!(get32(ack, 12), 1);
    assert_eq!(i32::from_le_bytes(ack[16..20].try_into().unwrap()), EINVAL);
    assert_eq!(&ack[20..], request.as_slice());
    assert!(matches!(
        sockets.user_recvmsg(fd, 4096, MSG_DONTWAIT),
        Err(EAGAIN)
    ));
}

#[test]
fn success_is_capped_and_invalid_mac_has_no_partial_warning() {
    let _guard = RATE_TEST_LOCK.lock().unwrap();
    reset_rate_limit();
    let mut sockets = sockets();
    let fd = route_socket(&mut sockets);
    let mac = [2, 0, 0, 0, 0, 3];
    let request = make_request(7, mac, None);
    assert_eq!(
        send_at(&mut sockets, fd, &request, 0, &Cred::root()),
        Ok(56)
    );
    assert_eq!(
        sockets.devices.device_by_name(b"eth0").unwrap().address(),
        &mac
    );
    assert!(sockets.route_events.is_empty());

    let received = sockets.user_recvmsg(fd, 4096, MSG_DONTWAIT).unwrap();
    let ack = received.message.as_bytes();
    assert_eq!(ack.len(), 36);
    assert_eq!(get16(ack, 6), NLM_F_CAPPED);
    assert_eq!(i32::from_le_bytes(ack[16..20].try_into().unwrap()), 0);
    assert_eq!(&ack[20..], &request[..16]);

    let invalid = make_request(8, [0; ETH_ALEN], Some(0x8000_0000));
    assert_eq!(
        send_at(&mut sockets, fd, &invalid, 0, &Cred::root()),
        Ok(68)
    );
    assert!(sockets.route_events.is_empty());
    assert_eq!(
        sockets.devices.device_by_name(b"eth0").unwrap().address(),
        &mac
    );
    let received = sockets.user_recvmsg(fd, 4096, MSG_DONTWAIT).unwrap();
    assert_eq!(
        i32::from_le_bytes(received.message.as_bytes()[16..20].try_into().unwrap()),
        -99
    );
}

#[test]
fn unprivileged_route_request_is_denied_before_device_mutation() {
    let _guard = RATE_TEST_LOCK.lock().unwrap();
    reset_rate_limit();
    let mut sockets = sockets();
    let fd = route_socket(&mut sockets);
    let original = sockets
        .devices
        .device_by_name(b"eth0")
        .unwrap()
        .address()
        .to_vec();
    let request = make_request(1, [2, 0, 0, 0, 0, 4], Some(0x8000_0000));
    assert_eq!(
        send_at(&mut sockets, fd, &request, 0, &Cred::new(1000, 1000)),
        Ok(68)
    );
    assert_eq!(
        sockets.devices.device_by_name(b"eth0").unwrap().address(),
        original
    );
    assert!(sockets.route_events.is_empty());
    let received = sockets.user_recvmsg(fd, 4096, MSG_DONTWAIT).unwrap();
    assert_eq!(
        i32::from_le_bytes(received.message.as_bytes()[16..20].try_into().unwrap()),
        EPERM
    );
}

#[test]
fn burst_reset_preserves_event_order_and_dynamic_ack_queue() {
    let _guard = RATE_TEST_LOCK.lock().unwrap();
    reset_rate_limit();
    let mut sockets = sockets();
    let fd = route_socket(&mut sockets);
    let mac = [2, 0, 0, 0, 0, 5];
    for seq in 1..=12 {
        let request = make_request(seq, mac, Some(0x8000_0000));
        assert_eq!(
            send_at(&mut sockets, fd, &request, 0, &Cred::root()),
            Ok(68)
        );
    }
    assert_eq!(sockets.route_events.len(), 10);
    assert!(sockets
        .route_events
        .iter()
        .all(|event| matches!(event, RouteEvent::LinkWarning { .. })));
    assert_eq!(
        sockets.route_acks[index(&sockets, fd)]
            .as_ref()
            .unwrap()
            .len(),
        12
    );

    let request = make_request(13, mac, Some(0x8000_0000));
    assert_eq!(
        send_at(&mut sockets, fd, &request, 6000, &Cred::root()),
        Ok(68)
    );
    assert_eq!(sockets.route_events.len(), 12);
    assert!(matches!(
        &sockets.route_events[10],
        RouteEvent::CallbacksSuppressed { func, missed: 2 } if func == b"net_ratelimit"
    ));
    assert!(matches!(
        &sockets.route_events[11],
        RouteEvent::LinkWarning { interface } if interface == b"eth0"
    ));
    assert_eq!(
        sockets.route_acks[index(&sockets, fd)]
            .as_ref()
            .unwrap()
            .len(),
        13
    );

    // Drain every dynamically owned ACK and verify sequence/order, not just a
    // count or the first queued message.
    for seq in 1..=13 {
        let received = sockets.user_recvmsg(fd, 4096, MSG_DONTWAIT).unwrap();
        let ack = received.message.as_bytes();
        assert_eq!(get32(ack, 8), seq);
        assert_eq!(i32::from_le_bytes(ack[16..20].try_into().unwrap()), EINVAL);
    }
    assert!(matches!(
        sockets.user_recvmsg(fd, 4096, MSG_DONTWAIT),
        Err(EAGAIN)
    ));
}

#[test]
fn live_socket_caller_uses_explicit_credentials_and_route_dispatch() {
    let _guard = RATE_TEST_LOCK.lock().unwrap();
    reset_rate_limit();
    let mut sockets = sockets();
    let fd = route_socket(&mut sockets);
    let request = make_request(1, [2, 0, 0, 0, 0, 6], Some(0x8000_0000));
    let mut kobj = KobjectTable::NEW;
    assert_eq!(
        sockets.user_sendmsg_scattered_with_cred(
            fd,
            SockAddrNl::kernel(),
            &SliceMessage::new(&request),
            &mut kobj,
            &Cred::root(),
        ),
        Ok(request.len())
    );
    assert_eq!(sockets.route_events.len(), 1);
    let received = sockets.user_recvmsg(fd, 4096, MSG_DONTWAIT).unwrap();
    assert_eq!(get32(received.message.as_bytes(), 8), 1);
}

#[test]
fn route_without_kernel_ack_uses_existing_user_datagram_queue() {
    let mut sockets = sockets();
    let receiver = route_socket(&mut sockets);
    let sender = route_socket(&mut sockets);
    let receiver_portid = sockets.user_sockets[index(&sockets, receiver)]
        .unwrap()
        .portid;
    let destination = SockAddrNl {
        family: AF_NETLINK as u16,
        pad: 0,
        pid: receiver_portid,
        groups: 0,
    };
    let payload = b"route-user\0";
    let mut kobj = KobjectTable::NEW;
    assert_eq!(
        sockets.user_sendmsg_scattered_with_cred(
            sender,
            destination,
            &SliceMessage::new(payload),
            &mut kobj,
            &Cred::root(),
        ),
        Ok(payload.len())
    );
    let received = sockets.user_recvmsg(receiver, 4096, MSG_DONTWAIT).unwrap();
    assert_eq!(received.message.as_bytes(), payload);
}

struct MockMacWriter {
    calls: usize,
    readback: [u8; ETH_ALEN],
    fail: i32,
}

fn mock_write_mac(
    context: *mut (),
    _ifindex: i32,
    _address: &[u8],
    out: &mut [u8; ETH_ALEN],
) -> i32 {
    // SAFETY: the test owns `writer` for the complete send call and clears the
    // socket's context before dropping it. No callback outlives that interval.
    let writer = unsafe { &mut *(context as *mut MockMacWriter) };
    writer.calls += 1;
    if writer.fail < 0 {
        return writer.fail;
    }
    out.copy_from_slice(&writer.readback);
    0
}

fn clear_route_writer(sockets: &mut NetlinkSockets) {
    sockets.route_mac_writer = None;
    sockets.route_mac_context = core::ptr::null_mut();
    sockets.route_mac_ifindex = 0;
}

#[test]
fn route_mac_writer_reads_back_before_registry_publication() {
    let _guard = RATE_TEST_LOCK.lock().unwrap();
    reset_rate_limit();
    let mut sockets = sockets();
    let fd = route_socket(&mut sockets);
    let ifindex = sockets.devices.device_by_name(b"eth0").unwrap().ifindex();
    let mac = [2, 0, 0, 0, 0, 7];
    let mut writer = MockMacWriter {
        calls: 0,
        readback: mac,
        fail: 0,
    };
    sockets.route_mac_ifindex = ifindex;
    // SAFETY: `writer` remains live and stationary until the context is cleared.
    sockets.route_mac_context = &mut writer as *mut MockMacWriter as *mut ();
    sockets.route_mac_writer = Some(mock_write_mac);

    let request = make_request(1, mac, None);
    assert_eq!(
        send_at(&mut sockets, fd, &request, 0, &Cred::root()),
        Ok(56)
    );
    clear_route_writer(&mut sockets);
    assert_eq!(writer.calls, 1);
    assert_eq!(
        sockets.devices.device_by_name(b"eth0").unwrap().address(),
        &mac
    );
}

#[test]
fn route_mac_writer_failures_preserve_the_previous_address() {
    let _guard = RATE_TEST_LOCK.lock().unwrap();
    for (fail, readback) in [(-5, [2, 0, 0, 0, 0, 8]), (0, [2, 0, 0, 0, 0, 9])] {
        reset_rate_limit();
        let mut sockets = sockets();
        let fd = route_socket(&mut sockets);
        let ifindex = sockets.devices.device_by_name(b"eth0").unwrap().ifindex();
        let original = sockets
            .devices
            .device_by_name(b"eth0")
            .unwrap()
            .address()
            .to_vec();
        let requested = [2, 0, 0, 0, 0, 10];
        let mut writer = MockMacWriter {
            calls: 0,
            readback,
            fail,
        };
        sockets.route_mac_ifindex = ifindex;
        // SAFETY: `writer` remains live and stationary until the context is cleared.
        sockets.route_mac_context = &mut writer as *mut MockMacWriter as *mut ();
        sockets.route_mac_writer = Some(mock_write_mac);

        let request = make_request(1, requested, None);
        assert_eq!(
            send_at(&mut sockets, fd, &request, 0, &Cred::root()),
            Ok(56)
        );
        clear_route_writer(&mut sockets);
        assert_eq!(writer.calls, 1);
        assert_eq!(
            sockets.devices.device_by_name(b"eth0").unwrap().address(),
            original
        );
        let received = sockets.user_recvmsg(fd, 4096, MSG_DONTWAIT).unwrap();
        assert_eq!(
            i32::from_le_bytes(received.message.as_bytes()[16..20].try_into().unwrap()),
            -5
        );
        assert!(sockets.route_events.is_empty());
    }
}

#[test]
fn route_mac_writer_is_scoped_to_the_intel_ifindex() {
    let _guard = RATE_TEST_LOCK.lock().unwrap();
    reset_rate_limit();
    let mut sockets = sockets();
    let fd = route_socket(&mut sockets);
    let intel_ifindex = sockets.devices.device_by_name(b"eth0").unwrap().ifindex();
    let mut writer = MockMacWriter {
        calls: 0,
        readback: [2, 0, 0, 0, 0, 11],
        fail: 0,
    };
    sockets.route_mac_ifindex = intel_ifindex;
    // SAFETY: `writer` remains live and stationary until the context is cleared.
    sockets.route_mac_context = &mut writer as *mut MockMacWriter as *mut ();
    sockets.route_mac_writer = Some(mock_write_mac);

    let mut request = make_request(1, [2, 0, 0, 0, 0, 11], None);
    request[36..41].copy_from_slice(b"lo\0\0\0");
    assert_eq!(
        send_at(&mut sockets, fd, &request, 0, &Cred::root()),
        Ok(56)
    );
    clear_route_writer(&mut sockets);
    assert_eq!(writer.calls, 0);
    assert_eq!(
        sockets.devices.device_by_name(b"lo").unwrap().address(),
        &[2, 0, 0, 0, 0, 11]
    );
}

#[test]
fn rtnetlink_rcv_msg_checks_max_rtgenmsg_and_opener_cred_before_parse() {
    let _guard = RATE_TEST_LOCK.lock().unwrap();
    reset_rate_limit();
    let mut sockets = sockets();
    let root = Cred::root();
    let unpriv = Cred::new(1000, 1000);
    let fd_root = sockets
        .user_socket_with_reserved_and_cred(AF_NETLINK, SOCK_RAW, NETLINK_ROUTE, &[], root)
        .unwrap();
    let fd_unpriv = sockets
        .user_socket_with_reserved_and_cred(AF_NETLINK, SOCK_RAW, NETLINK_ROUTE, &[], unpriv)
        .unwrap();
    let mut kobj = KobjectTable::NEW;

    let mut send_err = |fd: u32, explicit_dst: bool, bytes: &[u8], cred: &Cred| -> i32 {
        assert_eq!(
            sockets.user_sendmsg_scattered_with_cred_and_dst(
                fd,
                SockAddrNl::kernel(),
                explicit_dst,
                &SliceMessage::new(bytes),
                &mut kobj,
                cred,
            ),
            Ok(bytes.len())
        );
        let received = sockets.user_recvmsg(fd, 4096, MSG_DONTWAIT).unwrap();
        i32::from_le_bytes(received.message.as_bytes()[16..20].try_into().unwrap())
    };

    let make_hdr = |len: usize, msg_type: u16, seq: u32| -> Vec<u8> {
        let mut b = vec![0u8; len];
        put32(&mut b, 0, len as u32);
        put16(&mut b, 4, msg_type);
        put16(&mut b, 6, NLM_F_REQUEST | NLM_F_ACK);
        put32(&mut b, 8, seq);
        b
    };

    // type > RTM_MAX (123) -> -EOPNOTSUPP even for unprivileged sender.
    assert_eq!(
        send_err(fd_root, false, &make_hdr(20, 124, 1), &unpriv),
        -95
    );
    // nlmsg_len == 0 (< sizeof(struct rtgenmsg)) -> 0 even for unprivileged sender.
    assert_eq!(
        send_err(fd_root, false, &make_hdr(16, RTM_SETLINK, 2), &unpriv),
        0
    );
    // Short RTM_SETLINK (17 bytes, 1 byte payload): -EPERM unpriv, -EINVAL priv.
    assert_eq!(
        send_err(fd_root, false, &make_hdr(17, RTM_SETLINK, 3), &unpriv),
        EPERM
    );
    assert_eq!(
        send_err(fd_root, false, &make_hdr(17, RTM_SETLINK, 4), &root),
        EINVAL
    );
    // Malformed attribute on RTM_SETLINK: -EPERM unpriv before nlmsg_parse.
    let mut bad_attr = make_hdr(36, RTM_SETLINK, 5);
    put16(&mut bad_attr, 32, 2);
    put16(&mut bad_attr, 34, 3);
    assert_eq!(send_err(fd_root, false, &bad_attr, &unpriv), EPERM);
    // Non-GET rtnetlink types (RTM_NEWLINK=16, RTM_DELLINK=17, RTM_MAX=123): -EPERM unpriv.
    assert_eq!(
        send_err(fd_root, false, &make_hdr(20, 16, 6), &unpriv),
        EPERM
    );
    assert_eq!(
        send_err(fd_root, false, &make_hdr(20, 17, 7), &unpriv),
        EPERM
    );
    assert_eq!(
        send_err(fd_root, false, &make_hdr(20, 123, 8), &unpriv),
        EPERM
    );

    // Opener file_cred check (__netlink_ns_capable): fd_unpriv opened without
    // CAP_NET_ADMIN is denied when sent by root without explicit msg_name,
    // allowed when NETLINK_SKB_DST (explicit msg_name) is set, and returns 0
    // for 16-byte empty payload before the capability check.
    let valid = make_request(9, [2, 0, 0, 0, 0, 1], None);
    assert_eq!(send_err(fd_unpriv, false, &valid, &root), EPERM);
    assert_eq!(send_err(fd_unpriv, true, &valid, &root), 0);
    assert_eq!(
        send_err(fd_unpriv, false, &make_hdr(16, RTM_SETLINK, 10), &root),
        0
    );
}

#[test]
fn rtnetlink_bind_isolates_protocol_and_enforces_mroute_caps_and_rtnlgrp_max() {
    let mut sockets = NetlinkSockets::new();
    sockets.uevent_init().unwrap();
    let mut table = KobjectTable::NEW;

    let u1 = sockets
        .user_socket(
            AF_NETLINK,
            net_core::netlink::SOCK_DGRAM,
            net_core::uevent::NETLINK_KOBJECT_UEVENT,
        )
        .unwrap();
    let r1 = sockets
        .user_socket(AF_NETLINK, net_core::netlink::SOCK_DGRAM, NETLINK_ROUTE)
        .unwrap();
    let r2 = sockets
        .user_socket(AF_NETLINK, net_core::netlink::SOCK_DGRAM, NETLINK_ROUTE)
        .unwrap();

    // Separate nl_table[protocol]: uevent and route can both bind portid 100.
    let a100 = SockAddrNl {
        family: AF_NETLINK as u16,
        pad: 0,
        pid: 100,
        groups: 1,
    };
    assert_eq!(sockets.user_bind(u1, a100), Ok(()));
    assert_eq!(sockets.user_bind(r1, a100), Ok(()));
    assert_eq!(
        sockets.user_bind(
            r2,
            SockAddrNl {
                family: AF_NETLINK as u16,
                pad: 0,
                pid: 100,
                groups: 0,
            },
        ),
        Err(net_core::uevent::EADDRINUSE)
    );
    // Closing r1 leaves only u1 at portid 100: route unicast to 100 must fail
    // with -ECONNREFUSED instead of injecting into the uevent socket.
    sockets.user_close(r1).unwrap();
    assert_eq!(
        sockets.user_sendmsg(
            r2,
            SockAddrNl {
                family: AF_NETLINK as u16,
                pad: 0,
                pid: 100,
                groups: 0,
            },
            b"hello",
            &mut table,
        ),
        Err(net_core::uevent::ECONNREFUSED)
    );
    // Kobject uevent broadcasts only deliver to NETLINK_KOBJECT_UEVENT listeners.
    let r2_name = sockets.user_getname(r2, false).unwrap();
    assert_eq!(
        sockets.user_bind(
            r2,
            SockAddrNl {
                family: AF_NETLINK as u16,
                pad: 0,
                pid: r2_name.pid,
                groups: 1,
            },
        ),
        Ok(())
    );
    assert_eq!(sockets.uevent_broadcast(b"add@/test\0"), 0);
    assert_eq!(
        sockets.user_recvmsg(r2, 512, MSG_DONTWAIT).unwrap_err(),
        EAGAIN
    );
    assert!(sockets.user_recvmsg(u1, 512, MSG_DONTWAIT).is_ok());

    // NETLINK_ROUTE has RTNLGRP_MAX (39) groups (8-byte LIST_MEMBERSHIPS);
    // rebinding low 32 groups preserves bits 33..=39.
    assert_eq!(
        sockets.user_setsockopt(
            r2,
            net_core::netlink::SOL_NETLINK,
            net_core::netlink::NETLINK_ADD_MEMBERSHIP,
            39,
        ),
        Ok(())
    );
    assert_eq!(
        sockets.user_setsockopt(
            r2,
            net_core::netlink::SOL_NETLINK,
            net_core::netlink::NETLINK_ADD_MEMBERSHIP,
            40,
        ),
        Err(EINVAL)
    );
    let list = sockets
        .user_list_memberships(r2, net_core::netlink::SOL_NETLINK, 8)
        .unwrap();
    assert_eq!(list.required_len, 8);
    assert_eq!(list.copy_len, 8);
    assert_eq!(u32::from_le_bytes(list.bytes[0..4].try_into().unwrap()), 1);
    assert_eq!(
        u32::from_le_bytes(list.bytes[4..8].try_into().unwrap()),
        1u32 << 6
    );
    assert_eq!(
        sockets.user_bind(
            r2,
            SockAddrNl {
                family: AF_NETLINK as u16,
                pad: 0,
                pid: r2_name.pid,
                groups: 4,
            },
        ),
        Ok(())
    );
    let list_after = sockets
        .user_list_memberships(r2, net_core::netlink::SOL_NETLINK, 8)
        .unwrap();
    assert_eq!(
        u32::from_le_bytes(list_after.bytes[0..4].try_into().unwrap()),
        4
    );
    assert_eq!(
        u32::from_le_bytes(list_after.bytes[4..8].try_into().unwrap()),
        1u32 << 6
    );
    assert_eq!(
        sockets.user_setsockopt(
            u1,
            net_core::netlink::SOL_NETLINK,
            net_core::netlink::NETLINK_ADD_MEMBERSHIP,
            33,
        ),
        Err(EINVAL)
    );

    // Unprivileged rtnetlink_bind enforces CAP_NET_ADMIN for RTNLGRP_IPV4_MROUTE_R
    // (30) and RTNLGRP_IPV6_MROUTE_R (31) in both bind() and NETLINK_ADD_MEMBERSHIP,
    // preserves group-array allocation on failure, checks bound pid mismatch before
    // rtnetlink_bind, permits NETLINK_DROP_MEMBERSHIP, and does not restrict uevent.
    sockets.user_close(r2).unwrap();
    let unpriv = Cred::new(1000, 1000);
    let r3 = sockets
        .user_socket_with_reserved_and_cred(
            AF_NETLINK,
            net_core::netlink::SOCK_DGRAM,
            NETLINK_ROUTE,
            &[],
            unpriv,
        )
        .unwrap();
    let u2 = sockets
        .user_socket_with_reserved_and_cred(
            AF_NETLINK,
            net_core::netlink::SOCK_DGRAM,
            net_core::uevent::NETLINK_KOBJECT_UEVENT,
            &[],
            unpriv,
        )
        .unwrap();
    let m4 = SockAddrNl {
        family: AF_NETLINK as u16,
        pad: 0,
        pid: 0,
        groups: 1u32 << 29,
    };
    let m6 = SockAddrNl {
        family: AF_NETLINK as u16,
        pad: 0,
        pid: 0,
        groups: 1u32 << 30,
    };
    assert_eq!(sockets.user_bind_with_cred(r3, m4, &unpriv), Err(EPERM));
    let r3_list = sockets
        .user_list_memberships(r3, net_core::netlink::SOL_NETLINK, 8)
        .unwrap();
    assert_eq!(r3_list.required_len, 8);
    assert_eq!(r3_list.bytes, [0; 8]);
    assert_eq!(sockets.user_bind_with_cred(r3, m6, &unpriv), Err(EPERM));
    assert_eq!(
        sockets.user_setsockopt_with_cred(
            r3,
            net_core::netlink::SOL_NETLINK,
            net_core::netlink::NETLINK_ADD_MEMBERSHIP,
            30,
            &unpriv,
        ),
        Err(EPERM)
    );
    assert_eq!(
        sockets.user_setsockopt_with_cred(
            r3,
            net_core::netlink::SOL_NETLINK,
            net_core::netlink::NETLINK_ADD_MEMBERSHIP,
            31,
            &unpriv,
        ),
        Err(EPERM)
    );
    assert_eq!(
        sockets.user_setsockopt_with_cred(
            r3,
            net_core::netlink::SOL_NETLINK,
            net_core::netlink::NETLINK_DROP_MEMBERSHIP,
            30,
            &unpriv,
        ),
        Ok(())
    );
    assert_eq!(
        sockets.user_bind_with_cred(
            r3,
            SockAddrNl {
                family: AF_NETLINK as u16,
                pad: 0,
                pid: 300,
                groups: 1,
            },
            &unpriv,
        ),
        Ok(())
    );
    assert_eq!(
        sockets.user_bind_with_cred(
            r3,
            SockAddrNl {
                family: AF_NETLINK as u16,
                pad: 0,
                pid: 301,
                groups: 1u32 << 29,
            },
            &unpriv,
        ),
        Err(EINVAL)
    );
    assert_eq!(sockets.user_bind_with_cred(u2, m4, &unpriv), Ok(()));
}
