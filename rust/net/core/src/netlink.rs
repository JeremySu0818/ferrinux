// SPDX-License-Identifier: GPL-2.0-only
//! Netlink userspace ABI records used by the bounded uevent socket path.
//!
//! The structures are C-layout records at the syscall boundary.  The
//! no_std net core keeps this boundary safe; the payload adapter is the
//! only place that reads and writes these records in identity-mapped user
//! memory. Raw owned-message block management is confined to `owned.rs`.

use fs_core::permission::{Cred, UserNamespace};

/// `AF_UNSPEC` and `AF_NETLINK/PF_NETLINK` from the pinned UAPI.
pub const AF_UNSPEC: u32 = 0;
pub const AF_NETLINK: u32 = 16;
/// `NETLINK_ROUTE` from the pinned UAPI.
pub const NETLINK_ROUTE: u32 = 0;
/// `SOL_SOCKET` and the bounded generic socket options from the pinned UAPI.
pub const SOL_SOCKET: u32 = 1;
pub const SO_DEBUG: u32 = 1;
pub const SO_REUSEADDR: u32 = 2;
pub const SO_TYPE: u32 = 3;
pub const SO_ERROR: u32 = 4;
pub const SO_SNDBUF: u32 = 7;
pub const SO_SNDBUFFORCE: u32 = 32;
pub const SO_RXQ_OVFL: u32 = 40;
pub const SO_WIFI_STATUS: u32 = 41;
pub const SO_NOFCS: u32 = 43;
pub const SO_LOCK_FILTER: u32 = 44;
pub const SO_SELECT_ERR_QUEUE: u32 = 45;
pub const SO_BUF_LOCK: u32 = 72;
pub const SO_RCVMARK: u32 = 75;
pub const SO_RCVPRIORITY: u32 = 82;
pub const SO_MARK: u32 = 36;
pub const SO_PEEK_OFF: u32 = 42;
pub const SO_BUSY_POLL: u32 = 46;
pub const SO_PREFER_BUSY_POLL: u32 = 69;
pub const SO_BUSY_POLL_BUDGET: u32 = 70;
pub const SO_CNX_ADVICE: u32 = 53;
pub const SO_PEERNAME: u32 = 28;
pub const SO_ACCEPTCONN: u32 = 30;
pub const SO_PASSCRED: u32 = 16;
pub const SO_PASSSEC: u32 = 34;
pub const SO_PASSPIDFD: u32 = 76;
pub const SO_PASSRIGHTS: u32 = 83;
pub const SO_DEVMEM_LINEAR: u32 = 78;
pub const SO_DEVMEM_DMABUF: u32 = 79;
pub const SO_DEVMEM_DONTNEED: u32 = 80;
pub const SO_MAX_PACING_RATE: u32 = 47;
pub const SO_INCOMING_CPU: u32 = 49;
pub const SO_INCOMING_NAPI_ID: u32 = 56;
pub const SO_ZEROCOPY: u32 = 60;
pub const SO_TXREHASH: u32 = 74;
pub const SO_RESERVE_MEM: u32 = 73;
pub const SO_DONTROUTE: u32 = 5;
pub const SO_BROADCAST: u32 = 6;
pub const SO_KEEPALIVE: u32 = 9;
pub const SO_OOBINLINE: u32 = 10;
pub const SO_NO_CHECK: u32 = 11;
/// Old and new receive-timestamp option numbers from the pinned UAPI.
pub const SO_TIMESTAMP_OLD: u32 = 29;
pub const SO_TIMESTAMPNS_OLD: u32 = 35;
pub const SO_TIMESTAMP_NEW: u32 = 63;
pub const SO_TIMESTAMPNS_NEW: u32 = 64;
pub const SO_LINGER: u32 = 13;
pub const SO_PRIORITY: u32 = 12;
pub const SO_RCVTIMEO_OLD: u32 = 20;
pub const SO_SNDTIMEO_OLD: u32 = 21;
pub const SO_BINDTODEVICE: u32 = 25;
pub const SO_RCVTIMEO_NEW: u32 = 66;
pub const SO_SNDTIMEO_NEW: u32 = 67;
pub const SO_BSDCOMPAT: u32 = 14;
pub const SO_REUSEPORT: u32 = 15;
pub const SO_RCVLOWAT: u32 = 18;
pub const SO_SNDLOWAT: u32 = 19;
pub const SO_PROTOCOL: u32 = 38;
pub const SO_DOMAIN: u32 = 39;
/// `CONFIG_HZ` from the pinned reference configuration, used by `SO_LINGER`.
pub const LINGER_HZ: u64 = 1000;
/// Native x86_64 `MAX_SCHEDULE_TIMEOUT` (`LONG_MAX`).
pub const MAX_SCHEDULE_TIMEOUT: i64 = i64::MAX;
/// `SZ_1G` from `include/linux/sizes.h`, the `SO_RESERVE_MEM` set upper bound.
pub const SZ_1G: i32 = 0x4000_0000;
/// `SOL_NETLINK` and the membership option numbers from the pinned UAPI.
pub const SOL_NETLINK: u32 = 270;
pub const NETLINK_ADD_MEMBERSHIP: u32 = 1;
pub const NETLINK_DROP_MEMBERSHIP: u32 = 2;
pub const NETLINK_NO_ENOBUFS: u32 = 5;
pub const NETLINK_LIST_MEMBERSHIPS: u32 = 9;
pub const NETLINK_CAP_ACK: u32 = 10;
pub const NETLINK_EXT_ACK: u32 = 11;
/// `SOCK_RAW` and `SOCK_DGRAM`, the two types accepted by `netlink_create`.
pub const SOCK_RAW: u32 = 3;
pub const SOCK_DGRAM: u32 = 2;
pub const SOCK_TYPE_MASK: u32 = 0xf;
pub const SOCK_MAX: u32 = 11;
/// `SOCK_SNDBUF_LOCK` and `SOCK_RCVBUF_LOCK` from the pinned UAPI.
pub const SOCK_SNDBUF_LOCK: u8 = 1;
pub const SOCK_RCVBUF_LOCK: u8 = 2;
pub const SOCK_BUF_LOCK_MASK: u8 = SOCK_SNDBUF_LOCK | SOCK_RCVBUF_LOCK;
/// `SOCK_MIN_SNDBUF` on x86_64: `2 * (2048 + ALIGN(232, 64))`.
pub const SOCK_MIN_SNDBUF: i32 = 4_608;
/// Initial `sysctl_wmem_max`; runtime netns sysctl mutation remains a separate
/// obligation.
pub const SYSCTL_WMEM_MAX: u32 = 4 << 20;
/// Pinned TCP state numbers from `include/net/tcp_states.h`.
pub const TCP_CLOSE: u32 = 7;
pub const TCP_LISTEN: u32 = 10;
/// Pinned pacing status values from `include/net/sock.h`.
pub const SK_PACING_NONE: u32 = 0;
pub const SK_PACING_NEEDED: u32 = 1;
pub const SOCK_CLOEXEC: u32 = 0x8_0000;
pub const SOCK_NONBLOCK: u32 = 0x800;

/// `struct sockaddr_nl` (12 bytes on x86_64).
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SockAddrNl {
    pub family: u16,
    pub pad: u16,
    pub pid: u32,
    pub groups: u32,
}

impl SockAddrNl {
    pub const fn kernel() -> Self {
        Self {
            family: AF_NETLINK as u16,
            pad: 0,
            pid: 0,
            groups: 0,
        }
    }

    pub const fn group_one() -> Self {
        Self {
            family: AF_NETLINK as u16,
            pad: 0,
            pid: 0,
            groups: 1,
        }
    }
}

/// A peer-name result and the number of bytes the caller may copy.  The
/// SO_PEERNAME ABI rejects lengths greater than the 12-byte netlink record;
/// shorter and zero lengths are copied as prefixes without padding.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct UserPeerName {
    pub address: SockAddrNl,
    pub copy_len: usize,
}

/// `struct linger` at the socket-option ABI boundary.
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Linger {
    pub l_onoff: i32,
    pub l_linger: i32,
}

/// Native `__kernel_sock_timeval`/`__kernel_old_timeval` on x86_64.
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SocketTimeval {
    pub tv_sec: i64,
    pub tv_usec: i64,
}

/// `ffs(nl_groups)`: the one-based index of the lowest set group bit.
pub const fn group_index(groups: u32) -> u32 {
    if groups == 0 {
        0
    } else {
        groups.trailing_zeros() + 1
    }
}

/// `netlink_group_mask`: convert a one-based group index back to a bit mask.
pub const fn group_mask(group: u32) -> u32 {
    if group == 0 || group > 32 {
        0
    } else {
        1 << (group - 1)
    }
}

/// `struct iovec` at the userspace ABI boundary.
#[repr(C)]
pub struct Iovec {
    pub base: *mut u8,
    pub len: usize,
}

/// `struct msghdr` at the x86_64 userspace ABI boundary.
#[repr(C)]
pub struct MsgHdr {
    pub name: *mut u8,
    pub namelen: u32,
    pub iov: *mut Iovec,
    pub iovlen: usize,
    pub control: *mut u8,
    pub controllen: usize,
    pub flags: i32,
}

/// `UIO_MAXIOV` from the pinned UAPI.  The syscall importer uses this before
/// multiplying the iovec count by the C record size.
pub const UIO_MAXIOV: usize = 1024;
/// `MAX_RW_COUNT` from include/linux/fs.h (INT_MAX & PAGE_MASK).
pub const MAX_RW_COUNT: usize = 0x7fff_f000;
/// Negative EFAULT used by the safe net-core byte-source boundary.
pub const EFAULT: i32 = -14;

/// A contiguous or scattered message imported by a syscall adapter.
///
/// The adapter validates every source extent before net-core changes any
/// kobject or listener state.  `copy_to` is then a bounded read within
/// [`MessageSource::len`]; it does not allocate or expose user pointers to
/// the unsafe-free net-core crate.
pub trait MessageSource {
    fn len(&self) -> usize;
    fn is_empty(&self) -> bool {
        self.len() == 0
    }
    /// Validate every source extent before the caller has side effects.
    fn validate(&self) -> Result<(), i32>;
    fn copy_to(&self, offset: usize, out: &mut [u8]) -> Result<(), i32>;
}

/// A safe contiguous [`MessageSource`], used by the existing one-iovec path.
pub struct SliceMessage<'a> {
    bytes: &'a [u8],
}

impl<'a> SliceMessage<'a> {
    pub const fn new(bytes: &'a [u8]) -> Self {
        Self { bytes }
    }
}

impl MessageSource for SliceMessage<'_> {
    fn len(&self) -> usize {
        self.bytes.len()
    }

    fn validate(&self) -> Result<(), i32> {
        Ok(())
    }

    fn copy_to(&self, offset: usize, out: &mut [u8]) -> Result<(), i32> {
        if offset > self.bytes.len() || out.len() > self.bytes.len() - offset {
            return Err(EFAULT);
        }
        out.copy_from_slice(&self.bytes[offset..offset + out.len()]);
        Ok(())
    }
}

/// A safe scatter/gather destination for a received datagram.
///
/// `write` is called only after the queue's normal remove/peek transition.
/// Implementations validate each destination extent at that point, preserving
/// the existing partial-copy and peek behavior at the syscall boundary.
pub trait MessageSink {
    /// Total receive capacity after the pinned MAX_RW_COUNT truncation.
    fn len(&self) -> usize;
    fn is_empty(&self) -> bool {
        self.len() == 0
    }
    fn write(&mut self, bytes: &[u8]) -> Result<(), i32>;
}

pub const NLMSG_HDRLEN: usize = 16;
pub const NLM_F_ACK: u16 = 4;
pub const NLM_F_CAPPED: u16 = 0x100;
pub const NLM_F_ACK_TLVS: u16 = 0x200;
pub const NLMSGERR_ATTR_MSG: u16 = 1;
pub const NLMSG_ERROR: u16 = 2;
pub const NLM_F_REQUEST: u16 = 1;
pub const NLMSG_MIN_TYPE: u16 = 0x10;
pub const MSG_PEEK: i32 = 2;
pub const MSG_CMSG_CLOEXEC: i32 = 0x40000000;
/// `MSG_CMSG_COMPAT` (`include/linux/socket.h:352`, `CONFIG_COMPAT=y`).
pub const MSG_CMSG_COMPAT: u32 = 0x8000_0000;
pub const MSG_OOB: i32 = 1;
pub const MSG_DONTWAIT: i32 = 0x40;
pub const MSG_TRUNC: i32 = 0x20;
/// Initial `net.core.optmem_max` (`net/core/net_namespace.c:401`).
pub const SYSCTL_OPTMEM_MAX: usize = 128 * 1024;
/// `sizeof(struct cmsghdr)` on x86_64 (`size_t cmsg_len; int cmsg_level; int cmsg_type`).
pub const CMSG_HDR_LEN: usize = 16;
/// `SCM_RIGHTS` and `SCM_CREDENTIALS` from `include/linux/socket.h`.
pub const SCM_RIGHTS: i32 = 1;
pub const SCM_CREDENTIALS: i32 = 2;

/// Validate `msg_control` bytes for an `AF_NETLINK` `sendmsg` according to
/// `__scm_send` (`net/core/scm.c:167-244`) and `CMSG_FIRSTHDR`/`CMSG_OK`/
/// `CMSG_NXTHDR` (`include/linux/socket.h:142-177`).
///
/// Lengths shorter than `sizeof(struct cmsghdr)` execute zero iterations and
/// succeed, matching `CMSG_FIRSTHDR`. Non-`SOL_SOCKET` records are ignored by
/// `__scm_send`. `SOL_SOCKET`/`SCM_RIGHTS` (non-`PF_UNIX`) and unknown
/// `SOL_SOCKET` types return `-EINVAL`; malformed `SCM_CREDENTIALS` length
/// returns `-EINVAL`; well-formed `SCM_CREDENTIALS` remains explicitly
/// unsupported (`-EOPNOTSUPP`).
pub fn validate_netlink_control(control: &[u8]) -> Result<(), i32> {
    let mut offset = 0usize;
    while control.len().saturating_sub(offset) >= CMSG_HDR_LEN {
        let remaining = control.len() - offset;
        let cmsg_len = usize::from_le_bytes(
            control[offset..offset + 8]
                .try_into()
                .expect("8-byte cmsg_len"),
        );
        let cmsg_level = i32::from_le_bytes(
            control[offset + 8..offset + 12]
                .try_into()
                .expect("4-byte cmsg_level"),
        );
        let cmsg_type = i32::from_le_bytes(
            control[offset + 12..offset + 16]
                .try_into()
                .expect("4-byte cmsg_type"),
        );
        // CMSG_OK: cmsg_len >= sizeof(struct cmsghdr) && cmsg_len <= remaining.
        if cmsg_len < CMSG_HDR_LEN || cmsg_len > remaining {
            return Err(crate::uevent::EINVAL);
        }
        if cmsg_level == SOL_SOCKET as i32 {
            match cmsg_type {
                SCM_RIGHTS => return Err(crate::uevent::EINVAL),
                SCM_CREDENTIALS => {
                    // CMSG_LEN(sizeof(struct ucred)) = 16 + 12 = 28.
                    if cmsg_len != CMSG_HDR_LEN + 12 {
                        return Err(crate::uevent::EINVAL);
                    }
                    // Full SCM_CREDENTIALS pid/uid/gid override remains open.
                    return Err(crate::uevent::EOPNOTSUPP);
                }
                _ => return Err(crate::uevent::EINVAL),
            }
        }
        // CMSG_NXTHDR: advance by CMSG_ALIGN(cmsg_len) = (cmsg_len + 7) & !7.
        let Some(aligned) = cmsg_len.checked_add(7).map(|n| n & !7) else {
            break;
        };
        let Some(next) = offset.checked_add(aligned) else {
            break;
        };
        offset = next;
    }
    Ok(())
}

/// `sk_setsockopt` preamble (`net/core/sock.c:1211-1218`): every `SOL_SOCKET`
/// option other than `SO_BINDTODEVICE` requires `optlen >= sizeof(int)` and
/// imports the leading four-byte `int` before `switch (optname)`.
pub const fn sk_setsockopt_preamble_len(optname: u32, optlen: i32) -> Result<usize, i32> {
    if optlen < 0 {
        return Err(crate::uevent::EINVAL);
    }
    if optname == SO_BINDTODEVICE {
        return Ok(0);
    }
    if optlen < 4 {
        return Err(crate::uevent::EINVAL);
    }
    Ok(4)
}

/// `do_sock_getsockopt` (`net/socket.c:2478-2493`): for `AF_NETLINK`,
/// `level == SOL_SOCKET` routes to `sk_getsockopt` (which skips writing
/// `optlen` on error), whereas every other level routes through
/// `ops->getsockopt_iter` (`netlink_getsockopt`) and always writes `optlen`
/// back even when returning `-ENOPROTOOPT`.
pub const fn getsockopt_writes_back_optlen_on_error(level: u32) -> bool {
    level != SOL_SOCKET
}

/// A socket option in its ABI byte representation.  `len` is the record size;
/// the syscall adapter copies only the caller-requested prefix.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct UserSocketOption {
    pub bytes: [u8; 8],
    pub len: usize,
}

/// A native 16-byte socket timeout result.  The syscall adapter copies only
/// the caller-requested prefix and reports the copied length.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct UserTimeoutOption {
    pub bytes: [u8; 16],
    pub len: usize,
}

/// The bounded `NETLINK_LIST_MEMBERSHIPS` result.  Supports up to two 32-bit
/// group words (64 groups, covering both `NETLINK_KOBJECT_UEVENT`'s 32 and
/// `NETLINK_ROUTE`'s `RTNLGRP_MAX = 39`).  `copy_len` counts complete words
/// that fit in the caller's input buffer; `required_len` is the aligned size
/// that Linux writes back through `optlen`, including on a data fault.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct UserMembershipList {
    pub bytes: [u8; 8],
    pub copy_len: usize,
    pub required_len: usize,
}

/// One userspace netlink socket and its fd/listener binding.
#[derive(Clone, Copy, Debug)]
pub struct UserNetlinkSocket {
    pub fd: u32,
    pub protocol: u32,
    pub kind: u32,
    pub nonblocking: bool,
    pub dont_route: bool,
    pub no_check: bool,
    pub broadcast: bool,
    pub keepalive: bool,
    /// `SOCK_RXQ_OVFL`, controlled by `SO_RXQ_OVFL`.
    pub rxq_ovfl: bool,
    /// `SOCK_WIFI_STATUS`, controlled by `SO_WIFI_STATUS`.
    pub wifi_status: bool,
    /// `SOCK_NOFCS`, controlled by `SO_NOFCS`.
    pub nofcs: bool,
    /// `SOCK_RCVMARK`, controlled by `SO_RCVMARK`.
    pub rcvmark: bool,
    /// `SOCK_RCVPRIORITY`, controlled by `SO_RCVPRIORITY`.
    pub rcvpriority: bool,
    /// `SOCK_FILTER_LOCKED`, controlled by `SO_LOCK_FILTER`.
    pub filter_locked: bool,
    /// `SOCK_SELECT_ERR_QUEUE`, controlled by `SO_SELECT_ERR_QUEUE`.
    pub select_err_queue: bool,
    /// `SOCK_RCVTSTAMP`, controlled by the old/new `SO_TIMESTAMP` options.
    pub rcv_tstamp: bool,
    /// `SOCK_RCVTSTAMPNS`, controlled by the old/new `SO_TIMESTAMPNS` options.
    pub rcv_tstamp_ns: bool,
    /// `SOCK_TSTAMP_NEW`, retained when a timestamp option is disabled.
    pub tstamp_new: bool,
    /// `SOCK_TIMESTAMP`; global net timestamp enablement remains open.
    pub timestamp: bool,
    pub oob_inline: bool,
    pub reuseaddr: bool,
    pub reuseport: bool,
    pub rcvlowat: i32,
    /// `sk_priority` as a u32 bit pattern and `SOCK_DBG`.
    pub priority: u32,
    pub debug: bool,
    /// `sk_mark`, stored with the input's u32 bit pattern.
    pub mark: u32,
    /// `sock_net(sk)->user_ns`; initial namespace at boot.
    pub user_ns: UserNamespace,
    /// `sock->file->f_cred` captured at socket creation for `__netlink_ns_capable`.
    pub file_cred: Cred,
    /// `sk_sndbuf` in bytes, including the pinned doubling/minimum rules.
    pub sndbuf: i32,
    /// `sk_userlocks`; `SOCK_SNDBUF_LOCK` is set by `SO_SNDBUF`.
    pub userlocks: u8,
    pub linger_on: bool,
    /// `sk_lingertime` in jiffies; disabling linger does not clear it.
    pub linger_time: u64,
    /// `sk_rcvtimeo` and `sk_sndtimeo` in jiffies, initialized to
    /// `MAX_SCHEDULE_TIMEOUT` by `sock_init_data_uid`.
    pub rcvtimeo: i64,
    pub sndtimeo: i64,
    pub bound: bool,
    pub portid: u32,
    pub groups: u32,
    /// Upper 32 group bits (groups 33..=64, covering `RTNLGRP_MAX = 39`).
    /// `bind()` replaces only the low 32 bits (`groups`), preserving this word.
    pub groups_hi: u32,
    /// `nlk->ngroups`: zero before group storage is published, then 32 for
    /// `NETLINK_KOBJECT_UEVENT` or `RTNLGRP_MAX` (39) for `NETLINK_ROUTE`.
    pub ngroups: u32,
    /// `NETLINK_F_CAP_ACK`, controlling error-ACK payload capping.
    pub cap_ack: bool,
    /// `NETLINK_F_EXT_ACK`, controlling extended-ACK TLV generation.
    pub ext_ack: bool,
    /// `NETLINK_F_RECV_NO_ENOBUFS`, suppressing queue-overflow socket errors.
    pub no_enobufs: bool,
    /// `sk_state`; netlink remains in `TCP_CLOSE` because listen is unsupported.
    pub state: u32,
    /// `sk_scm_credentials`, controlled by `SO_PASSCRED`.
    pub scm_credentials: bool,
    /// `sk_scm_security`, controlled by `SO_PASSSEC` when security networking
    /// and SCM receive are enabled; ancillary delivery remains open.
    pub scm_security: bool,
    /// `sk_ll_usec`; the initial sysctl_net_busy_read is zero. Runtime netns
    /// sysctl mutation and busy-poll scheduling remain open.
    pub busy_poll: u32,
    /// `sk_prefer_busy_poll`, normalized to a boolean by `SO_PREFER_BUSY_POLL`.
    pub prefer_busy_poll: bool,
    /// `sk_busy_poll_budget`; zero-initialized and stored as the pinned u16.
    pub busy_poll_budget: u16,
    /// `sk_incoming_cpu`; AF_NETLINK has no reuseport callback.
    pub incoming_cpu: i32,
    /// `sk_max_pacing_rate`, `sk_pacing_rate`, and `sk_pacing_status`.
    pub max_pacing_rate: u64,
    pub pacing_rate: u64,
    pub pacing_status: u32,
    /// `NETLINK_CONNECTED` and the saved `dst_portid`/`ffs(dst_group)` state.
    pub connected: bool,
    pub dst_portid: u32,
    pub dst_group: u32,
}

pub const MAX_USER_SOCKETS: usize = 4;
