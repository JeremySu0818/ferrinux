// SPDX-License-Identifier: GPL-2.0-only
//! F.8a — the kobject/kset core (`lib/kobject.c` + the environment,
//! state and raw-netlink subset of `lib/kobject_uevent.c`, pinned
//! v7.3.9; all cites line-verified 2026-12-19).
//!
//! Design: docs/design/f8-kobject-base-notes.md. This is the REAL
//! kobject lifecycle state machine: `kobject_init` (:333-358),
//! `kobject_set_name_vargs` (:264-300), `kobject_add/_varg/_internal`
//! (:410-434, :360-372, :210-253), `kobj_kset_join/leave` (:174-195),
//! `kobject_get/get_unless_zero/put` (:636-647, :649-657, :730-740),
//! `kobject_release/cleanup` (:709-727 non-delayed — CONFIG_DEBUG_KOBJECT_RELEASE
//! is set-off in the pinned defconfig (CONFIG_DEBUG_KOBJECT is not set
//! :5326) — :663-702), `__kobject_del/kobject_del` (:585-641),
//! `kobject_create` (:764-775) / `kobject_create_and_add` (:789-806), `kset_init/register/
//! unregister` (:812-818, :861-888, :890-900), `kset_create` (:962-1000) /
//! `kset_create_and_add` (:1005-1025), `kset_find_obj`
//! (:908-930), `kset_release` (:927-934) and `kobject_get_path` +
//! `get_kobj_path_length` + `fill_kobj_path` (:107-172), plus the
//! kobject_uevent_env legs (`state_remove_uevent_sent` at entry
//! :493-494, the kset walk :500-502, the no-kset `-EINVAL` :504-510,
//! `uevent_suppress` drop :516-521, environment/default keys and kset
//! callbacks :531-583, action switch :585-603, SEQNUM :605-609 and raw
//! broadcast :611-612).
//!
//! # Representation (recorded — docs/design/f8-kobject-base-notes.md §4)
//!
//! Upstream `struct kobject` is a 64-byte DWARF-pinned layout
//! (name/entry/parent/kset/ktype/sd/kref/state-bitfields). Nothing in
//! this era crosses a C boundary, so objects live in a fixed SLOT
//! TABLE (`Kid` handles) instead of free-standing pointers: slot ids
//! replace `kobject *`, the intrusive `entry` list_head is modelled
//! with `Kid` links (HEAD = the wrap-to-head sentinel ≙
//! INIT_LIST_HEAD self-link), and the name buffer is inline
//! (`NAME_MAX`, capacity overflow ≙ the `-ENOMEM` alloc-failure leg).
//! `kobj->sd` is CONSTANTLY absent: there is no kernfs yet — the
//! `create_dir`/`remove_dir` legs (sysfs_create_dir_ns, default_groups,
//! sysfs_get/put, sysfs_enable_ns) create no nodes. The lifecycle
//! STATE those legs drive (`state_in_sysfs`, the auto-cleanup branch,
//! the `(parent,name)` collision that upstream sees as the sysfs
//! `-EEXIST`) IS modelled faithfully — the collision check is the
//! recorded in-table substitute for the sysfs name collision.
//! `kobject_uevent` builds the pinned environment and raw
//! `action@devpath\0` payload. Its optional transport is the netlink
//! broadcast seam; with no registered transport/listener the upstream
//! empty-list silent drop is preserved, while sequence and state legs
//! remain at their exact upstream placement. The general userspace
//! socket runtime is a separate obligation. `dump_stack_lvl` companions of
//! the misuse `pr_err`s are out of model; the console rendering of
//! every misuse/error print lives with the CALLER (the init-crate
//! precedent): each leg raises a sticky `EV_*` event bit instead.
//! `kobject_rename` (no boot consumer pre-F.8b) and
//! `kobject_get_ownership`/namespace glue (sysfs-display-only) are
//! recorded deferrals.

#![no_std]

extern crate alloc;

use alloc::vec::Vec;

/// Slot handle (≙ `struct kobject *`).
pub type Kid = u32;
/// ≙ NULL.
pub const NIL: Kid = u32::MAX;
/// List-link sentinel ≙ "this link IS the head / self-linked"
/// (INIT_LIST_HEAD); list heads store it when empty.
pub const HEAD: Kid = u32::MAX - 1;

/// Kobject slot name capacity; overflow takes the `-ENOMEM` leg (recorded —
/// C's kvasprintf allocation failure analogue). Sysfs link names may instead
/// use the table's dynamic side storage.
pub const NAME_MAX: usize = 64;
/// `kobject_get_path` caller buffer capacity.
pub const PATH_BUF: usize = 256;
/// `UEVENT_NUM_ENVP` and `UEVENT_BUFFER_SIZE` from kobject.h.
pub const UEVENT_NUM_ENVP: usize = 64;
pub const UEVENT_BUFFER_SIZE: usize = 2048;
/// Storage for the raw `action@devpath\\0` plus environment payload.
/// The largest action and the bounded path fit with headroom.
pub const UEVENT_MESSAGE_SIZE: usize = UEVENT_BUFFER_SIZE + PATH_BUF + 16;

/// Kobject slot capacity (boot era: kernel_kobj + the driver-model
/// kobjects; recorded capacity).
const NSLOT: usize = 256;
/// Kset slot capacity (recorded capacity).
const NKSET: usize = 64;

// errno (asm-generic/errno.h): ENOENT 2, ENOMEM 12, EEXIST 17, EFAULT 14, EINVAL 22.
const ENOENT: i32 = -2;
const EFAULT: i32 = -14;
const ENOMEM: i32 = -12;
const EEXIST: i32 = -17;
const EINVAL: i32 = -22;
const ESRCH: i32 = -3;
const ENOBUFS: i32 = -105;

/// Sticky misuse/event bits — the caller renders the upstream prints
/// (init-crate precedent); the payload gates assert `events() == 0`.
pub const EV_INIT_REINIT: u32 = 1 << 0; // kobject_init on an initialized object (:345-349 pr_err)
pub const EV_ADD_UNINIT: u32 = 1 << 1; // kobject_add on an uninitialized object (:417-421 pr_err)
pub const EV_ADD_EMPTY_NAME: u32 = 1 << 2; // add_internal empty name (:219-223 WARN)
pub const EV_GET_UNINIT: u32 = 1 << 3; // kobject_get on an uninitialized object (:639-642 WARN)
pub const EV_PUT_UNINIT: u32 = 1 << 4; // kobject_put on an uninitialized object (:734-737 WARN)
pub const EV_REF_UNDERFLOW: u32 = 1 << 5; // kref_put on 0 (refcount_warn_saturate — no cleanup, kref.h)
pub const EV_ADD_DIR_ERROR: u32 = 1 << 6; // create_dir failure prints (:247-252 pr_err x2)
pub const EV_CREATE_ADD_FAIL: u32 = 1 << 7; // kobject_create_and_add pr_warn (:799-800)
pub const EV_KSET_NO_KTYPE: u32 = 1 << 8; // kset_register without ktype (:869-872 pr_err)
pub const EV_NO_RELEASE: u32 = 1 << 9; // cleanup with a release-less ktype (:672-675 pr_debug)
pub const EV_SET_NAME_NOMEM: u32 = 1 << 10; // kvasprintf_const failure (:273-276)
pub const EV_SET_NAME_TOOLONG: u32 = 1 << 11; // NAME_MAX capacity (recorded ≙ ENOMEM)
pub const EV_INIT_BAD_KOBJ: u32 = 1 << 12; // kobject_init on a dead slot (:336-338 "invalid kobject pointer!")

/// `enum kobject_action` (kobject_uevent.h) — the variants with legs
/// in the state machine.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum KobjAction {
    Add,
    Remove,
    Change,
    Move,
    Offline,
    Online,
    Bind,
    Unbind,
}

impl KobjAction {
    /// `kobject_actions[]` in lib/kobject_uevent.c.
    pub fn as_bytes(self) -> &'static [u8] {
        match self {
            KobjAction::Add => b"add",
            KobjAction::Remove => b"remove",
            KobjAction::Change => b"change",
            KobjAction::Move => b"move",
            KobjAction::Offline => b"offline",
            KobjAction::Online => b"online",
            KobjAction::Bind => b"bind",
            KobjAction::Unbind => b"unbind",
        }
    }
}

/// The fixed inline environment representation of `struct
/// kobj_uevent_env`. Offsets replace the C envp pointers; the buffer
/// retains the exact NUL-terminated variable representation used by
/// `add_uevent_var` and by the raw netlink payload.
#[derive(Clone, Copy)]
pub struct UeventEnv {
    offsets: [u16; UEVENT_NUM_ENVP],
    pub envp_idx: usize,
    buf: [u8; UEVENT_BUFFER_SIZE],
    pub buflen: usize,
}

impl UeventEnv {
    pub const fn new() -> Self {
        Self {
            offsets: [0; UEVENT_NUM_ENVP],
            envp_idx: 0,
            buf: [0; UEVENT_BUFFER_SIZE],
            buflen: 0,
        }
    }

    fn c_bytes(bytes: &[u8]) -> &[u8] {
        let len = bytes.iter().position(|&b| b == 0).unwrap_or(bytes.len());
        &bytes[..len]
    }

    /// `add_uevent_var`: append one C string and its terminating NUL.
    /// On overflow, retain vsnprintf's truncated bytes at the current
    /// buffer tail but do not publish an envp entry or advance buflen.
    pub fn add(&mut self, value: &[u8]) -> i32 {
        self.add_parts(&[value])
    }

    /// Append a formatted variable from its literal pieces. This is the
    /// no_std equivalent of the formatted `add_uevent_var` call sites.
    pub fn add_parts(&mut self, parts: &[&[u8]]) -> i32 {
        if self.envp_idx >= UEVENT_NUM_ENVP {
            return ENOMEM;
        }
        let mut value_len = 0usize;
        for part in parts {
            let Some(next) = value_len.checked_add(Self::c_bytes(part).len()) else {
                return ENOMEM;
            };
            value_len = next;
        }
        let remaining = UEVENT_BUFFER_SIZE - self.buflen;
        let writable = remaining.saturating_sub(1);
        let mut written = 0usize;
        for part in parts {
            let bytes = Self::c_bytes(part);
            let take = bytes.len().min(writable.saturating_sub(written));
            if take != 0 {
                let dst = self.buflen + written;
                self.buf[dst..dst + take].copy_from_slice(&bytes[..take]);
                written += take;
            }
            if written == writable {
                break;
            }
        }
        if remaining != 0 {
            self.buf[self.buflen + written] = 0;
        }
        if value_len >= remaining {
            return ENOMEM;
        }
        self.offsets[self.envp_idx] = self.buflen as u16;
        self.envp_idx += 1;
        self.buflen += value_len + 1;
        0
    }

    /// Return one variable without its terminating NUL.
    pub fn get(&self, index: usize) -> Option<&[u8]> {
        if index >= self.envp_idx {
            return None;
        }
        let start = self.offsets[index] as usize;
        let end = if index + 1 < self.envp_idx {
            self.offsets[index + 1] as usize - 1
        } else {
            self.buflen - 1
        };
        Some(&self.buf[start..end])
    }

    /// The exact environment bytes appended after `action@devpath\\0`.
    pub fn raw(&self) -> &[u8] {
        &self.buf[..self.buflen]
    }

    /// `zap_modalias_env`: remove every MODALIAS variable while
    /// preserving the order and bytes of all neighboring variables.
    pub fn zap_modalias(&mut self) {
        const PREFIX: &[u8] = b"MODALIAS=";
        let old_offsets = self.offsets;
        let mut new_offsets = [0u16; UEVENT_NUM_ENVP];
        let mut read = 0usize;
        let mut write = 0usize;
        let mut new_idx = 0usize;
        while read < self.envp_idx {
            let start = old_offsets[read] as usize;
            let end = if read + 1 < self.envp_idx {
                old_offsets[read + 1] as usize
            } else {
                self.buflen
            };
            let is_modalias =
                end - start >= PREFIX.len() && &self.buf[start..start + PREFIX.len()] == PREFIX;
            if !is_modalias {
                let len = end - start;
                self.buf.copy_within(start..end, write);
                new_offsets[new_idx] = write as u16;
                new_idx += 1;
                write += len;
            }
            read += 1;
        }
        self.offsets = new_offsets;
        self.envp_idx = new_idx;
        self.buflen = write;
    }
}

impl Default for UeventEnv {
    fn default() -> Self {
        Self::new()
    }
}

/// `kset_uevent_ops.name`: a static bus/class name or NULL.
pub type UeventNameFn = fn(&KobjectTable, Kid) -> Option<&'static [u8]>;
/// `kset_uevent_ops.uevent`: add subsystem/device-specific variables.
pub type UeventFn = fn(&KobjectTable, Kid, &mut UeventEnv) -> i32;
/// The netlink broadcast seam. The context is owned by the transport;
/// the message is the raw payload, without an nlmsghdr.
pub type UeventBroadcastFn = fn(*mut (), &[u8]) -> i32;

/// The ktype legs this era consumes: `release` (kobject.c `t->release`).
/// `sysfs_ops`/`default_groups`/`child_ns_type`/`namespace`/
/// `get_ownership` are sysfs-display legs — recorded absent (§4).
pub struct KobjType {
    pub name: &'static str,
    pub release: Option<ReleaseFn>,
}

/// ≙ `void (*release)(struct kobject *)`; the slot table is passed
/// explicitly (the slot-id representation of the container_of idiom).
pub type ReleaseFn = fn(&mut KobjectTable, Kid);

/// One kobject (≙ `struct kobject`; `sd` is constantly NULL — the
/// kernfs record).
#[derive(Clone, Copy)]
pub struct KobjSlot {
    pub used: bool,
    pub name: [u8; NAME_MAX],
    pub name_len: u8,
    /// `struct list_head entry` (the kset membership link).
    pub entry_next: Kid,
    pub entry_prev: Kid,
    pub parent: Kid,
    /// The kset this kobject belongs to (slot id), NIL = none.
    pub kset: Kid,
    pub ktype: Option<&'static KobjType>,
    pub refcount: u32,
    pub state_initialized: bool,
    pub state_in_sysfs: bool,
    pub state_add_uevent_sent: bool,
    pub state_remove_uevent_sent: bool,
    pub uevent_suppress: bool,
}

const ZERO_SLOT: KobjSlot = KobjSlot {
    used: false,
    name: [0; NAME_MAX],
    name_len: 0,
    entry_next: HEAD,
    entry_prev: HEAD,
    parent: NIL,
    kset: NIL,
    ktype: None,
    refcount: 0,
    state_initialized: false,
    state_in_sysfs: false,
    state_add_uevent_sent: false,
    state_remove_uevent_sent: false,
    uevent_suppress: false,
};

/// One kset (≙ `struct kset` {list, list_lock, kobj, uevent_ops};
/// the list_lock regions are boot-order single-CPU — recorded. The
/// filter, subsystem-name and environment callback legs are represented;
/// the transport is owned by the optional broadcast seam).
#[derive(Clone, Copy)]
pub struct KsetRec {
    pub used: bool,
    /// ≙ `k->kobj` (its own kobject slot).
    pub kobj: Kid,
    /// ≙ `k->list` head.
    pub list_next: Kid,
    pub list_prev: Kid,
    /// ≙ `uevent_ops->filter` (returns false => event dropped,
    /// kobject_uevent.c:522-529).
    pub filter: Option<fn(&KobjectTable, Kid) -> bool>,
    /// ≙ `uevent_ops->name` (SUBSYSTEM selection).
    pub name: Option<UeventNameFn>,
    /// ≙ `uevent_ops->uevent` (device/bus/class environment legs).
    pub uevent: Option<UeventFn>,
}

const ZERO_KSET: KsetRec = KsetRec {
    used: false,
    kobj: NIL,
    list_next: HEAD,
    list_prev: HEAD,
    filter: None,
    name: None,
    uevent: None,
};

/// The kobject universe for this boot era (one instance owned by the
/// consumer — the payload holds it as a static; host tests own
/// locals).
/// One `sysfs_create_link()` entry: a symlink named `name`
/// in `from`'s directory pointing at `to`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LinkRec {
    pub from: Kid,
    pub to: Kid,
    pub name: [u8; NAME_MAX],
    pub name_len: u8,
    /// Zero for an inline name; otherwise one plus the dynamic-name slot.
    pub name_id: u16,
}

impl LinkRec {
    pub const ZERO: LinkRec = LinkRec {
        from: NIL,
        to: NIL,
        name: [0; NAME_MAX],
        name_len: 0,
        name_id: 0,
    };
    /// Inline name bytes. Dynamic records must be observed through `LinkView`.
    pub fn name_bytes(&self) -> &[u8] {
        assert_eq!(self.name_id, 0, "dynamic link name requires table view");
        &self.name[..self.name_len as usize]
    }
}

/// A link record together with the table that owns any dynamic name storage.
/// Deref preserves the existing `from`/`to` record-field access, while
/// `name_bytes` works for both inline and dynamically allocated names.
#[derive(Clone, Copy)]
pub struct LinkView<'a> {
    table: &'a KobjectTable,
    rec: &'a LinkRec,
}

impl<'a> LinkView<'a> {
    pub fn name_bytes(&self) -> &'a [u8] {
        self.table.link_name_bytes(self.rec)
    }
}

impl<'a> core::ops::Deref for LinkView<'a> {
    type Target = LinkRec;

    fn deref(&self) -> &Self::Target {
        self.rec
    }
}

/// C string view of a link name, stopping at the first NUL like the pinned
/// `const char *` API. Comparisons and dynamic storage use the resulting
/// complete C-string identity rather than truncating it to `NAME_MAX`.
fn link_name(name: &[u8]) -> &[u8] {
    match name.iter().position(|&c| c == 0) {
        Some(end) => &name[..end],
        None => name,
    }
}

pub const NLINK: usize = 64;

pub struct KobjectTable {
    pub slots: [KobjSlot; NSLOT],
    pub ksets: [KsetRec; NKSET],
    /// `sysfs_create_link` entries (the directory symlink
    /// layer; `kobject_add`'s file model has no link
    /// analogue upstream either — links live in the
    /// parent's dentry).
    pub links: [LinkRec; NLINK],
    pub nlinks: usize,
    /// Dynamic link names, indexed by `LinkRec::name_id - 1`. Empty slots are
    /// reusable holes; inline names do not consume an entry here.
    link_names: Vec<Option<Vec<u8>>>,
    events: u32,
    /// `atomic64_t uevent_seqnum`; incremented only after a complete
    /// environment has been built, just before the broadcast attempt.
    uevent_seqnum: u64,
    /// Optional transport for `kobject_uevent_net_broadcast`. A missing
    /// transport is the upstream empty uevent_sock_list case: the
    /// environment and sequence number still advance, but there is no
    /// listener to receive a message and the result is success.
    uevent_broadcast_context: *mut (),
    uevent_broadcast: Option<UeventBroadcastFn>,
    /// Opaque OWNER context for ktype release fns whose owner object
    /// lives outside this table (the drivers/base DeviceModel; the
    /// upstream analogue is `container_of` from the kobject to the
    /// embedding struct). SAFETY INVARIANT (reviewed per AGENTS
    /// unsafe rules): while any kobject with such a ktype is alive,
    /// `owner` points to the live object that OWNS the release
    /// contract for every table object (set once before those ktypes
    /// are first used; the default null is never dereferenced by the
    /// kobject crate itself — only by owner-crate releases, which
    /// halt loudly on a violation rather than mis-free).
    pub owner: *mut (),
}

impl KobjectTable {
    pub const NEW: KobjectTable = KobjectTable {
        slots: [ZERO_SLOT; NSLOT],
        ksets: [ZERO_KSET; NKSET],
        links: [LinkRec::ZERO; NLINK],
        nlinks: 0,
        link_names: Vec::new(),
        events: 0,
        uevent_seqnum: 0,
        uevent_broadcast_context: core::ptr::null_mut(),
        uevent_broadcast: None,
        owner: core::ptr::null_mut(),
    };

    /// The sticky event bits (misuse legs reached since construction).
    pub fn events(&self) -> u32 {
        self.events
    }
    pub fn take_events(&mut self) -> u32 {
        let e = self.events;
        self.events = 0;
        e
    }
    fn evt(&mut self, bit: u32) {
        self.events |= bit;
    }

    /// The current `uevent_seqnum` value (the next successful event
    /// increments it before formatting `SEQNUM`).
    pub fn uevent_seqnum(&self) -> u64 {
        self.uevent_seqnum
    }

    /// Append the sequence number used by `uevent_net_broadcast` to the
    /// remaining skb including its netlink header.  The transport is deliberately
    /// separate: the netlink input path owns delivery to group 1.
    ///
    /// As in the pinned function, the sequence number is incremented before
    /// the size and copy checks.  A failure therefore does not roll it back,
    /// and no bytes are published to the caller on that failure path.
    pub fn append_uevent_seqnum(&mut self, data: &[u8], out: &mut [u8]) -> Result<usize, i32> {
        self.append_uevent_seqnum_from(data.len(), out, |dst| {
            dst.copy_from_slice(data);
        })
    }

    /// Append a sequence number to an already imported skb extent.
    ///
    /// The closure performs the kernel-side copy only after the same sequence
    /// increment, length and capacity checks as `append_uevent_seqnum`.  A
    /// scattered syscall importer pre-copies any extent that can fit, so a
    /// user fault is returned before this operation changes the sequence.
    /// Extents too large for the uevent buffer return `EINVAL` without calling
    /// the closure, just as the pinned broadcast returns before its copy.
    pub fn append_uevent_seqnum_from<F>(
        &mut self,
        data_len: usize,
        out: &mut [u8],
        copy: F,
    ) -> Result<usize, i32>
    where
        F: FnOnce(&mut [u8]),
    {
        self.uevent_seqnum = self.uevent_seqnum.wrapping_add(1);
        let mut digits = [0u8; 20];
        let mut first = digits.len();
        let mut value = self.uevent_seqnum;
        loop {
            first -= 1;
            digits[first] = b'0' + (value % 10) as u8;
            value /= 10;
            if value == 0 {
                break;
            }
        }
        let suffix_len = 7 + (digits.len() - first) + 1; // "SEQNUM=" + digits + NUL
        let total = data_len.checked_add(suffix_len).ok_or(ENOMEM)?;
        if total > UEVENT_BUFFER_SIZE {
            return Err(EINVAL);
        }
        if out.len() < total {
            return Err(ENOMEM);
        }
        copy(&mut out[..data_len]);
        out[data_len..data_len + 7].copy_from_slice(b"SEQNUM=");
        out[data_len + 7..data_len + 7 + digits.len() - first].copy_from_slice(&digits[first..]);
        out[total - 1] = 0;
        Ok(total)
    }

    /// Install the transport used by subsequent uevent broadcasts.
    ///
    /// # Safety
    /// `context` must remain alive and exclusively borrowed by the
    /// transport for as long as this callback is installed. The callback
    /// must not reenter this table; the message borrow ends on return.
    pub unsafe fn set_uevent_broadcast<T>(&mut self, context: &mut T, f: UeventBroadcastFn) {
        self.uevent_broadcast_context = core::ptr::from_mut(context).cast::<()>();
        self.uevent_broadcast = Some(f);
    }

    pub fn clear_uevent_broadcast(&mut self) {
        self.uevent_broadcast = None;
        self.uevent_broadcast_context = core::ptr::null_mut();
    }

    /// A live slot, if any.
    pub fn slot(&self, kid: Kid) -> Option<&KobjSlot> {
        self.slots.get(kid as usize).filter(|s| s.used)
    }
    /// A live kset, if any.
    pub fn krec(&self, ksid: Kid) -> Option<&KsetRec> {
        self.ksets.get(ksid as usize).filter(|k| k.used)
    }
    /// ≙ `kobject_name()`.
    pub fn name(&self, kid: Kid) -> &[u8] {
        match self.slot(kid) {
            Some(s) => &s.name[..s.name_len as usize],
            None => b"",
        }
    }
    pub fn refcount(&self, kid: Kid) -> u32 {
        self.slot(kid).map_or(0, |s| s.refcount)
    }

    fn evt_str_eq(a: &[u8], b: &[u8]) -> bool {
        let al = a.iter().position(|&c| c == 0).unwrap_or(a.len());
        let bl = b.iter().position(|&c| c == 0).unwrap_or(b.len());
        al == bl && a[..al] == b[..bl]
    }

    fn alloc_slot(&mut self) -> Kid {
        for (i, s) in self.slots.iter_mut().enumerate() {
            if !s.used {
                *s = ZERO_SLOT;
                s.used = true;
                return i as Kid;
            }
        }
        NIL
    }
    /// ≙ `kfree(kobj)` from a ktype release (the dynamic-kobject leg
    /// `dynamic_kobj_release` :775-779, and every user release).
    pub fn free_slot(&mut self, kid: Kid) {
        if let Some(s) = self.slots.get_mut(kid as usize) {
            if s.used {
                *s = ZERO_SLOT;
            }
        }
    }
    fn alloc_kset(&mut self) -> Kid {
        for (i, k) in self.ksets.iter_mut().enumerate() {
            if !k.used {
                *k = ZERO_KSET;
                k.used = true;
                return i as Kid;
            }
        }
        NIL
    }
    fn free_kset(&mut self, ksid: Kid) {
        if let Some(k) = self.ksets.get_mut(ksid as usize) {
            *k = ZERO_KSET;
        }
    }

    /// ≙ the `kfree(kset)` legs owned by CUSTOM ktype releases
    /// (bus_release/class_release free the `struct subsys_private`
    /// that embeds the kset — the drivers-base bridges need this;
    /// `kset_release` covers the plain kset_ktype case internally).
    pub fn free_kset_rec(&mut self, ksid: Kid) {
        self.free_kset(ksid);
    }

    // ------------------------------------------------------------------
    // kobject core
    // ------------------------------------------------------------------

    /// ≙ `kobject_init()` (:333-358). The NULL-ktype leg is
    /// type-enforced; the dead-slot slot-NULL leg takes the
    /// "invalid kobject pointer!" event.
    pub fn kobject_init(&mut self, kid: Kid, ktype: &'static KobjType) {
        let live = matches!(self.slots.get(kid as usize), Some(s) if s.used);
        if !live {
            self.evt(EV_INIT_BAD_KOBJ); // :336-338 + pr_err
            return;
        }
        if self.slots[kid as usize].state_initialized {
            self.evt(EV_INIT_REINIT); // :345-349 pr_err (+dump_stack, out of model)
        }
        // kobject_init_internal (:197-208)
        let s = &mut self.slots[kid as usize];
        s.refcount = 1; // kref_init
        s.entry_next = HEAD; // INIT_LIST_HEAD(&kobj->entry)
        s.entry_prev = HEAD;
        s.state_in_sysfs = false;
        s.state_add_uevent_sent = false;
        s.state_remove_uevent_sent = false;
        s.state_initialized = true;
        s.ktype = Some(ktype);
    }

    /// ≙ `kobject_init_and_add()` (:448-462): init + set name +
    /// parent + add_internal.
    pub fn kobject_init_and_add(
        &mut self,
        kid: Kid,
        ktype: &'static KobjType,
        parent: Kid,
        name: &[u8],
    ) -> i32 {
        self.kobject_init(kid, ktype);
        self.kobject_add(kid, parent, Some(name))
    }

    /// ≙ `kobject_set_name_vargs()` (:264-300). `fmt: None` models
    /// `fmt == NULL` (the keep-the-old-name leg :270-271; without an
    /// existing name it is kvasprintf_const's failure path).
    pub fn kobject_set_name(&mut self, kid: Kid, fmt: Option<&[u8]>) -> i32 {
        let live = matches!(self.slots.get(kid as usize), Some(s) if s.used);
        if !live {
            return EINVAL;
        }
        if self.slots[kid as usize].name_len > 0 && fmt.is_none() {
            return 0; // :270-271 "kobj->name && !fmt"
        }
        let src = match fmt {
            Some(n) => n,
            None => {
                self.evt(EV_SET_NAME_NOMEM); // kvasprintf_const(NULL) failure
                return ENOMEM;
            }
        };
        let src = {
            // C strings: strlen stops at the first NUL.
            let l = src.iter().position(|&c| c == 0).unwrap_or(src.len());
            &src[..l]
        };
        if src.len() > NAME_MAX {
            self.evt(EV_SET_NAME_TOOLONG); // recorded capacity ≙ -ENOMEM
            return ENOMEM;
        }
        let s = &mut self.slots[kid as usize];
        // The strchr(s, '/') leg (:281-292): C re-dups the string when
        // it may alias .rodata and strreplaces '/' with '!'; the
        // inline-buffer copy below always owns its bytes, so the
        // replacement applies to the copy — the SAME final name.
        for (d, &c) in s.name.iter_mut().zip(src.iter()) {
            *d = if c == b'/' { b'!' } else { c };
        }
        s.name_len = src.len() as u8;
        // kfree_const(kobj->name) is subsumed by the overwrite.
        0
    }

    /// ≙ `kobject_add()` (:410-434) + `kobject_add_varg()` (:360-372).
    pub fn kobject_add(&mut self, kid: Kid, parent: Kid, name: Option<&[u8]>) -> i32 {
        if self.slot(kid).is_none() {
            return EINVAL; // the !kobj leg (:414-415)
        }
        if !self.slots[kid as usize].state_initialized {
            self.evt(EV_ADD_UNINIT); // :417-421 pr_err (+dump_stack)
            return EINVAL;
        }
        let retval = self.kobject_set_name(kid, name);
        if retval != 0 {
            // kobject_add_varg's pr_err("can not set name properly!")
            // — the event was already raised by set_name.
            return retval;
        }
        self.slots[kid as usize].parent = parent; // :370 kobj->parent = parent
        self.kobject_add_internal(kid)
    }

    /// ≙ `kobject_add_internal()` (:210-253).
    pub fn kobject_add_internal(&mut self, kid: Kid) -> i32 {
        if self.slot(kid).is_none() {
            return ENOENT; // the !kobj leg (:215-216)
        }
        if self.slots[kid as usize].name_len == 0 {
            self.evt(EV_ADD_EMPTY_NAME); // :219-223 WARN, empty name
            return EINVAL;
        }

        let parent = self.kobject_get(self.slots[kid as usize].parent); // :224

        if self.slots[kid as usize].kset != NIL {
            // :226-232 join kset if set, use it as parent if we do
            // not already have one.
            let ks = self.slots[kid as usize].kset;
            let parent = if parent == NIL {
                let kk = self.ksets[ks as usize].kobj;
                self.kobject_get(kk)
            } else {
                parent
            };
            self.kobj_kset_join(kid);
            self.slots[kid as usize].parent = parent;
        }

        let error = self.create_dir(kid);
        if error != 0 {
            self.kobj_kset_leave(kid); // :241-244 rollback
            let p = self.slots[kid as usize].parent;
            self.kobject_put(p);
            self.slots[kid as usize].parent = NIL;
            self.evt(EV_ADD_DIR_ERROR); // the :247-252 noisy pr_errs
        } else {
            self.slots[kid as usize].state_in_sysfs = true; // :253
        }
        error
    }

    /// ≙ `create_dir()` (:67-105) MINUS the kernfs node legs (recorded
    /// §4): the only failure upstream can observe here in this boot
    /// is the sysfs name collision (`sysfs_create_dir_ns` ->
    /// `-EEXIST`); the in-table `(parent, name)` uniqueness check is
    /// the recorded substitute.
    fn create_dir(&self, kid: Kid) -> i32 {
        let me = &self.slots[kid as usize];
        for (i, s) in self.slots.iter().enumerate() {
            if i != kid as usize
                && s.used
                && s.state_in_sysfs
                && s.parent == me.parent
                && Self::evt_str_eq(
                    &s.name[..s.name_len as usize],
                    &me.name[..me.name_len as usize],
                )
            {
                return EEXIST;
            }
        }
        0
    }

    /// ≙ `kobj_kset_join()` (:174-184): kset_get + list_add_tail.
    fn kobj_kset_join(&mut self, kid: Kid) {
        let ks = self.slots[kid as usize].kset;
        if ks == NIL {
            return;
        }
        let kk = self.ksets[ks as usize].kobj;
        self.kobject_get(kk); // kset_get (kset.h: kobject_get(&k->kobj))
                              // list_add_tail(&kobj->entry, &k->list)
        let tail = self.ksets[ks as usize].list_prev;
        self.slots[kid as usize].entry_prev = tail;
        self.slots[kid as usize].entry_next = HEAD;
        self.ksets[ks as usize].list_prev = kid;
        if tail == HEAD {
            self.ksets[ks as usize].list_next = kid;
        } else {
            self.slots[tail as usize].entry_next = kid;
        }
    }

    /// ≙ `kobj_kset_leave()` (:186-195): list_del_init + kset_put.
    fn kobj_kset_leave(&mut self, kid: Kid) {
        let ks = self.slots[kid as usize].kset;
        if ks == NIL {
            return;
        }
        // list_del_init(&kobj->entry)
        let p = self.slots[kid as usize].entry_prev;
        let n = self.slots[kid as usize].entry_next;
        if p == HEAD && n == HEAD {
            self.ksets[ks as usize].list_next = HEAD;
            self.ksets[ks as usize].list_prev = HEAD;
        } else {
            if p == HEAD {
                self.ksets[ks as usize].list_next = n;
            } else {
                self.slots[p as usize].entry_next = n;
            }
            if n == HEAD {
                self.ksets[ks as usize].list_prev = p;
            } else {
                self.slots[n as usize].entry_prev = p;
            }
        }
        self.slots[kid as usize].entry_next = HEAD;
        self.slots[kid as usize].entry_prev = HEAD;
        let kk = self.ksets[ks as usize].kobj;
        self.kobject_put(kk); // kset_put
    }

    /// ≙ `kobject_get()` (:636-647).
    pub fn kobject_get(&mut self, kid: Kid) -> Kid {
        if kid == NIL {
            return NIL;
        }
        if self.slot(kid).is_none() {
            return NIL; // defensive: the slot model has no dangling pointers
        }
        if !self.slots[kid as usize].state_initialized {
            self.evt(EV_GET_UNINIT); // :639-642 WARN
        }
        self.slots[kid as usize].refcount += 1; // kref_get
        kid
    }

    /// ≙ `kobject_get_unless_zero()` (:649-657): zero-refcount
    /// objects are NOT resurrected.
    pub fn kobject_get_unless_zero(&mut self, kid: Kid) -> Kid {
        if kid == NIL || self.slot(kid).is_none() {
            return NIL;
        }
        if self.slots[kid as usize].refcount == 0 {
            return NIL; // kref_get_unless_zero failed
        }
        self.slots[kid as usize].refcount += 1;
        kid
    }

    /// ≙ `kobject_put()` (:730-740) -> `kref_put(&kobj->kref,
    /// kobject_release)` -> `kobject_cleanup` (non-delayed: the
    /// CONFIG_DEBUG_KOBJECT_RELEASE branch is compiled out in the
    /// pinned build).
    pub fn kobject_put(&mut self, kid: Kid) {
        if kid == NIL || self.slot(kid).is_none() {
            return;
        }
        if !self.slots[kid as usize].state_initialized {
            self.evt(EV_PUT_UNINIT); // :734-737 WARN
        }
        if self.slots[kid as usize].refcount == 0 {
            self.evt(EV_REF_UNDERFLOW); // refcount_warn_saturate: no decrement, no release
            return;
        }
        self.slots[kid as usize].refcount -= 1;
        if self.slots[kid as usize].refcount == 0 {
            self.kobject_cleanup(kid);
        }
    }

    /// ≙ `kobject_cleanup()` (:663-702).
    fn kobject_cleanup(&mut self, kid: Kid) {
        let mut parent = self.slots[kid as usize].parent; // :665
        let ktype = self.slots[kid as usize].ktype; // :666
        let had_name = self.slots[kid as usize].name_len > 0; // :667 (C saves the pointer)

        if let Some(t) = ktype {
            if t.release.is_none() {
                // :672-675 pr_debug "does not have a release() function"
                self.evt(EV_NO_RELEASE);
            }
        }

        // :677-687 remove from sysfs if the caller did not do it
        if self.slots[kid as usize].state_in_sysfs {
            self.kobject_del_inner(kid);
        } else {
            // "avoid dropping the parent reference unnecessarily"
            parent = NIL;
        }

        // :689-694 calling ktype release
        if let Some(t) = ktype {
            if let Some(rel) = t.release {
                rel(self, kid); // may free the slot (dynamic/kset releases)
            }
        }

        // :696-700 free name if we allocated it (kfree_const); a slot
        // freed by the release already dropped the name with it.
        if let Some(s) = self.slots.get_mut(kid as usize) {
            if s.used && had_name {
                s.name = [0; NAME_MAX];
                s.name_len = 0;
            }
        }

        self.kobject_put(parent); // :701
    }

    /// ≙ `__kobject_del()` (:585-614).
    fn kobject_del_inner(&mut self, kid: Kid) {
        // :592-595 sysfs_remove_groups(ktype->default_groups) —
        // recorded absent (no default groups exist without kernfs).
        // :597-602 send "remove" if the caller did not do it but sent
        // "add"
        if self.slots[kid as usize].state_add_uevent_sent
            && !self.slots[kid as usize].state_remove_uevent_sent
        {
            let _ = self.kobject_uevent(kid, KobjAction::Remove);
        }
        // :604-605 sysfs_remove_dir + sysfs_put(sd) — recorded absent
        // (sd is constantly NULL).
        self.slots[kid as usize].state_in_sysfs = false; // :606
        self.kobj_kset_leave(kid); // :607
        self.slots[kid as usize].parent = NIL; // :608
    }

    /// Return a link name through the table that owns its storage. Inline
    /// records use their existing array; dynamic records use the side table.
    pub fn link_name_bytes<'a>(&'a self, rec: &'a LinkRec) -> &'a [u8] {
        if rec.name_id == 0 {
            return rec.name_bytes();
        }
        self.link_names
            .get(rec.name_id as usize - 1)
            .and_then(Option::as_deref)
            .expect("dynamic link name slot missing")
    }

    /// Allocate one dynamic link name without publishing a partial record.
    fn store_link_name(&mut self, name: &[u8]) -> Result<u16, i32> {
        let mut owned = Vec::new();
        owned.try_reserve_exact(name.len()).map_err(|_| ENOMEM)?;
        owned.extend_from_slice(name);
        let slot = match self.link_names.iter().position(Option::is_none) {
            Some(slot) => slot,
            None => {
                self.link_names.try_reserve(1).map_err(|_| ENOMEM)?;
                self.link_names.push(None);
                self.link_names.len() - 1
            }
        };
        let id = u16::try_from(slot + 1).map_err(|_| ENOMEM)?;
        self.link_names[slot] = Some(owned);
        Ok(id)
    }

    /// ≙ `kobject_del()` (:619-630).
    /// `sysfs_create_link()` (fs/sysfs/link.c): a symlink
    /// named `name` in `from`'s directory pointing at
    /// `to`. `-EEXIST` on a duplicate (from, name) pair,
    /// `-ENOMEM` at capacity.
    pub fn sysfs_create_link(&mut self, from: Kid, to: Kid, name: &[u8]) -> i32 {
        let name = link_name(name);
        // `sysfs_do_create_link` resolves the parent before the target.  NIL
        // denotes the sysfs root; every other parent and the target need a
        // live sysfs directory in the model's state_in_sysfs substitute.
        if from != NIL && !self.slot(from).is_some_and(|slot| slot.state_in_sysfs) {
            return EFAULT;
        }
        if !self.slot(to).is_some_and(|slot| slot.state_in_sysfs) {
            return ENOENT;
        }
        if self.links_of(from).any(|l| l.name_bytes() == name) {
            return -17; // -EEXIST
        }
        if self.nlinks >= NLINK {
            return -12; // -ENOMEM
        }
        let mut rec = LinkRec::ZERO;
        rec.from = from;
        rec.to = to;
        if name.len() > NAME_MAX {
            match self.store_link_name(name) {
                Ok(id) => rec.name_id = id,
                Err(error) => return error,
            }
        } else {
            let n = name.len();
            rec.name[..n].copy_from_slice(&name[..n]);
            rec.name_len = n as u8;
        }
        self.links[self.nlinks] = rec;
        self.nlinks += 1;
        0
    }

    /// `sysfs_create_link_nowarn()` (fs/sysfs/link.c): like
    /// `sysfs_create_link` but `-EEXIST` is tolerated.
    pub fn sysfs_create_link_nowarn(&mut self, from: Kid, to: Kid, name: &[u8]) -> i32 {
        let ret = self.sysfs_create_link(from, to, name);
        if ret == -17 {
            0
        } else {
            ret
        }
    }

    /// `sysfs_remove_link()` (fs/sysfs/link.c).
    pub fn sysfs_remove_link(&mut self, from: Kid, name: &[u8]) {
        let name = link_name(name);
        if let Some(i) = self.links[..self.nlinks]
            .iter()
            .position(|l| l.from == from && self.link_name_bytes(l) == name)
        {
            let name_id = self.links[i].name_id;
            self.links[..self.nlinks].copy_within(i + 1..self.nlinks, i);
            self.nlinks -= 1;
            self.links[self.nlinks] = LinkRec::ZERO;
            if name_id != 0 {
                let slot = name_id as usize - 1;
                assert!(
                    self.link_names[slot].is_some(),
                    "dynamic link name slot missing"
                );
                self.link_names[slot] = None;
            }
        }
    }

    /// The links whose `from` is `kid`, with table-backed name observation.
    pub fn links_of(&self, kid: Kid) -> impl Iterator<Item = LinkView<'_>> {
        self.links[..self.nlinks]
            .iter()
            .filter(move |l| l.from == kid)
            .map(|rec| LinkView { table: self, rec })
    }

    pub fn kobject_del(&mut self, kid: Kid) {
        if self.slot(kid).is_none() {
            return; // :624-625 the !kobj leg
        }
        let parent = self.slots[kid as usize].parent;
        self.kobject_del_inner(kid);
        self.kobject_put(parent); // :629
    }

    /// ≙ `kobject_create()` (:764-775): a zeroed slot + kobject_init
    /// with `dynamic_kobj_ktype` (its release ≙ the `kfree(kobj)` at
    /// :742-746 -> `free_slot`).
    /// Allocate a RAW slot for the object cores whose structs embed
    /// the kobject (device_initialize's `kobject_init(&dev->kobj,
    /// &device_ktype)`; bus/class/driver private kobjects): the
    /// caller owns the slot from here; kobject_init is the caller's
    /// own step.
    pub fn alloc_kobject(&mut self) -> Kid {
        self.alloc_slot()
    }

    pub fn kobject_create(&mut self) -> Kid {
        let kid = self.alloc_slot();
        if kid == NIL {
            return NIL; // kzalloc_obj failure
        }
        self.kobject_init(kid, &DYNAMIC_KOBJ_KTYPE);
        kid
    }

    /// ≙ `kobject_create_and_add()` (:789-806).
    pub fn kobject_create_and_add(&mut self, name: &[u8], parent: Kid) -> Kid {
        let kid = self.kobject_create();
        if kid == NIL {
            return NIL;
        }
        let retval = self.kobject_add(kid, parent, Some(name));
        if retval != 0 {
            self.evt(EV_CREATE_ADD_FAIL); // :800 pr_warn "%s: kobject_add error: %d"
            self.kobject_put(kid); // frees the dynamic slot via the ktype release
            return NIL;
        }
        kid
    }

    // ------------------------------------------------------------------
    // ksets
    // ------------------------------------------------------------------

    /// ≙ `kset_init()` (:812-818): kobject_init_internal on `k->kobj`,
    /// INIT_LIST_HEAD(k->list) and spin_lock_init (boot-order no-op,
    /// recorded).
    pub fn kset_init(&mut self, ksid: Kid) {
        if self.krec(ksid).is_none() {
            return;
        }
        let kobj = self.ksets[ksid as usize].kobj;
        let s = match self.slots.get_mut(kobj as usize) {
            Some(s) if s.used => s,
            _ => return,
        };
        s.refcount = 1;
        s.entry_next = HEAD;
        s.entry_prev = HEAD;
        s.state_in_sysfs = false;
        s.state_add_uevent_sent = false;
        s.state_remove_uevent_sent = false;
        s.state_initialized = true;
        self.ksets[ksid as usize].list_next = HEAD;
        self.ksets[ksid as usize].list_prev = HEAD;
    }

    /// Allocate a BARE kset record with NO kobject (≙ the
    /// `kset_init()`-only `cp->glue_dirs` member of
    /// `struct subsys_private`, class.c:207 — a list head + lock that
    /// class-directory kobjects join via `kobj->kset`, never itself
    /// registered). `kobject_get`/`kobject_put` of its NIL kobj are
    /// no-ops (the recorded micro-deviation of the F.8b design note:
    /// upstream glue-dir joins take no kset reference because the
    /// glue_dirs "kset" has no kobject to hold one).
    pub fn kset_alloc_bare(&mut self) -> Kid {
        let ksid = self.alloc_kset();
        if ksid != NIL {
            self.ksets[ksid as usize].kobj = NIL;
            self.ksets[ksid as usize].list_next = HEAD;
            self.ksets[ksid as usize].list_prev = HEAD;
        }
        ksid
    }

    /// ≙ `kset_create()` (:962-1000): kzalloc kset + kobject_set_name
    /// (on failure kfree the kset) + kobj.parent + ktype = kset_ktype
    /// + kobj.kset = NULL ("belong to no kset itself", :984-988).
    pub fn kset_create(&mut self, name: &[u8], parent_kobj: Kid) -> Kid {
        self.kset_create_with(name, parent_kobj, Some(&KSET_KTYPE), NIL)
    }

    /// ≙ the MANUAL subsys shape (bus_register bus.c:969-978 /
    /// class_register class.c:212-215): the kset's kobject gets a
    /// CUSTOM ktype and KSET MEMBERSHIP (bus_kset/class_kset) before
    /// kset_register, instead of kset_create's fixed kset_ktype with
    /// no kset. `parent_kset` = the kset slot this kset's kobject
    /// joins (the kobj_kset_join membership + kset_get ref land in
    /// kset_register's add_internal leg).
    pub fn kset_create_with(
        &mut self,
        name: &[u8],
        parent_kobj: Kid,
        ktype: Option<&'static KobjType>,
        parent_kset: Kid,
    ) -> Kid {
        let ksid = self.alloc_kset();
        if ksid == NIL {
            return NIL;
        }
        let kid = self.alloc_slot();
        if kid == NIL {
            self.free_kset(ksid);
            return NIL;
        }
        self.ksets[ksid as usize].kobj = kid;
        let retval = self.kobject_set_name(kid, Some(name));
        if retval != 0 {
            self.free_slot(kid); // kfree(kset) covers both (C composes them)
            self.free_kset(ksid);
            return NIL;
        }
        self.slots[kid as usize].parent = parent_kobj;
        self.slots[kid as usize].ktype = ktype;
        self.slots[kid as usize].kset = parent_kset;
        ksid
    }

    /// ≙ `kset_register()` (:861-888). The kset's own KOBJ_ADD uevent
    /// runs at :882 (its result is discarded upstream — a kset's
    /// kobject belongs to no kset, so the real function returns
    /// -EINVAL there unless an ancestor chain reaches one).
    pub fn kset_register(&mut self, ksid: Kid) -> i32 {
        if self.krec(ksid).is_none() {
            return EINVAL; // the !k leg (:865-867)
        }
        let kobj = self.ksets[ksid as usize].kobj;
        let has_ktype = self.slot(kobj).is_some_and(|s| s.ktype.is_some());
        if !has_ktype {
            self.evt(EV_KSET_NO_KTYPE); // :869-872 pr_err "must have a ktype"
            return EINVAL;
        }
        self.kset_init(ksid);
        let err = self.kobject_add_internal(kobj);
        if err != 0 {
            // :877-881 kfree_const(name) + name = NULL
            let s = &mut self.slots[kobj as usize];
            s.name = [0; NAME_MAX];
            s.name_len = 0;
            return err;
        }
        let _ = self.kobject_uevent(kobj, KobjAction::Add);
        0
    }

    /// ≙ `kset_create_and_add()` (:1005-1025).
    pub fn kset_create_and_add(&mut self, name: &[u8], parent_kobj: Kid) -> Kid {
        let ksid = self.kset_create(name, parent_kobj);
        if ksid == NIL {
            return NIL;
        }
        let error = self.kset_register(ksid);
        if error != 0 {
            return NIL; // upstream returns NULL (the kobject_put contract of the caller era)
        }
        ksid
    }

    /// ≙ `kset_unregister()` (:890-900).
    pub fn kset_unregister(&mut self, ksid: Kid) {
        if self.krec(ksid).is_none() {
            return; // the !k leg
        }
        let kobj = self.ksets[ksid as usize].kobj;
        self.kobject_del(kobj);
        self.kobject_put(kobj);
    }

    /// ≙ `kset_find_obj()` (:908-930): list walk (insertion order),
    /// name match -> `kobject_get_unless_zero`.
    pub fn kset_find_obj(&mut self, ksid: Kid, name: &[u8]) -> Kid {
        if self.krec(ksid).is_none() {
            return NIL;
        }
        let mut cur = self.ksets[ksid as usize].list_next;
        while cur != HEAD {
            let next = self.slots[cur as usize].entry_next;
            if self.slots[cur as usize].name_len > 0
                && Self::evt_str_eq(
                    &self.slots[cur as usize].name[..self.slots[cur as usize].name_len as usize],
                    name,
                )
            {
                return self.kobject_get_unless_zero(cur);
            }
            cur = next;
        }
        NIL
    }

    /// ≙ `kset_release()` (:927-934): the kset's ktype release —
    /// `kfree(kset)` (the kobject slot is part of "the kset").
    pub fn kset_release(table: &mut KobjectTable, kid: Kid) {
        let mut ksid = NIL;
        for (i, k) in table.ksets.iter().enumerate() {
            if k.used && k.kobj == kid {
                ksid = i as Kid;
                break;
            }
        }
        table.free_slot(kid);
        if ksid != NIL {
            table.free_kset(ksid);
        }
    }

    // ------------------------------------------------------------------
    // paths + uevent state legs
    // ------------------------------------------------------------------

    /// ≙ `get_kobj_path_length()` (:107-122): 1 (the NUL) + 1 per
    /// level; 0 when any ancestor has no name.
    fn get_kobj_path_length(&self, kid: Kid) -> usize {
        let mut length = 1;
        let mut cur = kid;
        loop {
            let s = match self.slot(cur) {
                Some(s) => s,
                None => return 0,
            };
            if s.name_len == 0 {
                return 0; // kobject_name == NULL
            }
            length += s.name_len as usize + 1;
            if s.parent == NIL {
                break;
            }
            cur = s.parent;
        }
        length
    }

    /// ≙ `fill_kobj_path()` (:124-146) into a zeroed `buf[..length]`;
    /// returns 0 / -EINVAL exactly like C.
    fn fill_kobj_path(&self, kid: Kid, path: &mut [u8], length: usize) -> i32 {
        let mut length = length as i32 - 1; // skip the NUL
        let mut cur = kid;
        loop {
            let s = match self.slot(cur) {
                Some(s) => s,
                None => return EINVAL,
            };
            let cur_len = s.name_len as i32;
            length -= cur_len;
            if length <= 0 {
                return EINVAL;
            }
            path[length as usize..(length + cur_len) as usize]
                .copy_from_slice(&s.name[..s.name_len as usize]);
            length -= 1;
            path[length as usize] = b'/';
            if s.parent == NIL {
                break;
            }
            cur = s.parent;
        }
        0
    }

    /// ≙ `kobject_get_path()` (:156-172): compute the length, allocate
    /// (the caller's `buf` is the recorded allocation stand-in —
    /// capacity overflow takes the kzalloc-NULL leg), fill, and RETRY
    /// on the fill race exactly like C. Returns the path length
    /// WITHOUT the NUL (`buf` holds a C string).
    pub fn kobject_get_path(&self, kid: Kid, buf: &mut [u8; PATH_BUF]) -> Option<usize> {
        loop {
            // "retry:"
            let len = self.get_kobj_path_length(kid);
            if len == 0 {
                return None;
            }
            if len > PATH_BUF {
                return None; // kzalloc(len) failure analogue (recorded capacity)
            }
            for b in buf[..len].iter_mut() {
                *b = 0;
            }
            if self.fill_kobj_path(kid, &mut buf[..len], len) != 0 {
                continue; // kfree(path); goto retry
            }
            return Some(len - 1);
        }
    }

    /// `kobject_uevent`: send an event without caller-supplied
    /// environment extensions.
    pub fn kobject_uevent(&mut self, kid: Kid, action: KobjAction) -> i32 {
        self.kobject_uevent_env(kid, action, &[])
    }

    /// `kobject_uevent_env` (kobject_uevent.c:476-645). The early
    /// REMOVE/kset/suppress/filter legs retain their original ordering;
    /// only a complete environment reaches the action switch, sequence
    /// number, and netlink broadcast.
    pub fn kobject_uevent_env(&mut self, kid: Kid, action: KobjAction, envp_ext: &[&[u8]]) -> i32 {
        if self.slot(kid).is_none() {
            return EINVAL;
        }
        if action == KobjAction::Remove {
            // :493-494 mark "remove" event done regardless of result.
            self.slots[kid as usize].state_remove_uevent_sent = true;
        }
        // :500-502 search the kset we belong to.
        let mut top = kid;
        loop {
            let Some(slot) = self.slot(top) else {
                return EINVAL;
            };
            if slot.kset != NIL {
                break;
            }
            let p = slot.parent;
            if p == NIL {
                // :504-510 attempted to send uevent without kset.
                return EINVAL;
            }
            top = p;
        }
        if self.slots[kid as usize].uevent_suppress {
            return 0; // :515-520 uevent_suppress caused the event to drop.
        }
        let ksid = self.slots[top as usize].kset;
        let Some(krec) = self.krec(ksid) else {
            return EINVAL;
        };
        let (filter, name_fn, uevent_fn, kset_kobj) =
            (krec.filter, krec.name, krec.uevent, krec.kobj);
        if let Some(f) = filter {
            if !f(self, kid) {
                return 0; // :522-529 filter caused the event to drop.
            }
        }

        // :531-540 originating subsystem. A NULL name callback result
        // drops the event before allocating the environment or taking a
        // sequence number; an empty but non-NULL name is still valid.
        let mut subsystem_storage = [0u8; NAME_MAX];
        let subsystem: &[u8] = if let Some(name_fn) = name_fn {
            match name_fn(self, kid) {
                Some(name) => name,
                None => return 0,
            }
        } else {
            let name = self.name(kset_kobj);
            // The slot representation uses a zero length for an absent
            // name; kobject_add rejects an empty name, so this is the
            // unset-subsystem drop leg rather than a fabricated key.
            if name.is_empty() || name.len() > NAME_MAX {
                return 0;
            }
            subsystem_storage[..name.len()].copy_from_slice(name);
            &subsystem_storage[..name.len()]
        };

        // :542-552 complete object path before adding default keys.
        let mut path = [0u8; PATH_BUF];
        let Some(path_len) = self.kobject_get_path(kid, &mut path) else {
            return ENOENT;
        };
        let devpath = &path[..path_len];
        let mut env = UeventEnv::new();
        let action_string = action.as_bytes();
        let mut ret = env.add_parts(&[b"ACTION=", action_string]);
        if ret != 0 {
            return ret;
        }
        ret = env.add_parts(&[b"DEVPATH=", devpath]);
        if ret != 0 {
            return ret;
        }
        ret = env.add_parts(&[b"SUBSYSTEM=", subsystem]);
        if ret != 0 {
            return ret;
        }
        // :565-572 caller-provided environment extensions.
        for var in envp_ext {
            ret = env.add(var);
            if ret != 0 {
                return ret;
            }
        }
        // :574-583 kset-specific device/bus/class variables.
        if let Some(f) = uevent_fn {
            ret = f(self, kid, &mut env);
            if ret != 0 {
                return ret;
            }
        }

        // :585-603 action switch. UNBIND alone removes MODALIAS; BIND
        // deliberately leaves it in place.
        match action {
            KobjAction::Add => {
                self.slots[kid as usize].state_add_uevent_sent = true; // :594
            }
            KobjAction::Unbind => env.zap_modalias(),
            _ => {}
        }

        // :605-609 request and format the next sequence number.
        self.uevent_seqnum = self.uevent_seqnum.wrapping_add(1);
        let mut digits = [0u8; 20];
        let mut first = digits.len();
        let mut value = self.uevent_seqnum;
        loop {
            first -= 1;
            digits[first] = b'0' + (value % 10) as u8;
            value /= 10;
            if value == 0 {
                break;
            }
        }
        ret = env.add_parts(&[b"SEQNUM=", &digits[first..]]);
        if ret != 0 {
            return ret;
        }

        // :611-612 and alloc_uevent_skb: raw `action@devpath\\0` followed
        // by the environment bytes. netlink_broadcast adds no nlmsghdr.
        let header_len = action_string.len() + 1 + devpath.len() + 1;
        let message_len = header_len + env.buflen;
        if message_len > UEVENT_MESSAGE_SIZE {
            return ENOMEM;
        }
        let mut message = [0u8; UEVENT_MESSAGE_SIZE];
        message[..action_string.len()].copy_from_slice(action_string);
        message[action_string.len()] = b'@';
        let devpath_start = action_string.len() + 1;
        message[devpath_start..devpath_start + devpath.len()].copy_from_slice(devpath);
        message[devpath_start + devpath.len()] = 0;
        message[header_len..message_len].copy_from_slice(env.raw());

        // :308-340 untagged broadcast. With no registered transport the
        // uevent_sock_list is empty, which is a silent successful drop.
        // ENOBUFS and ESRCH are explicitly handled as success upstream.
        if let Some(broadcast) = self.uevent_broadcast {
            let ret = broadcast(self.uevent_broadcast_context, &message[..message_len]);
            if ret == ENOBUFS || ret == ESRCH {
                0
            } else {
                ret
            }
        } else {
            0
        }
    }

    /// ≙ `uevent_suppress` setter (`kobject_uevent.h`'s inline; F.8b
    /// device creation consumes it).
    pub fn kobject_uevent_suppress(&mut self, kid: Kid, suppress: bool) {
        if let Some(s) = self.slots.get_mut(kid as usize) {
            if s.used {
                s.uevent_suppress = suppress;
            }
        }
    }
}

/// ≙ `dynamic_kobj_release()` (:742-746): `kfree(kobj)` -> free_slot.
pub fn dynamic_kobj_release(table: &mut KobjectTable, kid: Kid) {
    table.free_slot(kid);
}

/// ≙ `dynamic_kobj_ktype` (:748-751; `sysfs_ops` recorded absent).
pub static DYNAMIC_KOBJ_KTYPE: KobjType = KobjType {
    name: "dynamic_kobj_ktype",
    release: Some(dynamic_kobj_release),
};

/// ≙ `kset_ktype` (:941-945; `sysfs_ops`/`get_ownership` recorded
/// absent).
pub static KSET_KTYPE: KobjType = KobjType {
    name: "kset_ktype",
    release: Some(KobjectTable::kset_release),
};
