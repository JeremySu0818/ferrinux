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
fn prefer_busy_poll_capability_and_boolean_normalization() {
    let (mut sockets, fd) = socket();
    let root = Cred::root();
    let user = Cred::new(1000, 1000);

    assert_eq!(
        sockets.user_socket_option(fd, SOL_SOCKET, SO_PREFER_BUSY_POLL),
        Ok(0)
    );
    for value in [2, -1] {
        assert_eq!(
            sockets.user_set_prefer_busy_poll(fd, SOL_SOCKET, SO_PREFER_BUSY_POLL, value, &root),
            Ok(())
        );
        assert_eq!(
            sockets.user_socket_option(fd, SOL_SOCKET, SO_PREFER_BUSY_POLL),
            Ok(1)
        );
    }
    let option = sockets
        .user_socket_option_bytes(fd, SOL_SOCKET, SO_PREFER_BUSY_POLL)
        .unwrap();
    assert_eq!(option.len, 4);
    assert_eq!(option.bytes, [1, 0, 0, 0, 0, 0, 0, 0]);

    assert_eq!(
        sockets.user_set_prefer_busy_poll(fd, SOL_SOCKET, SO_PREFER_BUSY_POLL, 1, &user),
        Err(EPERM)
    );
    assert_eq!(
        sockets.user_socket_option(fd, SOL_SOCKET, SO_PREFER_BUSY_POLL),
        Ok(1)
    );
    assert_eq!(
        sockets.user_set_prefer_busy_poll(fd, SOL_SOCKET, SO_PREFER_BUSY_POLL, 0, &user),
        Ok(())
    );
    assert_eq!(
        sockets.user_socket_option(fd, SOL_SOCKET, SO_PREFER_BUSY_POLL),
        Ok(0)
    );
    assert_eq!(
        sockets.user_set_prefer_busy_poll(fd, SOL_SOCKET, SO_PREFER_BUSY_POLL, -1, &user),
        Err(EPERM)
    );
    assert_eq!(
        sockets.user_socket_option(fd, SOL_SOCKET, SO_PREFER_BUSY_POLL),
        Ok(0)
    );

    assert_eq!(
        sockets.user_set_prefer_busy_poll(fd, 999, SO_PREFER_BUSY_POLL, 0, &user),
        Err(ENOPROTOOPT)
    );
    assert_eq!(
        sockets.user_set_prefer_busy_poll(fd, SOL_SOCKET, SO_BUSY_POLL, 0, &user),
        Err(ENOPROTOOPT)
    );
    assert_eq!(
        sockets.user_set_prefer_busy_poll(999, SOL_SOCKET, SO_PREFER_BUSY_POLL, 0, &user),
        Err(EBADF)
    );
}

#[test]
fn budget_growth_capability_precedes_range_and_preserves_state() {
    let (mut sockets, fd) = socket();
    let other = sockets
        .user_socket(AF_NETLINK, SOCK_RAW, NETLINK_KOBJECT_UEVENT)
        .unwrap();
    let root = Cred::root();
    let user = Cred::new(1000, 1000);

    assert_eq!(
        sockets.user_socket_option(fd, SOL_SOCKET, SO_BUSY_POLL_BUDGET),
        Err(ENOPROTOOPT)
    );
    assert_eq!(
        sockets.user_set_busy_poll_budget(fd, SOL_SOCKET, SO_BUSY_POLL_BUDGET, -1, &root),
        Err(EINVAL)
    );
    assert_eq!(
        sockets.user_set_busy_poll_budget(fd, SOL_SOCKET, SO_BUSY_POLL_BUDGET, 65536, &root),
        Err(EINVAL)
    );
    assert_eq!(
        sockets.user_set_busy_poll_budget(fd, SOL_SOCKET, SO_BUSY_POLL_BUDGET, 1, &user),
        Err(EPERM)
    );
    assert_eq!(
        sockets.user_set_busy_poll_budget(fd, SOL_SOCKET, SO_BUSY_POLL_BUDGET, 0, &user),
        Ok(())
    );

    assert_eq!(
        sockets.user_set_busy_poll_budget(fd, SOL_SOCKET, SO_BUSY_POLL_BUDGET, 10, &root),
        Ok(())
    );
    for _ in 0..2 {
        assert_eq!(
            sockets.user_set_busy_poll_budget(fd, SOL_SOCKET, SO_BUSY_POLL_BUDGET, 11, &user),
            Err(EPERM)
        );
    }
    assert_eq!(
        sockets.user_set_busy_poll_budget(fd, SOL_SOCKET, SO_BUSY_POLL_BUDGET, -1, &user),
        Err(EINVAL)
    );
    for _ in 0..2 {
        assert_eq!(
            sockets.user_set_busy_poll_budget(fd, SOL_SOCKET, SO_BUSY_POLL_BUDGET, 65536, &user),
            Err(EPERM)
        );
    }
    assert_eq!(
        sockets.user_set_busy_poll_budget(fd, SOL_SOCKET, SO_BUSY_POLL_BUDGET, 10, &user),
        Ok(())
    );
    assert_eq!(
        sockets.user_set_busy_poll_budget(fd, SOL_SOCKET, SO_BUSY_POLL_BUDGET, 9, &user),
        Ok(())
    );
    assert_eq!(
        sockets.user_set_busy_poll_budget(fd, SOL_SOCKET, SO_BUSY_POLL_BUDGET, 10, &user),
        Err(EPERM)
    );
    assert_eq!(
        sockets.user_set_busy_poll_budget(fd, SOL_SOCKET, SO_BUSY_POLL_BUDGET, 9, &user),
        Ok(())
    );
    assert_eq!(
        sockets.user_set_busy_poll_budget(fd, SOL_SOCKET, SO_BUSY_POLL_BUDGET, 0, &user),
        Ok(())
    );
    assert_eq!(
        sockets.user_set_busy_poll_budget(fd, SOL_SOCKET, SO_BUSY_POLL_BUDGET, 1, &user),
        Err(EPERM)
    );
    assert_eq!(
        sockets.user_set_busy_poll_budget(fd, SOL_SOCKET, SO_BUSY_POLL_BUDGET, 0, &user),
        Ok(())
    );

    assert_eq!(
        sockets.user_set_busy_poll_budget(other, SOL_SOCKET, SO_BUSY_POLL_BUDGET, 1, &user),
        Err(EPERM)
    );
    assert_eq!(
        sockets.user_set_busy_poll_budget(other, SOL_SOCKET, SO_BUSY_POLL_BUDGET, 0, &user),
        Ok(())
    );

    assert_eq!(
        sockets.user_set_busy_poll_budget(fd, SOL_SOCKET, SO_BUSY_POLL_BUDGET, 65535, &root),
        Ok(())
    );
    assert_eq!(
        sockets.user_set_busy_poll_budget(fd, SOL_SOCKET, SO_BUSY_POLL_BUDGET, 65535, &user),
        Ok(())
    );
    assert_eq!(
        sockets.user_set_busy_poll_budget(fd, SOL_SOCKET, SO_BUSY_POLL_BUDGET, 65536, &root),
        Err(EINVAL)
    );
    assert_eq!(
        sockets.user_set_busy_poll_budget(fd, SOL_SOCKET, SO_BUSY_POLL_BUDGET, 65535, &user),
        Ok(())
    );
}
