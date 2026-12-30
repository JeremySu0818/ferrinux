//! `NETLINK_KOBJECT_UEVENT` socket and group-1 delivery state.
//!
//! The kobject crate constructs the raw `action@devpath\0` + environment
//! payload. This module owns the netlink side of that operation: creation
//! of the kernel socket, listener group subscriptions, and queued delivery.
//! The bounded userspace path implements socket/bind/sendmsg/recvmsg/close
//! for one contiguous request to the kernel uevent socket.  General socket
//! families, connected destinations, multi-iovec messages, and blocking waits
//! remain separate runtime obligations.

use crate::families::NetlinkSockets;
use crate::netlink::{
    SockAddrNl, UserNetlinkSocket, AF_NETLINK, MSG_DONTWAIT, MSG_OOB, MSG_PEEK, MSG_TRUNC,
    NLMSG_ERROR, NLMSG_HDRLEN, NLMSG_MIN_TYPE, NLM_F_ACK, NLM_F_CAPPED, NLM_F_REQUEST,
    SOCK_CLOEXEC, SOCK_DGRAM, SOCK_MAX, SOCK_NONBLOCK, SOCK_RAW, SOCK_TYPE_MASK,
};
use kobject::KobjectTable;

pub const NETLINK_KOBJECT_UEVENT: u32 = 15;
pub const UEVENT_GROUP: u32 = 1;
pub const MAX_UEVENT_LISTENERS: usize = 4;
pub const UEVENT_QUEUE_LEN: usize = 4;
/// 2048-byte environment + bounded kobject path + action/header headroom.
pub const UEVENT_MESSAGE_SIZE: usize = 2048 + 256 + 16;

pub const ENOMEM: i32 = -12;
pub const EEXIST: i32 = -17;
pub const ENODEV: i32 = -19;
pub const ESRCH: i32 = -3;
pub const ENOBUFS: i32 = -105;
pub const EBADF: i32 = -9;
pub const EAGAIN: i32 = -11;
pub const EINVAL: i32 = -22;
pub const EMFILE: i32 = -24;
pub const ENODATA: i32 = -61;
pub const ENOTSOCK: i32 = -88;
pub const EOPNOTSUPP: i32 = -95;
pub const EPROTONOSUPPORT: i32 = -93;
pub const ESOCKTNOSUPPORT: i32 = -94;
pub const EAFNOSUPPORT: i32 = -97;
pub const EADDRINUSE: i32 = -98;

/// The result of a userspace receive. `message` retains the complete queued
/// payload while `copied` and `return_len` describe the caller-visible copy
/// and syscall return value separately. An empty blocking wait is unsupported.
#[derive(Clone, Copy, Debug)]
pub struct UserRecv {
    pub message: UeventMessage,
    pub copied: usize,
    pub return_len: usize,
    pub truncated: bool,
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

/// One owned raw uevent payload. The length is separate from the inline
/// storage so a queued message never exposes uninitialized trailing bytes.
#[derive(Clone, Copy, Debug)]
pub struct UeventMessage {
    pub groups: u32,
    len: usize,
    bytes: [u8; UEVENT_MESSAGE_SIZE],
}

impl UeventMessage {
    pub const ZERO: Self = Self {
        groups: 0,
        len: 0,
        bytes: [0; UEVENT_MESSAGE_SIZE],
    };

    pub fn new(bytes: &[u8]) -> Result<Self, i32> {
        if bytes.len() > UEVENT_MESSAGE_SIZE {
            return Err(ENOMEM);
        }
        let mut message = Self::ZERO;
        message.groups = UEVENT_GROUP;
        message.bytes[..bytes.len()].copy_from_slice(bytes);
        message.len = bytes.len();
        Ok(message)
    }

    pub fn as_bytes(&self) -> &[u8] {
        &self.bytes[..self.len]
    }
}

/// A userspace listener subscription and its bounded receive queue.
#[derive(Clone, Copy, Debug)]
pub struct UeventListener {
    pub portid: u32,
    /// Bitmask of subscribed groups; bit 0 is group 1.
    pub groups: u32,
    queue: [UeventMessage; UEVENT_QUEUE_LEN],
    pending_error: Option<i32>,
    head: usize,
    len: usize,
}

impl UeventListener {
    pub const fn new(portid: u32, groups: u32) -> Self {
        Self {
            portid,
            groups,
            queue: [UeventMessage::ZERO; UEVENT_QUEUE_LEN],
            pending_error: None,
            head: 0,
            len: 0,
        }
    }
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
        if protocol != NETLINK_KOBJECT_UEVENT || self.uevent_socket.is_none() {
            return Err(EPROTONOSUPPORT);
        }
        let Some(index) = self.user_sockets.iter().position(|slot| slot.is_none()) else {
            return Err(EMFILE);
        };
        let fd = index as u32 + 3;
        self.user_sockets[index] = Some(UserNetlinkSocket {
            fd,
            protocol,
            kind: base_kind,
            nonblocking: kind & SOCK_NONBLOCK != 0,
            bound: false,
            portid: 0,
            groups: 0,
        });
        Ok(fd)
    }

    /// Bind a userspace socket to a port ID and group mask.  The first
    /// autobind uses the init task's TGID (1).  A collision on that autobind
    /// is left as an explicit EADDRINUSE result; Linux's randomized negative
    /// port-ID fallback is not invented here.
    pub fn user_bind(&mut self, fd: u32, address: SockAddrNl) -> Result<(), i32> {
        let index = self.find_user_socket(fd).ok_or(EBADF)?;
        let mut socket = self.user_sockets[index].expect("socket slot checked");
        if address.family != AF_NETLINK as u16 {
            return Err(EINVAL);
        }
        if socket.bound {
            if address.pid != socket.portid {
                return Err(EINVAL);
            }
            if !self.uevent_set_groups(socket.portid, address.groups) {
                return Err(ESRCH);
            }
            socket.groups = address.groups;
            self.user_sockets[index] = Some(socket);
            return Ok(());
        }

        let portid = if address.pid == 0 { 1 } else { address.pid };
        let collision = self
            .uevent_listeners
            .iter()
            .flatten()
            .any(|listener| listener.portid == portid)
            || self
                .user_sockets
                .iter()
                .flatten()
                .any(|other| other.bound && other.portid == portid);
        if collision {
            return Err(EADDRINUSE);
        }
        self.uevent_listen(portid, address.groups)
            .map_err(|error| if error == EEXIST { EADDRINUSE } else { error })?;
        socket.bound = true;
        socket.portid = portid;
        socket.groups = address.groups;
        self.user_sockets[index] = Some(socket);
        Ok(())
    }

    /// Close a userspace socket and remove its group subscription.  The fd
    /// slot becomes available for immediate reuse.
    pub fn user_close(&mut self, fd: u32) -> Result<(), i32> {
        let index = self.find_user_socket(fd).ok_or(EBADF)?;
        let socket = self.user_sockets[index].expect("socket slot checked");
        self.user_sockets[index] = None;
        if socket.bound {
            self.uevent_unlisten(socket.portid);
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
        let index = self.find_user_socket(fd).ok_or(EBADF)?;
        let socket = self.user_sockets[index].expect("socket slot checked");
        if packet.is_empty() {
            return Err(ENODATA);
        }
        if destination.family != AF_NETLINK as u16 {
            return Err(EINVAL);
        }
        // Connected and multicast destinations are a separate runtime unit.
        if destination.pid != 0 || destination.groups != 0 {
            return Err(EOPNOTSUPP);
        }
        if !socket.bound {
            self.user_bind(fd, SockAddrNl::kernel())?;
        }

        let mut offset = 0usize;
        while packet.len().saturating_sub(offset) >= NLMSG_HDRLEN {
            let remaining = packet.len() - offset;
            let len = read_u32(packet, offset) as usize;
            if len < NLMSG_HDRLEN || len > remaining {
                break;
            }
            let flags = read_u16(packet, offset + 6);
            let kind = read_u16(packet, offset + 4);
            // netlink_rcv_skb passes the *remaining* skb to the callback
            // before pulling the aligned nlmsg. The header still counts
            // against UEVENT_BUFFER_SIZE when SEQNUM is appended.
            let mut error = 0;
            if flags & NLM_F_REQUEST != 0 && kind >= NLMSG_MIN_TYPE {
                let mut message = [0u8; kobject::UEVENT_BUFFER_SIZE];
                match kobj.append_uevent_seqnum(&packet[offset..], &mut message) {
                    Ok(end) => {
                        let result = self.uevent_broadcast(&message[NLMSG_HDRLEN..end]);
                        if !matches!(result, ESRCH | ENOBUFS) {
                            error = result;
                        }
                    }
                    Err(errno) => error = errno,
                }
            }
            if flags & NLM_F_ACK != 0 || error != 0 {
                let portid = self.user_sockets[index].expect("bound sender").portid;
                self.netlink_ack(portid, &packet[offset..offset + len], error);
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
        Ok(packet.len())
    }

    /// Default NETLINK_CAP_ACK and EXT_ACK are off. Success echoes
    /// only the header. Errors echo the aligned request to the sender.
    fn netlink_ack(&mut self, portid: u32, request: &[u8], error: i32) {
        let echoed = if error == 0 {
            NLMSG_HDRLEN
        } else {
            request.len()
        };
        let mut reply = UeventMessage::ZERO;
        let len = NLMSG_HDRLEN + 4 + ((echoed + 3) & !3);
        let Some(listener) = self
            .uevent_listeners
            .iter_mut()
            .flatten()
            .find(|l| l.portid == portid)
        else {
            return;
        };
        if len > reply.bytes.len() || listener.len == UEVENT_QUEUE_LEN {
            listener.pending_error = Some(ENOBUFS);
            self.uevent_dropped += 1;
            return;
        }
        reply.len = len;
        reply.bytes[..4].copy_from_slice(&(len as u32).to_le_bytes());
        reply.bytes[4..6].copy_from_slice(&NLMSG_ERROR.to_le_bytes());
        if error == 0 {
            reply.bytes[6..8].copy_from_slice(&NLM_F_CAPPED.to_le_bytes());
        }
        reply.bytes[8..12].copy_from_slice(&request[8..12]);
        reply.bytes[12..16].copy_from_slice(&portid.to_le_bytes());
        reply.bytes[16..20].copy_from_slice(&error.to_le_bytes());
        reply.bytes[20..20 + echoed].copy_from_slice(&request[..echoed]);
        listener.queue[(listener.head + listener.len) % UEVENT_QUEUE_LEN] = reply;
        listener.len += 1;
    }

    /// Peek or remove the oldest message for a bound user socket, preserving the
    /// distinction between copied bytes, truncation, and the return value.
    pub fn user_recvmsg(&mut self, fd: u32, capacity: usize, flags: i32) -> Result<UserRecv, i32> {
        let index = self.find_user_socket(fd).ok_or(EBADF)?;
        let socket = self.user_sockets[index].expect("socket slot checked");
        if flags & MSG_OOB != 0 {
            return Err(EOPNOTSUPP);
        }
        let mut listener = self
            .uevent_listeners
            .iter_mut()
            .flatten()
            .find(|l| socket.bound && l.portid == socket.portid);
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
            listener.queue[listener.head]
        } else {
            self.uevent_pop(socket.portid).ok_or(EAGAIN)?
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

    /// Model a group subscription for a userspace netlink socket. The
    /// returned handle is the listener slot, not a fabricated port ID.
    pub fn uevent_listen(&mut self, portid: u32, groups: u32) -> Result<u32, i32> {
        if self
            .uevent_listeners
            .iter()
            .flatten()
            .any(|l| l.portid == portid)
        {
            return Err(EEXIST);
        }
        let Some(index) = self.uevent_listeners.iter().position(|slot| slot.is_none()) else {
            return Err(ENOMEM);
        };
        self.uevent_listeners[index] = Some(UeventListener::new(portid, groups));
        Ok(index as u32)
    }

    /// `netlink_broadcast(..., portid=0, group=1, ...)` for one raw
    /// payload. A full queue is recorded as a dropped delivery and is
    /// reported as ENOBUFS when no other listener accepted the message.
    pub fn uevent_broadcast(&mut self, bytes: &[u8]) -> i32 {
        if self.uevent_socket.is_none() {
            return ENODEV;
        }
        // alloc_uevent_skb is lazy in the untagged broadcast loop: with
        // no group-1 listener there is no allocation and the result is
        // ESRCH (normalized to success by the kobject caller).
        if !self
            .uevent_listeners
            .iter()
            .flatten()
            .any(|listener| listener.groups & UEVENT_GROUP != 0)
        {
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
            if listener.groups & UEVENT_GROUP == 0 {
                continue;
            }
            if listener.len == UEVENT_QUEUE_LEN {
                listener.pending_error = Some(ENOBUFS);
                overflow = true;
                dropped += 1;
                continue;
            }
            let tail = (listener.head + listener.len) % UEVENT_QUEUE_LEN;
            listener.queue[tail] = message;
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

    /// Change an existing subscription's group mask without replacing its
    /// receive queue or port ID.
    pub fn uevent_set_groups(&mut self, portid: u32, groups: u32) -> bool {
        if let Some(listener) = self
            .uevent_listeners
            .iter_mut()
            .flatten()
            .find(|listener| listener.portid == portid)
        {
            listener.groups = groups;
            true
        } else {
            false
        }
    }

    /// Remove a subscription and its queued messages during socket close.
    pub fn uevent_unlisten(&mut self, portid: u32) -> bool {
        let Some(index) = self.uevent_listeners.iter().position(|slot| {
            slot.as_ref()
                .is_some_and(|listener| listener.portid == portid)
        }) else {
            return false;
        };
        self.uevent_listeners[index] = None;
        true
    }

    pub fn uevent_queued(&self, portid: u32) -> usize {
        self.uevent_listeners
            .iter()
            .flatten()
            .find(|listener| listener.portid == portid)
            .map_or(0, |listener| listener.len)
    }

    /// Return a queued message in FIFO order without removing it.
    pub fn uevent_message(&self, portid: u32, index: usize) -> Option<&[u8]> {
        let listener = self
            .uevent_listeners
            .iter()
            .flatten()
            .find(|listener| listener.portid == portid)?;
        if index >= listener.len {
            return None;
        }
        let physical = (listener.head + index) % UEVENT_QUEUE_LEN;
        Some(listener.queue[physical].as_bytes())
    }

    /// Remove the oldest queued message for a listener.
    pub fn uevent_pop(&mut self, portid: u32) -> Option<UeventMessage> {
        let listener = self
            .uevent_listeners
            .iter_mut()
            .flatten()
            .find(|listener| listener.portid == portid)?;
        if listener.len == 0 {
            return None;
        }
        let message = listener.queue[listener.head];
        listener.head = (listener.head + 1) % UEVENT_QUEUE_LEN;
        listener.len -= 1;
        if listener.len == 0 {
            listener.head = 0;
        }
        Some(message)
    }

    pub fn uevent_dropped(&self) -> usize {
        self.uevent_dropped
    }
}
