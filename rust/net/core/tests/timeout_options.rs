// SPDX-License-Identifier: GPL-2.0-only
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

fn get(sockets: &mut NetlinkSockets, fd: u32, option: u32) -> (i64, i64) {
    let result = sockets.user_timeout_option(fd, SOL_SOCKET, option).unwrap();
    assert_eq!(result.len, 16);
    (
        i64::from_le_bytes(result.bytes[..8].try_into().unwrap()),
        i64::from_le_bytes(result.bytes[8..].try_into().unwrap()),
    )
}

#[test]
fn timeout_defaults_and_native_records() {
    let (mut sockets, fd) = socket();
    for option in [
        SO_RCVTIMEO_OLD,
        SO_RCVTIMEO_NEW,
        SO_SNDTIMEO_OLD,
        SO_SNDTIMEO_NEW,
    ] {
        assert_eq!(get(&mut sockets, fd, option), (0, 0));
    }
    assert_eq!(
        sockets.user_timeout_option(fd, SOL_SOCKET, SO_PEERNAME),
        Err(ENOPROTOOPT)
    );
}

#[test]
fn timeout_set_get_rounding_and_validation() {
    let (mut sockets, fd) = socket();
    assert_eq!(
        sockets.user_set_timeout(
            fd,
            SOL_SOCKET,
            SO_RCVTIMEO_OLD,
            SocketTimeval {
                tv_sec: 1,
                tv_usec: 500_000,
            },
        ),
        Ok(false)
    );
    assert_eq!(get(&mut sockets, fd, SO_RCVTIMEO_OLD), (1, 500_000));

    assert_eq!(
        sockets.user_set_timeout(
            fd,
            SOL_SOCKET,
            SO_RCVTIMEO_NEW,
            SocketTimeval {
                tv_sec: 0,
                tv_usec: 1,
            },
        ),
        Ok(false)
    );
    assert_eq!(get(&mut sockets, fd, SO_RCVTIMEO_NEW), (0, 1_000));

    for usec in [-1, 1_000_000] {
        assert_eq!(
            sockets.user_set_timeout(
                fd,
                SOL_SOCKET,
                SO_RCVTIMEO_OLD,
                SocketTimeval {
                    tv_sec: 9,
                    tv_usec: usec,
                },
            ),
            Err(EDOM)
        );
        assert_eq!(get(&mut sockets, fd, SO_RCVTIMEO_OLD), (0, 1_000));
    }

    assert_eq!(
        sockets.user_set_timeout(
            fd,
            SOL_SOCKET,
            SO_SNDTIMEO_NEW,
            SocketTimeval {
                tv_sec: -1,
                tv_usec: 0,
            },
        ),
        Ok(true)
    );
    assert_eq!(get(&mut sockets, fd, SO_SNDTIMEO_NEW), (0, 0));

    assert_eq!(
        sockets.user_set_timeout(
            fd,
            SOL_SOCKET,
            SO_RCVTIMEO_OLD,
            SocketTimeval {
                tv_sec: 0,
                tv_usec: 0,
            },
        ),
        Ok(false)
    );
    assert_eq!(get(&mut sockets, fd, SO_RCVTIMEO_OLD), (0, 0));

    assert_eq!(
        sockets.user_set_timeout(
            fd,
            SOL_SOCKET,
            SO_RCVTIMEO_OLD,
            SocketTimeval {
                tv_sec: i64::MAX,
                tv_usec: 0,
            },
        ),
        Ok(false)
    );
    assert_eq!(get(&mut sockets, fd, SO_RCVTIMEO_OLD), (0, 0));
}

#[test]
fn timeout_clamp_threshold_matches_pin() {
    let (mut sockets, fd) = socket();
    let threshold = MAX_SCHEDULE_TIMEOUT / 1000 - 1;
    assert_eq!(
        sockets.user_set_timeout(
            fd,
            SOL_SOCKET,
            SO_RCVTIMEO_OLD,
            SocketTimeval {
                tv_sec: threshold - 1,
                tv_usec: 999_999,
            },
        ),
        Ok(false)
    );
    assert_eq!(get(&mut sockets, fd, SO_RCVTIMEO_OLD), (threshold, 0));
    assert_eq!(
        sockets.user_set_timeout(
            fd,
            SOL_SOCKET,
            SO_RCVTIMEO_OLD,
            SocketTimeval {
                tv_sec: threshold,
                tv_usec: 0,
            },
        ),
        Ok(false)
    );
    assert_eq!(get(&mut sockets, fd, SO_RCVTIMEO_OLD), (0, 0));
}
