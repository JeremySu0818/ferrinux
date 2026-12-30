use kobject::KobjectTable;
use net_core::families::NetlinkSockets;
use net_core::netlink::*;
use net_core::uevent::*;

fn request_packet(payload: &[u8]) -> Vec<u8> {
    let len = NLMSG_HDRLEN + payload.len();
    let mut packet = vec![0u8; len];
    packet[0..4].copy_from_slice(&(len as u32).to_le_bytes());
    packet[4..6].copy_from_slice(&NLMSG_MIN_TYPE.to_le_bytes());
    packet[6..8].copy_from_slice(&NLM_F_REQUEST.to_le_bytes());
    packet[8..12].copy_from_slice(&0x1234u32.to_le_bytes());
    packet[NLMSG_HDRLEN..].copy_from_slice(payload);
    packet
}

fn address(pid: u32, groups: u32) -> SockAddrNl {
    SockAddrNl {
        family: AF_NETLINK as u16,
        pad: 0,
        pid,
        groups,
    }
}

fn initialized() -> (NetlinkSockets, KobjectTable) {
    let mut netlinks = NetlinkSockets::new();
    netlinks.uevent_init().unwrap();
    (netlinks, KobjectTable::NEW)
}

#[test]
fn userspace_request_reaches_group_one_and_close_reuses_fd() {
    let (mut netlinks, mut kobj) = initialized();
    assert_eq!(
        netlinks.user_socket(AF_NETLINK, SOCK_RAW, NETLINK_KOBJECT_UEVENT),
        Ok(3)
    );
    netlinks.user_bind(3, address(100, UEVENT_GROUP)).unwrap();
    let packet = request_packet(b"probe\0");
    assert_eq!(
        netlinks.user_sendmsg(3, SockAddrNl::kernel(), &packet, &mut kobj),
        Ok(packet.len())
    );
    assert_eq!(kobj.uevent_seqnum(), 1);
    assert_eq!(netlinks.uevent_queued(100), 1);

    let received = netlinks.user_recvmsg(3, 512, MSG_DONTWAIT).unwrap();
    assert_eq!(received.copied, received.message.as_bytes().len());
    assert_eq!(received.return_len, received.copied);
    assert!(!received.truncated);
    assert_eq!(received.message.as_bytes(), b"probe\0SEQNUM=1\0");
    assert!(matches!(
        netlinks.user_recvmsg(3, 512, MSG_DONTWAIT),
        Err(EAGAIN)
    ));

    netlinks.user_close(3).unwrap();
    assert_eq!(netlinks.uevent_queued(100), 0);
    assert_eq!(
        netlinks.user_socket(AF_NETLINK, SOCK_RAW, NETLINK_KOBJECT_UEVENT),
        Ok(3)
    );
}

#[test]
fn invalid_socket_bind_and_destination_inputs_are_not_success() {
    let (mut netlinks, mut kobj) = initialized();
    assert_eq!(
        netlinks.user_socket(2, SOCK_RAW, NETLINK_KOBJECT_UEVENT),
        Err(EAFNOSUPPORT)
    );
    assert_eq!(
        netlinks.user_socket(AF_NETLINK, 1, NETLINK_KOBJECT_UEVENT),
        Err(ESOCKTNOSUPPORT)
    );
    assert_eq!(
        netlinks.user_socket(AF_NETLINK, SOCK_RAW, 14),
        Err(EPROTONOSUPPORT)
    );
    assert_eq!(
        netlinks.user_socket(AF_NETLINK, SOCK_RAW | 0x4000_0000, NETLINK_KOBJECT_UEVENT),
        Err(EINVAL)
    );
    let fd = netlinks
        .user_socket(AF_NETLINK, SOCK_RAW, NETLINK_KOBJECT_UEVENT)
        .unwrap();
    assert_eq!(netlinks.user_bind(fd, address(100, 0)), Ok(()));
    assert_eq!(
        netlinks.user_bind(
            fd,
            SockAddrNl {
                family: 2,
                ..address(100, 0)
            },
        ),
        Err(EINVAL)
    );
    assert_eq!(
        netlinks.user_sendmsg(fd, SockAddrNl::kernel(), &[], &mut kobj),
        Err(ENODATA)
    );
    let packet = request_packet(b"x");
    assert_eq!(
        netlinks.user_sendmsg(fd, address(1, 0), &packet, &mut kobj),
        Err(EOPNOTSUPP)
    );
}

#[test]
fn control_and_malformed_messages_do_not_publish_and_receive_tracks_truncation() {
    let (mut netlinks, mut kobj) = initialized();
    let fd = netlinks
        .user_socket(AF_NETLINK, SOCK_RAW, NETLINK_KOBJECT_UEVENT)
        .unwrap();
    netlinks.user_bind(fd, address(100, UEVENT_GROUP)).unwrap();

    let mut control = request_packet(b"control");
    control[6..8].copy_from_slice(&0u16.to_le_bytes());
    assert_eq!(
        netlinks.user_sendmsg(fd, SockAddrNl::kernel(), &control, &mut kobj),
        Ok(control.len())
    );
    assert_eq!(netlinks.uevent_queued(100), 0);
    assert_eq!(kobj.uevent_seqnum(), 0);

    let mut malformed = request_packet(b"bad");
    malformed[0..4].copy_from_slice(&8u32.to_le_bytes());
    assert_eq!(
        netlinks.user_sendmsg(fd, SockAddrNl::kernel(), &malformed, &mut kobj),
        Ok(malformed.len())
    );
    assert_eq!(netlinks.uevent_queued(100), 0);
    assert_eq!(kobj.uevent_seqnum(), 0);
    assert!(matches!(netlinks.user_recvmsg(fd, 512, 0), Err(EOPNOTSUPP)));

    let packet = request_packet(b"abcdef");
    netlinks
        .user_sendmsg(fd, SockAddrNl::kernel(), &packet, &mut kobj)
        .unwrap();
    let short = netlinks.user_recvmsg(fd, 2, 0).unwrap();
    assert_eq!(short.copied, 2);
    assert_eq!(short.return_len, 2);
    assert!(short.truncated);
    assert_eq!(short.message.as_bytes(), b"abcdefSEQNUM=1\0");

    let packet = request_packet(b"abcdef");
    netlinks
        .user_sendmsg(fd, SockAddrNl::kernel(), &packet, &mut kobj)
        .unwrap();
    let full = netlinks.user_recvmsg(fd, 512, MSG_TRUNC).unwrap();
    assert_eq!(full.copied, full.message.as_bytes().len());
    assert_eq!(full.return_len, full.copied);
    assert!(!full.truncated);
    assert_eq!(full.message.as_bytes(), b"abcdefSEQNUM=2\0");
}

#[test]
fn rebinding_and_autobind_collision_have_distinct_results() {
    let (mut netlinks, _kobj) = initialized();
    let first = netlinks
        .user_socket(AF_NETLINK, SOCK_RAW, NETLINK_KOBJECT_UEVENT)
        .unwrap();
    netlinks.user_bind(first, address(0, UEVENT_GROUP)).unwrap();
    assert_eq!(netlinks.user_bind(first, address(1, 0)), Ok(()));
    assert_eq!(netlinks.user_bind(first, address(2, 0)), Err(EINVAL));

    let second = netlinks
        .user_socket(AF_NETLINK, SOCK_DGRAM, NETLINK_KOBJECT_UEVENT)
        .unwrap();
    assert_eq!(
        netlinks.user_bind(second, address(1, UEVENT_GROUP)),
        Err(EADDRINUSE)
    );
    netlinks.user_close(first).unwrap();
    netlinks
        .user_bind(second, address(1, UEVENT_GROUP))
        .unwrap();
}

#[test]
fn sequence_append_failure_keeps_the_advanced_counter() {
    let mut kobj = KobjectTable::NEW;
    let mut out = [0u8; 8];
    assert_eq!(kobj.append_uevent_seqnum(b"abc", &mut out), Err(ENOMEM));
    assert_eq!(kobj.uevent_seqnum(), 1);
}
