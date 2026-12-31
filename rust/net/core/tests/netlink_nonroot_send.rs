use fs_core::permission::Cred;
use kobject::KobjectTable;
use net_core::families::NetlinkSockets;
use net_core::netlink::{
    SliceMessage, SockAddrNl, AF_NETLINK, MSG_DONTWAIT, NETLINK_EXT_ACK, NETLINK_ROUTE,
    NLMSGERR_ATTR_MSG, NLMSG_ERROR, NLMSG_MIN_TYPE, NLM_F_ACK, NLM_F_ACK_TLVS, NLM_F_REQUEST,
    SOCK_DGRAM, SOCK_NONBLOCK, SOL_NETLINK,
};
use net_core::uevent::{EAGAIN, EPERM, NETLINK_KOBJECT_UEVENT};

fn build_uevent_req() -> [u8; 24] {
    let mut msg = [0u8; 24];
    msg[0..4].copy_from_slice(&24u32.to_le_bytes());
    msg[4..6].copy_from_slice(&NLMSG_MIN_TYPE.to_le_bytes());
    msg[6..8].copy_from_slice(&(NLM_F_REQUEST | NLM_F_ACK).to_le_bytes());
    msg[8..12].copy_from_slice(&7u32.to_le_bytes());
    msg[16..21].copy_from_slice(b"a@/x\0");
    msg
}

#[test]
fn nonroot_connect_and_explicit_send_require_cap_net_admin_without_autobind() {
    let mut sockets = NetlinkSockets::new();
    sockets.uevent_init().unwrap();
    let mut kobj = KobjectTable::NEW;
    let root = Cred::root();
    let unpriv = Cred::new(1000, 1000);

    let srv = sockets
        .user_socket_with_reserved_and_cred(
            AF_NETLINK,
            SOCK_DGRAM | SOCK_NONBLOCK,
            NETLINK_KOBJECT_UEVENT,
            &[],
            root,
        )
        .unwrap();
    sockets
        .user_bind(
            srv,
            SockAddrNl {
                family: AF_NETLINK as u16,
                pad: 0,
                pid: 100,
                groups: 1,
            },
        )
        .unwrap();

    let su = sockets
        .user_socket_with_reserved_and_cred(
            AF_NETLINK,
            SOCK_DGRAM | SOCK_NONBLOCK,
            NETLINK_KOBJECT_UEVENT,
            &[],
            unpriv,
        )
        .unwrap();
    let sr = sockets
        .user_socket_with_reserved_and_cred(
            AF_NETLINK,
            SOCK_DGRAM | SOCK_NONBLOCK,
            NETLINK_ROUTE,
            &[],
            unpriv,
        )
        .unwrap();

    let grp1 = SockAddrNl::group_one();
    let peer = SockAddrNl {
        family: AF_NETLINK as u16,
        pad: 0,
        pid: 100,
        groups: 0,
    };

    assert_eq!(
        sockets.user_connect_with_cred(su, grp1, &unpriv),
        Err(EPERM)
    );
    assert_eq!(
        sockets.user_connect_with_cred(su, peer, &unpriv),
        Err(EPERM)
    );
    assert_eq!(
        sockets.user_connect_with_cred(sr, grp1, &unpriv),
        Err(EPERM)
    );

    let req = build_uevent_req();
    let msg = SliceMessage::new(&req);
    assert_eq!(
        sockets.user_sendmsg_scattered_with_cred_and_dst(su, grp1, true, &msg, &mut kobj, &unpriv),
        Err(EPERM)
    );
    assert_eq!(
        sockets.user_sendmsg_scattered_with_cred_and_dst(su, peer, true, &msg, &mut kobj, &unpriv),
        Err(EPERM)
    );
    assert_eq!(
        sockets.user_sendmsg_scattered_with_cred_and_dst(sr, peer, true, &msg, &mut kobj, &unpriv),
        Err(EPERM)
    );

    // None of the rejected calls may autobind the sender or deliver packets.
    assert_eq!(sockets.user_getname(su, false).unwrap().pid, 0);
    assert_eq!(
        sockets.user_recvmsg(srv, 128, MSG_DONTWAIT).unwrap_err(),
        EAGAIN
    );

    // Root-authorized pre-connected socket may still send without msg_name after setuid.
    let sp = sockets
        .user_socket_with_reserved_and_cred(
            AF_NETLINK,
            SOCK_DGRAM | SOCK_NONBLOCK,
            NETLINK_KOBJECT_UEVENT,
            &[],
            root,
        )
        .unwrap();
    sockets.user_connect_with_cred(sp, grp1, &root).unwrap();
    let dst = sockets.user_connected_destination(sp).unwrap();
    assert_eq!(
        sockets.user_sendmsg_scattered_with_cred_and_dst(sp, dst, false, &msg, &mut kobj, &unpriv),
        Ok(req.len())
    );
    assert_eq!(
        sockets
            .user_recvmsg(srv, 128, MSG_DONTWAIT)
            .unwrap()
            .return_len,
        req.len()
    );
}

#[test]
fn uevent_kernel_input_requires_cap_sys_admin_on_sender_and_opener() {
    let mut sockets = NetlinkSockets::new();
    sockets.uevent_init().unwrap();
    let mut kobj = KobjectTable::NEW;
    let root = Cred::root();
    let unpriv = Cred::new(1000, 1000);

    let srv = sockets
        .user_socket_with_reserved_and_cred(
            AF_NETLINK,
            SOCK_DGRAM | SOCK_NONBLOCK,
            NETLINK_KOBJECT_UEVENT,
            &[],
            root,
        )
        .unwrap();
    sockets
        .user_bind(
            srv,
            SockAddrNl {
                family: AF_NETLINK as u16,
                pad: 0,
                pid: 100,
                groups: 1,
            },
        )
        .unwrap();

    // Unprivileged sender on root-opened socket gets -EPERM ACK + extack and
    // does not broadcast or bump seqnum.
    let su = sockets
        .user_socket_with_reserved_and_cred(
            AF_NETLINK,
            SOCK_DGRAM | SOCK_NONBLOCK,
            NETLINK_KOBJECT_UEVENT,
            &[],
            root,
        )
        .unwrap();
    sockets
        .user_setsockopt(su, SOL_NETLINK, NETLINK_EXT_ACK, 1)
        .unwrap();
    let req = build_uevent_req();
    let msg = SliceMessage::new(&req);
    assert_eq!(
        sockets.user_sendmsg_scattered_with_cred_and_dst(
            su,
            SockAddrNl::kernel(),
            true,
            &msg,
            &mut kobj,
            &unpriv
        ),
        Ok(req.len())
    );
    let ack = sockets.user_recvmsg(su, 128, MSG_DONTWAIT).unwrap();
    let bytes = ack.message.as_bytes();
    assert_eq!(bytes.len(), 84);
    assert_eq!(u16::from_le_bytes([bytes[4], bytes[5]]), NLMSG_ERROR);
    assert_ne!(u16::from_le_bytes([bytes[6], bytes[7]]) & NLM_F_ACK_TLVS, 0);
    assert_eq!(i32::from_le_bytes(bytes[16..20].try_into().unwrap()), EPERM);
    assert_eq!(
        u16::from_le_bytes([bytes[46], bytes[47]]),
        NLMSGERR_ATTR_MSG
    );
    assert_eq!(&bytes[48..81], b"missing CAP_SYS_ADMIN capability\0");
    assert_eq!(
        sockets.user_recvmsg(srv, 128, MSG_DONTWAIT).unwrap_err(),
        EAGAIN
    );

    // Unprivileged opener + privileged sender without NETLINK_SKB_DST also
    // fails __netlink_ns_capable (file_ns_capable).
    let su_open = sockets
        .user_socket_with_reserved_and_cred(
            AF_NETLINK,
            SOCK_DGRAM | SOCK_NONBLOCK,
            NETLINK_KOBJECT_UEVENT,
            &[],
            unpriv,
        )
        .unwrap();
    assert_eq!(
        sockets.user_sendmsg_scattered_with_cred_and_dst(
            su_open,
            SockAddrNl::kernel(),
            false,
            &msg,
            &mut kobj,
            &root
        ),
        Ok(req.len())
    );
    let ack2 = sockets.user_recvmsg(su_open, 128, MSG_DONTWAIT).unwrap();
    assert_eq!(
        i32::from_le_bytes(ack2.message.as_bytes()[16..20].try_into().unwrap()),
        EPERM
    );
    assert_eq!(
        sockets.user_recvmsg(srv, 128, MSG_DONTWAIT).unwrap_err(),
        EAGAIN
    );
}
