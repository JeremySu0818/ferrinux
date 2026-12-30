use net_core::families::NetlinkSockets;
use net_core::socket::{netlink_proto_init, SocketCore, PF_NETLINK};
use net_core::uevent::*;
use net_core::BootLog;

#[test]
fn uevent_socket_group_delivery_and_fifo() {
    let mut netlinks = NetlinkSockets::new();
    assert_eq!(netlinks.uevent_broadcast(b"before-init"), ENODEV);
    netlinks.uevent_init().unwrap();
    assert_eq!(netlinks.count_for(NETLINK_KOBJECT_UEVENT), 1);
    assert_eq!(netlinks.uevent_init(), Err(EEXIST));
    assert_eq!(netlinks.uevent_broadcast(b"no-listeners"), ESRCH);

    let subscribed = netlinks.uevent_listen(100, UEVENT_GROUP).unwrap();
    let unsubscribed = netlinks.uevent_listen(200, 0).unwrap();
    assert_ne!(subscribed, unsubscribed);
    assert_eq!(netlinks.uevent_broadcast(b"one"), 0);
    assert_eq!(netlinks.uevent_queued(100), 1);
    assert_eq!(netlinks.uevent_queued(200), 0);
    assert_eq!(netlinks.uevent_message(100, 0), Some(&b"one"[..]));
    assert_eq!(netlinks.uevent_pop(100).unwrap().as_bytes(), b"one");
    assert_eq!(netlinks.uevent_queued(100), 0);

    for value in [b"zero".as_slice(), b"one", b"two", b"three"] {
        assert_eq!(netlinks.uevent_broadcast(value), 0);
    }
    assert_eq!(netlinks.uevent_broadcast(b"overflow"), ENOBUFS);
    assert_eq!(netlinks.uevent_dropped(), 1);
    assert_eq!(netlinks.uevent_queued(100), UEVENT_QUEUE_LEN);
    for expected in [b"zero".as_slice(), b"one", b"two", b"three"] {
        assert_eq!(netlinks.uevent_pop(100).unwrap().as_bytes(), expected);
    }
    assert!(netlinks.uevent_pop(100).is_none());
}

struct Log(Vec<Vec<u8>>);

impl BootLog for Log {
    fn pr_info(&mut self, line: &[u8]) {
        self.0.push(line.to_vec());
    }
}

#[test]
fn netlink_family_registration_is_a_real_socket_slot() {
    let mut sockets = SocketCore::new();
    let mut log = Log(Vec::new());
    assert_eq!(netlink_proto_init(&mut sockets, &mut log), 0);
    assert!(sockets.families[PF_NETLINK as usize].is_some());
    assert_eq!(
        log.0,
        vec![b"NET: Registered PF_NETLINK/PF_ROUTE protocol family".to_vec()]
    );
    assert_eq!(netlink_proto_init(&mut sockets, &mut log), -17);
}
