// SPDX-License-Identifier: GPL-2.0-only
use fs_core::permission::Cred;
use kobject::KobjectTable;
use net_core::families::NetlinkSockets;
use net_core::netlink::*;
use net_core::uevent::*;

fn address(pid: u32, groups: u32) -> SockAddrNl {
    SockAddrNl {
        family: AF_NETLINK as u16,
        pad: 0,
        pid,
        groups,
    }
}

fn socket() -> (NetlinkSockets, u32) {
    let mut sockets = NetlinkSockets::new();
    sockets.uevent_init().unwrap();
    let fd = sockets
        .user_socket(AF_NETLINK, SOCK_RAW, NETLINK_KOBJECT_UEVENT)
        .unwrap();
    (sockets, fd)
}

#[test]
fn sndbuf_force_capability_normalization_and_send_limit() {
    let (mut sockets, fd) = socket();
    let other = sockets
        .user_socket(AF_NETLINK, SOCK_RAW, NETLINK_KOBJECT_UEVENT)
        .unwrap();
    let root = Cred::root();
    let user = Cred::new(1000, 1000);

    assert_eq!(
        sockets.user_socket_option(fd, SOL_SOCKET, SO_SNDBUF),
        Ok(212_992)
    );
    assert_eq!(
        sockets.user_set_socket_option(fd, SOL_SOCKET, SO_SNDBUF, i32::MAX),
        Ok(())
    );
    assert_eq!(
        sockets.user_socket_option(fd, SOL_SOCKET, SO_SNDBUF),
        Ok(8_388_608)
    );

    for value in [0, 1, 64, 1000, -1] {
        assert_eq!(
            sockets.user_set_sndbuf_force(fd, SOL_SOCKET, SO_SNDBUFFORCE, value, &root),
            Ok(())
        );
        assert_eq!(
            sockets.user_socket_option(fd, SOL_SOCKET, SO_SNDBUF),
            Ok(4_608)
        );
    }
    assert_eq!(
        sockets.user_set_sndbuf_force(fd, SOL_SOCKET, SO_SNDBUFFORCE, i32::MAX, &root),
        Ok(())
    );
    assert_eq!(
        sockets.user_socket_option(fd, SOL_SOCKET, SO_SNDBUF),
        Ok(2_147_483_646)
    );
    assert_eq!(
        sockets.user_set_sndbuf_force(fd, SOL_SOCKET, SO_SNDBUFFORCE, 1000, &root),
        Ok(())
    );
    assert_eq!(
        sockets.user_socket_option(fd, SOL_SOCKET, SO_SNDBUF),
        Ok(4_608)
    );

    for value in [1000, -1, 0] {
        assert_eq!(
            sockets.user_set_sndbuf_force(fd, SOL_SOCKET, SO_SNDBUFFORCE, value, &user),
            Err(EPERM)
        );
        assert_eq!(
            sockets.user_socket_option(fd, SOL_SOCKET, SO_SNDBUF),
            Ok(4_608)
        );
    }
    assert_eq!(
        sockets.user_set_sndbuf_force(other, SOL_SOCKET, SO_SNDBUFFORCE, 1, &user),
        Err(EPERM)
    );
    assert_eq!(
        sockets.user_socket_option(other, SOL_SOCKET, SO_SNDBUF),
        Ok(212_992)
    );

    let receiver = sockets
        .user_socket(AF_NETLINK, SOCK_RAW, NETLINK_KOBJECT_UEVENT)
        .unwrap();
    sockets.user_bind(fd, address(200, 0)).unwrap();
    sockets.user_bind(receiver, address(100, 0)).unwrap();
    let packet = vec![0x5a; 5000];
    let mut table = KobjectTable::NEW;
    assert_eq!(
        sockets.user_sendmsg(fd, address(100, 0), &packet, &mut table),
        Err(EMSGSIZE)
    );
    assert_eq!(
        sockets.user_set_sndbuf_force(fd, SOL_SOCKET, SO_SNDBUFFORCE, 10_000, &root),
        Ok(())
    );
    assert_eq!(
        sockets.user_socket_option(fd, SOL_SOCKET, SO_SNDBUF),
        Ok(20_000)
    );
    assert_eq!(
        sockets.user_sendmsg(fd, address(100, 0), &packet, &mut table),
        Ok(5000)
    );
    let received = sockets.user_recvmsg(receiver, 5000, MSG_DONTWAIT).unwrap();
    assert_eq!(received.return_len, 5000);

    assert_eq!(
        sockets.user_set_sndbuf_force(fd, 999, SO_SNDBUFFORCE, 0, &user),
        Err(ENOPROTOOPT)
    );
    assert_eq!(
        sockets.user_set_sndbuf_force(fd, SOL_SOCKET, SO_SNDBUF, 0, &user),
        Err(ENOPROTOOPT)
    );
    assert_eq!(
        sockets.user_set_sndbuf_force(999, SOL_SOCKET, SO_SNDBUFFORCE, 0, &user),
        Err(EBADF)
    );
}
