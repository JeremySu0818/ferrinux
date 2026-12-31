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
fn priority_range_capability_fallback_and_u32_roundtrip() {
    let (mut sockets, fd) = socket();
    let root = Cred::root();
    let user = Cred::new(1000, 1000);

    for value in [0, 6] {
        assert_eq!(
            sockets.user_set_priority(fd, SOL_SOCKET, SO_PRIORITY, value, &user),
            Ok(())
        );
        assert_eq!(
            sockets.user_socket_option(fd, SOL_SOCKET, SO_PRIORITY),
            Ok(value)
        );
    }
    for value in [7, -1] {
        assert_eq!(
            sockets.user_set_priority(fd, SOL_SOCKET, SO_PRIORITY, value, &user),
            Err(EPERM)
        );
        assert_eq!(
            sockets.user_set_priority(fd, SOL_SOCKET, SO_PRIORITY, value, &root),
            Ok(())
        );
        assert_eq!(
            sockets.user_socket_option(fd, SOL_SOCKET, SO_PRIORITY),
            Ok(value)
        );
    }
}

#[test]
fn debug_enable_requires_capability_but_clear_is_allowed() {
    let (mut sockets, fd) = socket();
    let root = Cred::root();
    let user = Cred::new(1000, 1000);

    assert_eq!(
        sockets.user_set_debug(fd, SOL_SOCKET, SO_DEBUG, 1, &root),
        Ok(())
    );
    assert_eq!(sockets.user_socket_option(fd, SOL_SOCKET, SO_DEBUG), Ok(1));

    assert_eq!(
        sockets.user_set_debug(fd, SOL_SOCKET, SO_DEBUG, 1, &user),
        Err(EACCES)
    );
    assert_eq!(sockets.user_socket_option(fd, SOL_SOCKET, SO_DEBUG), Ok(1));
    assert_eq!(
        sockets.user_set_debug(fd, SOL_SOCKET, SO_DEBUG, 0, &user),
        Ok(())
    );
    assert_eq!(sockets.user_socket_option(fd, SOL_SOCKET, SO_DEBUG), Ok(0));

    assert_eq!(
        sockets.user_set_debug(fd, SOL_SOCKET, SO_DEBUG, -1, &user),
        Err(EACCES)
    );
    assert_eq!(sockets.user_socket_option(fd, SOL_SOCKET, SO_DEBUG), Ok(0));
}
