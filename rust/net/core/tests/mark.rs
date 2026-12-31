// SPDX-License-Identifier: GPL-2.0-only
use fs_core::permission::Cred;
use net_core::families::NetlinkSockets;
use net_core::netlink::*;
use net_core::uevent::*;

fn socket() -> (NetlinkSockets, u32) {
    let mut sockets = NetlinkSockets::new();
    sockets.uevent_init().unwrap();
    let fd = sockets
        .user_socket(AF_NETLINK, SOCK_RAW, NETLINK_KOBJECT_UEVENT)
        .unwrap();
    (sockets, fd)
}

#[test]
fn mark_capability_bit_patterns_and_peer_preservation() {
    let (mut sockets, fd) = socket();
    let root = Cred::root();
    let user = Cred::new(1000, 1000);
    let address = SockAddrNl {
        family: AF_NETLINK as u16,
        pad: 0,
        pid: 1234,
        groups: 1,
    };

    assert_eq!(sockets.user_socket_option(fd, SOL_SOCKET, SO_MARK), Ok(0));
    assert_eq!(sockets.user_connect(fd, address), Ok(()));
    for value in [0, 1, 42, -1, i32::MIN, i32::MAX] {
        assert_eq!(
            sockets.user_set_mark(fd, SOL_SOCKET, SO_MARK, value, &root),
            Ok(())
        );
        assert_eq!(
            sockets.user_socket_option(fd, SOL_SOCKET, SO_MARK),
            Ok(value)
        );
        let peer = sockets.user_getname(fd, true).unwrap();
        assert_eq!(peer.pid, 1234);
        assert_eq!(peer.groups, 1);
    }
    let option = sockets
        .user_socket_option_bytes(fd, SOL_SOCKET, SO_MARK)
        .unwrap();
    assert_eq!(option.len, 4);
    assert_eq!(option.bytes, [0xff, 0xff, 0xff, 0x7f, 0, 0, 0, 0]);

    assert_eq!(
        sockets.user_set_mark(fd, SOL_SOCKET, SO_MARK, 42, &root),
        Ok(())
    );
    for value in [7, -1, 0] {
        assert_eq!(
            sockets.user_set_mark(fd, SOL_SOCKET, SO_MARK, value, &user),
            Err(EPERM)
        );
        assert_eq!(sockets.user_socket_option(fd, SOL_SOCKET, SO_MARK), Ok(42));
        let peer = sockets.user_getname(fd, true).unwrap();
        assert_eq!(peer.pid, 1234);
        assert_eq!(peer.groups, 1);
    }

    let other = sockets
        .user_socket(AF_NETLINK, SOCK_RAW, NETLINK_KOBJECT_UEVENT)
        .unwrap();
    assert_eq!(
        sockets.user_set_mark(other, SOL_SOCKET, SO_MARK, 1, &user),
        Err(EPERM)
    );
    assert_eq!(
        sockets.user_socket_option(other, SOL_SOCKET, SO_MARK),
        Ok(0)
    );
    assert_eq!(
        sockets.user_set_mark(fd, 999, SO_MARK, 0, &user),
        Err(ENOPROTOOPT)
    );
    assert_eq!(
        sockets.user_set_mark(fd, SOL_SOCKET, SO_PRIORITY, 0, &user),
        Err(ENOPROTOOPT)
    );
    assert_eq!(
        sockets.user_set_mark(999, SOL_SOCKET, SO_MARK, 0, &user),
        Err(EBADF)
    );
}
