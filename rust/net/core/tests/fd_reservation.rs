use net_core::families::NetlinkSockets;
use net_core::netlink::{AF_NETLINK, SOCK_RAW};
use net_core::uevent::NETLINK_KOBJECT_UEVENT;

#[test]
fn reserved_file_descriptors_are_skipped_and_reused() {
    let mut sockets = NetlinkSockets::new();
    sockets.uevent_init().unwrap();
    assert_eq!(
        sockets.user_socket_with_reserved(AF_NETLINK, SOCK_RAW, NETLINK_KOBJECT_UEVENT, &[3]),
        Ok(4)
    );
    assert_eq!(
        sockets.user_socket_with_reserved(AF_NETLINK, SOCK_RAW, NETLINK_KOBJECT_UEVENT, &[3, 4],),
        Ok(5)
    );
    sockets.user_close(4).unwrap();
    assert_eq!(
        sockets.user_socket_with_reserved(AF_NETLINK, SOCK_RAW, NETLINK_KOBJECT_UEVENT, &[3]),
        Ok(4)
    );
}
