//! `NETLINK_KOBJECT_UEVENT` socket and group-1 delivery state.
//!
//! The kobject crate constructs the raw `action@devpath\0` + environment
//! payload. This module owns the netlink side of that operation: creation
//! of the kernel socket, listener group subscriptions, and queued delivery.
//! It deliberately does not claim the userspace socket()/bind()/recvmsg()
//! syscall implementation; those remain a separate runtime obligation.

use crate::families::NetlinkSockets;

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

/// One owned raw uevent payload. The length is separate from the inline
/// storage so a queued message never exposes uninitialized trailing bytes.
#[derive(Clone, Copy, Debug)]
pub struct UeventMessage {
    len: usize,
    bytes: [u8; UEVENT_MESSAGE_SIZE],
}

impl UeventMessage {
    pub const ZERO: Self = Self {
        len: 0,
        bytes: [0; UEVENT_MESSAGE_SIZE],
    };

    pub fn new(bytes: &[u8]) -> Result<Self, i32> {
        if bytes.len() > UEVENT_MESSAGE_SIZE {
            return Err(ENOMEM);
        }
        let mut message = Self::ZERO;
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
    head: usize,
    len: usize,
}

impl UeventListener {
    pub const fn new(portid: u32, groups: u32) -> Self {
        Self {
            portid,
            groups,
            queue: [UeventMessage::ZERO; UEVENT_QUEUE_LEN],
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
