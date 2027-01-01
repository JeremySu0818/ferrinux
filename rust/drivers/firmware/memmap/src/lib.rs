// SPDX-License-Identifier: GPL-2.0-only
//! Early firmware memory-map entries from `drivers/firmware/memmap.c`.
//!
//! The entry and kobject layouts are the pinned x86-64 C layouts. Allocation
//! is deliberately owned by the caller: early boot supplies zeroed memblock
//! storage, and this crate initializes and publishes the entry without
//! allocating or freeing it.

#![no_std]

use core::ffi::c_void;
use list::ListHead;

/// The pinned x86-64 `struct kobject` layout. The state word uses the C
/// bitfield positions: initialized, in-sysfs, add-sent, remove-sent, suppress.
#[repr(C)]
pub struct KobjectRaw {
    pub name: *const u8,
    pub entry: ListHead,
    pub parent: *mut KobjectRaw,
    pub kset: *mut c_void,
    pub ktype: *const c_void,
    pub sd: *mut c_void,
    pub kref: u32,
    pub state: u32,
}

impl Default for KobjectRaw {
    fn default() -> Self {
        Self::new()
    }
}

impl KobjectRaw {
    pub const fn new() -> Self {
        Self {
            name: core::ptr::null(),
            entry: ListHead::new(),
            parent: core::ptr::null_mut(),
            kset: core::ptr::null_mut(),
            ktype: core::ptr::null(),
            sd: core::ptr::null_mut(),
            kref: 0,
            state: 0,
        }
    }
}

/// Opaque ktype storage for the early entry. Full release/sysfs lifetime
/// handling is a separate obligation; the early `kobject_init` only requires
/// a non-NULL type identity.
#[repr(C)]
pub struct KobjTypeRaw {
    pub release: *const c_void,
    pub sysfs_ops: *const c_void,
    pub default_groups: *const c_void,
    pub child_ns_type: *const c_void,
    pub namespace: *const c_void,
    pub get_ownership: *const c_void,
}

static mut MEMMAP_KTYPE: KobjTypeRaw = KobjTypeRaw {
    release: core::ptr::null(),
    sysfs_ops: core::ptr::null(),
    default_groups: core::ptr::null(),
    child_ns_type: core::ptr::null(),
    namespace: core::ptr::null(),
    get_ownership: core::ptr::null(),
};

/// `struct firmware_map_entry` from drivers/firmware/memmap.c.
#[repr(C)]
pub struct FirmwareMapEntry {
    pub start: u64,
    pub end: u64,
    pub type_: *const u8,
    pub list: ListHead,
    pub kobj: KobjectRaw,
}

impl Default for FirmwareMapEntry {
    fn default() -> Self {
        Self::new()
    }
}

impl FirmwareMapEntry {
    pub const fn new() -> Self {
        Self {
            start: 0,
            end: 0,
            type_: core::ptr::null(),
            list: ListHead::new(),
            kobj: KobjectRaw::new(),
        }
    }
}

#[cfg(target_pointer_width = "64")]
const _: () = assert!(core::mem::size_of::<KobjectRaw>() == 64);
#[cfg(target_pointer_width = "64")]
const _: () = assert!(core::mem::size_of::<FirmwareMapEntry>() == 104);
#[cfg(target_pointer_width = "64")]
const _: () = assert!(core::mem::offset_of!(FirmwareMapEntry, list) == 24);
#[cfg(target_pointer_width = "64")]
const _: () = assert!(core::mem::offset_of!(FirmwareMapEntry, kobj) == 40);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FirmwareMapError {
    NullEntry,
    InvalidRange,
}

/// Intrusive `map_entries` list and its allocation-independent entry publisher.
pub struct FirmwareMap {
    head: ListHead,
    count: usize,
}

impl FirmwareMap {
    pub const fn new() -> Self {
        Self {
            head: ListHead::new(),
            count: 0,
        }
    }

    pub fn len(&self) -> usize {
        self.count
    }

    pub fn is_empty(&self) -> bool {
        self.count == 0
    }

    pub fn head(&self) -> &ListHead {
        &self.head
    }

    /// Reset list ownership without freeing caller-owned entries.
    pub fn reset(&mut self) {
        self.head = ListHead::new();
        self.count = 0;
    }

    /// Initialize and append one caller-owned entry. The caller must provide a
    /// writable, aligned, live `FirmwareMapEntry` extent. No reference is
    /// retained beyond this call; the intrusive list owns subsequent access.
    ///
    /// # Safety
    /// `entry` must be non-null, valid for reads/writes of the complete entry,
    /// and not already linked into another list. The type string must remain
    /// alive for as long as the entry is observed.
    pub unsafe fn add_entry(
        &mut self,
        entry: *mut FirmwareMapEntry,
        start: u64,
        end: u64,
        type_: *const u8,
    ) -> Result<(), FirmwareMapError> {
        if entry.is_null() {
            return Err(FirmwareMapError::NullEntry);
        }
        if start > end {
            return Err(FirmwareMapError::InvalidRange);
        }

        let entry = &mut *entry;
        entry.start = start;
        entry.end = end.wrapping_sub(1);
        entry.type_ = type_;
        entry.list.init();
        init_kobject(&mut entry.kobj);

        if self.head.next == 0 {
            self.head.init();
        }
        let head = core::ptr::addr_of_mut!(self.head) as u64;
        let link = core::ptr::addr_of_mut!(entry.list) as u64;
        let previous = self.head.prev;
        entry.list.next = head;
        entry.list.prev = previous;
        if previous == head {
            self.head.next = link;
        } else {
            // SAFETY: `previous` is either the list head or a previously
            // published entry link. The registry's single-boot-owner discipline
            // keeps that link alive and excludes concurrent mutation.
            unsafe { (*(previous as *mut ListHead)).next = link };
        }
        self.head.prev = link;
        self.count += 1;
        Ok(())
    }

    /// Resolve an entry by list position without retaining a borrowed reference.
    ///
    /// # Safety
    /// The registry and all entries must remain alive and unmodified while the
    /// returned raw pointer is used.
    pub unsafe fn entry_at(&self, index: usize) -> Option<*mut FirmwareMapEntry> {
        if index >= self.count {
            return None;
        }
        let head = core::ptr::addr_of!(self.head) as u64;
        let mut link = self.head.next;
        for _ in 0..index {
            if link == 0 || link == head {
                return None;
            }
            link = unsafe { (*(link as *const ListHead)).next };
        }
        if link == 0 || link == head {
            return None;
        }
        Some((link - core::mem::offset_of!(FirmwareMapEntry, list) as u64) as *mut FirmwareMapEntry)
    }
}

impl Default for FirmwareMap {
    fn default() -> Self {
        Self::new()
    }
}

/// `kobject_init`/`kobject_init_internal` state transitions used by the early
/// entry. Other fields retain their prior values, as in the C implementation.
fn init_kobject(kobj: &mut KobjectRaw) {
    kobj.entry.init();
    kobj.kref = 1;
    kobj.state &= !((1 << 1) | (1 << 2) | (1 << 3));
    kobj.state |= 1;
    kobj.ktype = core::ptr::addr_of!(MEMMAP_KTYPE).cast::<c_void>();
}
