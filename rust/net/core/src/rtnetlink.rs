// SPDX-License-Identifier: GPL-2.0-only
//! Bounded `NETLINK_ROUTE` / `RTM_SETLINK` producer.
//!
//! The route socket is a real userspace entry point, not a log generator.
//! Devices are owned by [`DeviceRegistry`], route replies are owned by the
//! sender's dynamic ACK queue, and warning/reset notifications are returned to
//! the architecture payload in emission order.  The supported link operations
//! are deliberately small: interface selection, Ethernet address changes,
//! optional MTU/broadcast state with an explicitly supplied range, and XDP
//! validation.  Other route operations and XDP program attachment remain
//! errors; they are not reported as successful link changes.

use alloc::vec::Vec;

use crate::credential::{ns_capable, CAP_NET_ADMIN};
use crate::families::NetlinkSockets;
use crate::netlink::{
    SockAddrNl, MSG_DONTWAIT, MSG_OOB, MSG_PEEK, MSG_TRUNC, NLMSG_ERROR, NLMSG_HDRLEN,
    NLMSG_MIN_TYPE, NLM_F_ACK, NLM_F_CAPPED, NLM_F_REQUEST,
};
use crate::ratelimit::{net_ratelimit, RateLimitEvent};
use crate::uevent::{
    UeventMessage, UserRecv, EAGAIN, EBADF, EEXIST, EINVAL, ENODEV, ENOMEM, EOPNOTSUPP, EPERM,
};
use fs_core::permission::Cred;

pub const RTM_BASE: u16 = 16;
pub const RTM_NEWLINK: u16 = 16;
pub const RTM_DELLINK: u16 = 17;
pub const RTM_GETLINK: u16 = 18;
pub const RTM_SETLINK: u16 = 19;
/// `RTM_MAX = (((__RTM_MAX + 3) & ~3) - 1)` (`include/uapi/linux/rtnetlink.h:205-206`).
pub const RTM_MAX: u16 = 123;
/// `RTNLGRP_IPV4_MROUTE_R` (`include/uapi/linux/rtnetlink.h:798`).
pub const RTNLGRP_IPV4_MROUTE_R: u32 = 30;
/// `RTNLGRP_IPV6_MROUTE_R` (`include/uapi/linux/rtnetlink.h:800`).
pub const RTNLGRP_IPV6_MROUTE_R: u32 = 31;
/// `RTNLGRP_MAX = __RTNLGRP_MAX - 1` (`include/uapi/linux/rtnetlink.h:819`).
pub const RTNLGRP_MAX: u32 = 39;

/// `rtnetlink_bind` (`net/core/rtnetlink.c:7171-7181`): subscribing to the
/// multicast routing table groups (`RTNLGRP_IPV4_MROUTE_R` /
/// `RTNLGRP_IPV6_MROUTE_R`) requires `CAP_NET_ADMIN` in the socket's network
/// user namespace.
pub fn rtnetlink_bind(
    cred: &Cred,
    user_ns: fs_core::permission::UserNamespace,
    group: u32,
) -> Result<(), i32> {
    if matches!(group, RTNLGRP_IPV4_MROUTE_R | RTNLGRP_IPV6_MROUTE_R)
        && !ns_capable(cred, user_ns, CAP_NET_ADMIN)
    {
        return Err(EPERM);
    }
    Ok(())
}
pub const IFLA_ADDRESS: u16 = 1;
pub const IFLA_BROADCAST: u16 = 2;
pub const IFLA_IFNAME: u16 = 3;
pub const IFLA_MTU: u16 = 4;
pub const IFLA_NET_NS_PID: u16 = 19;
pub const IFLA_NET_NS_FD: u16 = 28;
pub const IFLA_XDP: u16 = 43;
pub const IFLA_TARGET_NETNSID: u16 = 46;
pub const IFLA_ALT_IFNAME: u16 = 53;
pub const IFLA_PERM_ADDRESS: u16 = 55;
pub const IFLA_MAX: u16 = 69;

pub const IFLA_XDP_FD: u16 = 1;
pub const IFLA_XDP_ATTACHED: u16 = 2;
pub const IFLA_XDP_FLAGS: u16 = 3;
pub const IFLA_XDP_PROG_ID: u16 = 4;
pub const IFLA_XDP_EXPECTED_FD: u16 = 8;
pub const IFLA_XDP_MAX: u16 = 8;

pub const XDP_FLAGS_UPDATE_IF_NOEXIST: u32 = 1;
pub const XDP_FLAGS_SKB_MODE: u32 = 1 << 1;
pub const XDP_FLAGS_DRV_MODE: u32 = 1 << 2;
pub const XDP_FLAGS_HW_MODE: u32 = 1 << 3;
pub const XDP_FLAGS_REPLACE: u32 = 1 << 4;
pub const XDP_FLAGS_MODES: u32 = XDP_FLAGS_SKB_MODE | XDP_FLAGS_DRV_MODE | XDP_FLAGS_HW_MODE;
pub const XDP_FLAGS_MASK: u32 = XDP_FLAGS_UPDATE_IF_NOEXIST | XDP_FLAGS_MODES | XDP_FLAGS_REPLACE;

pub const IFNAMSIZ: usize = 16;
pub const MAX_ADDR_LEN: usize = 32;
pub const ETH_ALEN: usize = 6;
/// Optional route-MAC writer: context, ifindex, requested address, and the
/// address read back from the device. Negative returns are errors.
pub type RouteMacWriteFn = fn(*mut (), i32, &[u8], &mut [u8; ETH_ALEN]) -> i32;
pub const ETH_MTU: u32 = 1500;
pub const LOOPBACK_MTU: u32 = 64 * 1024;

const EADDRNOTAVAIL: i32 = -99;
const EIO: i32 = -5;
const ENOSPC: i32 = -28;
const NLA_TYPE_MASK: u16 = 0x3fff;
const NLA_HDRLEN: usize = 4;
/// `sizeof(struct rtgenmsg)` (`net/core/rtnetlink.c:7062`).
const RTGENMSG_LEN: usize = 1;
/// `RTNL_KIND_GET` (`include/net/rtnetlink.h:25`).
const RTNL_KIND_GET: u16 = 2;
const IFINFOMSG_LEN: usize = 16;
const LINK_HEADER_LEN: usize = NLMSG_HDRLEN + IFINFOMSG_LEN;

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

fn write_u16(bytes: &mut [u8], offset: usize, value: u16) {
    bytes[offset..offset + 2].copy_from_slice(&value.to_le_bytes());
}

fn write_u32(bytes: &mut [u8], offset: usize, value: u32) {
    bytes[offset..offset + 4].copy_from_slice(&value.to_le_bytes());
}

fn align4(value: usize) -> Result<usize, i32> {
    value.checked_add(3).map(|v| v & !3).ok_or(EINVAL)
}

/// One registered network device.  Name and address storage have the same
/// bounded C-array roles as `net_device`; the registry itself is dynamic.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Device {
    ifindex: i32,
    name: [u8; IFNAMSIZ],
    name_len: usize,
    address: [u8; MAX_ADDR_LEN],
    address_len: usize,
    broadcast: [u8; MAX_ADDR_LEN],
    mtu: u32,
    mtu_range: Option<(u32, u32)>,
    kind: u16,
    mac_supported: bool,
}

impl Device {
    fn new(
        ifindex: i32,
        name: &[u8],
        address: &[u8],
        mtu: u32,
        mtu_range: Option<(u32, u32)>,
        kind: u16,
        mac_supported: bool,
    ) -> Self {
        let mut device = Self {
            ifindex,
            name: [0; IFNAMSIZ],
            name_len: name.len(),
            address: [0; MAX_ADDR_LEN],
            address_len: address.len(),
            broadcast: [0; MAX_ADDR_LEN],
            mtu,
            mtu_range,
            kind,
            mac_supported,
        };
        device.name[..name.len()].copy_from_slice(name);
        device.address[..address.len()].copy_from_slice(address);
        device
    }

    pub fn ifindex(&self) -> i32 {
        self.ifindex
    }

    pub fn name(&self) -> &[u8] {
        &self.name[..self.name_len]
    }

    pub fn address(&self) -> &[u8] {
        &self.address[..self.address_len]
    }

    pub fn broadcast(&self) -> &[u8] {
        &self.broadcast[..self.address_len]
    }

    pub fn mtu(&self) -> u32 {
        self.mtu
    }

    pub fn kind(&self) -> u16 {
        self.kind
    }
}

/// Dynamically owned `net_device` records and their ifindex allocator.
#[derive(Clone, Debug)]
pub struct DeviceRegistry {
    devices: Vec<Device>,
    next_ifindex: i32,
}

impl Default for DeviceRegistry {
    fn default() -> Self {
        Self::new()
    }
}

impl DeviceRegistry {
    pub const fn new() -> Self {
        Self {
            devices: Vec::new(),
            next_ifindex: 1,
        }
    }

    pub fn len(&self) -> usize {
        self.devices.len()
    }

    pub fn is_empty(&self) -> bool {
        self.devices.is_empty()
    }

    pub fn devices(&self) -> &[Device] {
        &self.devices
    }

    pub fn device(&self, ifindex: i32) -> Option<&Device> {
        self.devices.iter().find(|device| device.ifindex == ifindex)
    }

    pub fn device_by_name(&self, name: &[u8]) -> Option<&Device> {
        self.devices.iter().find(|device| device.name() == name)
    }

    fn device_mut(&mut self, ifindex: i32) -> Option<&mut Device> {
        self.devices
            .iter_mut()
            .find(|device| device.ifindex == ifindex)
    }

    fn allocate_ifindex(&self) -> Result<i32, i32> {
        let start = self.next_ifindex.max(1);
        let mut candidate = start;
        loop {
            if self.device(candidate).is_none() {
                return Ok(candidate);
            }
            candidate = if candidate == i32::MAX {
                1
            } else {
                candidate + 1
            };
            if candidate == start {
                return Err(ENOSPC);
            }
        }
    }

    fn valid_name(name: &[u8]) -> bool {
        !name.is_empty() && name.len() < IFNAMSIZ && !name.contains(&0) && !name.contains(&b'/')
    }

    #[allow(clippy::too_many_arguments)]
    fn register_device(
        &mut self,
        name: &[u8],
        address: &[u8],
        mtu: u32,
        mtu_range: Option<(u32, u32)>,
        kind: u16,
        requested_ifindex: i32,
        mac_supported: bool,
    ) -> Result<i32, i32> {
        if !Self::valid_name(name) || address.len() > MAX_ADDR_LEN {
            return Err(EINVAL);
        }
        if self.device_by_name(name).is_some() {
            return Err(EEXIST);
        }
        let ifindex = if requested_ifindex > 0 {
            if self.device(requested_ifindex).is_some() {
                return Err(EEXIST);
            }
            requested_ifindex
        } else {
            self.allocate_ifindex()?
        };
        self.devices.try_reserve(1).map_err(|_| ENOMEM)?;
        self.devices.push(Device::new(
            ifindex,
            name,
            address,
            mtu,
            mtu_range,
            kind,
            mac_supported,
        ));
        if ifindex >= self.next_ifindex {
            self.next_ifindex = if ifindex == i32::MAX { 1 } else { ifindex + 1 };
        }
        Ok(ifindex)
    }

    /// `loopback_net_init`: the first per-net registration is `lo` at index 1.
    pub fn register_loopback(&mut self) -> Result<i32, i32> {
        self.register_device(b"lo", &[0; ETH_ALEN], LOOPBACK_MTU, None, 1, 1, true)
    }

    fn ethernet_name(&self, number: usize) -> Result<([u8; IFNAMSIZ], usize), i32> {
        let mut name = [0u8; IFNAMSIZ];
        name[..3].copy_from_slice(b"eth");
        let mut digits = [0u8; 20];
        let mut n = digits.len();
        let mut value = number;
        loop {
            n -= 1;
            digits[n] = b'0' + (value % 10) as u8;
            value /= 10;
            if value == 0 {
                break;
            }
        }
        let digit_len = digits.len() - n;
        if 3 + digit_len >= IFNAMSIZ {
            return Err(ENOSPC);
        }
        name[3..3 + digit_len].copy_from_slice(&digits[n..]);
        Ok((name, 3 + digit_len))
    }

    fn register_ethernet_inner(
        &mut self,
        address: &[u8],
        mtu: u32,
        mtu_range: Option<(u32, u32)>,
    ) -> Result<i32, i32> {
        if address.len() != ETH_ALEN {
            return Err(EINVAL);
        }
        let mut number = 0usize;
        loop {
            let (name, name_len) = self.ethernet_name(number)?;
            if self.device_by_name(&name[..name_len]).is_none() {
                return self.register_device(
                    &name[..name_len],
                    address,
                    mtu,
                    mtu_range,
                    1,
                    0,
                    true,
                );
            }
            number = number.checked_add(1).ok_or(ENOSPC)?;
        }
    }

    /// `alloc_etherdev`/`register_netdev`: allocate the first unused `ethN`
    /// name and a cyclic positive ifindex.  No fixture device name is built in.
    pub fn register_ethernet(&mut self, address: &[u8], mtu: u32) -> Result<i32, i32> {
        self.register_ethernet_inner(address, mtu, None)
    }

    /// Register an Ethernet device whose driver supplied its actual MTU range.
    /// A missing range is not replaced with an invented limit.
    pub fn register_ethernet_with_mtu_range(
        &mut self,
        address: &[u8],
        mtu: u32,
        range: (u32, u32),
    ) -> Result<i32, i32> {
        self.register_ethernet_inner(address, mtu, Some(range))
    }

    fn rename(&mut self, ifindex: i32, name: &[u8]) -> Result<(), i32> {
        if !Self::valid_name(name) {
            return Err(EINVAL);
        }
        if self
            .devices
            .iter()
            .any(|device| device.ifindex != ifindex && device.name() == name)
        {
            return Err(EEXIST);
        }
        let device = self.device_mut(ifindex).ok_or(ENODEV)?;
        device.name = [0; IFNAMSIZ];
        device.name[..name.len()].copy_from_slice(name);
        device.name_len = name.len();
        Ok(())
    }

    fn validate_mac_for(device: &Device, address: &[u8]) -> Result<(), i32> {
        if address.len() != device.address_len || !device.mac_supported {
            return Err(if address.len() != device.address_len {
                EINVAL
            } else {
                EOPNOTSUPP
            });
        }
        if device.address[..device.address_len] != address[..]
            && device.address_len == ETH_ALEN
            && !valid_ether_addr(address)
        {
            return Err(EADDRNOTAVAIL);
        }
        Ok(())
    }

    fn validate_mac(&self, ifindex: i32, address: &[u8]) -> Result<(), i32> {
        let device = self.device(ifindex).ok_or(ENODEV)?;
        Self::validate_mac_for(device, address)
    }

    fn set_mac(&mut self, ifindex: i32, address: &[u8]) -> Result<(), i32> {
        let device = self.device_mut(ifindex).ok_or(ENODEV)?;
        Self::validate_mac_for(device, address)?;
        if device.address[..device.address_len] != address[..] {
            device.address[..device.address_len].copy_from_slice(address);
        }
        Ok(())
    }

    fn set_broadcast(&mut self, ifindex: i32, address: &[u8]) -> Result<(), i32> {
        let device = self.device_mut(ifindex).ok_or(ENODEV)?;
        if address.len() < device.address_len {
            return Err(EINVAL);
        }
        device.broadcast[..device.address_len].copy_from_slice(&address[..device.address_len]);
        Ok(())
    }

    fn set_mtu(&mut self, ifindex: i32, mtu: u32) -> Result<(), i32> {
        let device = self.device_mut(ifindex).ok_or(ENODEV)?;
        let Some((minimum, maximum)) = device.mtu_range else {
            return Err(EOPNOTSUPP);
        };
        if mtu < minimum || mtu > maximum {
            return Err(EINVAL);
        }
        device.mtu = mtu;
        Ok(())
    }
}

/// `is_valid_ether_addr`: nonzero, unicast Ethernet addresses only.
pub fn valid_ether_addr(address: &[u8]) -> bool {
    address.len() == ETH_ALEN && address[0] & 1 == 0 && address.iter().any(|byte| *byte != 0)
}

/// A bounded `nla_strscpy`-style interface name.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BoundedName {
    bytes: [u8; IFNAMSIZ],
    len: usize,
}

impl BoundedName {
    fn from_nla(payload: &[u8]) -> Result<Self, i32> {
        if payload.is_empty() {
            return Err(EINVAL);
        }
        let effective_len = if payload.last() == Some(&0) {
            payload.len() - 1
        } else {
            payload.len()
        };
        if effective_len >= IFNAMSIZ {
            return Err(EINVAL);
        }
        let mut name = Self {
            bytes: [0; IFNAMSIZ],
            len: 0,
        };
        for &byte in payload.iter().take(IFNAMSIZ - 1) {
            if byte == 0 {
                break;
            }
            name.bytes[name.len] = byte;
            name.len += 1;
        }
        Ok(name)
    }

    pub fn as_slice(&self) -> &[u8] {
        &self.bytes[..self.len]
    }
}

/// A route warning/reset notification awaiting the payload's printk adapter.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum RouteEvent {
    CallbacksSuppressed { func: Vec<u8>, missed: i32 },
    LinkWarning { interface: Vec<u8> },
}

#[derive(Clone, Copy, Debug, Default)]
struct XdpAttrs<'a> {
    fd: Option<&'a [u8]>,
    attached: Option<&'a [u8]>,
    flags: Option<u32>,
    prog_id: Option<&'a [u8]>,
    expected_fd: Option<&'a [u8]>,
}

#[derive(Clone, Copy, Debug, Default)]
struct LinkAttrs<'a> {
    ifname: Option<BoundedName>,
    address: Option<&'a [u8]>,
    broadcast: Option<&'a [u8]>,
    mtu: Option<u32>,
    xdp: Option<XdpAttrs<'a>>,
    unsupported_error: Option<i32>,
}

fn valid_nla_string(payload: &[u8], maximum: usize) -> bool {
    if payload.is_empty() {
        return false;
    }
    let length = if payload.last() == Some(&0) {
        payload.len() - 1
    } else {
        payload.len()
    };
    length <= maximum
}

fn parse_xdp(payload: &[u8]) -> Result<XdpAttrs<'_>, i32> {
    let mut result = XdpAttrs::default();
    let mut offset = 0usize;
    while offset < payload.len() {
        if payload.len() - offset < NLA_HDRLEN {
            return Err(EINVAL);
        }
        let attr_len = read_u16(payload, offset) as usize;
        if attr_len < NLA_HDRLEN || attr_len > payload.len() - offset {
            return Err(EINVAL);
        }
        let kind = read_u16(payload, offset + 2) & NLA_TYPE_MASK;
        let data = &payload[offset + NLA_HDRLEN..offset + attr_len];
        match kind {
            IFLA_XDP_FD | IFLA_XDP_EXPECTED_FD => {
                if data.len() < 4 {
                    return Err(EINVAL);
                }
                if kind == IFLA_XDP_FD {
                    result.fd = Some(data);
                } else {
                    result.expected_fd = Some(data);
                }
            }
            IFLA_XDP_ATTACHED => {
                if data.is_empty() {
                    return Err(EINVAL);
                }
                result.attached = Some(data);
            }
            IFLA_XDP_FLAGS | IFLA_XDP_PROG_ID => {
                if data.len() < 4 {
                    return Err(EINVAL);
                }
                if kind == IFLA_XDP_FLAGS {
                    result.flags = Some(read_u32(data, 0));
                } else {
                    result.prog_id = Some(data);
                }
            }
            _ => {
                // The deprecated parser ignores unknown attribute types.  In
                // particular, the driver/skb/hw program-ID attributes do not
                // alias IFLA_XDP_PROG_ID's explicit rejection branch.
            }
        }
        let aligned = align4(attr_len)?;
        offset = if aligned > payload.len() - offset {
            payload.len()
        } else {
            offset + aligned
        };
    }
    Ok(result)
}

fn parse_link_attrs(message: &[u8]) -> Result<LinkAttrs<'_>, i32> {
    if message.len() < LINK_HEADER_LEN {
        return Err(EINVAL);
    }
    let mut result = LinkAttrs::default();
    let mut offset = LINK_HEADER_LEN;
    while offset < message.len() {
        if message.len() - offset < NLA_HDRLEN {
            return Err(EINVAL);
        }
        let attr_len = read_u16(message, offset) as usize;
        if attr_len < NLA_HDRLEN || attr_len > message.len() - offset {
            return Err(EINVAL);
        }
        let kind = read_u16(message, offset + 2) & NLA_TYPE_MASK;
        let data = &message[offset + NLA_HDRLEN..offset + attr_len];
        match kind {
            IFLA_IFNAME => {
                if !valid_nla_string(data, IFNAMSIZ - 1) {
                    return Err(EINVAL);
                }
                result.ifname = Some(BoundedName::from_nla(data)?);
            }
            IFLA_ADDRESS | IFLA_BROADCAST => {
                if data.len() > MAX_ADDR_LEN {
                    return Err(EINVAL);
                }
                if kind == IFLA_ADDRESS {
                    result.address = Some(data);
                } else {
                    result.broadcast = Some(data);
                }
            }
            IFLA_MTU => {
                if data.len() < 4 {
                    return Err(EINVAL);
                }
                result.mtu = Some(read_u32(data, 0));
            }
            IFLA_XDP => {
                if !data.is_empty() && data.len() < NLA_HDRLEN {
                    return Err(EINVAL);
                }
                result.xdp = Some(parse_xdp(data)?);
            }
            IFLA_PERM_ADDRESS => result.unsupported_error = Some(EINVAL),
            IFLA_NET_NS_PID | IFLA_NET_NS_FD | IFLA_TARGET_NETNSID | IFLA_ALT_IFNAME => {
                result.unsupported_error = Some(EOPNOTSUPP);
            }
            0 => {}
            _ if kind > IFLA_MAX => {}
            _ => result.unsupported_error = Some(EOPNOTSUPP),
        }
        let aligned = align4(attr_len)?;
        offset = if aligned > message.len() - offset {
            message.len()
        } else {
            offset + aligned
        };
    }
    Ok(result)
}

fn validate_xdp(xdp: &XdpAttrs<'_>) -> i32 {
    if xdp.attached.is_some() || xdp.prog_id.is_some() {
        return EINVAL;
    }
    let flags = xdp.flags.unwrap_or(0);
    if flags & !XDP_FLAGS_MASK != 0 || (flags & XDP_FLAGS_MODES).count_ones() > 1 {
        return EINVAL;
    }
    if xdp.fd.is_some() {
        if flags & XDP_FLAGS_REPLACE != 0 && xdp.expected_fd.is_none() {
            return EINVAL;
        }
        // There is no XDP program/fd producer in this bounded net core.  Keep
        // the operation an explicit error after all preceding link effects.
        return EOPNOTSUPP;
    }
    0
}

fn owned_bytes(bytes: &[u8]) -> Result<Vec<u8>, i32> {
    let mut owned = Vec::new();
    owned.try_reserve_exact(bytes.len()).map_err(|_| ENOMEM)?;
    owned.extend_from_slice(bytes);
    Ok(owned)
}

fn push_route_event(sockets: &mut NetlinkSockets, event: RouteEvent) -> Result<(), i32> {
    sockets.route_events.try_reserve(1).map_err(|_| ENOMEM)?;
    sockets.route_events.push(event);
    Ok(())
}

fn emit_link_warning(
    sockets: &mut NetlinkSockets,
    ifindex: i32,
    now: Option<u64>,
) -> Result<(), i32> {
    let Some(device) = sockets.devices.device(ifindex) else {
        return Ok(());
    };
    let interface = owned_bytes(device.name())?;
    let now = now.unwrap_or_else(time_timer::get_jiffies_64);
    let mut event_error = None;
    let allowed = net_ratelimit(now, |event| {
        let RateLimitEvent::CallbacksSuppressed { func, missed } = event;
        let result = owned_bytes(func).and_then(|func| {
            push_route_event(sockets, RouteEvent::CallbacksSuppressed { func, missed })
        });
        if let Err(error) = result {
            event_error = Some(error);
        }
    });
    if let Some(error) = event_error {
        return Err(error);
    }
    if allowed {
        push_route_event(sockets, RouteEvent::LinkWarning { interface })?;
    }
    Ok(())
}

fn finish_setlink(
    sockets: &mut NetlinkSockets,
    ifindex: i32,
    error: i32,
    modified: bool,
    now: Option<u64>,
) -> i32 {
    if modified && error < 0 {
        if let Err(log_error) = emit_link_warning(sockets, ifindex, now) {
            return log_error;
        }
    }
    error
}

fn do_setlink(
    sockets: &mut NetlinkSockets,
    ifindex: i32,
    ifm_index: i32,
    ifm_flags: u32,
    ifm_change: u32,
    attrs: &LinkAttrs<'_>,
    now: Option<u64>,
) -> i32 {
    let Some(device) = sockets.devices.device(ifindex) else {
        return ENODEV;
    };
    let address_len = device.address_len;
    if attrs
        .address
        .is_some_and(|address| address.len() < address_len)
        || attrs
            .broadcast
            .is_some_and(|address| address.len() < address_len)
    {
        return EINVAL;
    }
    if let Some(error) = attrs.unsupported_error {
        return error;
    }

    let mut modified = false;
    if let Some(address) = attrs.address {
        if let Err(error) = sockets.devices.validate_mac(ifindex, address) {
            return finish_setlink(sockets, ifindex, error, modified, now);
        }
        let unchanged = sockets
            .devices
            .device(ifindex)
            .is_some_and(|device| device.address() == address);
        let mut published = address;
        let mut programmed = [0u8; ETH_ALEN];
        if !unchanged && sockets.route_mac_ifindex == ifindex && address_len == ETH_ALEN {
            if let Some(writer) = sockets.route_mac_writer {
                let rc = writer(
                    sockets.route_mac_context,
                    ifindex,
                    &address[..address_len],
                    &mut programmed,
                );
                if rc < 0 {
                    return finish_setlink(sockets, ifindex, rc, modified, now);
                }
                if programmed[..address_len] != address[..] {
                    return finish_setlink(sockets, ifindex, EIO, modified, now);
                }
                published = &programmed[..address_len];
            }
        }
        let error = sockets.devices.set_mac(ifindex, published);
        if let Err(error) = error {
            return finish_setlink(sockets, ifindex, error, modified, now);
        }
        modified = true;
    }

    if let Some(mtu) = attrs.mtu {
        if let Err(error) = sockets.devices.set_mtu(ifindex, mtu) {
            return finish_setlink(sockets, ifindex, error, modified, now);
        }
        modified = true;
    }

    if ifm_index > 0 {
        if let Some(name) = attrs.ifname {
            if let Err(error) = sockets.devices.rename(ifindex, name.as_slice()) {
                return finish_setlink(sockets, ifindex, error, modified, now);
            }
            modified = true;
        }
    }

    if let Some(broadcast) = attrs.broadcast {
        if let Err(error) = sockets
            .devices
            .set_broadcast(ifindex, &broadcast[..address_len])
        {
            return finish_setlink(sockets, ifindex, error, modified, now);
        }
        // The pinned broadcast arm does not set DO_SETLINK_MODIFIED.
    }

    if ifm_flags != 0 || ifm_change != 0 {
        return finish_setlink(sockets, ifindex, EOPNOTSUPP, modified, now);
    }

    if let Some(xdp) = attrs.xdp {
        let error = validate_xdp(&xdp);
        if error < 0 {
            return finish_setlink(sockets, ifindex, error, modified, now);
        }
    }

    finish_setlink(sockets, ifindex, 0, modified, now)
}

fn rtnl_setlink(sockets: &mut NetlinkSockets, message: &[u8], now: Option<u64>) -> i32 {
    let attrs = match parse_link_attrs(message) {
        Ok(attrs) => attrs,
        Err(error) => return error,
    };
    let ifm_index = i32::from_le_bytes([message[20], message[21], message[22], message[23]]);
    let ifindex = if ifm_index > 0 {
        ifm_index
    } else if let Some(name) = attrs.ifname {
        let Some(device) = sockets.devices.device_by_name(name.as_slice()) else {
            return ENODEV;
        };
        device.ifindex
    } else {
        return EINVAL;
    };
    if sockets.devices.device(ifindex).is_none() {
        return ENODEV;
    }
    let ifm_flags = read_u32(message, 24);
    let ifm_change = read_u32(message, 28);
    do_setlink(
        sockets, ifindex, ifm_index, ifm_flags, ifm_change, &attrs, now,
    )
}

/// `rtnetlink_rcv_msg` (`net/core/rtnetlink.c:7042-7070`): enforce `RTM_MAX`,
/// the `sizeof(struct rtgenmsg)` minimum length check, and
/// `netlink_net_capable(skb, CAP_NET_ADMIN)` (checking both sender and opener
/// `file_cred` unless `NETLINK_SKB_DST` was set by an explicit destination)
/// before invoking `rtnl_setlink` or returning `-EOPNOTSUPP`.
fn rtnetlink_rcv_msg(
    sockets: &mut NetlinkSockets,
    index: usize,
    request: &[u8],
    msg_type: u16,
    explicit_destination: bool,
    cred: &Cred,
    now: Option<u64>,
) -> i32 {
    if msg_type > RTM_MAX {
        return EOPNOTSUPP;
    }
    if request.len() < NLMSG_HDRLEN + RTGENMSG_LEN {
        return 0;
    }
    let socket = match sockets.user_sockets.get(index).and_then(Option::as_ref) {
        Some(socket) => socket,
        None => return EBADF,
    };
    let rtnl_kind = (msg_type - RTM_BASE) & 0x3;
    if rtnl_kind != RTNL_KIND_GET {
        let opener_ok =
            explicit_destination || ns_capable(&socket.file_cred, socket.user_ns, CAP_NET_ADMIN);
        let sender_ok = ns_capable(cred, socket.user_ns, CAP_NET_ADMIN);
        if !(opener_ok && sender_ok) {
            return EPERM;
        }
    }
    if msg_type == RTM_SETLINK {
        rtnl_setlink(sockets, request, now)
    } else {
        EOPNOTSUPP
    }
}

/// Build the pinned `netlink_ack` wire image.  Errors echo the complete
/// original request unless `NETLINK_CAP_ACK` was requested; success and capped
/// errors echo only its header and carry `NLM_F_CAPPED`.
fn build_ack(
    request: &[u8],
    portid: u32,
    error: i32,
    cap_ack: bool,
    ext_message: Option<&[u8]>,
) -> Result<Vec<u8>, i32> {
    if request.len() < NLMSG_HDRLEN {
        return Err(EINVAL);
    }
    let request_len = read_u32(request, 0) as usize;
    if request_len < NLMSG_HDRLEN || request_len > request.len() {
        return Err(EINVAL);
    }
    let capped = error == 0 || cap_ack;
    let echoed = if capped { NLMSG_HDRLEN } else { request_len };
    let aligned_echoed = align4(echoed)?;
    let tlv_len = match ext_message {
        Some(message) if error != 0 => align4(4 + message.len())?,
        _ => 0,
    };
    let total = NLMSG_HDRLEN
        .checked_add(4)
        .and_then(|v| v.checked_add(aligned_echoed))
        .and_then(|v| v.checked_add(tlv_len))
        .ok_or(ENOMEM)?;
    let mut ack = Vec::new();
    ack.try_reserve_exact(total).map_err(|_| ENOMEM)?;
    ack.resize(total, 0);
    write_u32(&mut ack, 0, total as u32);
    write_u16(&mut ack, 4, NLMSG_ERROR);
    let mut flags = 0u16;
    if capped {
        flags |= NLM_F_CAPPED;
    }
    if tlv_len != 0 {
        flags |= crate::netlink::NLM_F_ACK_TLVS;
    }
    write_u16(&mut ack, 6, flags);
    ack[8..12].copy_from_slice(&request[8..12]);
    write_u32(&mut ack, 12, portid);
    ack[16..20].copy_from_slice(&error.to_le_bytes());
    ack[20..20 + echoed].copy_from_slice(&request[..echoed]);
    if let (Some(message), true) = (ext_message, tlv_len != 0) {
        let offset = 20 + aligned_echoed;
        let attr_len = 4 + message.len();
        if attr_len > u16::MAX as usize {
            return Err(EINVAL);
        }
        write_u16(&mut ack, offset, attr_len as u16);
        write_u16(&mut ack, offset + 2, crate::netlink::NLMSGERR_ATTR_MSG);
        ack[offset + 4..offset + 4 + message.len()].copy_from_slice(message);
    }
    Ok(ack)
}

fn queue_ack(
    sockets: &mut NetlinkSockets,
    index: usize,
    request: &[u8],
    error: i32,
) -> Result<(), i32> {
    let socket = sockets.user_sockets[index].ok_or(EBADF)?;
    let ack = build_ack(request, socket.portid, error, socket.cap_ack, None)?;
    let queue = sockets.route_acks[index].get_or_insert_with(Vec::new);
    queue.try_reserve(1).map_err(|_| ENOMEM)?;
    queue.push(ack);
    Ok(())
}

fn route_sendmsg_inner(
    sockets: &mut NetlinkSockets,
    index: usize,
    packet: &UeventMessage,
    explicit_destination: bool,
    cred: &Cred,
    now: Option<u64>,
) -> Result<usize, i32> {
    let socket = sockets
        .user_sockets
        .get(index)
        .and_then(Option::as_ref)
        .ok_or(EBADF)?;
    if socket.protocol != crate::netlink::NETLINK_ROUTE {
        return Err(EOPNOTSUPP);
    }
    if !socket.bound {
        sockets.user_bind(socket.fd, SockAddrNl::kernel())?;
    }
    let bytes = packet.as_bytes();
    let packet_len = bytes.len();
    let mut offset = 0usize;
    while packet_len.saturating_sub(offset) >= NLMSG_HDRLEN {
        let remaining = packet_len - offset;
        let request_len = read_u32(bytes, offset) as usize;
        if request_len < NLMSG_HDRLEN || request_len > remaining {
            break;
        }
        let request = &bytes[offset..offset + request_len];
        let flags = read_u16(bytes, offset + 6);
        let kind = read_u16(bytes, offset + 4);
        let mut error = 0;
        if flags & NLM_F_REQUEST != 0 && kind >= NLMSG_MIN_TYPE {
            error = rtnetlink_rcv_msg(
                sockets,
                index,
                request,
                kind,
                explicit_destination,
                cred,
                now,
            );
        }
        if flags & NLM_F_ACK != 0 || error != 0 {
            queue_ack(sockets, index, request, error)?;
        }
        let aligned = align4(request_len)?;
        offset += if aligned > remaining {
            remaining
        } else {
            aligned
        };
    }
    Ok(packet_len)
}

/// Send an owned route message using the live jiffies clock for each warning.
pub fn route_sendmsg_scattered(
    sockets: &mut NetlinkSockets,
    index: usize,
    packet: &UeventMessage,
    cred: &Cred,
) -> Result<usize, i32> {
    route_sendmsg_inner(sockets, index, packet, false, cred, None)
}

/// Send an owned route message while carrying `NETLINK_SKB_DST`
/// (`explicit_destination`, `net/netlink/af_netlink.c:1884`) into
/// `netlink_net_capable`.
pub fn route_sendmsg_scattered_with_dst(
    sockets: &mut NetlinkSockets,
    index: usize,
    packet: &UeventMessage,
    explicit_destination: bool,
    cred: &Cred,
) -> Result<usize, i32> {
    route_sendmsg_inner(sockets, index, packet, explicit_destination, cred, None)
}

/// Explicit-jiffies entry for architecture-independent callers and differential
/// tests.  Production callers use [`route_sendmsg_scattered`], which reads the
/// real timer; this entry never advances or synthesizes a clock.
pub fn route_sendmsg_scattered_at(
    sockets: &mut NetlinkSockets,
    index: usize,
    packet: &UeventMessage,
    cred: &Cred,
    now: u64,
) -> Result<usize, i32> {
    route_sendmsg_inner(sockets, index, packet, false, cred, Some(now))
}

/// Receive the oldest route ACK with the same peek/truncation and unsupported
/// blocking-wait rules as the existing netlink receive boundary.
pub fn route_recvmsg(
    sockets: &mut NetlinkSockets,
    index: usize,
    capacity: usize,
    flags: i32,
) -> Result<UserRecv, i32> {
    let socket = sockets
        .user_sockets
        .get(index)
        .and_then(Option::as_ref)
        .ok_or(EBADF)?;
    if flags & MSG_OOB != 0 {
        return Err(EOPNOTSUPP);
    }
    let has_message = sockets.route_acks[index]
        .as_ref()
        .is_some_and(|queue| !queue.is_empty());
    if !has_message {
        if !socket.nonblocking && flags & MSG_DONTWAIT == 0 {
            return Err(EOPNOTSUPP);
        }
        return Err(EAGAIN);
    }
    let queued = sockets.route_acks[index].as_ref().expect("checked queue")[0].clone();
    let message = UeventMessage::new_from(socket.portid, 0, &queued)?;
    if flags & MSG_PEEK == 0 {
        sockets.route_acks[index]
            .as_mut()
            .expect("checked queue")
            .remove(0);
    }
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
