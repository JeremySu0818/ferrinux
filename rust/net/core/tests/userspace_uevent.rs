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

struct SegmentedMessage<'a> {
    parts: &'a [&'a [u8]],
}

impl MessageSource for SegmentedMessage<'_> {
    fn len(&self) -> usize {
        self.parts.iter().map(|part| part.len()).sum()
    }

    fn validate(&self) -> Result<(), i32> {
        Ok(())
    }

    fn copy_to(&self, offset: usize, out: &mut [u8]) -> Result<(), i32> {
        let len = self.len();
        if offset > len || out.len() > len - offset {
            return Err(EFAULT);
        }
        if out.is_empty() {
            return Ok(());
        }
        let mut skip = offset;
        let mut written = 0;
        for part in self.parts {
            if skip >= part.len() {
                skip -= part.len();
                continue;
            }
            let take = core::cmp::min(out.len() - written, part.len() - skip);
            out[written..written + take].copy_from_slice(&part[skip..skip + take]);
            written += take;
            skip = 0;
            if written == out.len() {
                return Ok(());
            }
        }
        Err(EFAULT)
    }
}

struct SegmentedSink<'a> {
    parts: &'a mut [&'a mut [u8]],
}

impl MessageSink for SegmentedSink<'_> {
    fn len(&self) -> usize {
        self.parts.iter().map(|part| part.len()).sum()
    }

    fn write(&mut self, bytes: &[u8]) -> Result<(), i32> {
        if bytes.len() > self.len() {
            return Err(EFAULT);
        }
        let mut written = 0;
        for part in self.parts.iter_mut() {
            let take = core::cmp::min(part.len(), bytes.len() - written);
            if take == 0 {
                continue;
            }
            part[..take].copy_from_slice(&bytes[written..written + take]);
            written += take;
            if written == bytes.len() {
                return Ok(());
            }
        }
        if written == bytes.len() {
            Ok(())
        } else {
            Err(EFAULT)
        }
    }
}

struct FailingSink;

impl MessageSink for FailingSink {
    fn len(&self) -> usize {
        32
    }

    fn write(&mut self, _bytes: &[u8]) -> Result<(), i32> {
        Err(EFAULT)
    }
}

struct InvalidMessage;

impl MessageSource for InvalidMessage {
    fn len(&self) -> usize {
        32
    }

    fn validate(&self) -> Result<(), i32> {
        Err(EFAULT)
    }

    fn copy_to(&self, _offset: usize, _out: &mut [u8]) -> Result<(), i32> {
        Err(EFAULT)
    }
}

struct OversizedMessage;

impl MessageSource for OversizedMessage {
    fn len(&self) -> usize {
        NETLINK_SNDBUF - NETLINK_SNDBUF_RESERVE + 1
    }

    fn validate(&self) -> Result<(), i32> {
        Ok(())
    }

    fn copy_to(&self, _offset: usize, _out: &mut [u8]) -> Result<(), i32> {
        Err(EFAULT)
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
        netlinks.user_sendmsg(fd, address(1, 2), &packet, &mut kobj),
        Err(ECONNREFUSED)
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
fn rebinding_and_explicit_collision_have_distinct_results() {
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

#[test]
fn socket_type_and_nonblocking_receive() {
    let (mut sockets, _) = initialized();
    assert_eq!(
        sockets.user_socket(AF_NETLINK, 10, NETLINK_KOBJECT_UEVENT),
        Err(ESOCKTNOSUPPORT)
    );
    assert_eq!(
        sockets.user_socket(AF_NETLINK, 11, NETLINK_KOBJECT_UEVENT),
        Err(EINVAL)
    );
    assert_eq!(sockets.user_socket(99, 0x1000, 0), Err(EINVAL));
    let fd = sockets
        .user_socket(AF_NETLINK, SOCK_RAW | SOCK_NONBLOCK, NETLINK_KOBJECT_UEVENT)
        .unwrap();
    assert!(matches!(sockets.user_recvmsg(fd, 1, 0), Err(EAGAIN)));
    sockets.user_close(fd).unwrap();
    let reused = sockets
        .user_socket(AF_NETLINK, SOCK_RAW, NETLINK_KOBJECT_UEVENT)
        .unwrap();
    assert!(matches!(
        sockets.user_recvmsg(reused, 1, 0),
        Err(EOPNOTSUPP)
    ));
}

#[test]
fn peek_and_oob_preserve_the_head() {
    let (mut sockets, _) = initialized();
    let fd = sockets
        .user_socket(AF_NETLINK, SOCK_RAW, NETLINK_KOBJECT_UEVENT)
        .unwrap();
    sockets.user_bind(fd, address(100, 1)).unwrap();
    sockets.uevent_broadcast(b"first");
    sockets.uevent_broadcast(b"second");
    let peek = sockets.user_recvmsg(fd, 2, MSG_PEEK | MSG_TRUNC).unwrap();
    assert_eq!((peek.copied, peek.return_len), (2, 5));
    assert_eq!(sockets.uevent_queued(100), 2);
    assert!(matches!(
        sockets.user_recvmsg(fd, 9, MSG_OOB),
        Err(EOPNOTSUPP)
    ));
    assert_eq!(
        sockets.user_recvmsg(fd, 9, 0).unwrap().message.as_bytes(),
        b"first"
    );
    assert_eq!(sockets.uevent_queued(100), 1);
}

#[test]
fn broadcast_copies_remaining_skb_before_aligned_pull() {
    let (mut sockets, mut table) = initialized();
    let fd = sockets
        .user_socket(AF_NETLINK, SOCK_RAW, NETLINK_KOBJECT_UEVENT)
        .unwrap();
    sockets.user_bind(fd, address(100, 1)).unwrap();
    let mut packet = request_packet(b"A");
    packet.extend_from_slice(&[0, 0, 0]);
    packet.extend(request_packet(b"B"));
    sockets
        .user_sendmsg(fd, SockAddrNl::kernel(), &packet, &mut table)
        .unwrap();
    let first = [packet[16..].to_vec(), b"SEQNUM=1\0".to_vec()].concat();
    assert_eq!(sockets.uevent_message(100, 0), Some(first.as_slice()));
    assert_eq!(sockets.uevent_message(100, 1), Some(&b"BSEQNUM=2\0"[..]));
}

#[test]
fn header_counts_against_limit_and_error_returns_to_sender_only() {
    let (mut sockets, mut table) = initialized();
    let fd = sockets
        .user_socket(AF_NETLINK, SOCK_RAW, NETLINK_KOBJECT_UEVENT)
        .unwrap();
    sockets.user_bind(fd, address(100, 1)).unwrap();
    sockets.uevent_listen(200, 1).unwrap();
    for n in [2023, 2024] {
        let packet = request_packet(&vec![b'X'; n]);
        assert_eq!(
            sockets.user_sendmsg(fd, SockAddrNl::kernel(), &packet, &mut table),
            Ok(packet.len())
        );
    }
    assert_eq!(table.uevent_seqnum(), 2);
    assert_eq!(sockets.uevent_queued(200), 1);
    assert_eq!(sockets.uevent_pop(100).unwrap().as_bytes().len(), 2032);
    let reply = sockets.uevent_pop(100).unwrap();
    let bytes = reply.as_bytes();
    assert_eq!(bytes.len(), 2060);
    assert_eq!(&bytes[4..8], &[2, 0, 0, 0]);
    assert_eq!(&bytes[16..20], &EINVAL.to_le_bytes());
    assert_eq!(&bytes[20..], request_packet(&[b'X'; 2024]));
}

#[test]
fn success_ack_follows_broadcast_and_overrun_precedes_data() {
    let (mut sockets, mut table) = initialized();
    let fd = sockets
        .user_socket(AF_NETLINK, SOCK_RAW, NETLINK_KOBJECT_UEVENT)
        .unwrap();
    sockets.user_bind(fd, address(100, 1)).unwrap();
    let mut request = request_packet(b"hello");
    request[6] |= NLM_F_ACK as u8;
    sockets
        .user_sendmsg(fd, SockAddrNl::kernel(), &request, &mut table)
        .unwrap();
    let event = sockets.user_recvmsg(fd, 128, 0).unwrap().message;
    assert_eq!(event.groups, 1);
    let ack = sockets.user_recvmsg(fd, 128, 0).unwrap().message;
    assert_eq!(ack.groups, 0);
    assert_eq!(
        &ack.as_bytes()[..20],
        &[36, 0, 0, 0, 2, 0, 0, 1, 0x34, 0x12, 0, 0, 100, 0, 0, 0, 0, 0, 0, 0]
    );
    assert_eq!(&ack.as_bytes()[20..], &request[..16]);
    for _ in 0..UEVENT_QUEUE_LEN {
        sockets.uevent_broadcast(b"pending");
    }
    assert_eq!(sockets.uevent_broadcast(b"dropped"), ENOBUFS);
    assert!(matches!(sockets.user_recvmsg(fd, 128, 0), Err(ENOBUFS)));
    assert_eq!(sockets.uevent_queued(100), UEVENT_QUEUE_LEN);
    assert_eq!(
        sockets.user_recvmsg(fd, 128, 0).unwrap().message.as_bytes(),
        b"pending"
    );
}

#[test]
fn oob_inline_option_tracks_boolean_state() {
    let (mut sockets, _table) = initialized();
    let fd = sockets
        .user_socket(AF_NETLINK, SOCK_RAW, NETLINK_KOBJECT_UEVENT)
        .unwrap();
    assert_eq!(
        sockets.user_socket_option(fd, SOL_SOCKET, SO_OOBINLINE),
        Ok(0)
    );
    assert_eq!(
        sockets.user_set_socket_option(fd, SOL_SOCKET, SO_OOBINLINE, 1),
        Ok(())
    );
    assert_eq!(
        sockets.user_socket_option(fd, SOL_SOCKET, SO_OOBINLINE),
        Ok(1)
    );
    assert_eq!(
        sockets.user_set_socket_option(fd, SOL_SOCKET, SO_OOBINLINE, 0),
        Ok(())
    );
    assert_eq!(
        sockets.user_socket_option(fd, SOL_SOCKET, SO_OOBINLINE),
        Ok(0)
    );
    assert_eq!(
        sockets.user_set_socket_option(fd, SOL_SOCKET, SO_OOBINLINE, 2),
        Ok(())
    );
    assert_eq!(
        sockets.user_socket_option(fd, SOL_SOCKET, SO_OOBINLINE),
        Ok(1)
    );
    assert_eq!(
        sockets.user_set_socket_option(fd, 999, SO_OOBINLINE, 1),
        Err(ENOPROTOOPT)
    );
    assert_eq!(
        sockets.user_set_socket_option(fd, SOL_SOCKET, 999, 1),
        Err(ENOPROTOOPT)
    );
}

#[test]
fn reuse_options_follow_netlink_sockopt_rules() {
    let (mut sockets, _table) = initialized();
    let fd = sockets
        .user_socket(AF_NETLINK, SOCK_RAW, NETLINK_KOBJECT_UEVENT)
        .unwrap();
    assert_eq!(
        sockets.user_socket_option(fd, SOL_SOCKET, SO_REUSEADDR),
        Ok(0)
    );
    assert_eq!(
        sockets.user_socket_option(fd, SOL_SOCKET, SO_REUSEPORT),
        Ok(0)
    );
    for (value, expected) in [(1, 1), (0, 0), (2, 1), (-1, 1)] {
        assert_eq!(
            sockets.user_set_socket_option(fd, SOL_SOCKET, SO_REUSEADDR, value),
            Ok(())
        );
        assert_eq!(
            sockets.user_socket_option(fd, SOL_SOCKET, SO_REUSEADDR),
            Ok(expected)
        );
    }
    assert_eq!(
        sockets.user_set_socket_option(fd, SOL_SOCKET, SO_REUSEPORT, 1),
        Err(EOPNOTSUPP)
    );
    assert_eq!(
        sockets.user_socket_option(fd, SOL_SOCKET, SO_REUSEPORT),
        Ok(0)
    );
    assert_eq!(
        sockets.user_set_socket_option(fd, SOL_SOCKET, SO_REUSEPORT, -1),
        Err(EOPNOTSUPP)
    );
    assert_eq!(
        sockets.user_set_socket_option(fd, SOL_SOCKET, SO_REUSEPORT, 0),
        Ok(())
    );
    assert_eq!(
        sockets.user_socket_option(fd, SOL_SOCKET, SO_REUSEPORT),
        Ok(0)
    );
    assert_eq!(
        sockets.user_set_socket_option(fd, 999, SO_REUSEADDR, 1),
        Err(ENOPROTOOPT)
    );
    assert_eq!(
        sockets.user_set_socket_option(fd, SOL_SOCKET, 999, 1),
        Err(ENOPROTOOPT)
    );
}

#[test]
fn reuseaddr_does_not_change_netlink_portid_collision() {
    let (mut sockets, _table) = initialized();
    let first = sockets
        .user_socket(AF_NETLINK, SOCK_RAW, NETLINK_KOBJECT_UEVENT)
        .unwrap();
    let second = sockets
        .user_socket(AF_NETLINK, SOCK_RAW, NETLINK_KOBJECT_UEVENT)
        .unwrap();
    assert_eq!(
        sockets.user_set_socket_option(first, SOL_SOCKET, SO_REUSEADDR, 1),
        Ok(())
    );
    sockets.user_bind(first, address(100, 0)).unwrap();
    assert_eq!(sockets.user_bind(second, address(100, 0)), Err(EADDRINUSE));
}

#[test]
fn linger_option_preserves_record_and_timeout_state() {
    let (mut sockets, _table) = initialized();
    let fd = sockets
        .user_socket(AF_NETLINK, SOCK_RAW, NETLINK_KOBJECT_UEVENT)
        .unwrap();
    let words = |option: UserSocketOption| {
        let onoff = i32::from_le_bytes(option.bytes[..4].try_into().unwrap());
        let time = i32::from_le_bytes(option.bytes[4..].try_into().unwrap());
        (onoff, time, option.len)
    };
    assert_eq!(
        words(
            sockets
                .user_socket_option_bytes(fd, SOL_SOCKET, SO_LINGER)
                .unwrap()
        ),
        (0, 0, 8)
    );
    sockets
        .user_set_linger(
            fd,
            SOL_SOCKET,
            Linger {
                l_onoff: 1,
                l_linger: 5,
            },
        )
        .unwrap();
    assert_eq!(
        words(
            sockets
                .user_socket_option_bytes(fd, SOL_SOCKET, SO_LINGER)
                .unwrap()
        ),
        (1, 5, 8)
    );
    sockets
        .user_set_linger(
            fd,
            SOL_SOCKET,
            Linger {
                l_onoff: 0,
                l_linger: 0,
            },
        )
        .unwrap();
    assert_eq!(
        words(
            sockets
                .user_socket_option_bytes(fd, SOL_SOCKET, SO_LINGER)
                .unwrap()
        ),
        (0, 5, 8)
    );
    sockets
        .user_set_linger(
            fd,
            SOL_SOCKET,
            Linger {
                l_onoff: 2,
                l_linger: -1,
            },
        )
        .unwrap();
    // LONG_MAX / 1000, truncated to the C int record field.
    assert_eq!(
        words(
            sockets
                .user_socket_option_bytes(fd, SOL_SOCKET, SO_LINGER)
                .unwrap()
        ),
        (1, -1511828489, 8)
    );
    sockets
        .user_set_linger(
            fd,
            SOL_SOCKET,
            Linger {
                l_onoff: 0,
                l_linger: 123,
            },
        )
        .unwrap();
    assert_eq!(
        words(
            sockets
                .user_socket_option_bytes(fd, SOL_SOCKET, SO_LINGER)
                .unwrap()
        ),
        (0, -1511828489, 8)
    );
    sockets
        .user_set_linger(
            fd,
            SOL_SOCKET,
            Linger {
                l_onoff: 1,
                l_linger: 11,
            },
        )
        .unwrap();
    assert_eq!(
        words(
            sockets
                .user_socket_option_bytes(fd, SOL_SOCKET, SO_LINGER)
                .unwrap()
        ),
        (1, 11, 8)
    );
    assert_eq!(
        words(
            sockets
                .user_socket_option_bytes(fd, SOL_SOCKET, SO_TYPE)
                .unwrap()
        ),
        (SOCK_RAW as i32, 0, 4)
    );
    assert_eq!(
        sockets.user_set_linger(
            fd,
            999,
            Linger {
                l_onoff: 1,
                l_linger: 1,
            },
        ),
        Err(ENOPROTOOPT)
    );
}

#[test]
fn broadcast_and_keepalive_options_track_boolean_state() {
    let (mut sockets, _table) = initialized();
    let fd = sockets
        .user_socket(AF_NETLINK, SOCK_RAW, NETLINK_KOBJECT_UEVENT)
        .unwrap();
    for optname in [SO_BROADCAST, SO_KEEPALIVE] {
        assert_eq!(sockets.user_socket_option(fd, SOL_SOCKET, optname), Ok(0));
        for (value, expected) in [(1, 1), (0, 0), (2, 1), (-1, 1)] {
            assert_eq!(
                sockets.user_set_socket_option(fd, SOL_SOCKET, optname, value),
                Ok(())
            );
            assert_eq!(
                sockets.user_socket_option(fd, SOL_SOCKET, optname),
                Ok(expected)
            );
        }
    }
    assert_eq!(
        sockets.user_set_socket_option(fd, 999, SO_BROADCAST, 1),
        Err(ENOPROTOOPT)
    );
    assert_eq!(
        sockets.user_set_socket_option(fd, SOL_SOCKET, 999, 1),
        Err(ENOPROTOOPT)
    );
}

#[test]
fn rxq_ovfl_option_tracks_valbool_state() {
    let (mut sockets, _table) = initialized();
    let fd = sockets
        .user_socket(AF_NETLINK, SOCK_RAW, NETLINK_KOBJECT_UEVENT)
        .unwrap();
    assert_eq!(
        sockets.user_socket_option(fd, SOL_SOCKET, SO_RXQ_OVFL),
        Ok(0)
    );
    for (value, expected) in [(1, 1), (2, 1), (0, 0), (-1, 1)] {
        assert_eq!(
            sockets.user_set_socket_option(fd, SOL_SOCKET, SO_RXQ_OVFL, value),
            Ok(())
        );
        assert_eq!(
            sockets.user_socket_option(fd, SOL_SOCKET, SO_RXQ_OVFL),
            Ok(expected)
        );
    }
    let option = sockets
        .user_socket_option_bytes(fd, SOL_SOCKET, SO_RXQ_OVFL)
        .unwrap();
    assert_eq!(option.len, 4);
    assert_eq!(option.bytes, [1, 0, 0, 0, 0, 0, 0, 0]);
    assert_eq!(
        sockets.user_set_socket_option(fd, 999, SO_RXQ_OVFL, 1),
        Err(ENOPROTOOPT)
    );
    assert_eq!(
        sockets.user_socket_option(fd, SOL_SOCKET, 999),
        Err(ENOPROTOOPT)
    );
}

#[test]
fn wifi_status_option_tracks_valbool_state() {
    let (mut sockets, _table) = initialized();
    let fd = sockets
        .user_socket(AF_NETLINK, SOCK_RAW, NETLINK_KOBJECT_UEVENT)
        .unwrap();
    assert_eq!(
        sockets.user_socket_option(fd, SOL_SOCKET, SO_WIFI_STATUS),
        Ok(0)
    );
    for (value, expected) in [(1, 1), (2, 1), (0, 0), (-1, 1)] {
        assert_eq!(
            sockets.user_set_socket_option(fd, SOL_SOCKET, SO_WIFI_STATUS, value),
            Ok(())
        );
        assert_eq!(
            sockets.user_socket_option(fd, SOL_SOCKET, SO_WIFI_STATUS),
            Ok(expected)
        );
    }
    let option = sockets
        .user_socket_option_bytes(fd, SOL_SOCKET, SO_WIFI_STATUS)
        .unwrap();
    assert_eq!(option.len, 4);
    assert_eq!(option.bytes, [1, 0, 0, 0, 0, 0, 0, 0]);
    assert_eq!(
        sockets.user_set_socket_option(fd, 999, SO_WIFI_STATUS, 1),
        Err(ENOPROTOOPT)
    );
    assert_eq!(
        sockets.user_socket_option(fd, SOL_SOCKET, 999),
        Err(ENOPROTOOPT)
    );
}

#[test]
fn nofcs_option_tracks_valbool_state() {
    let (mut sockets, _table) = initialized();
    let fd = sockets
        .user_socket(AF_NETLINK, SOCK_RAW, NETLINK_KOBJECT_UEVENT)
        .unwrap();
    assert_eq!(sockets.user_socket_option(fd, SOL_SOCKET, SO_NOFCS), Ok(0));
    for (value, expected) in [(1, 1), (2, 1), (0, 0), (-1, 1)] {
        assert_eq!(
            sockets.user_set_socket_option(fd, SOL_SOCKET, SO_NOFCS, value),
            Ok(())
        );
        assert_eq!(
            sockets.user_socket_option(fd, SOL_SOCKET, SO_NOFCS),
            Ok(expected)
        );
    }
    let option = sockets
        .user_socket_option_bytes(fd, SOL_SOCKET, SO_NOFCS)
        .unwrap();
    assert_eq!(option.len, 4);
    assert_eq!(option.bytes, [1, 0, 0, 0, 0, 0, 0, 0]);
    assert_eq!(
        sockets.user_set_socket_option(fd, 999, SO_NOFCS, 1),
        Err(ENOPROTOOPT)
    );
    assert_eq!(
        sockets.user_socket_option(fd, SOL_SOCKET, 999),
        Err(ENOPROTOOPT)
    );
}

#[test]
fn rcvmark_option_tracks_valbool_state() {
    let (mut sockets, _table) = initialized();
    let fd = sockets
        .user_socket(AF_NETLINK, SOCK_RAW, NETLINK_KOBJECT_UEVENT)
        .unwrap();
    assert_eq!(
        sockets.user_socket_option(fd, SOL_SOCKET, SO_RCVMARK),
        Ok(0)
    );
    for (value, expected) in [(1, 1), (2, 1), (0, 0), (-1, 1)] {
        assert_eq!(
            sockets.user_set_socket_option(fd, SOL_SOCKET, SO_RCVMARK, value),
            Ok(())
        );
        assert_eq!(
            sockets.user_socket_option(fd, SOL_SOCKET, SO_RCVMARK),
            Ok(expected)
        );
    }
    let option = sockets
        .user_socket_option_bytes(fd, SOL_SOCKET, SO_RCVMARK)
        .unwrap();
    assert_eq!(option.len, 4);
    assert_eq!(option.bytes, [1, 0, 0, 0, 0, 0, 0, 0]);
    assert_eq!(
        sockets.user_set_socket_option(fd, 999, SO_RCVMARK, 1),
        Err(ENOPROTOOPT)
    );
    assert_eq!(
        sockets.user_socket_option(fd, SOL_SOCKET, 999),
        Err(ENOPROTOOPT)
    );
}

#[test]
fn rcvpriority_option_tracks_valbool_state() {
    let (mut sockets, _table) = initialized();
    let fd = sockets
        .user_socket(AF_NETLINK, SOCK_RAW, NETLINK_KOBJECT_UEVENT)
        .unwrap();
    assert_eq!(
        sockets.user_socket_option(fd, SOL_SOCKET, SO_RCVPRIORITY),
        Ok(0)
    );
    for (value, expected) in [(1, 1), (2, 1), (0, 0), (-1, 1)] {
        assert_eq!(
            sockets.user_set_socket_option(fd, SOL_SOCKET, SO_RCVPRIORITY, value),
            Ok(())
        );
        assert_eq!(
            sockets.user_socket_option(fd, SOL_SOCKET, SO_RCVPRIORITY),
            Ok(expected)
        );
    }
    let option = sockets
        .user_socket_option_bytes(fd, SOL_SOCKET, SO_RCVPRIORITY)
        .unwrap();
    assert_eq!(option.len, 4);
    assert_eq!(option.bytes, [1, 0, 0, 0, 0, 0, 0, 0]);
    assert_eq!(
        sockets.user_set_socket_option(fd, 999, SO_RCVPRIORITY, 1),
        Err(ENOPROTOOPT)
    );
    assert_eq!(
        sockets.user_socket_option(fd, SOL_SOCKET, 999),
        Err(ENOPROTOOPT)
    );
}

#[test]
fn buflock_option_preserves_mask_and_rejects_invalid_bits() {
    let (mut sockets, _table) = initialized();
    let fd = sockets
        .user_socket(AF_NETLINK, SOCK_RAW, NETLINK_KOBJECT_UEVENT)
        .unwrap();
    assert_eq!(
        sockets.user_socket_option(fd, SOL_SOCKET, SO_BUF_LOCK),
        Ok(0)
    );
    for (value, expected) in [(1, 1), (2, 2), (3, 3), (0, 0)] {
        assert_eq!(
            sockets.user_set_socket_option(fd, SOL_SOCKET, SO_BUF_LOCK, value),
            Ok(())
        );
        assert_eq!(
            sockets.user_socket_option(fd, SOL_SOCKET, SO_BUF_LOCK),
            Ok(expected)
        );
    }
    assert_eq!(
        sockets.user_set_socket_option(fd, SOL_SOCKET, SO_BUF_LOCK, 3),
        Ok(())
    );
    let option = sockets
        .user_socket_option_bytes(fd, SOL_SOCKET, SO_BUF_LOCK)
        .unwrap();
    assert_eq!(option.len, 4);
    assert_eq!(option.bytes, [3, 0, 0, 0, 0, 0, 0, 0]);
    assert_eq!(
        sockets.user_set_socket_option(fd, SOL_SOCKET, SO_BUF_LOCK, 0),
        Ok(())
    );
    for value in [4, -1] {
        assert_eq!(
            sockets.user_set_socket_option(fd, SOL_SOCKET, SO_BUF_LOCK, value),
            Err(EINVAL)
        );
        assert_eq!(
            sockets.user_socket_option(fd, SOL_SOCKET, SO_BUF_LOCK),
            Ok(0)
        );
    }
    assert_eq!(
        sockets.user_set_socket_option(fd, SOL_SOCKET, SO_SNDBUF, 4608),
        Ok(())
    );
    assert_eq!(
        sockets.user_socket_option(fd, SOL_SOCKET, SO_BUF_LOCK),
        Ok(1)
    );
    assert_eq!(
        sockets.user_set_socket_option(fd, SOL_SOCKET, SO_BUF_LOCK, 2),
        Ok(())
    );
    assert_eq!(
        sockets.user_socket_option(fd, SOL_SOCKET, SO_BUF_LOCK),
        Ok(2)
    );
    assert_eq!(
        sockets.user_set_socket_option(fd, 999, SO_BUF_LOCK, 1),
        Err(ENOPROTOOPT)
    );
    assert_eq!(
        sockets.user_socket_option(fd, SOL_SOCKET, 999),
        Err(ENOPROTOOPT)
    );
}

#[test]
fn lockfilter_option_enforces_locked_transition() {
    let (mut sockets, _table) = initialized();
    let fd = sockets
        .user_socket(AF_NETLINK, SOCK_RAW, NETLINK_KOBJECT_UEVENT)
        .unwrap();
    assert_eq!(
        sockets.user_socket_option(fd, SOL_SOCKET, SO_LOCK_FILTER),
        Ok(0)
    );
    assert_eq!(
        sockets.user_set_socket_option(fd, SOL_SOCKET, SO_LOCK_FILTER, 0),
        Ok(())
    );
    assert_eq!(
        sockets.user_socket_option(fd, SOL_SOCKET, SO_LOCK_FILTER),
        Ok(0)
    );
    assert_eq!(
        sockets.user_set_socket_option(fd, SOL_SOCKET, SO_LOCK_FILTER, 1),
        Ok(())
    );
    assert_eq!(
        sockets.user_socket_option(fd, SOL_SOCKET, SO_LOCK_FILTER),
        Ok(1)
    );
    let option = sockets
        .user_socket_option_bytes(fd, SOL_SOCKET, SO_LOCK_FILTER)
        .unwrap();
    assert_eq!(option.len, 4);
    assert_eq!(option.bytes, [1, 0, 0, 0, 0, 0, 0, 0]);
    assert_eq!(
        sockets.user_set_socket_option(fd, SOL_SOCKET, SO_LOCK_FILTER, 0),
        Err(EPERM)
    );
    assert_eq!(
        sockets.user_socket_option(fd, SOL_SOCKET, SO_LOCK_FILTER),
        Ok(1)
    );
    assert_eq!(
        sockets.user_set_socket_option(fd, SOL_SOCKET, SO_LOCK_FILTER, 2),
        Ok(())
    );
    assert_eq!(
        sockets.user_socket_option(fd, SOL_SOCKET, SO_LOCK_FILTER),
        Ok(1)
    );
    assert_eq!(
        sockets.user_set_socket_option(fd, SOL_SOCKET, SO_LOCK_FILTER, 0),
        Err(EPERM)
    );
    let other = sockets
        .user_socket(AF_NETLINK, SOCK_RAW, NETLINK_KOBJECT_UEVENT)
        .unwrap();
    assert_eq!(
        sockets.user_socket_option(other, SOL_SOCKET, SO_LOCK_FILTER),
        Ok(0)
    );
    assert_eq!(
        sockets.user_set_socket_option(fd, 999, SO_LOCK_FILTER, 1),
        Err(ENOPROTOOPT)
    );
    assert_eq!(
        sockets.user_socket_option(fd, SOL_SOCKET, 999),
        Err(ENOPROTOOPT)
    );
}

#[test]
fn select_err_queue_option_tracks_valbool_state() {
    let (mut sockets, _table) = initialized();
    let fd = sockets
        .user_socket(AF_NETLINK, SOCK_RAW, NETLINK_KOBJECT_UEVENT)
        .unwrap();
    assert_eq!(
        sockets.user_socket_option(fd, SOL_SOCKET, SO_SELECT_ERR_QUEUE),
        Ok(0)
    );
    for (value, expected) in [(1, 1), (2, 1), (0, 0), (-1, 1)] {
        assert_eq!(
            sockets.user_set_socket_option(fd, SOL_SOCKET, SO_SELECT_ERR_QUEUE, value),
            Ok(())
        );
        assert_eq!(
            sockets.user_socket_option(fd, SOL_SOCKET, SO_SELECT_ERR_QUEUE),
            Ok(expected)
        );
    }
    let option = sockets
        .user_socket_option_bytes(fd, SOL_SOCKET, SO_SELECT_ERR_QUEUE)
        .unwrap();
    assert_eq!(option.len, 4);
    assert_eq!(option.bytes, [1, 0, 0, 0, 0, 0, 0, 0]);
    let other = sockets
        .user_socket(AF_NETLINK, SOCK_RAW, NETLINK_KOBJECT_UEVENT)
        .unwrap();
    assert_eq!(
        sockets.user_socket_option(other, SOL_SOCKET, SO_SELECT_ERR_QUEUE),
        Ok(0)
    );
    assert_eq!(
        sockets.user_set_socket_option(fd, 999, SO_SELECT_ERR_QUEUE, 1),
        Err(ENOPROTOOPT)
    );
    assert_eq!(
        sockets.user_socket_option(fd, SOL_SOCKET, 999),
        Err(ENOPROTOOPT)
    );
}

#[test]
fn timestamp_options_follow_pinned_flag_transitions() {
    let (mut sockets, _table) = initialized();
    let fd = sockets
        .user_socket(AF_NETLINK, SOCK_RAW, NETLINK_KOBJECT_UEVENT)
        .unwrap();
    let gets = |sockets: &mut NetlinkSockets, fd: u32| {
        [
            sockets
                .user_socket_option(fd, SOL_SOCKET, SO_TIMESTAMP_OLD)
                .unwrap(),
            sockets
                .user_socket_option(fd, SOL_SOCKET, SO_TIMESTAMPNS_OLD)
                .unwrap(),
            sockets
                .user_socket_option(fd, SOL_SOCKET, SO_TIMESTAMP_NEW)
                .unwrap(),
            sockets
                .user_socket_option(fd, SOL_SOCKET, SO_TIMESTAMPNS_NEW)
                .unwrap(),
        ]
    };
    assert_eq!(gets(&mut sockets, fd), [0; 4]);
    for (opt, value, expected) in [
        (SO_TIMESTAMP_OLD, 1, [1, 0, 0, 0]),
        (SO_TIMESTAMP_NEW, 1, [0, 0, 1, 0]),
        (SO_TIMESTAMPNS_OLD, 1, [0, 1, 0, 0]),
        (SO_TIMESTAMPNS_NEW, 1, [0, 0, 1, 1]),
        (SO_TIMESTAMP_OLD, 0, [0, 0, 0, 0]),
        (SO_TIMESTAMP_NEW, 1, [0, 0, 1, 0]),
        (SO_TIMESTAMP_OLD, 1, [1, 0, 0, 0]),
        (SO_TIMESTAMPNS_NEW, 1, [0, 0, 1, 1]),
        (SO_TIMESTAMPNS_NEW, 0, [0, 0, 0, 0]),
        (SO_TIMESTAMPNS_OLD, 2, [0, 1, 0, 0]),
        (SO_TIMESTAMP_NEW, -1, [0, 0, 1, 0]),
    ] {
        assert_eq!(
            sockets.user_set_socket_option(fd, SOL_SOCKET, opt, value),
            Ok(())
        );
        assert_eq!(gets(&mut sockets, fd), expected);
    }
    let socket = sockets.user_sockets[(fd - 3) as usize].unwrap();
    assert!(socket.rcv_tstamp);
    assert!(!socket.rcv_tstamp_ns);
    assert!(socket.tstamp_new);
    assert!(socket.timestamp);
    assert_eq!(
        sockets.user_set_socket_option(fd, SOL_SOCKET, SO_TIMESTAMP_OLD, 0),
        Ok(())
    );
    let socket = sockets.user_sockets[(fd - 3) as usize].unwrap();
    assert!(!socket.rcv_tstamp);
    assert!(!socket.rcv_tstamp_ns);
    assert!(socket.tstamp_new);
    assert!(socket.timestamp);
    assert_eq!(gets(&mut sockets, fd), [0; 4]);
    assert_eq!(
        sockets.user_set_socket_option(fd, SOL_SOCKET, SO_TIMESTAMPNS_OLD, 2),
        Ok(())
    );
    assert_eq!(gets(&mut sockets, fd), [0, 1, 0, 0]);
    let option = sockets
        .user_socket_option_bytes(fd, SOL_SOCKET, SO_TIMESTAMPNS_OLD)
        .unwrap();
    assert_eq!(option.len, 4);
    assert_eq!(option.bytes, [1, 0, 0, 0, 0, 0, 0, 0]);
    let other = sockets
        .user_socket(AF_NETLINK, SOCK_RAW, NETLINK_KOBJECT_UEVENT)
        .unwrap();
    assert_eq!(gets(&mut sockets, other), [0; 4]);
    assert_eq!(
        sockets.user_set_socket_option(fd, 999, SO_TIMESTAMP_OLD, 1),
        Err(ENOPROTOOPT)
    );
    assert_eq!(
        sockets.user_socket_option(fd, SOL_SOCKET, 999),
        Err(ENOPROTOOPT)
    );
}

#[test]
fn incoming_cpu_option_preserves_signed_state() {
    let (mut sockets, _table) = initialized();
    let fd = sockets
        .user_socket(AF_NETLINK, SOCK_RAW, NETLINK_KOBJECT_UEVENT)
        .unwrap();
    assert_eq!(
        sockets.user_socket_option(fd, SOL_SOCKET, SO_INCOMING_CPU),
        Ok(-1)
    );
    for value in [0, 3, -1, i32::MAX, i32::MIN, 1] {
        assert_eq!(
            sockets.user_set_socket_option(fd, SOL_SOCKET, SO_INCOMING_CPU, value),
            Ok(())
        );
        assert_eq!(
            sockets.user_socket_option(fd, SOL_SOCKET, SO_INCOMING_CPU),
            Ok(value)
        );
    }
    let option = sockets
        .user_socket_option_bytes(fd, SOL_SOCKET, SO_INCOMING_CPU)
        .unwrap();
    assert_eq!(option.len, 4);
    assert_eq!(option.bytes, [1, 0, 0, 0, 0, 0, 0, 0]);
    let other = sockets
        .user_socket(AF_NETLINK, SOCK_RAW, NETLINK_KOBJECT_UEVENT)
        .unwrap();
    assert_eq!(
        sockets.user_socket_option(other, SOL_SOCKET, SO_INCOMING_CPU),
        Ok(-1)
    );
    assert_eq!(
        sockets.user_set_socket_option(fd, 999, SO_INCOMING_CPU, 0),
        Err(ENOPROTOOPT)
    );
    assert_eq!(
        sockets.user_socket_option(fd, SOL_SOCKET, 999),
        Err(ENOPROTOOPT)
    );
    assert_eq!(
        sockets.user_socket_option(fd, SOL_SOCKET, SO_INCOMING_CPU),
        Ok(1)
    );
}

#[test]
fn busy_poll_option_preserves_nonnegative_state() {
    let (mut sockets, _table) = initialized();
    let fd = sockets
        .user_socket(AF_NETLINK, SOCK_RAW, NETLINK_KOBJECT_UEVENT)
        .unwrap();
    assert_eq!(
        sockets.user_socket_option(fd, SOL_SOCKET, SO_BUSY_POLL),
        Ok(0)
    );
    for value in [0, 1, 7, i32::MAX] {
        assert_eq!(
            sockets.user_set_socket_option(fd, SOL_SOCKET, SO_BUSY_POLL, value),
            Ok(())
        );
        assert_eq!(
            sockets.user_socket_option(fd, SOL_SOCKET, SO_BUSY_POLL),
            Ok(value)
        );
    }
    for value in [-1, i32::MIN] {
        assert_eq!(
            sockets.user_set_socket_option(fd, SOL_SOCKET, SO_BUSY_POLL, value),
            Err(EINVAL)
        );
        assert_eq!(
            sockets.user_socket_option(fd, SOL_SOCKET, SO_BUSY_POLL),
            Ok(i32::MAX)
        );
    }
    let option = sockets
        .user_socket_option_bytes(fd, SOL_SOCKET, SO_BUSY_POLL)
        .unwrap();
    assert_eq!(option.len, 4);
    assert_eq!(option.bytes, [0xff, 0xff, 0xff, 0x7f, 0, 0, 0, 0]);
    let other = sockets
        .user_socket(AF_NETLINK, SOCK_RAW, NETLINK_KOBJECT_UEVENT)
        .unwrap();
    assert_eq!(
        sockets.user_socket_option(other, SOL_SOCKET, SO_BUSY_POLL),
        Ok(0)
    );
    assert_eq!(
        sockets.user_set_socket_option(fd, 999, SO_BUSY_POLL, 0),
        Err(ENOPROTOOPT)
    );
    assert_eq!(
        sockets.user_socket_option(fd, 999, SO_BUSY_POLL),
        Err(ENOPROTOOPT)
    );
    assert_eq!(
        sockets.user_set_socket_option(fd, SOL_SOCKET, 999, 0),
        Err(ENOPROTOOPT)
    );
    assert_eq!(
        sockets.user_socket_option(fd, SOL_SOCKET, 999),
        Err(ENOPROTOOPT)
    );
    assert_eq!(
        sockets.user_set_socket_option(fd, SOL_SOCKET, SO_BUSY_POLL, 0),
        Ok(())
    );
    assert_eq!(
        sockets.user_socket_option(fd, SOL_SOCKET, SO_BUSY_POLL),
        Ok(0)
    );
}

#[test]
fn cnx_advice_set_is_netlink_noop() {
    let (mut sockets, _table) = initialized();
    let fd = sockets
        .user_socket(AF_NETLINK, SOCK_RAW, NETLINK_KOBJECT_UEVENT)
        .unwrap();
    assert_eq!(
        sockets.user_socket_option(fd, SOL_SOCKET, SO_CNX_ADVICE),
        Err(ENOPROTOOPT)
    );
    assert_eq!(
        sockets.user_set_socket_option(fd, SOL_SOCKET, SO_BUSY_POLL, 7),
        Ok(())
    );
    for value in [0, 1, 2, -1, i32::MAX, i32::MIN] {
        assert_eq!(
            sockets.user_set_socket_option(fd, SOL_SOCKET, SO_CNX_ADVICE, value),
            Ok(())
        );
        assert_eq!(
            sockets.user_socket_option(fd, SOL_SOCKET, SO_CNX_ADVICE),
            Err(ENOPROTOOPT)
        );
        assert_eq!(
            sockets.user_socket_option(fd, SOL_SOCKET, SO_BUSY_POLL),
            Ok(7)
        );
    }
    assert_eq!(
        sockets.user_set_socket_option(fd, 999, SO_CNX_ADVICE, 1),
        Err(ENOPROTOOPT)
    );
    assert_eq!(
        sockets.user_socket_option(fd, 999, SO_CNX_ADVICE),
        Err(ENOPROTOOPT)
    );
    assert_eq!(
        sockets.user_set_socket_option(fd, SOL_SOCKET, 999, 1),
        Err(ENOPROTOOPT)
    );
    assert_eq!(
        sockets.user_socket_option(fd, SOL_SOCKET, 999),
        Err(ENOPROTOOPT)
    );
    assert_eq!(
        sockets.user_socket_option(fd, SOL_SOCKET, SO_BUSY_POLL),
        Ok(7)
    );
}

#[test]
fn devmem_dontneed_rejects_non_tcp_before_token_validation() {
    let (mut sockets, _table) = initialized();
    let fd = sockets
        .user_socket(AF_NETLINK, SOCK_RAW, NETLINK_KOBJECT_UEVENT)
        .unwrap();
    assert_eq!(
        sockets.user_socket_option(fd, SOL_SOCKET, SO_DEVMEM_DONTNEED),
        Err(ENOPROTOOPT)
    );
    assert_eq!(
        sockets.user_set_socket_option(fd, SOL_SOCKET, SO_BUSY_POLL, 7),
        Ok(())
    );
    for value in [0, 1, -1, i32::MAX, i32::MIN] {
        assert_eq!(
            sockets.user_set_socket_option(fd, SOL_SOCKET, SO_DEVMEM_DONTNEED, value),
            Err(EBADF)
        );
        assert_eq!(
            sockets.user_socket_option(fd, SOL_SOCKET, SO_BUSY_POLL),
            Ok(7)
        );
    }
    assert_eq!(
        sockets.user_set_socket_option(fd, 999, SO_DEVMEM_DONTNEED, 1),
        Err(ENOPROTOOPT)
    );
    assert_eq!(
        sockets.user_socket_option(fd, 999, SO_DEVMEM_DONTNEED),
        Err(ENOPROTOOPT)
    );
    assert_eq!(
        sockets.user_set_socket_option(fd, SOL_SOCKET, 999, 1),
        Err(ENOPROTOOPT)
    );
    assert_eq!(
        sockets.user_socket_option(fd, SOL_SOCKET, 999),
        Err(ENOPROTOOPT)
    );
}

#[test]
fn incoming_napi_id_defaults_to_zero() {
    let (mut sockets, _table) = initialized();
    let fd = sockets
        .user_socket(AF_NETLINK, SOCK_RAW, NETLINK_KOBJECT_UEVENT)
        .unwrap();
    assert_eq!(
        sockets.user_socket_option(fd, SOL_SOCKET, SO_INCOMING_NAPI_ID),
        Ok(0)
    );
    let option = sockets
        .user_socket_option_bytes(fd, SOL_SOCKET, SO_INCOMING_NAPI_ID)
        .unwrap();
    assert_eq!(option.len, 4);
    assert_eq!(option.bytes, [0; 8]);
    assert_eq!(
        sockets.user_set_socket_option(fd, SOL_SOCKET, SO_BUSY_POLL, 7),
        Ok(())
    );
    for value in [0, 1, -1, i32::MAX, i32::MIN] {
        assert_eq!(
            sockets.user_set_socket_option(fd, SOL_SOCKET, SO_INCOMING_NAPI_ID, value),
            Err(ENOPROTOOPT)
        );
        assert_eq!(
            sockets.user_socket_option(fd, SOL_SOCKET, SO_INCOMING_NAPI_ID),
            Ok(0)
        );
    }
    assert_eq!(
        sockets.user_set_socket_option(fd, 999, SO_INCOMING_NAPI_ID, 1),
        Err(ENOPROTOOPT)
    );
    assert_eq!(
        sockets.user_socket_option(fd, 999, SO_INCOMING_NAPI_ID),
        Err(ENOPROTOOPT)
    );
    assert_eq!(
        sockets.user_set_socket_option(fd, SOL_SOCKET, 999, 1),
        Err(ENOPROTOOPT)
    );
    assert_eq!(
        sockets.user_socket_option(fd, SOL_SOCKET, 999),
        Err(ENOPROTOOPT)
    );
    assert_eq!(
        sockets.user_socket_option(fd, SOL_SOCKET, SO_BUSY_POLL),
        Ok(7)
    );
}

#[test]
fn devmem_unsupported_options_preserve_import_errors() {
    let (mut sockets, _table) = initialized();
    let fd = sockets
        .user_socket(AF_NETLINK, SOCK_RAW, NETLINK_KOBJECT_UEVENT)
        .unwrap();
    assert_eq!(
        sockets.user_set_socket_option(fd, SOL_SOCKET, SO_BUSY_POLL, 7),
        Ok(())
    );
    for optname in [SO_DEVMEM_LINEAR, SO_DEVMEM_DMABUF] {
        assert_eq!(
            sockets.user_socket_option(fd, SOL_SOCKET, optname),
            Err(ENOPROTOOPT)
        );
        for value in [0, 1, -1, i32::MAX, i32::MIN] {
            assert_eq!(
                sockets.user_set_socket_option(fd, SOL_SOCKET, optname, value),
                Err(ENOPROTOOPT)
            );
        }
        assert_eq!(
            sockets.user_set_socket_option(fd, 999, optname, 1),
            Err(ENOPROTOOPT)
        );
        assert_eq!(
            sockets.user_socket_option(fd, 999, optname),
            Err(ENOPROTOOPT)
        );
    }
    assert_eq!(
        sockets.user_set_socket_option(fd, SOL_SOCKET, 999, 1),
        Err(ENOPROTOOPT)
    );
    assert_eq!(
        sockets.user_socket_option(fd, SOL_SOCKET, 999),
        Err(ENOPROTOOPT)
    );
    assert_eq!(
        sockets.user_socket_option(fd, SOL_SOCKET, SO_BUSY_POLL),
        Ok(7)
    );
}

#[test]
fn unsupported_family_options_preserve_pinned_errors() {
    let (mut sockets, _table) = initialized();
    let fd = sockets
        .user_socket(AF_NETLINK, SOCK_RAW, NETLINK_KOBJECT_UEVENT)
        .unwrap();
    assert_eq!(
        sockets.user_socket_option(fd, SOL_SOCKET, SO_ZEROCOPY),
        Ok(0)
    );
    assert_eq!(
        sockets.user_socket_option(fd, SOL_SOCKET, SO_TXREHASH),
        Err(EOPNOTSUPP)
    );
    for optname in [SO_ZEROCOPY, SO_TXREHASH] {
        for value in [0, 1, -1, 2, i32::MIN, i32::MAX] {
            assert_eq!(
                sockets.user_set_socket_option(fd, SOL_SOCKET, optname, value),
                Err(EOPNOTSUPP)
            );
        }
        assert_eq!(
            sockets.user_set_socket_option(fd, 999, optname, 1),
            Err(ENOPROTOOPT)
        );
        assert_eq!(
            sockets.user_socket_option(fd, 999, optname),
            Err(ENOPROTOOPT)
        );
    }
    let option = sockets
        .user_socket_option_bytes(fd, SOL_SOCKET, SO_ZEROCOPY)
        .unwrap();
    assert_eq!(option.len, 4);
    assert_eq!(option.bytes, [0; 8]);
    assert_eq!(
        sockets.user_socket_option_bytes(fd, SOL_SOCKET, SO_TXREHASH),
        Err(EOPNOTSUPP)
    );
    assert_eq!(
        sockets.user_set_socket_option(fd, SOL_SOCKET, 999, 1),
        Err(ENOPROTOOPT)
    );
    assert_eq!(
        sockets.user_socket_option(fd, SOL_SOCKET, 999),
        Err(ENOPROTOOPT)
    );
    assert_eq!(
        sockets.user_socket_option(fd, SOL_SOCKET, SO_ZEROCOPY),
        Ok(0)
    );
}

#[test]
fn reserve_mem_option_preserves_unsupported_family_errors() {
    let (mut sockets, _table) = initialized();
    let fd = sockets
        .user_socket(AF_NETLINK, SOCK_RAW, NETLINK_KOBJECT_UEVENT)
        .unwrap();
    assert_eq!(
        sockets.user_socket_option(fd, SOL_SOCKET, SO_RESERVE_MEM),
        Ok(0)
    );
    for value in [0, 1, SZ_1G] {
        assert_eq!(
            sockets.user_set_socket_option(fd, SOL_SOCKET, SO_RESERVE_MEM, value),
            Err(EOPNOTSUPP)
        );
        assert_eq!(
            sockets.user_socket_option(fd, SOL_SOCKET, SO_RESERVE_MEM),
            Ok(0)
        );
    }
    for value in [-1, SZ_1G + 1, i32::MIN, i32::MAX] {
        assert_eq!(
            sockets.user_set_socket_option(fd, SOL_SOCKET, SO_RESERVE_MEM, value),
            Err(EINVAL)
        );
        assert_eq!(
            sockets.user_socket_option(fd, SOL_SOCKET, SO_RESERVE_MEM),
            Ok(0)
        );
    }
    let option = sockets
        .user_socket_option_bytes(fd, SOL_SOCKET, SO_RESERVE_MEM)
        .unwrap();
    assert_eq!(option.len, 4);
    assert_eq!(option.bytes, [0; 8]);
    assert_eq!(
        sockets.user_set_socket_option(fd, 999, SO_RESERVE_MEM, 0),
        Err(ENOPROTOOPT)
    );
    assert_eq!(
        sockets.user_socket_option(fd, 999, SO_RESERVE_MEM),
        Err(ENOPROTOOPT)
    );
    assert_eq!(
        sockets.user_set_socket_option(fd, SOL_SOCKET, 999, 0),
        Err(ENOPROTOOPT)
    );
    assert_eq!(
        sockets.user_socket_option(fd, SOL_SOCKET, 999),
        Err(ENOPROTOOPT)
    );
}

#[test]
fn peer_name_option_preserves_address_and_length_rules() {
    let (mut sockets, _table) = initialized();
    let fd = sockets
        .user_socket(AF_NETLINK, SOCK_RAW, NETLINK_KOBJECT_UEVENT)
        .unwrap();
    let option = sockets.user_peer_name_option(fd, 12).unwrap();
    assert_eq!(option.address, address(0, 0));
    assert_eq!(option.copy_len, 12);
    for (input_len, expected) in [(4, 4), (0, 0)] {
        let option = sockets.user_peer_name_option(fd, input_len).unwrap();
        assert_eq!(option.address, address(0, 0));
        assert_eq!(option.copy_len, expected);
    }
    assert_eq!(sockets.user_peer_name_option(fd, 13), Err(EINVAL));
    assert_eq!(sockets.user_peer_name_option(fd, -1), Err(EINVAL));
    assert_eq!(sockets.user_connect(fd, address(123, 1)), Ok(()));
    let option = sockets.user_peer_name_option(fd, 12).unwrap();
    assert_eq!(option.address, address(123, 1));
    assert_eq!(option.copy_len, 12);
    assert_eq!(sockets.user_peer_name_option(999, 12), Err(ENOTCONN));
}

#[test]
fn lowat_options_follow_pinned_normalization_and_errors() {
    let (mut sockets, _table) = initialized();
    let fd = sockets
        .user_socket(AF_NETLINK, SOCK_RAW, NETLINK_KOBJECT_UEVENT)
        .unwrap();
    assert_eq!(
        sockets.user_socket_option(fd, SOL_SOCKET, SO_RCVLOWAT),
        Ok(1)
    );
    assert_eq!(
        sockets.user_socket_option(fd, SOL_SOCKET, SO_SNDLOWAT),
        Ok(1)
    );
    for (value, expected) in [(0, 1), (7, 7), (-1, i32::MAX), (2, 2)] {
        assert_eq!(
            sockets.user_set_socket_option(fd, SOL_SOCKET, SO_RCVLOWAT, value),
            Ok(())
        );
        assert_eq!(
            sockets.user_socket_option(fd, SOL_SOCKET, SO_RCVLOWAT),
            Ok(expected)
        );
    }
    for value in [1, 0, -1] {
        assert_eq!(
            sockets.user_set_socket_option(fd, SOL_SOCKET, SO_SNDLOWAT, value),
            Err(ENOPROTOOPT)
        );
    }
    assert_eq!(
        sockets.user_socket_option(fd, SOL_SOCKET, SO_SNDLOWAT),
        Ok(1)
    );
    assert_eq!(
        sockets.user_set_socket_option(fd, 999, SO_RCVLOWAT, 1),
        Err(ENOPROTOOPT)
    );
}

#[test]
fn dont_route_and_no_check_options_track_boolean_state() {
    let (mut sockets, _table) = initialized();
    let fd = sockets
        .user_socket(AF_NETLINK, SOCK_RAW, NETLINK_KOBJECT_UEVENT)
        .unwrap();
    for optname in [SO_DONTROUTE, SO_NO_CHECK] {
        assert_eq!(sockets.user_socket_option(fd, SOL_SOCKET, optname), Ok(0));
        for (value, expected) in [(1, 1), (0, 0), (2, 1), (-1, 1)] {
            assert_eq!(
                sockets.user_set_socket_option(fd, SOL_SOCKET, optname, value),
                Ok(())
            );
            assert_eq!(
                sockets.user_socket_option(fd, SOL_SOCKET, optname),
                Ok(expected)
            );
        }
    }
    assert_eq!(
        sockets.user_set_socket_option(fd, 999, SO_DONTROUTE, 1),
        Err(ENOPROTOOPT)
    );
    assert_eq!(
        sockets.user_set_socket_option(fd, SOL_SOCKET, 999, 1),
        Err(ENOPROTOOPT)
    );
}

#[test]
fn bsdcompat_option_is_the_pinned_noop_with_zero_read() {
    let (mut sockets, _table) = initialized();
    let fd = sockets
        .user_socket(AF_NETLINK, SOCK_RAW, NETLINK_KOBJECT_UEVENT)
        .unwrap();
    assert_eq!(
        sockets.user_socket_option(fd, SOL_SOCKET, SO_BSDCOMPAT),
        Ok(0)
    );
    for value in [0, 1, 2, -1, i32::MIN, i32::MAX] {
        assert_eq!(
            sockets.user_set_socket_option(fd, SOL_SOCKET, SO_BSDCOMPAT, value),
            Ok(())
        );
        assert_eq!(
            sockets.user_socket_option(fd, SOL_SOCKET, SO_BSDCOMPAT),
            Ok(0)
        );
    }
    let option = sockets
        .user_socket_option_bytes(fd, SOL_SOCKET, SO_BSDCOMPAT)
        .unwrap();
    assert_eq!(option.len, 4);
    assert_eq!(option.bytes, [0; 8]);
    assert_eq!(
        sockets.user_set_socket_option(fd, 999, SO_BSDCOMPAT, 1),
        Err(ENOPROTOOPT)
    );
    assert_eq!(
        sockets.user_socket_option(fd, SOL_SOCKET, 999),
        Err(ENOPROTOOPT)
    );
}

#[test]
fn sndbuf_option_normalizes_and_drives_send_limit() {
    let (mut sockets, mut table) = initialized();
    let sender = sockets
        .user_socket(AF_NETLINK, SOCK_RAW, NETLINK_KOBJECT_UEVENT)
        .unwrap();
    let receiver = sockets
        .user_socket(AF_NETLINK, SOCK_RAW, NETLINK_KOBJECT_UEVENT)
        .unwrap();
    sockets.user_bind(sender, address(200, 0)).unwrap();
    sockets.user_bind(receiver, address(100, 0)).unwrap();
    assert_eq!(
        sockets.user_socket_option(sender, SOL_SOCKET, SO_SNDBUF),
        Ok(212_992)
    );
    for (value, expected) in [
        (0, 4_608),
        (1, 4_608),
        (2_305, 4_610),
        (4_096, 8_192),
        (4_194_304, 8_388_608),
        (4_194_305, 8_388_608),
        (-1, 8_388_608),
        (i32::MIN, 8_388_608),
        (i32::MAX, 8_388_608),
    ] {
        assert_eq!(
            sockets.user_set_socket_option(sender, SOL_SOCKET, SO_SNDBUF, value),
            Ok(())
        );
        assert_eq!(
            sockets.user_socket_option(sender, SOL_SOCKET, SO_SNDBUF),
            Ok(expected)
        );
    }

    assert_eq!(
        sockets.user_set_socket_option(sender, SOL_SOCKET, SO_SNDBUF, 0),
        Ok(())
    );
    let packet = vec![0x5a; 8192];
    let destination = address(100, 0);
    assert_eq!(
        sockets.user_sendmsg(sender, destination, &packet, &mut table),
        Err(EMSGSIZE)
    );
    assert_eq!(
        sockets.user_set_socket_option(sender, SOL_SOCKET, SO_SNDBUF, 8192),
        Ok(())
    );
    assert_eq!(
        sockets.user_socket_option(sender, SOL_SOCKET, SO_SNDBUF),
        Ok(16_384)
    );
    assert_eq!(
        sockets.user_sendmsg(sender, destination, &packet, &mut table),
        Ok(8192)
    );
    let received = sockets.user_recvmsg(receiver, 8192, MSG_DONTWAIT).unwrap();
    assert_eq!(received.return_len, 8192);
    assert_eq!(received.message.as_bytes(), packet.as_slice());
    assert_eq!(received.message.portid, 200);
    assert_eq!(
        sockets.user_set_socket_option(sender, 999, SO_SNDBUF, 1),
        Err(ENOPROTOOPT)
    );
}

#[test]
fn peekoff_option_is_unsupported_for_netlink() {
    let (mut sockets, _table) = initialized();
    let fd = sockets
        .user_socket(AF_NETLINK, SOCK_RAW, NETLINK_KOBJECT_UEVENT)
        .unwrap();
    assert_eq!(
        sockets.user_socket_option(fd, SOL_SOCKET, SO_PEEK_OFF),
        Err(EOPNOTSUPP)
    );
    for value in [0, 1, -1, i32::MIN, i32::MAX] {
        assert_eq!(
            sockets.user_set_socket_option(fd, SOL_SOCKET, SO_PEEK_OFF, value),
            Err(EOPNOTSUPP)
        );
    }
    assert_eq!(
        sockets.user_set_socket_option(fd, 999, SO_PEEK_OFF, 1),
        Err(ENOPROTOOPT)
    );
    assert_eq!(
        sockets.user_socket_option(fd, SOL_SOCKET, 999),
        Err(ENOPROTOOPT)
    );
}

#[test]
fn acceptconn_option_reports_netlink_close_state() {
    let (mut sockets, _table) = initialized();
    let fd = sockets
        .user_socket(AF_NETLINK, SOCK_RAW, NETLINK_KOBJECT_UEVENT)
        .unwrap();
    assert_eq!(
        sockets.user_socket_option(fd, SOL_SOCKET, SO_ACCEPTCONN),
        Ok(0)
    );
    for value in [0, 1, -1] {
        assert_eq!(
            sockets.user_set_socket_option(fd, SOL_SOCKET, SO_ACCEPTCONN, value),
            Err(ENOPROTOOPT)
        );
    }
    assert_eq!(
        sockets.user_set_socket_option(fd, 999, SO_ACCEPTCONN, 1),
        Err(ENOPROTOOPT)
    );
    assert_eq!(
        sockets.user_socket_option(fd, SOL_SOCKET, 999),
        Err(ENOPROTOOPT)
    );
}

#[test]
fn scm_options_follow_netlink_credential_rules() {
    let (mut sockets, _table) = initialized();
    let fd = sockets
        .user_socket(AF_NETLINK, SOCK_RAW, NETLINK_KOBJECT_UEVENT)
        .unwrap();
    assert_eq!(
        sockets.user_socket_option(fd, SOL_SOCKET, SO_PASSCRED),
        Ok(0)
    );
    for (value, expected) in [(1, 1), (0, 0), (2, 1), (-1, 1)] {
        assert_eq!(
            sockets.user_set_socket_option(fd, SOL_SOCKET, SO_PASSCRED, value),
            Ok(())
        );
        assert_eq!(
            sockets.user_socket_option(fd, SOL_SOCKET, SO_PASSCRED),
            Ok(expected)
        );
    }
    for optname in [SO_PASSPIDFD, SO_PASSRIGHTS] {
        assert_eq!(
            sockets.user_socket_option(fd, SOL_SOCKET, optname),
            Err(EOPNOTSUPP)
        );
        assert_eq!(
            sockets.user_set_socket_option(fd, SOL_SOCKET, optname, 1),
            Err(EOPNOTSUPP)
        );
    }
    assert_eq!(
        sockets.user_set_socket_option(fd, 999, SO_PASSCRED, 1),
        Err(ENOPROTOOPT)
    );
    assert_eq!(
        sockets.user_socket_option(fd, SOL_SOCKET, 999),
        Err(ENOPROTOOPT)
    );
}

#[test]
fn passsec_option_tracks_valbool_state() {
    let (mut sockets, _table) = initialized();
    let fd = sockets
        .user_socket(AF_NETLINK, SOCK_RAW, NETLINK_KOBJECT_UEVENT)
        .unwrap();
    assert_eq!(
        sockets.user_socket_option(fd, SOL_SOCKET, SO_PASSSEC),
        Ok(0)
    );
    for (value, expected) in [(1, 1), (0, 0), (2, 1), (-1, 1)] {
        assert_eq!(
            sockets.user_set_socket_option(fd, SOL_SOCKET, SO_PASSSEC, value),
            Ok(())
        );
        assert_eq!(
            sockets.user_socket_option(fd, SOL_SOCKET, SO_PASSSEC),
            Ok(expected)
        );
    }
    let option = sockets
        .user_socket_option_bytes(fd, SOL_SOCKET, SO_PASSSEC)
        .unwrap();
    assert_eq!(option.len, 4);
    assert_eq!(option.bytes, [1, 0, 0, 0, 0, 0, 0, 0]);
    assert_eq!(
        sockets.user_set_socket_option(fd, 999, SO_PASSSEC, 1),
        Err(ENOPROTOOPT)
    );
    assert_eq!(
        sockets.user_socket_option(fd, 999, SO_PASSSEC),
        Err(ENOPROTOOPT)
    );
    assert_eq!(
        sockets.user_set_socket_option(fd, SOL_SOCKET, 999, 1),
        Err(ENOPROTOOPT)
    );
    assert_eq!(
        sockets.user_socket_option(fd, SOL_SOCKET, 999),
        Err(ENOPROTOOPT)
    );
}

#[test]
fn max_pacing_rate_option_tracks_64bit_state_and_clamps() {
    let (mut sockets, _table) = initialized();
    let fd = sockets
        .user_socket(AF_NETLINK, SOCK_RAW, NETLINK_KOBJECT_UEVENT)
        .unwrap();
    let initial = sockets
        .user_socket_option_bytes_len(fd, SOL_SOCKET, SO_MAX_PACING_RATE, 8)
        .unwrap();
    assert_eq!(initial.bytes, u64::MAX.to_le_bytes());
    assert_eq!(initial.len, 8);
    let initial32 = sockets
        .user_socket_option_bytes_len(fd, SOL_SOCKET, SO_MAX_PACING_RATE, 4)
        .unwrap();
    assert_eq!(&initial32.bytes[..4], &u32::MAX.to_le_bytes());
    assert_eq!(initial32.len, 4);
    assert_eq!(
        sockets.user_sockets[(fd - 3) as usize]
            .as_ref()
            .unwrap()
            .pacing_status,
        SK_PACING_NONE
    );
    for (value, expected_max, expected_pacing) in [
        (1000, 1000, 1000),
        (2000, 2000, 1000),
        (500, 500, 500),
        (u64::MAX, u64::MAX, 500),
        (0, 0, 0),
    ] {
        assert_eq!(
            sockets.user_set_max_pacing_rate(fd, SOL_SOCKET, value),
            Ok(())
        );
        let socket = sockets.user_sockets[(fd - 3) as usize].as_ref().unwrap();
        assert_eq!(socket.max_pacing_rate, expected_max);
        assert_eq!(socket.pacing_rate, expected_pacing);
        assert_eq!(socket.pacing_status, SK_PACING_NEEDED);
    }
    assert_eq!(
        sockets.user_set_max_pacing_rate(fd, SOL_SOCKET, 0x0000000100000000),
        Ok(())
    );
    let option64 = sockets
        .user_socket_option_bytes_len(fd, SOL_SOCKET, SO_MAX_PACING_RATE, 8)
        .unwrap();
    assert_eq!(option64.bytes, 0x0000000100000000u64.to_le_bytes());
    assert_eq!(option64.len, 8);
    let option32 = sockets
        .user_socket_option_bytes_len(fd, SOL_SOCKET, SO_MAX_PACING_RATE, 4)
        .unwrap();
    assert_eq!(&option32.bytes[..4], &u32::MAX.to_le_bytes());
    assert_eq!(option32.len, 4);
    assert_eq!(
        sockets.user_set_max_pacing_rate(fd, 999, 1),
        Err(ENOPROTOOPT)
    );
}

#[test]
fn socket_identity_options_are_reported_without_changing_state() {
    let (mut sockets, _table) = initialized();
    let fd = sockets
        .user_socket(AF_NETLINK, SOCK_DGRAM, NETLINK_KOBJECT_UEVENT)
        .unwrap();
    assert_eq!(
        sockets.user_socket_option(fd, SOL_SOCKET, SO_TYPE),
        Ok(SOCK_DGRAM as i32)
    );
    assert_eq!(
        sockets.user_socket_option(fd, SOL_SOCKET, SO_PROTOCOL),
        Ok(NETLINK_KOBJECT_UEVENT as i32)
    );
    assert_eq!(
        sockets.user_socket_option(fd, SOL_SOCKET, SO_DOMAIN),
        Ok(AF_NETLINK as i32)
    );
    assert_eq!(sockets.user_socket_option(fd, SOL_SOCKET, SO_ERROR), Ok(0));
    assert_eq!(
        sockets.user_socket_option(fd, 999, SO_TYPE),
        Err(ENOPROTOOPT)
    );
    assert_eq!(
        sockets.user_socket_option(fd, SOL_SOCKET, 999),
        Err(ENOPROTOOPT)
    );
}

#[test]
fn socket_error_is_positive_cleared_and_precedes_queued_receive() {
    let (mut sockets, _table) = initialized();
    let fd = sockets
        .user_socket(AF_NETLINK, SOCK_RAW, NETLINK_KOBJECT_UEVENT)
        .unwrap();
    assert_eq!(sockets.user_socket_error(fd), Ok(0));
    sockets.user_bind(fd, address(100, 1)).unwrap();
    for _ in 0..UEVENT_QUEUE_LEN {
        assert_eq!(sockets.uevent_broadcast(b"pending"), 0);
    }
    assert_eq!(sockets.uevent_broadcast(b"dropped"), ENOBUFS);
    assert_eq!(sockets.user_socket_error(fd), Ok(-ENOBUFS));
    assert_eq!(sockets.user_socket_error(fd), Ok(0));
    assert_eq!(
        sockets
            .user_recvmsg(fd, 128, MSG_DONTWAIT)
            .unwrap()
            .message
            .as_bytes(),
        b"pending"
    );
}

#[test]
fn scattered_send_matches_contiguous_when_header_is_split() {
    let packet = request_packet(b"scattered\0");
    let parts: [&[u8]; 3] = [&packet[..7], &packet[7..16], &packet[16..]];

    let (mut scattered, mut scattered_kobj) = initialized();
    let scattered_fd = scattered
        .user_socket(AF_NETLINK, SOCK_RAW, NETLINK_KOBJECT_UEVENT)
        .unwrap();
    scattered
        .user_bind(scattered_fd, address(100, UEVENT_GROUP))
        .unwrap();
    let source = SegmentedMessage { parts: &parts };
    assert_eq!(
        scattered.user_sendmsg_scattered(
            scattered_fd,
            SockAddrNl::kernel(),
            &source,
            &mut scattered_kobj,
        ),
        Ok(packet.len())
    );

    let (mut contiguous, mut contiguous_kobj) = initialized();
    let contiguous_fd = contiguous
        .user_socket(AF_NETLINK, SOCK_RAW, NETLINK_KOBJECT_UEVENT)
        .unwrap();
    contiguous
        .user_bind(contiguous_fd, address(100, UEVENT_GROUP))
        .unwrap();
    assert_eq!(
        contiguous.user_sendmsg(
            contiguous_fd,
            SockAddrNl::kernel(),
            &packet,
            &mut contiguous_kobj,
        ),
        Ok(packet.len())
    );

    assert_eq!(
        scattered_kobj.uevent_seqnum(),
        contiguous_kobj.uevent_seqnum()
    );
    assert_eq!(
        scattered.uevent_message(100, 0),
        contiguous.uevent_message(100, 0)
    );
}

#[test]
fn every_two_segment_split_preserves_multiple_record_boundaries() {
    let mut packet = request_packet(b"A");
    packet.extend_from_slice(&[0, 0, 0]);
    packet.extend(request_packet(b"B"));
    let expected_first = [packet[16..].to_vec(), b"SEQNUM=1\0".to_vec()].concat();

    for split in 0..=packet.len() {
        let (mut sockets, mut table) = initialized();
        let fd = sockets
            .user_socket(AF_NETLINK, SOCK_RAW, NETLINK_KOBJECT_UEVENT)
            .unwrap();
        sockets.user_bind(fd, address(100, UEVENT_GROUP)).unwrap();
        let parts: [&[u8]; 2] = [&packet[..split], &packet[split..]];
        let source = SegmentedMessage { parts: &parts };
        assert_eq!(
            sockets.user_sendmsg_scattered(fd, SockAddrNl::kernel(), &source, &mut table),
            Ok(packet.len()),
            "split {split}"
        );
        assert_eq!(table.uevent_seqnum(), 2, "split {split}");
        assert_eq!(
            sockets.uevent_message(100, 0),
            Some(expected_first.as_slice()),
            "split {split}"
        );
        assert_eq!(
            sockets.uevent_message(100, 1),
            Some(&b"BSEQNUM=2\0"[..]),
            "split {split}"
        );
    }
}

#[test]
fn invalid_scattered_source_has_no_autobind_or_sequence_side_effects() {
    let (mut sockets, mut table) = initialized();
    let fd = sockets
        .user_socket(AF_NETLINK, SOCK_RAW, NETLINK_KOBJECT_UEVENT)
        .unwrap();
    assert_eq!(
        sockets.user_sendmsg_scattered(fd, SockAddrNl::kernel(), &InvalidMessage, &mut table,),
        Err(EFAULT)
    );
    assert!(
        !sockets
            .user_sockets
            .iter()
            .flatten()
            .find(|socket| socket.fd == fd)
            .unwrap()
            .bound
    );
    assert_eq!(table.uevent_seqnum(), 0);
    assert_eq!(sockets.uevent_dropped(), 0);
}

#[test]
fn large_scattered_remaining_skb_still_returns_a_gathered_error_ack() {
    let (mut sockets, mut table) = initialized();
    let fd = sockets
        .user_socket(AF_NETLINK, SOCK_RAW, NETLINK_KOBJECT_UEVENT)
        .unwrap();
    sockets.user_bind(fd, address(100, UEVENT_GROUP)).unwrap();
    let mut request = request_packet(b"ok");
    request[6] |= NLM_F_ACK as u8;
    let request_len = request.len();
    request.extend_from_slice(&[0xa5; 3000]);
    let parts: [&[u8]; 2] = [&request[..5], &request[5..]];
    let source = SegmentedMessage { parts: &parts };
    assert_eq!(
        sockets.user_sendmsg_scattered(fd, SockAddrNl::kernel(), &source, &mut table),
        Ok(request.len())
    );
    assert_eq!(table.uevent_seqnum(), 1);
    let ack = sockets.user_recvmsg(fd, 128, MSG_DONTWAIT).unwrap().message;
    assert_eq!(&ack.as_bytes()[16..20], &EINVAL.to_le_bytes());
    assert_eq!(
        &ack.as_bytes()[20..20 + request_len],
        &request[..request_len]
    );
    assert_eq!(&ack.as_bytes()[20 + request_len..], &[0, 0]);
}

#[test]
fn send_buffer_limit_follows_autobind_and_precedes_parsing() {
    let (mut sockets, mut table) = initialized();
    let fd = sockets
        .user_socket(AF_NETLINK, SOCK_RAW, NETLINK_KOBJECT_UEVENT)
        .unwrap();
    assert_eq!(
        sockets.user_sendmsg_scattered(fd, SockAddrNl::kernel(), &OversizedMessage, &mut table,),
        Err(EMSGSIZE)
    );
    assert!(
        sockets
            .user_sockets
            .iter()
            .flatten()
            .find(|socket| socket.fd == fd)
            .unwrap()
            .bound
    );
    assert_eq!(table.uevent_seqnum(), 0);
    assert_eq!(sockets.uevent_dropped(), 0);
}

#[test]
fn scattered_receive_copies_every_split_and_preserves_peek() {
    let (mut sockets, _table) = initialized();
    let fd = sockets
        .user_socket(AF_NETLINK, SOCK_RAW, NETLINK_KOBJECT_UEVENT)
        .unwrap();
    sockets.user_bind(fd, address(100, UEVENT_GROUP)).unwrap();
    let message = b"scatter-receive";
    assert_eq!(sockets.uevent_broadcast(message), 0);

    for split in 0..=message.len() {
        let mut left = vec![0u8; split];
        let mut right = vec![0u8; message.len() - split];
        let mut parts: [&mut [u8]; 2] = [&mut left, &mut right];
        let mut sink = SegmentedSink { parts: &mut parts };
        let result = sockets
            .user_recvmsg_into(fd, &mut sink, MSG_PEEK | MSG_DONTWAIT)
            .unwrap();
        assert_eq!(result.copied, message.len(), "split {split}");
        assert_eq!(&left[..], &message[..split], "split {split}");
        assert_eq!(&right[..], &message[split..], "split {split}");
        assert_eq!(sockets.uevent_queued(100), 1, "split {split}");
    }

    let mut output = [0u8; 32];
    let mut parts: [&mut [u8]; 1] = [&mut output];
    let mut sink = SegmentedSink { parts: &mut parts };
    let result = sockets
        .user_recvmsg_into(fd, &mut sink, MSG_DONTWAIT)
        .unwrap();
    assert_eq!(result.copied, message.len());
    assert_eq!(&output[..message.len()], message);
    assert_eq!(sockets.uevent_queued(100), 0);
}

#[test]
fn scattered_receive_write_fault_preserves_only_peeked_datagram() {
    let (mut sockets, _table) = initialized();
    let fd = sockets
        .user_socket(AF_NETLINK, SOCK_RAW, NETLINK_KOBJECT_UEVENT)
        .unwrap();
    sockets.user_bind(fd, address(100, UEVENT_GROUP)).unwrap();
    assert_eq!(sockets.uevent_broadcast(b"first"), 0);
    assert!(matches!(
        sockets.user_recvmsg_into(fd, &mut FailingSink, MSG_DONTWAIT),
        Err(EFAULT)
    ));
    assert_eq!(sockets.uevent_queued(100), 0);

    assert_eq!(sockets.uevent_broadcast(b"second"), 0);
    assert!(matches!(
        sockets.user_recvmsg_into(fd, &mut FailingSink, MSG_PEEK | MSG_DONTWAIT),
        Err(EFAULT)
    ));
    assert_eq!(sockets.uevent_queued(100), 1);
}

#[test]
fn scattered_receive_truncates_and_handles_zero_capacity() {
    let (mut sockets, _table) = initialized();
    let fd = sockets
        .user_socket(AF_NETLINK, SOCK_RAW, NETLINK_KOBJECT_UEVENT)
        .unwrap();
    sockets.user_bind(fd, address(100, UEVENT_GROUP)).unwrap();
    assert_eq!(sockets.uevent_broadcast(b"abcdef"), 0);
    let mut left = [0u8; 2];
    let mut right = [0u8; 2];
    let mut parts: [&mut [u8]; 2] = [&mut left, &mut right];
    let mut sink = SegmentedSink { parts: &mut parts };
    let result = sockets
        .user_recvmsg_into(fd, &mut sink, MSG_TRUNC | MSG_DONTWAIT)
        .unwrap();
    assert_eq!((result.copied, result.return_len), (4, 6));
    assert!(result.truncated);
    assert_eq!(&left, b"ab");
    assert_eq!(&right, b"cd");
    assert_eq!(sockets.uevent_queued(100), 0);

    assert_eq!(sockets.uevent_broadcast(b"xyz"), 0);
    let mut empty = [0u8; 0];
    let mut parts: [&mut [u8]; 1] = [&mut empty];
    let mut sink = SegmentedSink { parts: &mut parts };
    let result = sockets
        .user_recvmsg_into(fd, &mut sink, MSG_TRUNC | MSG_DONTWAIT)
        .unwrap();
    assert_eq!((result.copied, result.return_len), (0, 3));
    assert!(result.truncated);
    assert_eq!(sockets.uevent_queued(100), 0);
}

#[test]
fn explicit_unicast_preserves_raw_bytes_and_sender_portid() {
    let (mut sockets, mut table) = initialized();
    let receiver = sockets
        .user_socket(AF_NETLINK, SOCK_RAW, NETLINK_KOBJECT_UEVENT)
        .unwrap();
    let sender = sockets
        .user_socket(AF_NETLINK, SOCK_RAW, NETLINK_KOBJECT_UEVENT)
        .unwrap();
    sockets.user_bind(receiver, address(100, 0)).unwrap();
    sockets.user_bind(sender, address(200, 0)).unwrap();
    let packet = request_packet(b"raw\0");
    assert_eq!(
        sockets.user_sendmsg(sender, address(100, 0), &packet, &mut table),
        Ok(packet.len())
    );
    assert_eq!(table.uevent_seqnum(), 0);
    assert_eq!(sockets.uevent_queued(100), 1);
    assert_eq!(sockets.uevent_message(100, 0), Some(&packet[..]));
    let received = sockets.user_recvmsg(receiver, 512, MSG_DONTWAIT).unwrap();
    assert_eq!(received.message.portid, 200);
    assert_eq!(received.message.groups, 0);
    assert_eq!(received.message.as_bytes(), &packet[..]);
}

#[test]
fn explicit_unicast_missing_peer_after_owned_copy_is_refused() {
    let (mut sockets, mut table) = initialized();
    let sender = sockets
        .user_socket(AF_NETLINK, SOCK_RAW, NETLINK_KOBJECT_UEVENT)
        .unwrap();
    sockets.user_bind(sender, address(200, 0)).unwrap();
    let packet = request_packet(b"raw\0");
    assert_eq!(
        sockets.user_sendmsg(sender, address(999, 0), &packet, &mut table),
        Err(ECONNREFUSED)
    );
    assert_eq!(table.uevent_seqnum(), 0);
    let large = vec![0u8; UEVENT_MESSAGE_SIZE + 1];
    // Linux allocates and copies the skb before netlink_unicast looks up the
    // destination.  A missing peer is therefore ECONNREFUSED, not the old
    // artificial inline-storage ENOMEM.
    assert_eq!(
        sockets.user_sendmsg(sender, address(999, 0), &large, &mut table),
        Err(ECONNREFUSED)
    );
    assert_eq!(table.uevent_seqnum(), 0);
}

#[test]
fn large_unicast_preserves_bytes_and_peek_lifetime() {
    let (mut sockets, mut table) = initialized();
    let receiver = sockets
        .user_socket(AF_NETLINK, SOCK_RAW, NETLINK_KOBJECT_UEVENT)
        .unwrap();
    let sender = sockets
        .user_socket(AF_NETLINK, SOCK_RAW, NETLINK_KOBJECT_UEVENT)
        .unwrap();
    sockets.user_bind(receiver, address(100, 0)).unwrap();
    sockets.user_bind(sender, address(200, 0)).unwrap();
    let packet: Vec<u8> = (0..UEVENT_MESSAGE_SIZE + 517)
        .map(|index| (index % 251) as u8)
        .collect();
    assert_eq!(
        sockets.user_sendmsg(sender, address(100, 0), &packet, &mut table),
        Ok(packet.len())
    );
    assert_eq!(sockets.uevent_queued(100), 1);

    let peek = sockets
        .user_recvmsg(receiver, 32, MSG_PEEK | MSG_TRUNC | MSG_DONTWAIT)
        .unwrap();
    assert_eq!(peek.copied, 32);
    assert_eq!(peek.return_len, packet.len());
    assert!(peek.truncated);
    assert_eq!(peek.message.as_bytes(), &packet[..]);
    assert_eq!(sockets.uevent_queued(100), 1);

    let received = sockets
        .user_recvmsg(receiver, packet.len(), MSG_DONTWAIT)
        .unwrap();
    assert_eq!(received.return_len, packet.len());
    assert_eq!(received.message.as_bytes(), &packet[..]);
    assert_eq!(sockets.uevent_queued(100), 0);

    // The peek clone owns a reference independently of the queue and of the
    // original send message.  It remains readable after both are released.
    let retained = peek.message.clone();
    drop(peek);
    sockets.user_close(sender).unwrap();
    sockets.user_close(receiver).unwrap();
    assert_eq!(retained.as_bytes(), &packet[..]);
}

#[test]
fn large_multicast_clones_keep_each_listener_payload_alive() {
    let (mut sockets, mut table) = initialized();
    let destination = sockets
        .user_socket(AF_NETLINK, SOCK_RAW, NETLINK_KOBJECT_UEVENT)
        .unwrap();
    let observer = sockets
        .user_socket(AF_NETLINK, SOCK_RAW, NETLINK_KOBJECT_UEVENT)
        .unwrap();
    let sender = sockets
        .user_socket(AF_NETLINK, SOCK_RAW, NETLINK_KOBJECT_UEVENT)
        .unwrap();
    sockets.user_bind(destination, address(100, 2)).unwrap();
    sockets.user_bind(observer, address(101, 2)).unwrap();
    sockets.user_bind(sender, address(200, 2)).unwrap();
    let packet: Vec<u8> = (0..UEVENT_MESSAGE_SIZE + 129)
        .map(|index| (index % 239) as u8)
        .collect();
    assert_eq!(
        sockets.user_sendmsg(sender, address(100, 2), &packet, &mut table),
        Ok(packet.len())
    );
    assert_eq!(sockets.uevent_queued(100), 1);
    assert_eq!(sockets.uevent_queued(101), 1);
    assert_eq!(sockets.uevent_queued(200), 0);
    assert_eq!(sockets.uevent_message(100, 0), Some(&packet[..]));
    assert_eq!(sockets.uevent_message(101, 0), Some(&packet[..]));

    sockets.user_close(observer).unwrap();
    let received = sockets
        .user_recvmsg(destination, packet.len(), MSG_DONTWAIT)
        .unwrap();
    assert_eq!(received.message.as_bytes(), &packet[..]);
    assert_eq!(received.message.portid, 200);
    assert_eq!(received.message.groups, 2);
}

#[test]
fn explicit_multicast_excludes_sender_and_destination_with_group_metadata() {
    let (mut sockets, mut table) = initialized();
    let destination = sockets
        .user_socket(AF_NETLINK, SOCK_RAW, NETLINK_KOBJECT_UEVENT)
        .unwrap();
    let observer = sockets
        .user_socket(AF_NETLINK, SOCK_RAW, NETLINK_KOBJECT_UEVENT)
        .unwrap();
    let sender = sockets
        .user_socket(AF_NETLINK, SOCK_RAW, NETLINK_KOBJECT_UEVENT)
        .unwrap();
    sockets.user_bind(destination, address(100, 1)).unwrap();
    sockets.user_bind(observer, address(101, 1)).unwrap();
    sockets.user_bind(sender, address(200, 1)).unwrap();
    let packet = request_packet(b"raw\0");
    assert_eq!(
        sockets.user_sendmsg(sender, address(100, 1), &packet, &mut table),
        Ok(packet.len())
    );
    assert_eq!(table.uevent_seqnum(), 0);
    assert_eq!(sockets.uevent_queued(100), 1);
    assert_eq!(sockets.uevent_queued(101), 1);
    assert_eq!(sockets.uevent_queued(200), 0);
    assert_eq!(sockets.uevent_message(100, 0), Some(&packet[..]));
    assert_eq!(sockets.uevent_message(101, 0), Some(&packet[..]));
    let first = sockets
        .user_recvmsg(destination, 512, MSG_DONTWAIT)
        .unwrap();
    let second = sockets.user_recvmsg(observer, 512, MSG_DONTWAIT).unwrap();
    assert_eq!(first.message.portid, 200);
    assert_eq!(first.message.groups, 1);
    assert_eq!(second.message.portid, 200);
    assert_eq!(second.message.groups, 1);
    assert_eq!(first.message.as_bytes(), &packet[..]);
    assert_eq!(second.message.as_bytes(), &packet[..]);
}

#[test]
fn connect_autobinds_saves_destination_and_disconnect_resets() {
    let (mut sockets, _table) = initialized();
    let fd = sockets
        .user_socket(AF_NETLINK, SOCK_RAW, NETLINK_KOBJECT_UEVENT)
        .unwrap();
    assert!(
        !sockets
            .user_sockets
            .iter()
            .flatten()
            .find(|socket| socket.fd == fd)
            .unwrap()
            .bound
    );
    assert_eq!(sockets.user_connect(fd, address(100, 1)), Ok(()));
    let socket = sockets
        .user_sockets
        .iter()
        .flatten()
        .find(|socket| socket.fd == fd)
        .unwrap();
    assert!(socket.bound);
    assert_eq!(socket.portid, 1);
    assert!(socket.connected);
    assert_eq!(socket.dst_portid, 100);
    assert_eq!(socket.dst_group, 1);
    assert_eq!(sockets.user_connected_destination(fd), Ok(address(100, 1)));
    assert_eq!(
        sockets.user_connect(
            fd,
            SockAddrNl {
                family: AF_UNSPEC as u16,
                ..address(0, 0)
            },
        ),
        Ok(())
    );
    assert_eq!(
        sockets.user_connected_destination(fd),
        Ok(SockAddrNl::kernel())
    );
}

#[test]
fn connected_peer_mismatch_is_refused_but_matching_peer_is_allowed() {
    let (mut sockets, mut table) = initialized();
    let destination = sockets
        .user_socket(AF_NETLINK, SOCK_RAW, NETLINK_KOBJECT_UEVENT)
        .unwrap();
    let peer = sockets
        .user_socket(AF_NETLINK, SOCK_RAW, NETLINK_KOBJECT_UEVENT)
        .unwrap();
    let other = sockets
        .user_socket(AF_NETLINK, SOCK_RAW, NETLINK_KOBJECT_UEVENT)
        .unwrap();
    sockets.user_bind(destination, address(100, 0)).unwrap();
    sockets.user_bind(peer, address(200, 0)).unwrap();
    sockets.user_bind(other, address(300, 0)).unwrap();
    assert_eq!(sockets.user_connect(destination, address(200, 0)), Ok(()));
    let packet = request_packet(b"raw\0");
    assert_eq!(
        sockets.user_sendmsg(other, address(100, 0), &packet, &mut table),
        Err(ECONNREFUSED)
    );
    assert_eq!(
        sockets.user_sendmsg(peer, address(100, 0), &packet, &mut table),
        Ok(packet.len())
    );
    let received = sockets
        .user_recvmsg(destination, 512, MSG_DONTWAIT)
        .unwrap();
    assert_eq!(received.message.portid, 200);
    assert_eq!(received.message.as_bytes(), &packet[..]);
}

#[test]
fn membership_updates_unbound_and_bound_group_masks() {
    let (mut sockets, _table) = initialized();
    let fd = sockets
        .user_socket(AF_NETLINK, SOCK_RAW, NETLINK_KOBJECT_UEVENT)
        .unwrap();
    assert_eq!(
        sockets.user_setsockopt(fd, SOL_NETLINK, NETLINK_ADD_MEMBERSHIP, 1),
        Ok(())
    );
    assert_eq!(sockets.user_getname(fd, false), Ok(address(0, 1)));
    sockets.user_bind(fd, address(100, 0)).unwrap();
    assert_eq!(sockets.user_getname(fd, false), Ok(address(100, 0)));
    assert_eq!(
        sockets.user_setsockopt(fd, SOL_NETLINK, NETLINK_ADD_MEMBERSHIP, 1),
        Ok(())
    );
    assert_eq!(
        sockets.user_setsockopt(fd, SOL_NETLINK, NETLINK_ADD_MEMBERSHIP, 1),
        Ok(())
    );
    assert_eq!(sockets.user_getname(fd, false), Ok(address(100, 1)));
    assert_eq!(
        sockets.user_setsockopt(fd, SOL_NETLINK, NETLINK_DROP_MEMBERSHIP, 1),
        Ok(())
    );
    assert_eq!(
        sockets.user_setsockopt(fd, SOL_NETLINK, NETLINK_DROP_MEMBERSHIP, 1),
        Ok(())
    );
    assert_eq!(sockets.user_getname(fd, false), Ok(address(100, 0)));
    assert_eq!(
        sockets.user_setsockopt(fd, SOL_NETLINK, NETLINK_ADD_MEMBERSHIP, 2),
        Ok(())
    );
    assert_eq!(sockets.user_getname(fd, false), Ok(address(100, 2)));
    assert_eq!(
        sockets.user_setsockopt(fd, 0, NETLINK_ADD_MEMBERSHIP, 1),
        Err(ENOPROTOOPT)
    );
    assert_eq!(
        sockets.user_setsockopt(fd, SOL_NETLINK, 99, 1),
        Err(ENOPROTOOPT)
    );
    assert_eq!(
        sockets.user_setsockopt(fd, SOL_NETLINK, NETLINK_ADD_MEMBERSHIP, 0),
        Err(EINVAL)
    );
    assert_eq!(
        sockets.user_setsockopt(fd, SOL_NETLINK, NETLINK_ADD_MEMBERSHIP, 33),
        Err(EINVAL)
    );
    assert_eq!(
        sockets.user_setsockopt(999, SOL_NETLINK, NETLINK_ADD_MEMBERSHIP, 1),
        Err(EBADF)
    );
    assert_eq!(
        sockets.user_setsockopt(0, SOL_NETLINK, NETLINK_ADD_MEMBERSHIP, 1),
        Err(ENOTSOCK)
    );
}

#[test]
fn group_two_membership_delivers_multicast_and_drop_stops_it() {
    let (mut sockets, mut table) = initialized();
    let receiver = sockets
        .user_socket(AF_NETLINK, SOCK_RAW, NETLINK_KOBJECT_UEVENT)
        .unwrap();
    let sender = sockets
        .user_socket(AF_NETLINK, SOCK_RAW, NETLINK_KOBJECT_UEVENT)
        .unwrap();
    sockets.user_bind(receiver, address(100, 0)).unwrap();
    sockets.user_bind(sender, address(200, 0)).unwrap();
    assert_eq!(
        sockets.user_setsockopt(receiver, SOL_NETLINK, NETLINK_ADD_MEMBERSHIP, 2),
        Ok(())
    );
    assert_eq!(sockets.user_getname(receiver, false), Ok(address(100, 2)));
    let packet = request_packet(b"raw\0");
    assert_eq!(
        sockets.user_sendmsg(sender, address(0, 2), &packet, &mut table),
        Ok(packet.len())
    );
    assert_eq!(sockets.uevent_queued(100), 1);
    let received = sockets.user_recvmsg(receiver, 512, MSG_DONTWAIT).unwrap();
    assert_eq!(received.message.portid, 200);
    assert_eq!(received.message.groups, 2);
    assert_eq!(received.message.as_bytes(), &packet[..]);
    assert_eq!(
        sockets.user_setsockopt(receiver, SOL_NETLINK, NETLINK_DROP_MEMBERSHIP, 2),
        Ok(())
    );
    assert_eq!(sockets.user_getname(receiver, false), Ok(address(100, 0)));
    assert_eq!(
        sockets.user_sendmsg(sender, address(0, 2), &packet, &mut table),
        Ok(packet.len())
    );
    assert_eq!(sockets.uevent_queued(100), 0);
    assert!(matches!(
        sockets.user_recvmsg(receiver, 512, MSG_DONTWAIT),
        Err(EAGAIN)
    ));
}

#[test]
fn bind_preserves_group_mask_and_unicast_keeps_destination_group() {
    let (mut sockets, mut table) = initialized();
    let receiver = sockets
        .user_socket(AF_NETLINK, SOCK_RAW, NETLINK_KOBJECT_UEVENT)
        .unwrap();
    let sender = sockets
        .user_socket(AF_NETLINK, SOCK_RAW, NETLINK_KOBJECT_UEVENT)
        .unwrap();
    sockets.user_bind(receiver, address(100, 2)).unwrap();
    sockets.user_bind(sender, address(200, 0)).unwrap();
    assert_eq!(
        sockets
            .user_sockets
            .iter()
            .flatten()
            .find(|socket| socket.fd == receiver)
            .unwrap()
            .groups,
        2
    );
    let packet = request_packet(b"raw\0");
    assert_eq!(
        sockets.user_sendmsg(sender, address(100, 2), &packet, &mut table),
        Ok(packet.len())
    );
    let received = sockets.user_recvmsg(receiver, 512, MSG_DONTWAIT).unwrap();
    assert_eq!(received.message.portid, 200);
    assert_eq!(received.message.groups, 2);
    assert_eq!(received.message.as_bytes(), &packet[..]);
    assert_eq!(table.uevent_seqnum(), 0);
}

#[test]
fn combined_mask_uses_lowest_group_for_multicast_and_unicast() {
    let (mut sockets, mut table) = initialized();
    let destination = sockets
        .user_socket(AF_NETLINK, SOCK_RAW, NETLINK_KOBJECT_UEVENT)
        .unwrap();
    let observer = sockets
        .user_socket(AF_NETLINK, SOCK_RAW, NETLINK_KOBJECT_UEVENT)
        .unwrap();
    let sender = sockets
        .user_socket(AF_NETLINK, SOCK_RAW, NETLINK_KOBJECT_UEVENT)
        .unwrap();
    sockets.user_bind(destination, address(100, 1)).unwrap();
    sockets.user_bind(observer, address(101, 1)).unwrap();
    sockets.user_bind(sender, address(200, 0)).unwrap();
    let packet = request_packet(b"raw\0");
    assert_eq!(
        sockets.user_sendmsg(sender, address(100, 3), &packet, &mut table),
        Ok(packet.len())
    );
    assert_eq!(sockets.uevent_queued(100), 1);
    assert_eq!(sockets.uevent_queued(101), 1);
    assert_eq!(sockets.uevent_queued(200), 0);
    let first = sockets
        .user_recvmsg(destination, 512, MSG_DONTWAIT)
        .unwrap();
    let second = sockets.user_recvmsg(observer, 512, MSG_DONTWAIT).unwrap();
    assert_eq!(first.message.groups, 1);
    assert_eq!(second.message.groups, 1);
    assert_eq!(first.message.portid, 200);
    assert_eq!(second.message.portid, 200);
    assert_eq!(first.message.as_bytes(), &packet[..]);
    assert_eq!(second.message.as_bytes(), &packet[..]);
}

#[test]
fn connect_uses_ffs_for_group_metadata() {
    let (mut sockets, _table) = initialized();
    let fd = sockets
        .user_socket(AF_NETLINK, SOCK_RAW, NETLINK_KOBJECT_UEVENT)
        .unwrap();
    assert_eq!(sockets.user_connect(fd, address(100, 2)), Ok(()));
    assert_eq!(sockets.user_connected_destination(fd), Ok(address(100, 2)));
    assert_eq!(sockets.user_connect(fd, address(100, 3)), Ok(()));
    assert_eq!(sockets.user_connected_destination(fd), Ok(address(100, 1)));
}

#[test]
fn getname_reports_local_and_saved_peer_addresses() {
    let (mut sockets, _table) = initialized();
    let fd = sockets
        .user_socket(AF_NETLINK, SOCK_RAW, NETLINK_KOBJECT_UEVENT)
        .unwrap();
    assert_eq!(sockets.user_getname(fd, false), Ok(address(0, 0)));
    assert_eq!(sockets.user_getname(fd, true), Ok(address(0, 0)));
    sockets.user_bind(fd, address(100, 1)).unwrap();
    assert_eq!(sockets.user_getname(fd, false), Ok(address(100, 1)));
    assert_eq!(sockets.user_getname(fd, true), Ok(address(0, 0)));
    sockets.user_connect(fd, address(200, 2)).unwrap();
    assert_eq!(sockets.user_getname(fd, false), Ok(address(100, 1)));
    assert_eq!(sockets.user_getname(fd, true), Ok(address(200, 2)));
    sockets
        .user_connect(
            fd,
            SockAddrNl {
                family: AF_UNSPEC as u16,
                pad: 0,
                pid: 0,
                groups: 0,
            },
        )
        .unwrap();
    assert_eq!(sockets.user_getname(fd, true), Ok(address(0, 0)));
    assert_eq!(sockets.user_getname(999, false), Err(EBADF));
    assert_eq!(sockets.user_getname(0, false), Err(ENOTSOCK));
}

#[test]
fn autobind_collision_uses_unique_negative_portids_and_reuse() {
    let (mut sockets, _table) = initialized();
    let first = sockets
        .user_socket(AF_NETLINK, SOCK_RAW, NETLINK_KOBJECT_UEVENT)
        .unwrap();
    let second = sockets
        .user_socket(AF_NETLINK, SOCK_RAW, NETLINK_KOBJECT_UEVENT)
        .unwrap();
    assert_eq!(sockets.user_bind(first, address(0, 0)), Ok(()));
    assert_eq!(sockets.user_bind(second, address(0, 0)), Ok(()));
    let first_socket = sockets
        .user_sockets
        .iter()
        .flatten()
        .find(|socket| socket.fd == first)
        .unwrap();
    let second_socket = sockets
        .user_sockets
        .iter()
        .flatten()
        .find(|socket| socket.fd == second)
        .unwrap();
    assert_eq!(first_socket.portid, 1);
    assert!((second_socket.portid as i32) < 0);
    assert_ne!(first_socket.portid, second_socket.portid);
    assert_eq!(sockets.user_close(first), Ok(()));
    let third = sockets
        .user_socket(AF_NETLINK, SOCK_RAW, NETLINK_KOBJECT_UEVENT)
        .unwrap();
    assert_eq!(sockets.user_bind(third, address(0, 0)), Ok(()));
    assert_eq!(
        sockets
            .user_sockets
            .iter()
            .flatten()
            .find(|socket| socket.fd == third)
            .unwrap()
            .portid,
        1
    );
}

#[test]
fn autobind_retries_an_occupied_negative_rover() {
    let (mut sockets, _table) = initialized();
    let first = sockets
        .user_socket(AF_NETLINK, SOCK_RAW, NETLINK_KOBJECT_UEVENT)
        .unwrap();
    let occupied = sockets
        .user_socket(AF_NETLINK, SOCK_RAW, NETLINK_KOBJECT_UEVENT)
        .unwrap();
    let autobound = sockets
        .user_socket(AF_NETLINK, SOCK_RAW, NETLINK_KOBJECT_UEVENT)
        .unwrap();
    sockets.user_bind(first, address(0, 0)).unwrap();
    sockets
        .user_bind(occupied, address((-5000i32) as u32, 0))
        .unwrap();
    sockets.autobind_rover = -5000;
    sockets.user_bind(autobound, address(0, 0)).unwrap();
    let portid = sockets
        .user_sockets
        .iter()
        .flatten()
        .find(|socket| socket.fd == autobound)
        .unwrap()
        .portid;
    assert_eq!(portid, (-5001i32) as u32);
    assert_eq!(sockets.autobind_rover, -5002);
}

#[test]
fn autobind_wraparound_skips_an_occupied_boundary_candidate() {
    let (mut sockets, _table) = initialized();
    let first = sockets
        .user_socket(AF_NETLINK, SOCK_RAW, NETLINK_KOBJECT_UEVENT)
        .unwrap();
    let occupied = sockets
        .user_socket(AF_NETLINK, SOCK_RAW, NETLINK_KOBJECT_UEVENT)
        .unwrap();
    let autobound = sockets
        .user_socket(AF_NETLINK, SOCK_RAW, NETLINK_KOBJECT_UEVENT)
        .unwrap();
    sockets.user_bind(first, address(0, 0)).unwrap();
    sockets
        .user_bind(occupied, address(i32::MIN as u32, 0))
        .unwrap();
    sockets.autobind_rover = i32::MIN;
    sockets.user_bind(autobound, address(0, 0)).unwrap();
    let portid = sockets
        .user_sockets
        .iter()
        .flatten()
        .find(|socket| socket.fd == autobound)
        .unwrap()
        .portid;
    assert_eq!(portid, AUTOBIND_ROVER_START as u32);
    assert_eq!(sockets.autobind_rover, AUTOBIND_ROVER_START - 1);
}

#[test]
fn autobind_normalizes_non_negative_rover_state() {
    let (mut sockets, _table) = initialized();
    let first = sockets
        .user_socket(AF_NETLINK, SOCK_RAW, NETLINK_KOBJECT_UEVENT)
        .unwrap();
    let autobound = sockets
        .user_socket(AF_NETLINK, SOCK_RAW, NETLINK_KOBJECT_UEVENT)
        .unwrap();
    sockets.user_bind(first, address(0, 0)).unwrap();
    sockets.autobind_rover = 0;
    sockets.user_bind(autobound, address(0, 0)).unwrap();
    let portid = sockets
        .user_sockets
        .iter()
        .flatten()
        .find(|socket| socket.fd == autobound)
        .unwrap()
        .portid;
    assert_eq!(portid, AUTOBIND_ROVER_START as u32);
    assert_eq!(sockets.autobind_rover, AUTOBIND_ROVER_START - 1);
}

#[test]
fn explicit_collision_remains_eaddr_inuse() {
    let (mut sockets, _table) = initialized();
    let first = sockets
        .user_socket(AF_NETLINK, SOCK_RAW, NETLINK_KOBJECT_UEVENT)
        .unwrap();
    let second = sockets
        .user_socket(AF_NETLINK, SOCK_RAW, NETLINK_KOBJECT_UEVENT)
        .unwrap();
    let third = sockets
        .user_socket(AF_NETLINK, SOCK_RAW, NETLINK_KOBJECT_UEVENT)
        .unwrap();
    let fourth = sockets
        .user_socket(AF_NETLINK, SOCK_RAW, NETLINK_KOBJECT_UEVENT)
        .unwrap();
    sockets.user_bind(first, address(0, 0)).unwrap();
    sockets.user_bind(second, address(100, 0)).unwrap();
    assert_eq!(sockets.user_bind(third, address(100, 0)), Err(EADDRINUSE));
    assert_eq!(sockets.user_bind(fourth, address(0, 0)), Ok(()));
    let fourth_socket = sockets
        .user_sockets
        .iter()
        .flatten()
        .find(|socket| socket.fd == fourth)
        .unwrap();
    assert!((fourth_socket.portid as i32) < 0);
    assert_ne!(fourth_socket.portid, 100);
}

#[test]
fn membership_list_tracks_group_storage_and_short_inputs() {
    let (mut sockets, _table) = initialized();
    let fd = sockets
        .user_socket(AF_NETLINK, SOCK_RAW, NETLINK_KOBJECT_UEVENT)
        .unwrap();

    let initial = sockets.user_list_memberships(fd, SOL_NETLINK, 4).unwrap();
    assert_eq!(initial.required_len, 0);
    assert_eq!(initial.copy_len, 0);
    assert_eq!(initial.bytes, [0; 8]);

    // A zero-group bind does not allocate the group array.
    sockets.user_bind(fd, address(100, 0)).unwrap();
    let zero_bind = sockets.user_list_memberships(fd, SOL_NETLINK, 4).unwrap();
    assert_eq!(zero_bind.required_len, 0);
    assert_eq!(zero_bind.copy_len, 0);

    // The pinned membership operation publishes the array before rejecting
    // an invalid group number.
    assert_eq!(
        sockets.user_setsockopt(fd, SOL_NETLINK, NETLINK_ADD_MEMBERSHIP, 0),
        Err(EINVAL)
    );
    let after_invalid = sockets.user_list_memberships(fd, SOL_NETLINK, 4).unwrap();
    assert_eq!(after_invalid.required_len, 4);
    assert_eq!(after_invalid.copy_len, 4);
    assert_eq!(after_invalid.bytes, [0; 8]);
    assert_eq!(
        sockets.user_setsockopt(fd, SOL_NETLINK, NETLINK_ADD_MEMBERSHIP, 33),
        Err(EINVAL)
    );

    sockets
        .user_setsockopt(fd, SOL_NETLINK, NETLINK_ADD_MEMBERSHIP, 1)
        .unwrap();
    sockets
        .user_setsockopt(fd, SOL_NETLINK, NETLINK_ADD_MEMBERSHIP, 3)
        .unwrap();
    let groups = sockets.user_list_memberships(fd, SOL_NETLINK, 4).unwrap();
    assert_eq!(
        u32::from_le_bytes(groups.bytes[..4].try_into().unwrap()),
        0b101
    );
    assert_eq!(groups.copy_len, 4);
    assert_eq!(groups.required_len, 4);

    sockets
        .user_setsockopt(fd, SOL_NETLINK, NETLINK_DROP_MEMBERSHIP, 1)
        .unwrap();
    sockets
        .user_setsockopt(fd, SOL_NETLINK, NETLINK_ADD_MEMBERSHIP, 32)
        .unwrap();
    let high = sockets.user_list_memberships(fd, SOL_NETLINK, 4).unwrap();
    assert_eq!(
        u32::from_le_bytes(high.bytes[..4].try_into().unwrap()),
        0x8000_0004
    );

    let short = sockets.user_list_memberships(fd, SOL_NETLINK, 3).unwrap();
    assert_eq!(short.required_len, 4);
    assert_eq!(short.copy_len, 0);
    assert_eq!(short.bytes, [0; 8]);
    let empty = sockets.user_list_memberships(fd, SOL_NETLINK, 0).unwrap();
    assert_eq!(empty.required_len, 4);
    assert_eq!(empty.copy_len, 0);
    assert_eq!(sockets.user_list_memberships(fd, 0, 4), Err(ENOPROTOOPT));
    assert_eq!(
        sockets.user_list_memberships(fd, SOL_NETLINK, -1),
        Err(EINVAL)
    );
}

#[test]
fn membership_list_preserves_allocation_after_failed_bind() {
    let (mut sockets, _table) = initialized();
    let first = sockets
        .user_socket(AF_NETLINK, SOCK_RAW, NETLINK_KOBJECT_UEVENT)
        .unwrap();
    let second = sockets
        .user_socket(AF_NETLINK, SOCK_RAW, NETLINK_KOBJECT_UEVENT)
        .unwrap();
    sockets.user_bind(first, address(100, 1)).unwrap();
    assert_eq!(sockets.user_bind(second, address(100, 2)), Err(EADDRINUSE));
    let after_collision = sockets
        .user_list_memberships(second, SOL_NETLINK, 4)
        .unwrap();
    assert_eq!(after_collision.required_len, 4);
    assert_eq!(after_collision.copy_len, 4);
    assert_eq!(after_collision.bytes, [0; 8]);
}

#[test]
fn no_enobufs_option_tracks_valbool_without_group_allocation() {
    let (mut sockets, _table) = initialized();
    let fd = sockets
        .user_socket(AF_NETLINK, SOCK_RAW, NETLINK_KOBJECT_UEVENT)
        .unwrap();
    assert_eq!(
        sockets.user_netlink_flag(fd, SOL_NETLINK, NETLINK_NO_ENOBUFS),
        Ok(0)
    );
    for (value, expected) in [(1, 1), (2, 1), (0, 0), (u32::MAX, 1), (0, 0)] {
        assert_eq!(
            sockets.user_setsockopt(fd, SOL_NETLINK, NETLINK_NO_ENOBUFS, value),
            Ok(())
        );
        assert_eq!(
            sockets.user_netlink_flag(fd, SOL_NETLINK, NETLINK_NO_ENOBUFS),
            Ok(expected)
        );
    }
    sockets
        .user_setsockopt(fd, SOL_NETLINK, NETLINK_NO_ENOBUFS, 1)
        .unwrap();
    let list = sockets.user_list_memberships(fd, SOL_NETLINK, 4).unwrap();
    assert_eq!(list.required_len, 0);
    assert_eq!(
        sockets.user_netlink_flag(fd, 0, NETLINK_NO_ENOBUFS),
        Err(ENOPROTOOPT)
    );
    assert_eq!(
        sockets.user_netlink_flag(fd, SOL_NETLINK, 99),
        Err(ENOPROTOOPT)
    );
}

#[test]
fn no_enobufs_suppresses_overrun_error_and_preserves_drops() {
    let (mut sockets, _table) = initialized();
    let fd = sockets
        .user_socket(AF_NETLINK, SOCK_RAW, NETLINK_KOBJECT_UEVENT)
        .unwrap();
    sockets.user_bind(fd, address(100, 1)).unwrap();
    sockets
        .user_setsockopt(fd, SOL_NETLINK, NETLINK_NO_ENOBUFS, 1)
        .unwrap();
    for _ in 0..UEVENT_QUEUE_LEN {
        assert_eq!(sockets.uevent_broadcast(b"pending"), 0);
    }
    assert_eq!(sockets.uevent_broadcast(b"dropped"), ENOBUFS);
    assert_eq!(sockets.uevent_dropped(), 1);
    assert_eq!(sockets.user_socket_error(fd), Ok(0));
    assert_eq!(
        sockets
            .user_recvmsg(fd, 128, MSG_DONTWAIT)
            .unwrap()
            .message
            .as_bytes(),
        b"pending"
    );
    assert_eq!(sockets.uevent_queued(100), UEVENT_QUEUE_LEN - 1);
    assert_eq!(sockets.uevent_broadcast(b"refill"), 0);
    assert_eq!(sockets.uevent_broadcast(b"dropped-again"), ENOBUFS);
    assert_eq!(sockets.user_socket_error(fd), Ok(0));
    assert_eq!(sockets.uevent_dropped(), 2);
}

#[test]
fn congestion_survives_error_clear_and_partial_receive_until_empty() {
    let (mut sockets, _table) = initialized();
    let fd = sockets
        .user_socket(AF_NETLINK, SOCK_RAW, NETLINK_KOBJECT_UEVENT)
        .unwrap();
    sockets.user_bind(fd, address(100, 1)).unwrap();
    for _ in 0..UEVENT_QUEUE_LEN {
        assert_eq!(sockets.uevent_broadcast(b"pending"), 0);
    }
    assert_eq!(sockets.uevent_broadcast(b"drop-one"), ENOBUFS);
    assert_eq!(sockets.user_socket_error(fd), Ok(-ENOBUFS));
    assert_eq!(sockets.user_socket_error(fd), Ok(0));
    assert_eq!(sockets.uevent_broadcast(b"drop-two"), ENOBUFS);
    assert_eq!(sockets.user_socket_error(fd), Ok(0));

    assert_eq!(
        sockets
            .user_recvmsg(fd, 128, MSG_DONTWAIT)
            .unwrap()
            .message
            .as_bytes(),
        b"pending"
    );
    assert_eq!(sockets.uevent_queued(100), UEVENT_QUEUE_LEN - 1);
    assert_eq!(sockets.uevent_broadcast(b"refill"), 0);
    assert_eq!(sockets.uevent_broadcast(b"drop-three"), ENOBUFS);
    assert_eq!(sockets.user_socket_error(fd), Ok(0));

    for _ in 0..UEVENT_QUEUE_LEN {
        sockets.user_recvmsg(fd, 128, MSG_DONTWAIT).unwrap();
    }
    assert!(matches!(
        sockets.user_recvmsg(fd, 128, MSG_DONTWAIT),
        Err(EAGAIN)
    ));
    for _ in 0..UEVENT_QUEUE_LEN {
        assert_eq!(sockets.uevent_broadcast(b"rearmed"), 0);
    }
    assert_eq!(sockets.uevent_broadcast(b"drop-four"), ENOBUFS);
    assert_eq!(sockets.user_socket_error(fd), Ok(-ENOBUFS));
}

#[test]
fn congestion_wake_follows_a_fault_on_the_last_receive() {
    let (mut sockets, _table) = initialized();
    let fd = sockets
        .user_socket(AF_NETLINK, SOCK_RAW, NETLINK_KOBJECT_UEVENT)
        .unwrap();
    sockets.user_bind(fd, address(100, 1)).unwrap();
    for _ in 0..UEVENT_QUEUE_LEN {
        assert_eq!(sockets.uevent_broadcast(b"pending"), 0);
    }
    assert_eq!(sockets.uevent_broadcast(b"drop-one"), ENOBUFS);
    assert_eq!(sockets.user_socket_error(fd), Ok(-ENOBUFS));
    assert_eq!(sockets.user_socket_error(fd), Ok(0));
    assert_eq!(sockets.uevent_broadcast(b"drop-two"), ENOBUFS);
    assert_eq!(sockets.user_socket_error(fd), Ok(0));

    assert!(matches!(
        sockets.user_recvmsg_into(fd, &mut FailingSink, MSG_DONTWAIT),
        Err(EFAULT)
    ));
    assert_eq!(sockets.uevent_queued(100), UEVENT_QUEUE_LEN - 1);
    assert_eq!(sockets.uevent_broadcast(b"refill"), 0);
    assert_eq!(sockets.uevent_broadcast(b"drop-three"), ENOBUFS);
    assert_eq!(sockets.user_socket_error(fd), Ok(0));

    for _ in 0..(UEVENT_QUEUE_LEN - 1) {
        sockets.user_recvmsg(fd, 128, MSG_DONTWAIT).unwrap();
    }
    assert_eq!(sockets.uevent_queued(100), 1);
    assert!(matches!(
        sockets.user_recvmsg_into(fd, &mut FailingSink, MSG_DONTWAIT),
        Err(EFAULT)
    ));
    assert_eq!(sockets.uevent_queued(100), 0);

    for _ in 0..UEVENT_QUEUE_LEN {
        assert_eq!(sockets.uevent_broadcast(b"rearmed"), 0);
    }
    assert_eq!(sockets.uevent_broadcast(b"drop-four"), ENOBUFS);
    assert_eq!(sockets.user_socket_error(fd), Ok(-ENOBUFS));
}

#[test]
fn no_enobufs_enable_clears_congestion_but_preserves_pending_error() {
    let (mut sockets, _table) = initialized();
    let fd = sockets
        .user_socket(AF_NETLINK, SOCK_RAW, NETLINK_KOBJECT_UEVENT)
        .unwrap();
    sockets.user_bind(fd, address(100, 1)).unwrap();
    for _ in 0..UEVENT_QUEUE_LEN {
        assert_eq!(sockets.uevent_broadcast(b"pending"), 0);
    }
    assert_eq!(sockets.uevent_broadcast(b"drop-one"), ENOBUFS);
    sockets
        .user_setsockopt(fd, SOL_NETLINK, NETLINK_NO_ENOBUFS, 1)
        .unwrap();
    assert_eq!(sockets.user_socket_error(fd), Ok(-ENOBUFS));
    assert_eq!(sockets.user_socket_error(fd), Ok(0));
    assert_eq!(sockets.uevent_broadcast(b"drop-two"), ENOBUFS);
    assert_eq!(sockets.user_socket_error(fd), Ok(0));
    sockets
        .user_setsockopt(fd, SOL_NETLINK, NETLINK_NO_ENOBUFS, 0)
        .unwrap();
    assert_eq!(sockets.uevent_broadcast(b"drop-three"), ENOBUFS);
    assert_eq!(sockets.user_socket_error(fd), Ok(-ENOBUFS));
}

#[test]
fn cap_ack_option_tracks_valbool_without_group_allocation() {
    let (mut sockets, _table) = initialized();
    let fd = sockets
        .user_socket(AF_NETLINK, SOCK_RAW, NETLINK_KOBJECT_UEVENT)
        .unwrap();
    assert_eq!(
        sockets.user_netlink_flag(fd, SOL_NETLINK, NETLINK_CAP_ACK),
        Ok(0)
    );
    for (value, expected) in [(1, 1), (2, 1), (0, 0), (u32::MAX, 1), (0, 0)] {
        assert_eq!(
            sockets.user_setsockopt(fd, SOL_NETLINK, NETLINK_CAP_ACK, value),
            Ok(())
        );
        assert_eq!(
            sockets.user_netlink_flag(fd, SOL_NETLINK, NETLINK_CAP_ACK),
            Ok(expected)
        );
    }
    sockets
        .user_setsockopt(fd, SOL_NETLINK, NETLINK_CAP_ACK, 1)
        .unwrap();
    let list = sockets.user_list_memberships(fd, SOL_NETLINK, 4).unwrap();
    assert_eq!(list.required_len, 0);
    assert_eq!(
        sockets.user_netlink_flag(fd, 0, NETLINK_CAP_ACK),
        Err(ENOPROTOOPT)
    );
    assert_eq!(
        sockets.user_netlink_flag(fd, SOL_NETLINK, 99),
        Err(ENOPROTOOPT)
    );
}

#[test]
fn cap_ack_caps_error_reply_and_clear_restores_it() {
    let (mut sockets, mut table) = initialized();
    let fd = sockets
        .user_socket(AF_NETLINK, SOCK_RAW, NETLINK_KOBJECT_UEVENT)
        .unwrap();
    sockets.user_bind(fd, address(100, 0)).unwrap();
    let mut request = request_packet(&vec![b'X'; 2024]);
    request[6] |= NLM_F_ACK as u8;

    sockets
        .user_setsockopt(fd, SOL_NETLINK, NETLINK_CAP_ACK, 1)
        .unwrap();
    assert_eq!(
        sockets.user_sendmsg(fd, SockAddrNl::kernel(), &request, &mut table),
        Ok(request.len())
    );
    let capped = sockets.user_recvmsg(fd, 4096, MSG_DONTWAIT).unwrap();
    let bytes = capped.message.as_bytes();
    assert_eq!(bytes.len(), 36);
    assert_eq!(&bytes[4..8], &[2, 0, 0, 1]);
    assert_eq!(&bytes[16..20], &EINVAL.to_le_bytes());
    assert_eq!(&bytes[20..], &request[..16]);

    sockets
        .user_setsockopt(fd, SOL_NETLINK, NETLINK_CAP_ACK, 0)
        .unwrap();
    assert_eq!(
        sockets.user_sendmsg(fd, SockAddrNl::kernel(), &request, &mut table),
        Ok(request.len())
    );
    let uncapped = sockets.user_recvmsg(fd, 4096, MSG_DONTWAIT).unwrap();
    let bytes = uncapped.message.as_bytes();
    assert_eq!(bytes.len(), 2060);
    assert_eq!(&bytes[4..8], &[2, 0, 0, 0]);
    assert_eq!(&bytes[16..20], &EINVAL.to_le_bytes());
    assert_eq!(&bytes[20..36], &request[..16]);
    assert!(bytes[36..].iter().all(|byte| *byte == b'X'));
}

#[test]
fn ext_ack_option_tracks_valbool_without_group_allocation() {
    let (mut sockets, _table) = initialized();
    let fd = sockets
        .user_socket(AF_NETLINK, SOCK_RAW, NETLINK_KOBJECT_UEVENT)
        .unwrap();
    assert_eq!(
        sockets.user_netlink_flag(fd, SOL_NETLINK, NETLINK_EXT_ACK),
        Ok(0)
    );
    for (value, expected) in [(1, 1), (2, 1), (0, 0), (u32::MAX, 1), (0, 0)] {
        assert_eq!(
            sockets.user_setsockopt(fd, SOL_NETLINK, NETLINK_EXT_ACK, value),
            Ok(())
        );
        assert_eq!(
            sockets.user_netlink_flag(fd, SOL_NETLINK, NETLINK_EXT_ACK),
            Ok(expected)
        );
    }
    sockets
        .user_setsockopt(fd, SOL_NETLINK, NETLINK_EXT_ACK, 1)
        .unwrap();
    let list = sockets.user_list_memberships(fd, SOL_NETLINK, 4).unwrap();
    assert_eq!(list.required_len, 0);
    assert_eq!(
        sockets.user_netlink_flag(fd, 0, NETLINK_EXT_ACK),
        Err(ENOPROTOOPT)
    );
    assert_eq!(
        sockets.user_netlink_flag(fd, SOL_NETLINK, 99),
        Err(ENOPROTOOPT)
    );
}

#[test]
fn ext_ack_appends_size_error_tlv_and_preserves_cap_ack_control() {
    fn check_tlv(bytes: &[u8], offset: usize) {
        assert_eq!(u16::from_le_bytes([bytes[offset], bytes[offset + 1]]), 27);
        assert_eq!(
            u16::from_le_bytes([bytes[offset + 2], bytes[offset + 3]]),
            NLMSGERR_ATTR_MSG
        );
        assert_eq!(&bytes[offset + 4..offset + 27], b"uevent message too big\0");
        assert_eq!(bytes[offset + 27], 0);
    }

    let (mut sockets, mut table) = initialized();
    let fd = sockets
        .user_socket(AF_NETLINK, SOCK_RAW, NETLINK_KOBJECT_UEVENT)
        .unwrap();
    sockets.user_bind(fd, address(100, 0)).unwrap();
    let mut request = request_packet(&vec![b'X'; 2024]);
    request[6] |= NLM_F_ACK as u8;

    sockets
        .user_setsockopt(fd, SOL_NETLINK, NETLINK_EXT_ACK, 1)
        .unwrap();
    assert_eq!(
        sockets.user_sendmsg(fd, SockAddrNl::kernel(), &request, &mut table),
        Ok(request.len())
    );
    let extended = sockets.user_recvmsg(fd, 4096, MSG_DONTWAIT).unwrap();
    let bytes = extended.message.as_bytes();
    assert_eq!(bytes.len(), 2088);
    assert_eq!(u16::from_le_bytes([bytes[6], bytes[7]]), NLM_F_ACK_TLVS);
    assert_eq!(&bytes[16..20], &EINVAL.to_le_bytes());
    assert_eq!(&bytes[20..36], &request[..16]);
    assert!(bytes[36..2060].iter().all(|byte| *byte == b'X'));
    check_tlv(bytes, 2060);

    sockets
        .user_setsockopt(fd, SOL_NETLINK, NETLINK_CAP_ACK, 1)
        .unwrap();
    assert_eq!(
        sockets.user_sendmsg(fd, SockAddrNl::kernel(), &request, &mut table),
        Ok(request.len())
    );
    let both = sockets.user_recvmsg(fd, 4096, MSG_DONTWAIT).unwrap();
    let bytes = both.message.as_bytes();
    assert_eq!(bytes.len(), 64);
    assert_eq!(
        u16::from_le_bytes([bytes[6], bytes[7]]),
        NLM_F_CAPPED | NLM_F_ACK_TLVS
    );
    assert_eq!(&bytes[16..20], &EINVAL.to_le_bytes());
    assert_eq!(&bytes[20..36], &request[..16]);
    check_tlv(bytes, 36);

    sockets
        .user_setsockopt(fd, SOL_NETLINK, NETLINK_EXT_ACK, 0)
        .unwrap();
    assert_eq!(
        sockets.user_sendmsg(fd, SockAddrNl::kernel(), &request, &mut table),
        Ok(request.len())
    );
    let cap_only = sockets.user_recvmsg(fd, 4096, MSG_DONTWAIT).unwrap();
    let bytes = cap_only.message.as_bytes();
    assert_eq!(bytes.len(), 36);
    assert_eq!(u16::from_le_bytes([bytes[6], bytes[7]]), NLM_F_CAPPED);
    assert_eq!(&bytes[16..20], &EINVAL.to_le_bytes());
    assert_eq!(&bytes[20..], &request[..16]);

    // A non-aligned request is padded before the TLV, just as nlmsg_append does.
    sockets
        .user_setsockopt(fd, SOL_NETLINK, NETLINK_CAP_ACK, 0)
        .unwrap();
    sockets
        .user_setsockopt(fd, SOL_NETLINK, NETLINK_EXT_ACK, 1)
        .unwrap();
    let mut unaligned = request_packet(&vec![b'X'; 2025]);
    unaligned[6] |= NLM_F_ACK as u8;
    assert_eq!(
        sockets.user_sendmsg(fd, SockAddrNl::kernel(), &unaligned, &mut table),
        Ok(unaligned.len())
    );
    let reply = sockets.user_recvmsg(fd, 4096, MSG_DONTWAIT).unwrap();
    let bytes = reply.message.as_bytes();
    assert_eq!(bytes.len(), 2092);
    assert_eq!(u16::from_le_bytes([bytes[6], bytes[7]]), NLM_F_ACK_TLVS);
    assert_eq!(&bytes[20..36], &unaligned[..16]);
    assert!(bytes[36..2061].iter().all(|byte| *byte == b'X'));
    assert_eq!(&bytes[2061..2064], &[0, 0, 0]);
    check_tlv(bytes, 2064);
}

#[test]
fn sk_setsockopt_preamble_and_getsockopt_optlen_writeback_rules() {
    use net_core::netlink::{
        getsockopt_writes_back_optlen_on_error, sk_setsockopt_preamble_len, SO_BINDTODEVICE,
        SO_DOMAIN, SO_ERROR, SO_PROTOCOL, SO_RCVTIMEO_OLD, SO_TYPE,
    };

    // sk_setsockopt (net/core/sock.c:1211-1218): every SOL_SOCKET option other
    // than SO_BINDTODEVICE validates optlen >= 4 and imports 4 bytes before
    // option dispatch, including read-only, timeout, and unknown options.
    for optname in [
        999,
        SO_TYPE,
        SO_PROTOCOL,
        SO_DOMAIN,
        SO_ERROR,
        SO_RCVTIMEO_OLD,
    ] {
        assert_eq!(sk_setsockopt_preamble_len(optname, -1), Err(EINVAL));
        assert_eq!(sk_setsockopt_preamble_len(optname, 0), Err(EINVAL));
        assert_eq!(sk_setsockopt_preamble_len(optname, 3), Err(EINVAL));
        assert_eq!(sk_setsockopt_preamble_len(optname, 4), Ok(4));
        assert_eq!(sk_setsockopt_preamble_len(optname, 8), Ok(4));
    }
    assert_eq!(sk_setsockopt_preamble_len(SO_BINDTODEVICE, -1), Err(EINVAL));
    assert_eq!(sk_setsockopt_preamble_len(SO_BINDTODEVICE, 0), Ok(0));

    // do_sock_getsockopt (net/socket.c:2478-2493): AF_NETLINK's
    // ops->getsockopt_iter writes back optlen even on -ENOPROTOOPT for every
    // level != SOL_SOCKET, while sk_getsockopt (SOL_SOCKET) does not.
    assert!(!getsockopt_writes_back_optlen_on_error(SOL_SOCKET));
    assert!(getsockopt_writes_back_optlen_on_error(SOL_NETLINK));
    assert!(getsockopt_writes_back_optlen_on_error(999));

    let (mut sockets, _table) = initialized();
    let fd = sockets
        .user_socket(AF_NETLINK, SOCK_RAW, NETLINK_KOBJECT_UEVENT)
        .unwrap();
    for optname in [SO_TYPE, SO_PROTOCOL, SO_DOMAIN, SO_ERROR, 999] {
        assert_eq!(
            sockets.user_set_socket_option(fd, SOL_SOCKET, optname, 0),
            Err(ENOPROTOOPT)
        );
    }
}
