//! `NETLINK_KOBJECT_UEVENT` socket and group-1 delivery state.
//!
//! The kobject crate constructs the raw `action@devpath\0` + environment
//! payload. This module owns the netlink side of that operation: creation
//! of the kernel socket, listener group subscriptions, and queued delivery.
//! The bounded userspace path implements socket/bind/connect/sendmsg/recvmsg/close
//! for requests to the kernel uevent socket.  The send input accepts both a
//! contiguous slice and a validated scattered message source. General socket
//! families and blocking waits remain separate runtime obligations; large
//! messages use the owned storage in `owned.rs`.

use crate::credential::{capable, ns_capable, CAP_NET_ADMIN, CAP_NET_RAW, CAP_SYS_ADMIN};
use crate::families::NetlinkSockets;
use crate::netlink::{
    group_index, group_mask, Linger, MessageSink, MessageSource, SliceMessage, SockAddrNl,
    SocketTimeval, UserMembershipList, UserNetlinkSocket, UserPeerName, UserSocketOption,
    UserTimeoutOption, AF_NETLINK, AF_UNSPEC, EFAULT, LINGER_HZ, MSG_DONTWAIT, MSG_OOB, MSG_PEEK,
    MSG_TRUNC, NETLINK_ADD_MEMBERSHIP, NETLINK_CAP_ACK, NETLINK_DROP_MEMBERSHIP, NETLINK_EXT_ACK,
    NETLINK_NO_ENOBUFS, NETLINK_ROUTE, NLMSGERR_ATTR_MSG, NLMSG_ERROR, NLMSG_HDRLEN,
    NLMSG_MIN_TYPE, NLM_F_ACK, NLM_F_ACK_TLVS, NLM_F_CAPPED, NLM_F_REQUEST, SOCK_CLOEXEC,
    SOCK_DGRAM, SOCK_MAX, SOCK_NONBLOCK, SOCK_RAW, SOCK_TYPE_MASK, SOL_NETLINK,
};
use crate::owned::SharedMessageRef;
use alloc::vec::Vec;
use fs_core::permission::{Cred, UserNamespace};
use kobject::KobjectTable;

pub const NETLINK_KOBJECT_UEVENT: u32 = 15;
pub const UEVENT_GROUP: u32 = 1;
/// The uevent kernel socket's group bitmap has 32 entries, even though its
/// own kobject producer emits only group 1.
pub const NETLINK_GROUP_COUNT: u32 = 32;
/// The pinned oversized-uevent extended-error string, including its NUL.
const UEVENT_EXT_MSG: &[u8] = b"uevent message too big\0";
/// The pinned `uevent_net_rcv_skb` (`lib/kobject_uevent.c:757`) capability
/// extended-error string, including its NUL.
const UEVENT_CAP_EXT_MSG: &[u8] = b"missing CAP_SYS_ADMIN capability\0";
/// First deterministic negative candidate; Linux's randomized range ends at
/// -4097 and reserves -4096 as its rover sentinel.
pub const AUTOBIND_ROVER_START: i32 = -4097;
pub const MAX_UEVENT_LISTENERS: usize = 4;
pub const UEVENT_QUEUE_LEN: usize = 4;
/// 2048-byte environment + bounded kobject path + action/header headroom.
pub const UEVENT_MESSAGE_SIZE: usize = 2048 + 256 + 16;
/// `sysctl_wmem_default` on the pinned x86_64: `SKB_TRUESIZE(256) * 256`.
pub const NETLINK_SNDBUF: usize = 212_992;
/// The 32-byte reserve checked by `netlink_sendmsg` before skb allocation.
pub const NETLINK_SNDBUF_RESERVE: usize = 32;
/// `MAX_SCHEDULE_TIMEOUT` (`LONG_MAX`) on the pinned x86_64 target.
const LINGER_MAX_SCHEDULE_TIMEOUT: u64 = i64::MAX as u64;

pub const EPERM: i32 = -1;
pub const EACCES: i32 = -13;
pub const ENOMEM: i32 = -12;
pub const EEXIST: i32 = -17;
pub const ENODEV: i32 = -19;
pub const ESRCH: i32 = -3;
pub const ENOBUFS: i32 = -105;
pub const EBADF: i32 = -9;
pub const EAGAIN: i32 = -11;
pub const ECONNREFUSED: i32 = -111;
pub const EINVAL: i32 = -22;
pub const EMFILE: i32 = -24;
pub const ENODATA: i32 = -61;
pub const EMSGSIZE: i32 = -90;
pub const ENOTSOCK: i32 = -88;
pub const ENOTCONN: i32 = -107;
pub const EOPNOTSUPP: i32 = -95;
pub const EPROTONOSUPPORT: i32 = -93;
pub const ESOCKTNOSUPPORT: i32 = -94;
pub const EAFNOSUPPORT: i32 = -97;
pub const EADDRINUSE: i32 = -98;
pub const ENOPROTOOPT: i32 = -92;
pub const EDOM: i32 = -33;

/// The result of a userspace receive. `message` retains the complete queued
/// payload while `copied` and `return_len` describe the caller-visible copy
/// and syscall return value separately. An empty blocking wait is unsupported.
#[derive(Clone, Debug)]
pub struct UserRecv {
    pub message: UeventMessage,
    pub copied: usize,
    pub return_len: usize,
    pub truncated: bool,
}

/// Error metadata passed to the ACK builder.  Keeping the optional producer
/// message beside the errno avoids conflating unrelated error paths.
#[derive(Clone, Copy, Debug)]
struct AckError {
    code: i32,
    ext_message: Option<&'static [u8]>,
}

fn read_u16(bytes: &[u8], offset: usize) -> u16 {
    u16::from_le_bytes([bytes[offset], bytes[offset + 1]])
}

fn read_u32(bytes: &[u8], offset: usize) -> u32 {
    u32::from_le_bytes([
        bytes[offset],
        bytes[offset + 1],
        bytes[offset + 2],
        bytes[offset + 3],
    ])
}

// The inline variant is deliberate: bounded uevent messages avoid heap
// allocation, while only larger messages pay for owned storage.
#[allow(clippy::large_enum_variant)]
#[derive(Clone, Debug)]
enum MessageStorage {
    Inline { bytes: [u8; UEVENT_MESSAGE_SIZE] },
    Shared(SharedMessageRef),
}

/// One owned raw uevent or userspace-datagram payload.  Small messages retain
/// the original inline representation.  Larger messages own a fallibly
/// allocated, reference-counted buffer, so broadcast and peek clones keep the
/// bytes alive until their final owner is released.  `portid` is the sender
/// visible in recvmsg's source address.
#[derive(Clone, Debug)]
pub struct UeventMessage {
    pub portid: u32,
    pub groups: u32,
    len: usize,
    storage: MessageStorage,
}

impl UeventMessage {
    pub const ZERO: Self = Self {
        portid: 0,
        groups: 0,
        len: 0,
        storage: MessageStorage::Inline {
            bytes: [0; UEVENT_MESSAGE_SIZE],
        },
    };

    pub fn new(bytes: &[u8]) -> Result<Self, i32> {
        Self::new_from(0, UEVENT_GROUP, bytes)
    }

    pub fn new_from(portid: u32, groups: u32, bytes: &[u8]) -> Result<Self, i32> {
        Self::new_from_source(portid, groups, &SliceMessage::new(bytes))
    }

    /// Copy a validated source into owned storage before it is published.
    /// The shared header and byte buffer use fallible allocation; an error
    /// drops the partial message and releases any allocation already made.
    /// No user pointer crosses this safe boundary.
    pub fn new_from_source(
        portid: u32,
        groups: u32,
        packet: &dyn MessageSource,
    ) -> Result<Self, i32> {
        let mut message = Self::new_owned(portid, groups, packet.len())?;
        packet.copy_to(0, message.as_bytes_mut())?;
        Ok(message)
    }

    fn new_owned(portid: u32, groups: u32, len: usize) -> Result<Self, i32> {
        if len <= UEVENT_MESSAGE_SIZE {
            return Ok(Self {
                portid,
                groups,
                len,
                storage: MessageStorage::Inline {
                    bytes: [0; UEVENT_MESSAGE_SIZE],
                },
            });
        }
        let shared = SharedMessageRef::new(len).ok_or(ENOMEM)?;
        Ok(Self {
            portid,
            groups,
            len,
            storage: MessageStorage::Shared(shared),
        })
    }

    pub fn as_bytes(&self) -> &[u8] {
        let len = self.len;
        match &self.storage {
            MessageStorage::Inline { bytes } => &bytes[..len],
            MessageStorage::Shared(shared) => shared.as_bytes(),
        }
    }

    /// Mutate only the unique owner used by the constructors and ACK builder.
    /// Clones share immutable storage and cannot call this method.
    fn as_bytes_mut(&mut self) -> &mut [u8] {
        let len = self.len;
        match &mut self.storage {
            MessageStorage::Inline { bytes } => &mut bytes[..len],
            MessageStorage::Shared(shared) => shared.as_bytes_mut(),
        }
    }
}

impl MessageSource for UeventMessage {
    fn len(&self) -> usize {
        self.len
    }

    fn validate(&self) -> Result<(), i32> {
        Ok(())
    }

    fn copy_to(&self, offset: usize, out: &mut [u8]) -> Result<(), i32> {
        let bytes = self.as_bytes();
        if offset > bytes.len() || out.len() > bytes.len() - offset {
            return Err(EFAULT);
        }
        out.copy_from_slice(&bytes[offset..offset + out.len()]);
        Ok(())
    }
}

/// A userspace listener subscription and its bounded receive queue.
#[derive(Clone, Debug)]
pub struct UeventListener {
    /// Netlink protocol table (`nl_table[protocol]`) owning this listener.
    pub protocol: u32,
    pub portid: u32,
    /// Bitmask of subscribed groups 1..=32; bit 0 is group 1.
    pub groups: u32,
    /// Bitmask of subscribed groups 33..=64; bit 0 is group 33.
    pub groups_hi: u32,
    queue: [UeventMessage; UEVENT_QUEUE_LEN],
    pending_error: Option<i32>,
    /// Mirror of the bound socket's `NETLINK_F_RECV_NO_ENOBUFS` flag.
    no_enobufs: bool,
    /// `NETLINK_S_CONGESTED`, set only by the first overflow transition.
    congested: bool,
    head: usize,
    len: usize,
}

impl UeventListener {
    pub fn new(portid: u32, groups: u32) -> Self {
        Self::new_for_protocol(NETLINK_KOBJECT_UEVENT, portid, groups, 0)
    }

    pub fn new_for_protocol(protocol: u32, portid: u32, groups: u32, groups_hi: u32) -> Self {
        Self {
            protocol,
            portid,
            groups,
            groups_hi,
            queue: core::array::from_fn(|_| UeventMessage::ZERO),
            pending_error: None,
            no_enobufs: false,
            congested: false,
            head: 0,
            len: 0,
        }
    }

    /// `netlink_overrun`: only the first congested transition publishes
    /// `ENOBUFS`; drop accounting remains with the broadcast caller.
    fn overrun(&mut self) {
        if !self.no_enobufs && !self.congested {
            self.congested = true;
            self.pending_error = Some(ENOBUFS);
        }
    }

    /// `netlink_rcv_wake`: congestion is cleared only by an empty receive
    /// queue. The waitqueue itself is outside the bounded scheduler model.
    fn receive_wake(&mut self) {
        if self.len == 0 {
            self.congested = false;
        }
    }
}

/// `sk_setsockopt(SO_SNDBUF)` normalization for the initial pinned
/// `sysctl_wmem_max`. The signed input is first converted to `u32`, then the
/// result is clamped before the pinned doubling and minimum.
fn normalize_sndbuf(value: i32) -> i32 {
    let value = (value as u32).min(crate::netlink::SYSCTL_WMEM_MAX) as i32;
    let value = value.min(i32::MAX / 2);
    (value * 2).max(crate::netlink::SOCK_MIN_SNDBUF)
}

/// `SO_SNDBUFFORCE` jumps to `set_sndbuf` after the ordinary `sysctl_wmem_max`
/// clamp.  Negative values are clamped to zero after the capability check;
/// the ordinary wmem_max clamp is deliberately not applied here.
fn normalize_sndbuf_force(value: i32) -> i32 {
    let value = value.max(0);
    let value = value.min(i32::MAX / 2);
    (value * 2).max(crate::netlink::SOCK_MIN_SNDBUF)
}

const TIMEOUT_HZ: i64 = crate::netlink::LINGER_HZ as i64;
const USEC_PER_SEC: i64 = 1_000_000;

/// `sock_get_timeout` for the native 64-bit timeval representation.
fn timeout_to_timeval(timeo: i64) -> SocketTimeval {
    if timeo == crate::netlink::MAX_SCHEDULE_TIMEOUT {
        return SocketTimeval {
            tv_sec: 0,
            tv_usec: 0,
        };
    }
    SocketTimeval {
        tv_sec: timeo / TIMEOUT_HZ,
        tv_usec: ((timeo % TIMEOUT_HZ) * USEC_PER_SEC) / TIMEOUT_HZ,
    }
}

/// `sock_set_timeout`'s state transition.  The boolean reports the negative-
/// second warning condition; the payload performs rate limiting and logging
/// only after this state has been committed.
fn timeout_from_timeval(tv: SocketTimeval) -> Result<(i64, bool), i32> {
    if tv.tv_usec < 0 || tv.tv_usec >= USEC_PER_SEC {
        return Err(EDOM);
    }
    if tv.tv_sec < 0 {
        return Ok((0, true));
    }
    let mut value = crate::netlink::MAX_SCHEDULE_TIMEOUT;
    if (tv.tv_sec != 0 || tv.tv_usec != 0)
        && tv.tv_sec < (crate::netlink::MAX_SCHEDULE_TIMEOUT / TIMEOUT_HZ - 1)
    {
        let usec_jiffies = (tv.tv_usec as u64).div_ceil((USEC_PER_SEC / TIMEOUT_HZ) as u64);
        value = tv.tv_sec * TIMEOUT_HZ + usec_jiffies as i64;
    }
    Ok((value, false))
}

/// Apply the pinned `__sock_set_timestamps` transition for one old/new
/// receive-timestamp option.  Disabling clears the receive flags but retains
/// the format and `SOCK_TIMESTAMP` flags; global timestamp enablement is a
/// separate, still-open operation.
fn set_timestamp_flags(socket: &mut UserNetlinkSocket, new: bool, ns: bool, value: i32) {
    let enabled = value != 0;
    socket.rcv_tstamp = enabled;
    socket.rcv_tstamp_ns = enabled && ns;
    if enabled {
        socket.tstamp_new = new;
        socket.timestamp = true;
    }
}

/// Per-protocol `nl_table[protocol].groups` count (`af_netlink.c:2123`,
/// `rtnetlink.c:7220`, `lib/kobject_uevent.c:777`).
fn protocol_group_count(protocol: u32) -> u32 {
    match protocol {
        NETLINK_ROUTE => crate::rtnetlink::RTNLGRP_MAX,
        _ => NETLINK_GROUP_COUNT,
    }
}

/// `netlink_realloc_groups` publishes the protocol's group count before a
/// caller can observe a later validation or bind failure (`32` for uevent,
/// `RTNLGRP_MAX = 39` for route).
fn publish_group_storage(socket: &mut UserNetlinkSocket) {
    let target = protocol_group_count(socket.protocol);
    if socket.ngroups < target {
        socket.ngroups = target;
    }
}

/// `ALIGN(BITS_TO_BYTES(ngroups), sizeof(u32))` for the bounded group count.
fn membership_list_len(ngroups: u32) -> usize {
    let bits = ngroups as usize;
    let bytes = bits / 8 + usize::from(!bits.is_multiple_of(8));
    (bytes + 3) & !3
}

impl NetlinkSockets {
    /// `kobject_uevent_init`/`uevent_net_init`: create the kernel socket
    /// for NETLINK_KOBJECT_UEVENT. No userspace listener is invented here.
    pub fn uevent_init(&mut self) -> Result<u32, i32> {
        if self.uevent_socket.is_some() {
            return Err(EEXIST);
        }
        let id = self
            .netlink_kernel_create(NETLINK_KOBJECT_UEVENT)
            .map_err(|_| ENODEV)?;
        self.uevent_socket = Some(id);
        Ok(id)
    }

    fn find_user_socket(&self, fd: u32) -> Option<usize> {
        self.user_sockets
            .iter()
            .position(|slot| slot.is_some_and(|socket| socket.fd == fd))
    }

    /// Keep the listener's delivery-side flag in step with the bound socket.
    /// Binding does not itself clear an existing congestion transition.
    fn sync_listener_no_enobufs_for(&mut self, protocol: u32, portid: u32, enabled: bool) {
        if let Some(listener) = self
            .uevent_listeners
            .iter_mut()
            .flatten()
            .find(|listener| listener.protocol == protocol && listener.portid == portid)
        {
            listener.no_enobufs = enabled;
        }
    }

    fn portid_in_use_for(&self, protocol: u32, portid: u32) -> bool {
        self.uevent_listeners
            .iter()
            .flatten()
            .any(|listener| listener.protocol == protocol && listener.portid == portid)
            || self.user_sockets.iter().flatten().any(|socket| {
                socket.bound && socket.protocol == protocol && socket.portid == portid
            })
    }

    /// Deterministic bounded autobind: try TGID 1, then search unique negative
    /// port IDs within `nl_table[protocol]`.  This models collision progress
    /// without claiming Linux CRNG parity; the randomized entropy source
    /// remains an open obligation.
    fn autobind_portid_for(&mut self, protocol: u32) -> u32 {
        if !self.portid_in_use_for(protocol, 1) {
            return 1;
        }
        loop {
            // The field is public for the bounded model's callers.  Keep its
            // representation from admitting the TGID/positive range.
            let candidate = if self.autobind_rover > AUTOBIND_ROVER_START {
                AUTOBIND_ROVER_START
            } else {
                self.autobind_rover
            };
            self.autobind_rover = if candidate == i32::MIN {
                AUTOBIND_ROVER_START
            } else {
                candidate - 1
            };
            if !self.portid_in_use_for(protocol, candidate as u32) {
                return candidate as u32;
            }
        }
    }

    /// Resolve the descriptor before importing any user address or message.
    pub fn check_socket_fd(&self, fd: u32) -> Result<(), i32> {
        if fd < 3 {
            return Err(ENOTSOCK);
        }
        self.find_user_socket(fd).map(|_| ()).ok_or(EBADF)
    }

    /// Create one userspace NETLINK_KOBJECT_UEVENT socket and allocate its
    /// lowest available fd (the init task already owns fds 0, 1 and 2).
    /// Other protocol families and netlink protocols remain unsupported.
    pub fn user_socket(&mut self, family: u32, kind: u32, protocol: u32) -> Result<u32, i32> {
        self.user_socket_impl(family, kind, protocol, None, Cred::root())
    }

    /// Create a socket while reserving descriptors owned by another init-task
    /// file producer. The reserved slice is borrowed only for this allocation;
    /// existing socket descriptors and their route queues are unchanged.
    pub fn user_socket_with_reserved(
        &mut self,
        family: u32,
        kind: u32,
        protocol: u32,
        reserved: &[u32],
    ) -> Result<u32, i32> {
        self.user_socket_impl(family, kind, protocol, Some(reserved), Cred::root())
    }

    /// Create a socket while recording the opener's credential (`sock->file->f_cred`)
    /// for `__netlink_ns_capable` checks (`net/netlink/af_netlink.c:849-854`).
    pub fn user_socket_with_reserved_and_cred(
        &mut self,
        family: u32,
        kind: u32,
        protocol: u32,
        reserved: &[u32],
        file_cred: Cred,
    ) -> Result<u32, i32> {
        self.user_socket_impl(family, kind, protocol, Some(reserved), file_cred)
    }

    fn user_socket_impl(
        &mut self,
        family: u32,
        kind: u32,
        protocol: u32,
        reserved: Option<&[u32]>,
        file_cred: Cred,
    ) -> Result<u32, i32> {
        let allowed = SOCK_TYPE_MASK | SOCK_CLOEXEC | SOCK_NONBLOCK;
        if kind & !allowed != 0 {
            return Err(EINVAL);
        }
        if family != AF_NETLINK {
            return Err(EAFNOSUPPORT);
        }
        if (kind & SOCK_TYPE_MASK) >= SOCK_MAX {
            return Err(EINVAL);
        }
        let base_kind = kind & SOCK_TYPE_MASK;
        if base_kind != SOCK_RAW && base_kind != SOCK_DGRAM {
            return Err(ESOCKTNOSUPPORT);
        }
        if protocol != NETLINK_KOBJECT_UEVENT && protocol != NETLINK_ROUTE {
            return Err(EPROTONOSUPPORT);
        }
        if protocol == NETLINK_KOBJECT_UEVENT && self.uevent_socket.is_none() {
            return Err(EPROTONOSUPPORT);
        }
        let Some(index) = self.user_sockets.iter().position(|slot| slot.is_none()) else {
            return Err(EMFILE);
        };
        let fd = match reserved {
            Some(reserved) => {
                let mut candidate = 3u32;
                loop {
                    let socket_in_use = self
                        .user_sockets
                        .iter()
                        .flatten()
                        .any(|socket| socket.fd == candidate);
                    if !reserved.contains(&candidate) && !socket_in_use {
                        break candidate;
                    }
                    candidate = candidate.checked_add(1).ok_or(EMFILE)?;
                }
            }
            None => index as u32 + 3,
        };
        self.user_sockets[index] = Some(UserNetlinkSocket {
            fd,
            protocol,
            kind: base_kind,
            nonblocking: kind & SOCK_NONBLOCK != 0,
            dont_route: false,
            no_check: false,
            broadcast: false,
            keepalive: false,
            rxq_ovfl: false,
            wifi_status: false,
            nofcs: false,
            rcvmark: false,
            rcvpriority: false,
            filter_locked: false,
            select_err_queue: false,
            rcv_tstamp: false,
            rcv_tstamp_ns: false,
            tstamp_new: false,
            timestamp: false,
            oob_inline: false,
            reuseaddr: false,
            reuseport: false,
            rcvlowat: 1,
            priority: 0,
            debug: false,
            mark: 0,
            user_ns: UserNamespace::initial(),
            file_cred,
            sndbuf: NETLINK_SNDBUF as i32,
            userlocks: 0,
            linger_on: false,
            linger_time: 0,
            rcvtimeo: crate::netlink::MAX_SCHEDULE_TIMEOUT,
            sndtimeo: crate::netlink::MAX_SCHEDULE_TIMEOUT,
            bound: false,
            portid: 0,
            groups: 0,
            groups_hi: 0,
            ngroups: 0,
            cap_ack: false,
            ext_ack: false,
            no_enobufs: false,
            state: crate::netlink::TCP_CLOSE,
            scm_credentials: false,
            scm_security: false,
            busy_poll: 0,
            prefer_busy_poll: false,
            busy_poll_budget: 0,
            incoming_cpu: -1,
            max_pacing_rate: u64::MAX,
            pacing_rate: u64::MAX,
            pacing_status: crate::netlink::SK_PACING_NONE,
            connected: false,
            dst_portid: 0,
            dst_group: 0,
        });
        self.route_acks[index] = if protocol == NETLINK_ROUTE {
            Some(Vec::new())
        } else {
            None
        };
        Ok(fd)
    }

    /// Bind a userspace socket to a port ID and group mask.  The first
    /// autobind uses the init task's TGID (1).  If that ID is occupied in the
    /// same protocol table, the bounded deterministic rover searches unused
    /// negative port IDs; explicit-port collisions return EADDRINUSE.  Linux's
    /// randomized CRNG selection remains a separate obligation.
    pub fn user_bind(&mut self, fd: u32, address: SockAddrNl) -> Result<(), i32> {
        self.user_bind_with_cred(fd, address, &Cred::root())
    }

    /// Bind with an explicit caller credential, enforcing per-protocol
    /// `nl_table[protocol]` isolation, `netlink_realloc_groups`, bound portid
    /// matching, and `rtnetlink_bind` (`net/core/rtnetlink.c:7171-7181`) in
    /// the order of `netlink_bind` (`net/netlink/af_netlink.c:989-1080`).
    pub fn user_bind_with_cred(
        &mut self,
        fd: u32,
        address: SockAddrNl,
        cred: &Cred,
    ) -> Result<(), i32> {
        let index = self.find_user_socket(fd).ok_or(EBADF)?;
        let mut socket = self.user_sockets[index].expect("socket slot checked");
        if address.family != AF_NETLINK as u16 {
            return Err(EINVAL);
        }
        let groups = address.groups;
        if groups != 0 {
            // netlink_bind allocates/publishes the group array before checking
            // an already-bound port ID, protocol bind hooks, or insertion.
            // Keep that state even when one of those later operations fails.
            publish_group_storage(&mut socket);
            self.user_sockets[index] = Some(socket);
        }
        if socket.bound && address.pid != socket.portid {
            return Err(EINVAL);
        }
        if socket.protocol == NETLINK_ROUTE && groups != 0 {
            for bit in 0..32u32 {
                if groups & (1u32 << bit) != 0 {
                    crate::rtnetlink::rtnetlink_bind(cred, socket.user_ns, bit + 1)?;
                }
            }
        }
        if socket.bound {
            if !self.set_groups_for_protocol(
                socket.protocol,
                socket.portid,
                groups,
                socket.groups_hi,
            ) {
                return Err(ESRCH);
            }
            socket.groups = groups;
            self.user_sockets[index] = Some(socket);
            self.sync_listener_no_enobufs_for(socket.protocol, socket.portid, socket.no_enobufs);
            return Ok(());
        }

        let portid = if address.pid == 0 {
            self.autobind_portid_for(socket.protocol)
        } else {
            address.pid
        };
        if self.portid_in_use_for(socket.protocol, portid) {
            return Err(EADDRINUSE);
        }
        self.listen_for_protocol(socket.protocol, portid, groups, socket.groups_hi)
            .map_err(|error| if error == EEXIST { EADDRINUSE } else { error })?;
        socket.bound = true;
        socket.portid = portid;
        socket.groups = groups;
        self.user_sockets[index] = Some(socket);
        self.sync_listener_no_enobufs_for(socket.protocol, socket.portid, socket.no_enobufs);
        Ok(())
    }

    /// Connect a userspace socket to a saved netlink destination.  AF_UNSPEC
    /// disconnects; AF_NETLINK autobinds if needed and saves the peer and the
    /// one-based group index, matching netlink_connect.
    pub fn user_connect(&mut self, fd: u32, address: SockAddrNl) -> Result<(), i32> {
        self.user_connect_with_cred(fd, address, &Cred::root())
    }

    /// Connect with an explicit caller credential, enforcing
    /// `netlink_allowed(sock, NL_CFG_F_NONROOT_SEND)` (`af_netlink.c:1109-1111`)
    /// before autobinding whenever `nl_groups != 0 || nl_pid != 0`.
    pub fn user_connect_with_cred(
        &mut self,
        fd: u32,
        address: SockAddrNl,
        cred: &Cred,
    ) -> Result<(), i32> {
        let index = self.find_user_socket(fd).ok_or(EBADF)?;
        let mut socket = self.user_sockets[index].expect("socket slot checked");
        if address.family == AF_UNSPEC as u16 {
            socket.connected = false;
            socket.dst_portid = 0;
            socket.dst_group = 0;
            self.user_sockets[index] = Some(socket);
            return Ok(());
        }
        if address.family != AF_NETLINK as u16 {
            return Err(EINVAL);
        }
        // Neither NETLINK_KOBJECT_UEVENT nor NETLINK_ROUTE sets
        // NL_CFG_F_NONROOT_SEND, so connecting to a nonzero port ID or group
        // requires CAP_NET_ADMIN in the socket's network user namespace.
        if (address.groups != 0 || address.pid != 0)
            && !ns_capable(cred, socket.user_ns, CAP_NET_ADMIN)
        {
            return Err(EPERM);
        }
        if !socket.bound {
            self.user_bind(fd, SockAddrNl::kernel())?;
            socket = self.user_sockets[index].expect("socket slot checked");
        }
        socket.connected = true;
        socket.dst_portid = address.pid;
        socket.dst_group = group_index(address.groups);
        self.user_sockets[index] = Some(socket);
        Ok(())
    }

    /// Resolve the destination used by a send with no explicit msg_name.
    pub fn user_connected_destination(&self, fd: u32) -> Result<SockAddrNl, i32> {
        let index = self.find_user_socket(fd).ok_or(EBADF)?;
        let socket = self.user_sockets[index].expect("socket slot checked");
        if socket.connected {
            Ok(SockAddrNl {
                family: AF_NETLINK as u16,
                pad: 0,
                pid: socket.dst_portid,
                groups: group_mask(socket.dst_group),
            })
        } else {
            Ok(SockAddrNl::kernel())
        }
    }

    /// Return the local or saved-peer address through the netlink `getname`
    /// operation.  An unconnected peer has the zero destination stored by
    /// `netlink_connect`, while the local address remains the bound port ID and
    /// group mask even before the first bind.
    pub fn user_getname(&self, fd: u32, peer: bool) -> Result<SockAddrNl, i32> {
        self.check_socket_fd(fd)?;
        let index = self.find_user_socket(fd).ok_or(EBADF)?;
        let socket = self.user_sockets[index].expect("socket slot checked");
        if peer {
            if socket.connected {
                Ok(SockAddrNl {
                    family: AF_NETLINK as u16,
                    pad: 0,
                    pid: socket.dst_portid,
                    groups: group_mask(socket.dst_group),
                })
            } else {
                Ok(SockAddrNl::kernel())
            }
        } else {
            Ok(SockAddrNl {
                family: AF_NETLINK as u16,
                pad: 0,
                pid: socket.portid,
                groups: socket.groups,
            })
        }
    }

    /// Resolve `SO_PEERNAME` through the netlink peer getname operation.  The
    /// pinned branch maps a negative getname result to ENOTCONN and rejects an
    /// input length greater than the 12-byte address record with EINVAL.
    pub fn user_peer_name_option(&self, fd: u32, input_len: i32) -> Result<UserPeerName, i32> {
        if input_len < 0 {
            return Err(EINVAL);
        }
        let address = self.user_getname(fd, true).map_err(|_| ENOTCONN)?;
        let name_len = core::mem::size_of::<SockAddrNl>() as i32;
        if name_len < input_len {
            return Err(EINVAL);
        }
        Ok(UserPeerName {
            address,
            copy_len: input_len as usize,
        })
    }

    /// Return the pinned `NETLINK_LIST_MEMBERSHIPS` snapshot.  The safe
    /// result separates the complete words that fit in the caller's buffer
    /// from the aligned required length that the syscall writes back.  The
    /// registered uevent protocol has one 32-bit word; larger counts are
    /// explicitly unsupported rather than being truncated or indexed out of
    /// bounds.
    pub fn user_list_memberships(
        &self,
        fd: u32,
        level: u32,
        input_len: i32,
    ) -> Result<UserMembershipList, i32> {
        self.check_socket_fd(fd)?;
        if level != SOL_NETLINK {
            return Err(ENOPROTOOPT);
        }
        if input_len < 0 {
            return Err(EINVAL);
        }
        let index = self.find_user_socket(fd).ok_or(EBADF)?;
        let socket = self.user_sockets[index].expect("socket slot checked");
        if socket.ngroups > 64 {
            return Err(EOPNOTSUPP);
        }
        let required_len = membership_list_len(socket.ngroups);
        let copy_len = core::cmp::min(input_len as usize, required_len) & !3;
        let mut raw = [0u8; 8];
        raw[..4].copy_from_slice(&socket.groups.to_le_bytes());
        raw[4..8].copy_from_slice(&socket.groups_hi.to_le_bytes());
        let mut bytes = [0u8; 8];
        if copy_len != 0 {
            bytes[..copy_len].copy_from_slice(&raw[..copy_len]);
        }
        Ok(UserMembershipList {
            bytes,
            copy_len,
            required_len,
        })
    }

    /// Read one bounded `SOL_NETLINK` flag from the socket record.  CAP_ACK,
    /// EXT_ACK and NO_ENOBUFS are supported; other options retain ENOPROTOOPT.
    pub fn user_netlink_flag(&self, fd: u32, level: u32, optname: u32) -> Result<i32, i32> {
        self.check_socket_fd(fd)?;
        if level != SOL_NETLINK {
            return Err(ENOPROTOOPT);
        }
        let index = self.find_user_socket(fd).ok_or(EBADF)?;
        let socket = self.user_sockets[index].expect("socket slot checked");
        match optname {
            NETLINK_CAP_ACK => Ok(socket.cap_ack as i32),
            NETLINK_EXT_ACK => Ok(socket.ext_ack as i32),
            NETLINK_NO_ENOBUFS => Ok(socket.no_enobufs as i32),
            _ => Err(ENOPROTOOPT),
        }
    }

    /// Add or drop one group membership without replacing the socket's port ID
    /// or receive queue.  An unbound socket retains the mask for `getname`; a
    /// subsequent bind replaces only the low 32 bits of the mask, as in Linux.
    /// CAP_ACK, EXT_ACK and NO_ENOBUFS use the same common value import but do
    /// not allocate groups.
    pub fn user_setsockopt(
        &mut self,
        fd: u32,
        level: u32,
        optname: u32,
        value: u32,
    ) -> Result<(), i32> {
        self.user_setsockopt_with_cred(fd, level, optname, value, &Cred::root())
    }

    /// `netlink_setsockopt` (`af_netlink.c:1680-1725`) with an explicit caller
    /// credential for `rtnetlink_bind` on `NETLINK_ADD_MEMBERSHIP`.
    pub fn user_setsockopt_with_cred(
        &mut self,
        fd: u32,
        level: u32,
        optname: u32,
        value: u32,
        cred: &Cred,
    ) -> Result<(), i32> {
        self.check_socket_fd(fd)?;
        let membership = optname == NETLINK_ADD_MEMBERSHIP || optname == NETLINK_DROP_MEMBERSHIP;
        if level != SOL_NETLINK
            || (!membership
                && !matches!(
                    optname,
                    NETLINK_CAP_ACK | NETLINK_EXT_ACK | NETLINK_NO_ENOBUFS
                ))
        {
            return Err(ENOPROTOOPT);
        }
        let index = self.find_user_socket(fd).ok_or(EBADF)?;
        let mut socket = self.user_sockets[index].expect("socket slot checked");
        if matches!(
            optname,
            NETLINK_CAP_ACK | NETLINK_EXT_ACK | NETLINK_NO_ENOBUFS
        ) {
            if optname == NETLINK_CAP_ACK {
                socket.cap_ack = value != 0;
            } else if optname == NETLINK_EXT_ACK {
                socket.ext_ack = value != 0;
            } else {
                socket.no_enobufs = value != 0;
            }
            self.user_sockets[index] = Some(socket);
            if optname == NETLINK_NO_ENOBUFS && socket.bound {
                if let Some(listener) =
                    self.uevent_listeners.iter_mut().flatten().find(|listener| {
                        listener.protocol == socket.protocol && listener.portid == socket.portid
                    })
                {
                    listener.no_enobufs = socket.no_enobufs;
                    if socket.no_enobufs {
                        // The pinned option clears congestion on every nonzero
                        // set, but deliberately leaves an existing sk_err.
                        listener.congested = false;
                    }
                }
            }
            return Ok(());
        }
        // The pinned operation reallocates the group array before validating
        // the group number.  Preserve that visible state on EINVAL as well as
        // on a later bind-hook or subscription failure.
        publish_group_storage(&mut socket);
        self.user_sockets[index] = Some(socket);
        if value == 0 || value > socket.ngroups {
            return Err(EINVAL);
        }
        if optname == NETLINK_ADD_MEMBERSHIP && socket.protocol == NETLINK_ROUTE {
            crate::rtnetlink::rtnetlink_bind(cred, socket.user_ns, value)?;
        }
        let (groups, groups_hi) = if value <= 32 {
            let bit = 1u32 << (value - 1);
            let lo = if optname == NETLINK_ADD_MEMBERSHIP {
                socket.groups | bit
            } else {
                socket.groups & !bit
            };
            (lo, socket.groups_hi)
        } else {
            let bit = 1u32 << (value - 33);
            let hi = if optname == NETLINK_ADD_MEMBERSHIP {
                socket.groups_hi | bit
            } else {
                socket.groups_hi & !bit
            };
            (socket.groups, hi)
        };
        if socket.bound
            && !self.set_groups_for_protocol(socket.protocol, socket.portid, groups, groups_hi)
        {
            return Err(ESRCH);
        }
        socket.groups = groups;
        socket.groups_hi = groups_hi;
        self.user_sockets[index] = Some(socket);
        Ok(())
    }

    /// Close a userspace socket and remove its group subscription.  The fd
    /// slot becomes available for immediate reuse.
    pub fn user_close(&mut self, fd: u32) -> Result<(), i32> {
        let index = self.find_user_socket(fd).ok_or(EBADF)?;
        let socket = self.user_sockets[index].expect("socket slot checked");
        self.user_sockets[index] = None;
        self.route_acks[index] = None;
        if socket.bound {
            self.unlisten_for_protocol(socket.protocol, socket.portid);
        }
        Ok(())
    }

    /// Send one contiguous netlink message buffer to the kernel uevent
    /// socket.  Each request-flagged, type >= NLMSG_MIN_TYPE message follows
    /// `uevent_net_rcv_skb`: strip its header, append SEQNUM, and broadcast
    /// group 1.  The send return value remains the original buffer length,
    /// including when the kernel input handler drops a malformed message.
    pub fn user_sendmsg(
        &mut self,
        fd: u32,
        destination: SockAddrNl,
        packet: &[u8],
        kobj: &mut KobjectTable,
    ) -> Result<usize, i32> {
        self.user_sendmsg_scattered(fd, destination, &SliceMessage::new(packet), kobj)
    }

    /// Send a validated contiguous or scattered message source to the kernel
    /// uevent socket.  Headers and bounded callback/ACK copies may cross any
    /// iovec boundary; no userspace pointer enters the safe netlink boundary.
    pub fn user_sendmsg_scattered(
        &mut self,
        fd: u32,
        destination: SockAddrNl,
        packet: &dyn MessageSource,
        kobj: &mut KobjectTable,
    ) -> Result<usize, i32> {
        self.user_sendmsg_scattered_impl(fd, destination, true, packet, kobj, None)
    }

    /// Send with an explicit credential snapshot for capability checks.
    /// Existing callers retain the original API; the syscall boundary passes
    /// whether `msg_name` was explicit via [`Self::user_sendmsg_scattered_with_cred_and_dst`].
    pub fn user_sendmsg_scattered_with_cred(
        &mut self,
        fd: u32,
        destination: SockAddrNl,
        packet: &dyn MessageSource,
        kobj: &mut KobjectTable,
        cred: &Cred,
    ) -> Result<usize, i32> {
        self.user_sendmsg_scattered_impl(fd, destination, true, packet, kobj, Some(cred))
    }

    /// Send with explicit caller credential and whether `msg_namelen != 0`
    /// (`NETLINK_SKB_DST`, `af_netlink.c:1872-1889`).
    pub fn user_sendmsg_scattered_with_cred_and_dst(
        &mut self,
        fd: u32,
        destination: SockAddrNl,
        explicit_destination: bool,
        packet: &dyn MessageSource,
        kobj: &mut KobjectTable,
        cred: &Cred,
    ) -> Result<usize, i32> {
        self.user_sendmsg_scattered_impl(
            fd,
            destination,
            explicit_destination,
            packet,
            kobj,
            Some(cred),
        )
    }

    fn user_sendmsg_scattered_impl(
        &mut self,
        fd: u32,
        destination: SockAddrNl,
        explicit_destination: bool,
        packet: &dyn MessageSource,
        kobj: &mut KobjectTable,
        cred: Option<&Cred>,
    ) -> Result<usize, i32> {
        let index = self.find_user_socket(fd).ok_or(EBADF)?;
        let socket = self.user_sockets[index].expect("socket slot checked");
        packet.validate()?;
        let packet_len = packet.len();
        if packet.is_empty() {
            return Err(ENODATA);
        }
        if destination.family != AF_NETLINK as u16 {
            return Err(EINVAL);
        }
        let destination_group = group_index(destination.groups);
        let effective_cred = match cred {
            Some(cred) => *cred,
            None => task::current_cred().unwrap_or_else(|_| Cred::root()),
        };
        // netlink_sendmsg (af_netlink.c:1881-1884): explicit destinations with
        // nonzero group or port ID require netlink_allowed(NL_CFG_F_NONROOT_SEND)
        // before autobind; connected destinations (msg_namelen == 0) were
        // already authorized at connect().
        if explicit_destination
            && (destination_group != 0 || destination.pid != 0)
            && !ns_capable(&effective_cred, socket.user_ns, CAP_NET_ADMIN)
        {
            return Err(EPERM);
        }
        if !socket.bound {
            self.user_bind(fd, SockAddrNl::kernel())?;
        }
        // netlink_sendmsg checks the socket's send buffer after autobind and
        // before allocating/copying the skb. Normalization keeps this positive.
        let send_buffer = self.user_sockets[index].expect("bound sender").sndbuf;
        if packet_len > (send_buffer - NETLINK_SNDBUF_RESERVE as i32) as usize {
            return Err(EMSGSIZE);
        }
        let sender_portid = self.user_sockets[index].expect("bound sender").portid;
        let owned =
            UeventMessage::new_from_source(sender_portid, group_mask(destination_group), packet)?;
        if destination.groups != 0 {
            self.user_multicast_scattered(socket.protocol, destination.pid, &owned)?;
            if destination.pid != 0 {
                return self.user_unicast_scattered(socket.protocol, destination.pid, &owned);
            }
        } else if destination.pid != 0 {
            return self.user_unicast_scattered(socket.protocol, destination.pid, &owned);
        }
        if socket.protocol == NETLINK_ROUTE {
            let cred = match cred {
                Some(cred) => *cred,
                None => task::current_cred().map_err(|_| EPERM)?,
            };
            return crate::rtnetlink::route_sendmsg_scattered_with_dst(
                self,
                index,
                &owned,
                explicit_destination,
                &cred,
            );
        }
        // The owned skb-like image is the source for all later parsing and
        // ACK copies.  In particular, a user copy fault happens before any
        // multicast, unicast, callback, sequence, or ACK side effect.
        let packet = &owned;

        let mut offset = 0usize;
        while packet_len.saturating_sub(offset) >= NLMSG_HDRLEN {
            let remaining = packet_len - offset;
            let mut header = [0u8; NLMSG_HDRLEN];
            packet.copy_to(offset, &mut header)?;
            let len = read_u32(&header, 0) as usize;
            if len < NLMSG_HDRLEN || len > remaining {
                break;
            }
            let flags = read_u16(&header, 6);
            let kind = read_u16(&header, 4);
            // netlink_rcv_skb passes the *remaining* skb to the callback
            // before pulling the aligned nlmsg. The header still counts
            // against UEVENT_BUFFER_SIZE when SEQNUM is appended.
            let mut error = 0;
            let mut ext_message = None;
            if flags & NLM_F_REQUEST != 0 && kind >= NLMSG_MIN_TYPE {
                // uevent_net_rcv_skb (lib/kobject_uevent.c:756-760) +
                // __netlink_ns_capable (af_netlink.c:849-854): require
                // CAP_SYS_ADMIN on the sender, and also on the socket opener
                // unless NETLINK_SKB_DST (explicit destination) was set.
                let opener_ok = explicit_destination
                    || ns_capable(&socket.file_cred, socket.user_ns, CAP_SYS_ADMIN);
                let sender_ok = ns_capable(&effective_cred, socket.user_ns, CAP_SYS_ADMIN);
                if !(opener_ok && sender_ok) {
                    error = EPERM;
                    ext_message = Some(UEVENT_CAP_EXT_MSG);
                } else {
                    let mut gathered = [0u8; kobject::UEVENT_BUFFER_SIZE];
                    let mut message = [0u8; kobject::UEVENT_BUFFER_SIZE];
                    let appended = if remaining <= gathered.len() {
                        // Import the complete remaining skb before changing the
                        // sequence.  The closure is then an infallible kernel copy.
                        packet.copy_to(offset, &mut gathered[..remaining])?;
                        kobj.append_uevent_seqnum_from(remaining, &mut message, |dst| {
                            dst.copy_from_slice(&gathered[..remaining]);
                        })
                    } else {
                        // The pinned size check fails before skb_copy_expand.  No
                        // data copy is needed on this branch.
                        kobj.append_uevent_seqnum_from(remaining, &mut message, |_| {})
                    };
                    match appended {
                        Ok(end) => {
                            let result = self.uevent_broadcast(&message[NLMSG_HDRLEN..end]);
                            if !matches!(result, ESRCH | ENOBUFS) {
                                error = result;
                            }
                        }
                        Err(errno) => {
                            error = errno;
                            if errno == EINVAL {
                                // append_uevent_seqnum_from returns EINVAL only for
                                // the pinned UEVENT_BUFFER_SIZE overflow, whose
                                // extended-error producer is this exact string.
                                ext_message = Some(UEVENT_EXT_MSG);
                            }
                        }
                    }
                }
            }
            if flags & NLM_F_ACK != 0 || error != 0 {
                let portid = self.user_sockets[index].expect("bound sender").portid;
                self.netlink_ack(
                    portid,
                    &header,
                    len,
                    AckError {
                        code: error,
                        ext_message,
                    },
                    packet,
                    offset,
                )?;
            }
            let Some(aligned) = len.checked_add(3).map(|value| value & !3) else {
                break;
            };
            offset += if aligned > remaining {
                remaining
            } else {
                aligned
            };
        }
        Ok(packet_len)
    }

    /// Deliver a raw user multicast within `nl_table[protocol]` before the
    /// destination's unicast or kernel-input leg.  The broadcast result is
    /// intentionally ignored, as in netlink_sendmsg; per-listener overflow
    /// state remains observable.
    fn user_multicast_scattered(
        &mut self,
        protocol: u32,
        destination_portid: u32,
        message: &UeventMessage,
    ) -> Result<(), i32> {
        self.user_broadcast(
            protocol,
            message.clone(),
            destination_portid,
            message.portid,
        );
        Ok(())
    }

    fn user_broadcast(
        &mut self,
        protocol: u32,
        message: UeventMessage,
        destination_portid: u32,
        sender_portid: u32,
    ) {
        let mut dropped = 0usize;
        for slot in &mut self.uevent_listeners {
            let Some(listener) = slot else {
                continue;
            };
            if listener.protocol != protocol
                || listener.groups & message.groups == 0
                || listener.portid == sender_portid
                || listener.portid == destination_portid
            {
                continue;
            }
            if listener.len == UEVENT_QUEUE_LEN {
                listener.overrun();
                dropped += 1;
                continue;
            }
            let tail = (listener.head + listener.len) % UEVENT_QUEUE_LEN;
            listener.queue[tail] = message.clone();
            listener.len += 1;
        }
        self.uevent_dropped += dropped;
    }

    /// Route one explicit user-to-user unicast datagram within
    /// `nl_table[protocol]` through the owned message prepared by
    /// `user_sendmsg_scattered`.
    fn user_unicast_scattered(
        &mut self,
        protocol: u32,
        portid: u32,
        message: &UeventMessage,
    ) -> Result<usize, i32> {
        self.uevent_unicast(protocol, portid, message.clone())
    }

    fn uevent_unicast(
        &mut self,
        protocol: u32,
        portid: u32,
        message: UeventMessage,
    ) -> Result<usize, i32> {
        let return_len = message.as_bytes().len();
        if self.user_sockets.iter().flatten().any(|socket| {
            socket.bound
                && socket.protocol == protocol
                && socket.portid == portid
                && socket.connected
                && socket.dst_portid != message.portid
        }) {
            return Err(ECONNREFUSED);
        }
        let Some(listener) = self
            .uevent_listeners
            .iter_mut()
            .flatten()
            .find(|listener| listener.protocol == protocol && listener.portid == portid)
        else {
            return Err(ECONNREFUSED);
        };
        if listener.len == UEVENT_QUEUE_LEN {
            listener.pending_error = Some(ENOBUFS);
            self.uevent_dropped += 1;
            return Err(EAGAIN);
        }
        let tail = (listener.head + listener.len) % UEVENT_QUEUE_LEN;
        listener.queue[tail] = message;
        listener.len += 1;
        Ok(return_len)
    }

    /// Success always echoes only the header. Errors echo the aligned request
    /// unless the sender enabled NETLINK_CAP_ACK, in which case they are capped
    /// and marked NLM_F_CAPPED just like successful replies.  The bounded
    /// oversized-uevent message is appended as an NLMSGERR_ATTR_MSG TLV only
    /// when the sender also enabled NETLINK_EXT_ACK.
    fn netlink_ack(
        &mut self,
        portid: u32,
        request_header: &[u8],
        request_len: usize,
        error: AckError,
        packet: &dyn MessageSource,
        offset: usize,
    ) -> Result<(), i32> {
        let code = error.code;
        let ext_message = error.ext_message;
        let sender =
            self.user_sockets.iter().flatten().find(|socket| {
                socket.protocol == NETLINK_KOBJECT_UEVENT && socket.portid == portid
            });
        let cap_ack = sender.is_some_and(|socket| socket.cap_ack);
        let ext_ack = sender.is_some_and(|socket| socket.ext_ack);
        let capped = code == 0 || cap_ack;
        let echoed = if capped { NLMSG_HDRLEN } else { request_len };
        let tlv_len = match (ext_ack, ext_message) {
            (true, Some(message)) => {
                let attr_len = 4 + message.len();
                (attr_len + 3) & !3
            }
            _ => 0,
        };
        let len = NLMSG_HDRLEN + 4 + ((echoed + 3) & !3) + tlv_len;
        let mut ack_flags = 0;
        if capped {
            ack_flags |= NLM_F_CAPPED;
        }
        if tlv_len != 0 {
            ack_flags |= NLM_F_ACK_TLVS;
        }
        let mut reply = match UeventMessage::new_owned(portid, 0, len) {
            Ok(reply) => reply,
            Err(_) => {
                // netlink_ack reports allocation failure through sk_err rather
                // than replacing the original send result.
                if let Some(listener) = self
                    .uevent_listeners
                    .iter_mut()
                    .flatten()
                    .find(|l| l.protocol == NETLINK_KOBJECT_UEVENT && l.portid == portid)
                {
                    listener.pending_error = Some(ENOBUFS);
                    self.uevent_dropped += 1;
                }
                return Ok(());
            }
        };
        let Some(listener) = self
            .uevent_listeners
            .iter_mut()
            .flatten()
            .find(|l| l.protocol == NETLINK_KOBJECT_UEVENT && l.portid == portid)
        else {
            return Ok(());
        };
        if listener.len == UEVENT_QUEUE_LEN {
            listener.pending_error = Some(ENOBUFS);
            self.uevent_dropped += 1;
            return Ok(());
        }
        {
            let bytes = reply.as_bytes_mut();
            bytes[..4].copy_from_slice(&(len as u32).to_le_bytes());
            bytes[4..6].copy_from_slice(&NLMSG_ERROR.to_le_bytes());
            bytes[6..8].copy_from_slice(&ack_flags.to_le_bytes());
            bytes[8..12].copy_from_slice(&request_header[8..12]);
            bytes[12..16].copy_from_slice(&portid.to_le_bytes());
            bytes[16..20].copy_from_slice(&code.to_le_bytes());
            // Capped replies echo only the header; uncapped errors echo the
            // complete request. A source fault is returned before publication.
            packet.copy_to(offset, &mut bytes[20..20 + echoed])?;
            if let (true, Some(message)) = (ext_ack, ext_message) {
                // The bounded producer string is 23 bytes including NUL, so
                // attr_len is 27 and fits u16.  The owned reply is zeroed, so
                // the alignment byte after the string is already zero.
                // nlmsg_append pads the original request to a four-byte
                // boundary before attributes are appended.
                let tlv_offset = 20 + ((echoed + 3) & !3);
                let attr_len = 4 + message.len();
                bytes[tlv_offset..tlv_offset + 2].copy_from_slice(&(attr_len as u16).to_le_bytes());
                bytes[tlv_offset + 2..tlv_offset + 4]
                    .copy_from_slice(&NLMSGERR_ATTR_MSG.to_le_bytes());
                bytes[tlv_offset + 4..tlv_offset + 4 + message.len()].copy_from_slice(message);
            }
        }
        listener.queue[(listener.head + listener.len) % UEVENT_QUEUE_LEN] = reply;
        listener.len += 1;
        Ok(())
    }

    /// Read one of the bounded generic socket identity options.  `SO_ERROR`
    /// retains its clear-on-read behavior; the other options only inspect the
    /// existing socket record and never alter listener state.
    pub fn user_socket_option(&mut self, fd: u32, level: u32, optname: u32) -> Result<i32, i32> {
        self.check_socket_fd(fd)?;
        if level != crate::netlink::SOL_SOCKET {
            return Err(ENOPROTOOPT);
        }
        let index = self.find_user_socket(fd).ok_or(EBADF)?;
        let socket = self.user_sockets[index].expect("socket slot checked");
        match optname {
            crate::netlink::SO_DEBUG => Ok(socket.debug as i32),
            crate::netlink::SO_PRIORITY => Ok(socket.priority as i32),
            crate::netlink::SO_MARK => Ok(socket.mark as i32),
            crate::netlink::SO_TYPE => Ok(socket.kind as i32),
            crate::netlink::SO_PROTOCOL => Ok(socket.protocol as i32),
            crate::netlink::SO_DOMAIN => Ok(AF_NETLINK as i32),
            crate::netlink::SO_DONTROUTE => Ok(socket.dont_route as i32),
            crate::netlink::SO_NO_CHECK => Ok(socket.no_check as i32),
            crate::netlink::SO_BROADCAST => Ok(socket.broadcast as i32),
            crate::netlink::SO_KEEPALIVE => Ok(socket.keepalive as i32),
            crate::netlink::SO_RXQ_OVFL => Ok(socket.rxq_ovfl as i32),
            crate::netlink::SO_WIFI_STATUS => Ok(socket.wifi_status as i32),
            crate::netlink::SO_NOFCS => Ok(socket.nofcs as i32),
            crate::netlink::SO_RCVMARK => Ok(socket.rcvmark as i32),
            crate::netlink::SO_RCVPRIORITY => Ok(socket.rcvpriority as i32),
            crate::netlink::SO_LOCK_FILTER => Ok(socket.filter_locked as i32),
            crate::netlink::SO_SELECT_ERR_QUEUE => Ok(socket.select_err_queue as i32),
            crate::netlink::SO_TIMESTAMP_OLD => {
                Ok((socket.rcv_tstamp && !socket.tstamp_new && !socket.rcv_tstamp_ns) as i32)
            }
            crate::netlink::SO_TIMESTAMPNS_OLD => {
                Ok((socket.rcv_tstamp_ns && !socket.tstamp_new) as i32)
            }
            crate::netlink::SO_TIMESTAMP_NEW => Ok((socket.rcv_tstamp && socket.tstamp_new) as i32),
            crate::netlink::SO_TIMESTAMPNS_NEW => {
                Ok((socket.rcv_tstamp_ns && socket.tstamp_new) as i32)
            }
            crate::netlink::SO_INCOMING_CPU => Ok(socket.incoming_cpu),
            // The pinned initializer is zero and netlink has no NAPI producer.
            // Runtime NAPI assignment remains a separate obligation.
            crate::netlink::SO_INCOMING_NAPI_ID => Ok(0),
            // CONFIG_NET_RX_BUSY_POLL is enabled in the pinned configuration.
            // The initial sysctl value is zero; runtime sysctl changes remain open.
            crate::netlink::SO_BUSY_POLL => Ok(socket.busy_poll as i32),
            crate::netlink::SO_PREFER_BUSY_POLL => Ok(socket.prefer_busy_poll as i32),
            // AF_NETLINK never enables SOCK_ZEROCOPY: its set branch rejects
            // the family before publishing a value. TXREHASH requires TCP and
            // returns before producing a value for this socket.
            crate::netlink::SO_ZEROCOPY => Ok(0),
            crate::netlink::SO_TXREHASH => Err(EOPNOTSUPP),
            // No reserved-memory producer exists for AF_NETLINK, and every
            // in-range set is rejected by the non-TCP helper below.
            crate::netlink::SO_RESERVE_MEM => Ok(0),
            crate::netlink::SO_BUF_LOCK => Ok(i32::from(
                socket.userlocks & crate::netlink::SOCK_BUF_LOCK_MASK,
            )),
            crate::netlink::SO_OOBINLINE => Ok(socket.oob_inline as i32),
            crate::netlink::SO_REUSEADDR => Ok(socket.reuseaddr as i32),
            crate::netlink::SO_REUSEPORT => Ok(socket.reuseport as i32),
            crate::netlink::SO_RCVLOWAT => Ok(socket.rcvlowat),
            crate::netlink::SO_SNDLOWAT => Ok(1),
            crate::netlink::SO_SNDBUF => Ok(socket.sndbuf),
            // netlink_ops has no set_peek_off callback, so both generic
            // operations reject this option before any value is produced.
            crate::netlink::SO_PEEK_OFF => Err(EOPNOTSUPP),
            crate::netlink::SO_ACCEPTCONN => {
                Ok((socket.state == crate::netlink::TCP_LISTEN) as i32)
            }
            crate::netlink::SO_PASSCRED => Ok(socket.scm_credentials as i32),
            // The pinned configuration enables security networking, and
            // sk_may_scm_recv explicitly permits AF_NETLINK. LSM and SCM_SECURITY
            // ancillary delivery remain separate obligations.
            crate::netlink::SO_PASSSEC => Ok(socket.scm_security as i32),
            // PIDFD and rights require AF_UNIX, not AF_NETLINK.
            crate::netlink::SO_PASSPIDFD | crate::netlink::SO_PASSRIGHTS => Err(EOPNOTSUPP),
            // The pinned generic get branch leaves its zeroed union unchanged.
            crate::netlink::SO_BSDCOMPAT => Ok(0),
            crate::netlink::SO_ERROR => self.user_socket_error(fd),
            _ => Err(ENOPROTOOPT),
        }
    }

    /// Return a native 16-byte timeout record.  Old and new option numbers
    /// share this representation on x86_64; the caller's length controls only
    /// the copied prefix.
    pub fn user_timeout_option(
        &mut self,
        fd: u32,
        level: u32,
        optname: u32,
    ) -> Result<UserTimeoutOption, i32> {
        self.check_socket_fd(fd)?;
        if level != crate::netlink::SOL_SOCKET {
            return Err(ENOPROTOOPT);
        }
        let index = self.find_user_socket(fd).ok_or(EBADF)?;
        let socket = self.user_sockets[index].expect("socket slot checked");
        let timeo = match optname {
            crate::netlink::SO_RCVTIMEO_OLD | crate::netlink::SO_RCVTIMEO_NEW => socket.rcvtimeo,
            crate::netlink::SO_SNDTIMEO_OLD | crate::netlink::SO_SNDTIMEO_NEW => socket.sndtimeo,
            _ => return Err(ENOPROTOOPT),
        };
        let tv = timeout_to_timeval(timeo);
        let mut bytes = [0u8; 16];
        bytes[..8].copy_from_slice(&tv.tv_sec.to_le_bytes());
        bytes[8..].copy_from_slice(&tv.tv_usec.to_le_bytes());
        Ok(UserTimeoutOption { bytes, len: 16 })
    }

    /// Apply `sock_set_timeout` to one socket.  Invalid microseconds return
    /// before publication; a negative second commits zero and returns the
    /// condition for the payload's rate-limited warning path.
    pub fn user_set_timeout(
        &mut self,
        fd: u32,
        level: u32,
        optname: u32,
        tv: SocketTimeval,
    ) -> Result<bool, i32> {
        self.check_socket_fd(fd)?;
        if level != crate::netlink::SOL_SOCKET {
            return Err(ENOPROTOOPT);
        }
        let index = self.find_user_socket(fd).ok_or(EBADF)?;
        let mut socket = self.user_sockets[index].expect("socket slot checked");
        let receive = match optname {
            crate::netlink::SO_RCVTIMEO_OLD | crate::netlink::SO_RCVTIMEO_NEW => true,
            crate::netlink::SO_SNDTIMEO_OLD | crate::netlink::SO_SNDTIMEO_NEW => false,
            _ => return Err(ENOPROTOOPT),
        };
        let (timeo, negative) = timeout_from_timeval(tv)?;
        if receive {
            socket.rcvtimeo = timeo;
        } else {
            socket.sndtimeo = timeo;
        }
        self.user_sockets[index] = Some(socket);
        Ok(negative)
    }

    /// Return a generic socket option in its ABI byte representation.  The
    /// integer-only `user_socket_option` remains the compatibility path for
    /// existing callers; variable-size records use this method instead.
    pub fn user_socket_option_bytes(
        &mut self,
        fd: u32,
        level: u32,
        optname: u32,
    ) -> Result<UserSocketOption, i32> {
        if level == crate::netlink::SOL_SOCKET && optname == crate::netlink::SO_LINGER {
            self.check_socket_fd(fd)?;
            let index = self.find_user_socket(fd).ok_or(EBADF)?;
            let socket = self.user_sockets[index].expect("socket slot checked");
            let mut bytes = [0u8; 8];
            bytes[..4].copy_from_slice(&(socket.linger_on as i32).to_le_bytes());
            // C assigns the unsigned-long jiffy quotient to int.  Preserve its
            // low 32 bits rather than saturating the userspace record.
            let seconds = (socket.linger_time / LINGER_HZ) as u32 as i32;
            bytes[4..].copy_from_slice(&seconds.to_le_bytes());
            return Ok(UserSocketOption { bytes, len: 8 });
        }
        let value = self.user_socket_option(fd, level, optname)?;
        let mut bytes = [0u8; 8];
        bytes[..4].copy_from_slice(&value.to_le_bytes());
        Ok(UserSocketOption { bytes, len: 4 })
    }

    /// Return a generic socket option using the caller's input length. The
    /// pacing-rate option has a 64-bit result when `input_len >= 8` and a
    /// clamped 32-bit result otherwise; all other options retain their existing
    /// representation.
    pub fn user_socket_option_bytes_len(
        &mut self,
        fd: u32,
        level: u32,
        optname: u32,
        input_len: i32,
    ) -> Result<UserSocketOption, i32> {
        if input_len < 0 {
            return Err(EINVAL);
        }
        if level == crate::netlink::SOL_SOCKET && optname == crate::netlink::SO_MAX_PACING_RATE {
            self.check_socket_fd(fd)?;
            let index = self.find_user_socket(fd).ok_or(EBADF)?;
            let socket = self.user_sockets[index].expect("socket slot checked");
            let mut bytes = [0u8; 8];
            let len = if input_len >= 8 { 8 } else { 4 };
            if len == 8 {
                bytes.copy_from_slice(&socket.max_pacing_rate.to_le_bytes());
            } else {
                let value = socket.max_pacing_rate.min(u32::MAX as u64) as u32;
                bytes[..4].copy_from_slice(&value.to_le_bytes());
            }
            return Ok(UserSocketOption { bytes, len });
        }
        self.user_socket_option_bytes(fd, level, optname)
    }

    /// Return and clear the pending socket error for `SO_ERROR`. Linux reports
    /// the positive errno and atomically clears `sk_err`; an unbound socket or
    /// one without a pending error returns zero.
    pub fn user_socket_error(&mut self, fd: u32) -> Result<i32, i32> {
        self.check_socket_fd(fd)?;
        let index = self.find_user_socket(fd).ok_or(EBADF)?;
        let socket = self.user_sockets[index].expect("socket slot checked");
        if !socket.bound {
            return Ok(0);
        }
        let Some(listener) = self.uevent_listeners.iter_mut().flatten().find(|listener| {
            listener.protocol == socket.protocol && listener.portid == socket.portid
        }) else {
            return Ok(0);
        };
        Ok(listener.pending_error.take().map_or(0, |error| -error))
    }

    /// Apply the receive-side half of `netlink_rcv_wake` after the operation
    /// reaches the pinned `out` label. The scheduler wakeup remains unsupported.
    fn user_recv_wake(&mut self, fd: u32) {
        let Some(index) = self.find_user_socket(fd) else {
            return;
        };
        let socket = self.user_sockets[index].expect("socket slot checked");
        if !socket.bound {
            return;
        }
        if let Some(listener) = self.uevent_listeners.iter_mut().flatten().find(|listener| {
            listener.protocol == socket.protocol && listener.portid == socket.portid
        }) {
            listener.receive_wake();
        }
    }

    /// Whether the bounded receive control flow reaches `netlink_rcv_wake`.
    /// MSG_OOB and the unsupported blocking wait return before that label.
    fn user_recvmsg_wake_needed(&self, fd: u32, flags: i32) -> bool {
        if flags & MSG_OOB != 0 {
            return false;
        }
        let Some(index) = self.find_user_socket(fd) else {
            return false;
        };
        let socket = self.user_sockets[index].expect("socket slot checked");
        if !socket.bound {
            return false;
        }
        let Some(listener) = self.uevent_listeners.iter().flatten().find(|listener| {
            listener.protocol == socket.protocol && listener.portid == socket.portid
        }) else {
            return false;
        };
        listener.pending_error.is_some()
            || listener.len != 0
            || socket.nonblocking
            || flags & MSG_DONTWAIT != 0
    }

    /// Peek or remove the oldest message for a bound user socket, preserving the
    /// distinction between copied bytes, truncation, and the return value.
    pub fn user_recvmsg(&mut self, fd: u32, capacity: usize, flags: i32) -> Result<UserRecv, i32> {
        let wake = self.user_recvmsg_wake_needed(fd, flags);
        let result = self.user_recvmsg_inner(fd, capacity, flags);
        if wake {
            self.user_recv_wake(fd);
        }
        result
    }

    fn user_recvmsg_inner(
        &mut self,
        fd: u32,
        capacity: usize,
        flags: i32,
    ) -> Result<UserRecv, i32> {
        let index = self.find_user_socket(fd).ok_or(EBADF)?;
        let socket = self.user_sockets[index].expect("socket slot checked");
        if flags & MSG_OOB != 0 {
            return Err(EOPNOTSUPP);
        }
        if socket.protocol == NETLINK_ROUTE
            && self.route_acks[index]
                .as_ref()
                .is_some_and(|queue| !queue.is_empty())
        {
            return crate::rtnetlink::route_recvmsg(self, index, capacity, flags);
        }
        let mut listener =
            self.uevent_listeners.iter_mut().flatten().find(|l| {
                socket.bound && l.protocol == socket.protocol && l.portid == socket.portid
            });
        if let Some(err) = listener.as_deref_mut().and_then(|l| l.pending_error.take()) {
            return Err(err);
        }
        let front = listener.filter(|l| l.len != 0);
        if !socket.nonblocking && flags & MSG_DONTWAIT == 0 && front.is_none() {
            // A blocking wait needs a scheduler/waitqueue runtime.  Do not
            // turn that unsupported operation into a nonblocking EAGAIN.
            return Err(EOPNOTSUPP);
        }
        let listener = front.ok_or(EAGAIN)?;
        let message = if flags & MSG_PEEK != 0 {
            listener.queue[listener.head].clone()
        } else {
            self.pop_for_protocol(socket.protocol, socket.portid)
                .ok_or(EAGAIN)?
        };
        let full = message.as_bytes().len();
        let copied = core::cmp::min(capacity, full);
        let truncated = copied < full;
        let return_len = if flags & MSG_TRUNC != 0 { full } else { copied };
        Ok(UserRecv {
            message,
            copied,
            return_len,
            truncated,
        })
    }

    /// Receive into a validated scatter/gather sink.  Queue removal or peek
    /// happens before the sink write, exactly as in the existing syscall path;
    /// a write fault therefore leaves a peeked datagram queued but consumes a
    /// normal datagram. The congestion wake follows the sink copy as in Linux.
    pub fn user_recvmsg_into(
        &mut self,
        fd: u32,
        sink: &mut dyn MessageSink,
        flags: i32,
    ) -> Result<UserRecv, i32> {
        self.check_socket_fd(fd)?;
        let wake = self.user_recvmsg_wake_needed(fd, flags);
        let result = self.user_recvmsg_inner(fd, sink.len(), flags);
        let write_result = match &result {
            Ok(received) if received.copied != 0 => {
                sink.write(&received.message.as_bytes()[..received.copied])
            }
            _ => Ok(()),
        };
        if wake {
            self.user_recv_wake(fd);
        }
        match result {
            Ok(received) => {
                write_result?;
                Ok(received)
            }
            Err(error) => Err(error),
        }
    }

    /// Set `SO_MAX_PACING_RATE` with the pinned status transition and rate
    /// clamp. The pacing status changes only from `SK_PACING_NONE` to
    /// `SK_PACING_NEEDED`; a maximum value does not reset an existing request.
    pub fn user_set_max_pacing_rate(&mut self, fd: u32, level: u32, value: u64) -> Result<(), i32> {
        self.check_socket_fd(fd)?;
        if level != crate::netlink::SOL_SOCKET {
            return Err(ENOPROTOOPT);
        }
        let index = self.find_user_socket(fd).ok_or(EBADF)?;
        let mut socket = self.user_sockets[index].expect("socket slot checked");
        if value != u64::MAX && socket.pacing_status == crate::netlink::SK_PACING_NONE {
            socket.pacing_status = crate::netlink::SK_PACING_NEEDED;
        }
        socket.max_pacing_rate = value;
        if value < socket.pacing_rate {
            socket.pacing_rate = value;
        }
        self.user_sockets[index] = Some(socket);
        Ok(())
    }

    /// `sk_set_prio_allowed` and `sock_set_priority`.  The signed range check
    /// precedes capability fallback; an allowed value is stored as u32, so a
    /// privileged negative input retains its bit pattern on get.
    pub fn user_set_priority(
        &mut self,
        fd: u32,
        level: u32,
        optname: u32,
        value: i32,
        cred: &Cred,
    ) -> Result<(), i32> {
        self.check_socket_fd(fd)?;
        if level != crate::netlink::SOL_SOCKET || optname != crate::netlink::SO_PRIORITY {
            return Err(ENOPROTOOPT);
        }
        let index = self.find_user_socket(fd).ok_or(EBADF)?;
        let mut socket = self.user_sockets[index].expect("socket slot checked");
        let allowed = (0..=6).contains(&value)
            || ns_capable(cred, socket.user_ns, CAP_NET_RAW)
            || ns_capable(cred, socket.user_ns, CAP_NET_ADMIN);
        if !allowed {
            return Err(EPERM);
        }
        socket.priority = value as u32;
        self.user_sockets[index] = Some(socket);
        Ok(())
    }

    /// `SO_MARK`: require `CAP_NET_RAW` or `CAP_NET_ADMIN` in the socket's
    /// namespace and preserve the input's u32 bit pattern.  AF_NETLINK's
    /// connect/send path uses `dst_portid`/`dst_group` directly; there is no
    /// `sk_dst_cache` producer in this bounded model to reset.  Generic
    /// route-cache reset behavior remains a separate obligation.
    pub fn user_set_mark(
        &mut self,
        fd: u32,
        level: u32,
        optname: u32,
        value: i32,
        cred: &Cred,
    ) -> Result<(), i32> {
        self.check_socket_fd(fd)?;
        if level != crate::netlink::SOL_SOCKET || optname != crate::netlink::SO_MARK {
            return Err(ENOPROTOOPT);
        }
        let index = self.find_user_socket(fd).ok_or(EBADF)?;
        let mut socket = self.user_sockets[index].expect("socket slot checked");
        if !ns_capable(cred, socket.user_ns, CAP_NET_RAW)
            && !ns_capable(cred, socket.user_ns, CAP_NET_ADMIN)
        {
            return Err(EPERM);
        }
        socket.mark = value as u32;
        self.user_sockets[index] = Some(socket);
        Ok(())
    }

    /// `SO_SNDBUFFORCE`: require `CAP_NET_ADMIN` before clamping negative input
    /// to zero.  The pinned `goto set_sndbuf` skips the ordinary wmem_max clamp.
    pub fn user_set_sndbuf_force(
        &mut self,
        fd: u32,
        level: u32,
        optname: u32,
        value: i32,
        cred: &Cred,
    ) -> Result<(), i32> {
        self.check_socket_fd(fd)?;
        if level != crate::netlink::SOL_SOCKET || optname != crate::netlink::SO_SNDBUFFORCE {
            return Err(ENOPROTOOPT);
        }
        let index = self.find_user_socket(fd).ok_or(EBADF)?;
        let mut socket = self.user_sockets[index].expect("socket slot checked");
        if !capable(cred, CAP_NET_ADMIN) {
            return Err(EPERM);
        }
        socket.sndbuf = normalize_sndbuf_force(value);
        socket.userlocks |= crate::netlink::SOCK_SNDBUF_LOCK;
        self.user_sockets[index] = Some(socket);
        Ok(())
    }

    /// `SO_DEBUG`: enabling requires `CAP_NET_ADMIN` in the initial namespace;
    /// clearing is allowed for every credential and stores `valbool`.
    pub fn user_set_debug(
        &mut self,
        fd: u32,
        level: u32,
        optname: u32,
        value: i32,
        cred: &Cred,
    ) -> Result<(), i32> {
        self.check_socket_fd(fd)?;
        if level != crate::netlink::SOL_SOCKET || optname != crate::netlink::SO_DEBUG {
            return Err(ENOPROTOOPT);
        }
        if value != 0 && !capable(cred, CAP_NET_ADMIN) {
            return Err(EACCES);
        }
        let index = self.find_user_socket(fd).ok_or(EBADF)?;
        let mut socket = self.user_sockets[index].expect("socket slot checked");
        socket.debug = value != 0;
        self.user_sockets[index] = Some(socket);
        Ok(())
    }

    /// `SO_PREFER_BUSY_POLL`: nonzero values require `CAP_NET_ADMIN` in the
    /// initial namespace, while zero clears the per-socket boolean for anyone.
    pub fn user_set_prefer_busy_poll(
        &mut self,
        fd: u32,
        level: u32,
        optname: u32,
        value: i32,
        cred: &Cred,
    ) -> Result<(), i32> {
        self.check_socket_fd(fd)?;
        if level != crate::netlink::SOL_SOCKET || optname != crate::netlink::SO_PREFER_BUSY_POLL {
            return Err(ENOPROTOOPT);
        }
        let index = self.find_user_socket(fd).ok_or(EBADF)?;
        let mut socket = self.user_sockets[index].expect("socket slot checked");
        if value != 0 && !capable(cred, CAP_NET_ADMIN) {
            return Err(EPERM);
        }
        socket.prefer_busy_poll = value != 0;
        self.user_sockets[index] = Some(socket);
        Ok(())
    }

    /// `SO_BUSY_POLL_BUDGET`: growth beyond the current u16 budget requires
    /// `CAP_NET_ADMIN` before the signed range check, exactly as in `sock.c`.
    pub fn user_set_busy_poll_budget(
        &mut self,
        fd: u32,
        level: u32,
        optname: u32,
        value: i32,
        cred: &Cred,
    ) -> Result<(), i32> {
        self.check_socket_fd(fd)?;
        if level != crate::netlink::SOL_SOCKET || optname != crate::netlink::SO_BUSY_POLL_BUDGET {
            return Err(ENOPROTOOPT);
        }
        let index = self.find_user_socket(fd).ok_or(EBADF)?;
        let mut socket = self.user_sockets[index].expect("socket slot checked");
        if value > i32::from(socket.busy_poll_budget) && !capable(cred, CAP_NET_ADMIN) {
            return Err(EPERM);
        }
        if value < 0 || value > i32::from(u16::MAX) {
            return Err(EINVAL);
        }
        socket.busy_poll_budget = value as u16;
        self.user_sockets[index] = Some(socket);
        Ok(())
    }

    /// Set one of the bounded generic socket options.  Boolean options use the
    /// C `valbool` normalization.  `SO_RCVLOWAT` maps negative values to
    /// `INT_MAX` and zero to `1`; `SO_SNDLOWAT` is read-only and returns
    /// `ENOPROTOOPT`.  The other bounded options preserve netlink's existing
    /// rejection, collision, broadcast-delivery, and keepalive-timer rules.
    /// Enabling `SO_REUSEPORT` returns `EOPNOTSUPP` for this non-INET model;
    /// zero remains accepted.  `SO_DONTROUTE` and `SO_NO_CHECK` only store
    /// flags; route-cache reset and checksum behavior remain outside this model.
    pub fn user_set_socket_option(
        &mut self,
        fd: u32,
        level: u32,
        optname: u32,
        value: i32,
    ) -> Result<(), i32> {
        self.check_socket_fd(fd)?;
        if level != crate::netlink::SOL_SOCKET {
            return Err(ENOPROTOOPT);
        }
        let index = self.find_user_socket(fd).ok_or(EBADF)?;
        let mut socket = self.user_sockets[index].expect("socket slot checked");
        match optname {
            crate::netlink::SO_DONTROUTE => socket.dont_route = value != 0,
            crate::netlink::SO_NO_CHECK => socket.no_check = value != 0,
            crate::netlink::SO_BROADCAST => socket.broadcast = value != 0,
            crate::netlink::SO_KEEPALIVE => socket.keepalive = value != 0,
            crate::netlink::SO_RXQ_OVFL => socket.rxq_ovfl = value != 0,
            crate::netlink::SO_WIFI_STATUS => socket.wifi_status = value != 0,
            crate::netlink::SO_NOFCS => socket.nofcs = value != 0,
            crate::netlink::SO_RCVMARK => socket.rcvmark = value != 0,
            crate::netlink::SO_RCVPRIORITY => socket.rcvpriority = value != 0,
            crate::netlink::SO_LOCK_FILTER => {
                if socket.filter_locked && value == 0 {
                    return Err(EPERM);
                }
                socket.filter_locked = value != 0;
            }
            crate::netlink::SO_SELECT_ERR_QUEUE => socket.select_err_queue = value != 0,
            crate::netlink::SO_TIMESTAMP_OLD => {
                set_timestamp_flags(&mut socket, false, false, value)
            }
            crate::netlink::SO_TIMESTAMP_NEW => {
                set_timestamp_flags(&mut socket, true, false, value)
            }
            crate::netlink::SO_TIMESTAMPNS_OLD => {
                set_timestamp_flags(&mut socket, false, true, value)
            }
            crate::netlink::SO_TIMESTAMPNS_NEW => {
                set_timestamp_flags(&mut socket, true, true, value)
            }
            crate::netlink::SO_INCOMING_CPU => socket.incoming_cpu = value,
            crate::netlink::SO_INCOMING_NAPI_ID => return Err(ENOPROTOOPT),
            // AF_NETLINK has no sk_set_txhash or sk_dst_set producer. The
            // pinned val == 1 call to dst_negative_advice is therefore a no-op.
            crate::netlink::SO_CNX_ADVICE => {}
            crate::netlink::SO_BUSY_POLL => {
                if value < 0 {
                    return Err(EINVAL);
                }
                socket.busy_poll = value as u32;
            }
            // Both families reject these options before changing socket state.
            // The x86 adapter has already imported the common four-byte value.
            crate::netlink::SO_ZEROCOPY | crate::netlink::SO_TXREHASH => {
                return Err(EOPNOTSUPP);
            }
            crate::netlink::SO_RESERVE_MEM => {
                // The range check precedes sock_reserve_memory. Its non-TCP
                // guard then rejects every in-range delta, including zero.
                if !(0..=crate::netlink::SZ_1G).contains(&value) {
                    return Err(EINVAL);
                }
                return Err(EOPNOTSUPP);
            }
            // These options have no generic set/get case in the pinned path;
            // the common four-byte import still precedes ENOPROTOOPT.
            crate::netlink::SO_DEVMEM_LINEAR | crate::netlink::SO_DEVMEM_DMABUF => {
                return Err(ENOPROTOOPT);
            }
            // CONFIG_PAGE_POOL is enabled, but AF_NETLINK is non-TCP. The
            // pinned helper rejects it before token validation or allocation.
            crate::netlink::SO_DEVMEM_DONTNEED => return Err(EBADF),
            crate::netlink::SO_BUF_LOCK => {
                if value & !i32::from(crate::netlink::SOCK_BUF_LOCK_MASK) != 0 {
                    return Err(EINVAL);
                }
                socket.userlocks = (socket.userlocks & !crate::netlink::SOCK_BUF_LOCK_MASK)
                    | (value as u8 & crate::netlink::SOCK_BUF_LOCK_MASK);
            }
            crate::netlink::SO_OOBINLINE => socket.oob_inline = value != 0,
            crate::netlink::SO_REUSEADDR => socket.reuseaddr = value != 0,
            crate::netlink::SO_REUSEPORT => {
                if value != 0 {
                    return Err(EOPNOTSUPP);
                }
                socket.reuseport = false;
            }
            crate::netlink::SO_SNDBUF => {
                socket.sndbuf = normalize_sndbuf(value);
                socket.userlocks |= crate::netlink::SOCK_SNDBUF_LOCK;
            }
            crate::netlink::SO_RCVLOWAT => {
                socket.rcvlowat = if value < 0 {
                    i32::MAX
                } else if value == 0 {
                    1
                } else {
                    value
                };
            }
            crate::netlink::SO_SNDLOWAT => return Err(ENOPROTOOPT),
            crate::netlink::SO_PEEK_OFF => return Err(EOPNOTSUPP),
            // SO_ACCEPTCONN has no setsockopt case in the pinned generic path.
            crate::netlink::SO_ACCEPTCONN => return Err(ENOPROTOOPT),
            crate::netlink::SO_PASSCRED => socket.scm_credentials = value != 0,
            crate::netlink::SO_PASSSEC => socket.scm_security = value != 0,
            crate::netlink::SO_PASSPIDFD | crate::netlink::SO_PASSRIGHTS => return Err(EOPNOTSUPP),
            // The pinned generic set branch is intentionally empty after the
            // common four-byte import; it has no persistent socket state.
            crate::netlink::SO_BSDCOMPAT => {}
            _ => return Err(ENOPROTOOPT),
        }
        self.user_sockets[index] = Some(socket);
        Ok(())
    }

    /// Set the 8-byte `SO_LINGER` record.  The flag and timeout have separate
    /// commit points in the pinned code: disabling changes only the flag, while
    /// enabling converts the signed input to an unsigned jiffy timeout and
    /// applies `MAX_SCHEDULE_TIMEOUT` clamping.
    pub fn user_set_linger(&mut self, fd: u32, level: u32, option: Linger) -> Result<(), i32> {
        self.check_socket_fd(fd)?;
        if level != crate::netlink::SOL_SOCKET {
            return Err(ENOPROTOOPT);
        }
        let index = self.find_user_socket(fd).ok_or(EBADF)?;
        let mut socket = self.user_sockets[index].expect("socket slot checked");
        socket.linger_on = option.l_onoff != 0;
        if socket.linger_on {
            // The C assignment to unsigned long sign-extends a negative int.
            let seconds = option.l_linger as i64 as u64;
            socket.linger_time = if seconds >= LINGER_MAX_SCHEDULE_TIMEOUT / LINGER_HZ {
                LINGER_MAX_SCHEDULE_TIMEOUT
            } else {
                seconds * LINGER_HZ
            };
        }
        self.user_sockets[index] = Some(socket);
        Ok(())
    }

    fn listen_for_protocol(
        &mut self,
        protocol: u32,
        portid: u32,
        groups: u32,
        groups_hi: u32,
    ) -> Result<u32, i32> {
        if self
            .uevent_listeners
            .iter()
            .flatten()
            .any(|l| l.protocol == protocol && l.portid == portid)
        {
            return Err(EEXIST);
        }
        let Some(index) = self.uevent_listeners.iter().position(|slot| slot.is_none()) else {
            return Err(ENOMEM);
        };
        self.uevent_listeners[index] = Some(UeventListener::new_for_protocol(
            protocol, portid, groups, groups_hi,
        ));
        Ok(index as u32)
    }

    /// Model a group subscription for a userspace `NETLINK_KOBJECT_UEVENT`
    /// socket. The returned handle is the listener slot, not a fabricated
    /// port ID.
    pub fn uevent_listen(&mut self, portid: u32, groups: u32) -> Result<u32, i32> {
        self.listen_for_protocol(NETLINK_KOBJECT_UEVENT, portid, groups, 0)
    }

    /// `netlink_broadcast(..., portid=0, group=1, ...)` for one raw
    /// payload on `NETLINK_KOBJECT_UEVENT`. A full queue is recorded as a
    /// dropped delivery and is reported as ENOBUFS when no other listener
    /// accepted the message.
    pub fn uevent_broadcast(&mut self, bytes: &[u8]) -> i32 {
        if self.uevent_socket.is_none() {
            return ENODEV;
        }
        // alloc_uevent_skb is lazy in the untagged broadcast loop: with
        // no group-1 uevent listener there is no allocation and the result is
        // ESRCH (normalized to success by the kobject caller).
        if !self.uevent_listeners.iter().flatten().any(|listener| {
            listener.protocol == NETLINK_KOBJECT_UEVENT && listener.groups & UEVENT_GROUP != 0
        }) {
            return ESRCH;
        }
        let message = match UeventMessage::new(bytes) {
            Ok(message) => message,
            Err(error) => return error,
        };
        let mut delivered = false;
        let mut overflow = false;
        let mut dropped = 0usize;
        for slot in &mut self.uevent_listeners {
            let Some(listener) = slot else {
                continue;
            };
            if listener.protocol != NETLINK_KOBJECT_UEVENT || listener.groups & UEVENT_GROUP == 0 {
                continue;
            }
            if listener.len == UEVENT_QUEUE_LEN {
                listener.overrun();
                overflow = true;
                dropped += 1;
                continue;
            }
            let tail = (listener.head + listener.len) % UEVENT_QUEUE_LEN;
            listener.queue[tail] = message.clone();
            listener.len += 1;
            delivered = true;
        }
        self.uevent_dropped += dropped;
        if delivered {
            0
        } else if overflow {
            ENOBUFS
        } else {
            ESRCH
        }
    }

    fn set_groups_for_protocol(
        &mut self,
        protocol: u32,
        portid: u32,
        groups: u32,
        groups_hi: u32,
    ) -> bool {
        if let Some(listener) = self
            .uevent_listeners
            .iter_mut()
            .flatten()
            .find(|listener| listener.protocol == protocol && listener.portid == portid)
        {
            listener.groups = groups;
            listener.groups_hi = groups_hi;
            true
        } else {
            false
        }
    }

    /// Change an existing `NETLINK_KOBJECT_UEVENT` subscription's group mask
    /// without replacing its receive queue or port ID.
    pub fn uevent_set_groups(&mut self, portid: u32, groups: u32) -> bool {
        self.set_groups_for_protocol(NETLINK_KOBJECT_UEVENT, portid, groups, 0)
    }

    fn unlisten_for_protocol(&mut self, protocol: u32, portid: u32) -> bool {
        let Some(index) = self.uevent_listeners.iter().position(|slot| {
            slot.as_ref()
                .is_some_and(|listener| listener.protocol == protocol && listener.portid == portid)
        }) else {
            return false;
        };
        self.uevent_listeners[index] = None;
        true
    }

    /// Remove a `NETLINK_KOBJECT_UEVENT` subscription and its queued messages
    /// during socket close.
    pub fn uevent_unlisten(&mut self, portid: u32) -> bool {
        self.unlisten_for_protocol(NETLINK_KOBJECT_UEVENT, portid)
    }

    pub fn uevent_queued(&self, portid: u32) -> usize {
        self.uevent_listeners
            .iter()
            .flatten()
            .find(|listener| {
                listener.protocol == NETLINK_KOBJECT_UEVENT && listener.portid == portid
            })
            .map_or(0, |listener| listener.len)
    }

    /// Return a queued `NETLINK_KOBJECT_UEVENT` message in FIFO order without
    /// removing it.
    pub fn uevent_message(&self, portid: u32, index: usize) -> Option<&[u8]> {
        let listener = self.uevent_listeners.iter().flatten().find(|listener| {
            listener.protocol == NETLINK_KOBJECT_UEVENT && listener.portid == portid
        })?;
        if index >= listener.len {
            return None;
        }
        let physical = (listener.head + index) % UEVENT_QUEUE_LEN;
        Some(listener.queue[physical].as_bytes())
    }

    fn pop_for_protocol(&mut self, protocol: u32, portid: u32) -> Option<UeventMessage> {
        let listener = self
            .uevent_listeners
            .iter_mut()
            .flatten()
            .find(|listener| listener.protocol == protocol && listener.portid == portid)?;
        if listener.len == 0 {
            return None;
        }
        let message = core::mem::replace(&mut listener.queue[listener.head], UeventMessage::ZERO);
        listener.head = (listener.head + 1) % UEVENT_QUEUE_LEN;
        listener.len -= 1;
        if listener.len == 0 {
            listener.head = 0;
        }
        Some(message)
    }

    /// Remove the oldest queued message for a `NETLINK_KOBJECT_UEVENT` listener.
    pub fn uevent_pop(&mut self, portid: u32) -> Option<UeventMessage> {
        self.pop_for_protocol(NETLINK_KOBJECT_UEVENT, portid)
    }

    pub fn uevent_dropped(&self) -> usize {
        self.uevent_dropped
    }
}
