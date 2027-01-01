// SPDX-License-Identifier: GPL-2.0-only

//! The early `e820__reserve_resources` resource-array producer.
//!
//! The x86 caller owns the memblock extent and supplies it as a `'static`
//! slice. This module initializes those caller-owned records in place and
//! inserts the non-device records into the same resource tree as the payload's
//! other users. No record is copied into the inline slot table.

use core::ffi::CStr;
use resource::{ResourceRec, ResourceTree, Rid, EXTERNAL_RID_BASE};

use crate::{
    e820_device_region, e820_type_to_iomem_type, e820_type_to_iores_desc, firmware_type_name,
    E820Entry, E820_MAX_ENTRIES,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ReserveError {
    /// The allocation and the live table disagree; no attachment or record
    /// initialization has happened.
    LengthMismatch,
    /// The tree already owns an external array. The supplied records are left
    /// untouched so a retry cannot overwrite live tree objects.
    AlreadyAttached,
    /// A nonempty late walk requires the exact early external array. No late
    /// record is read or inserted when that array is missing or has another
    /// length; an empty late walk remains a no-op.
    NotAttached,
    /// A late soft-reserved record needs the compile-time soft-reserve root,
    /// but the caller has not provided one. No late insertion is attempted in
    /// this case; the caller must initialize that root before retrying.
    MissingSoftRoot,
    /// The table exceeds the declared E820 report capacity. No attachment or
    /// initialization has happened.
    Capacity,
}

const RESERVE_REPORT_WORDS: usize = E820_MAX_ENTRIES.div_ceil(64);

/// Actual early/late insertion outcomes for the live resource-array caller.
/// A set bit means the corresponding operation linked the record; a clear bit
/// records a conflict or a skipped entry without changing the C error policy.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ReserveReport {
    early: [u64; RESERVE_REPORT_WORDS],
    late: [u64; RESERVE_REPORT_WORDS],
}

impl ReserveReport {
    pub const fn new() -> Self {
        Self {
            early: [0; RESERVE_REPORT_WORDS],
            late: [0; RESERVE_REPORT_WORDS],
        }
    }

    pub fn early_linked(&self, index: usize) -> bool {
        self.early[index / 64] & (1u64 << (index % 64)) != 0
    }

    pub fn late_linked(&self, index: usize) -> bool {
        self.late[index / 64] & (1u64 << (index % 64)) != 0
    }

    pub fn merge_late(&mut self, other: &ReserveReport) {
        self.late = other.late;
    }

    fn set_early(&mut self, index: usize, linked: bool) {
        let mask = 1u64 << (index % 64);
        if linked {
            self.early[index / 64] |= mask;
        } else {
            self.early[index / 64] &= !mask;
        }
    }

    fn set_late(&mut self, index: usize, linked: bool) {
        let mask = 1u64 << (index % 64);
        if linked {
            self.late[index / 64] |= mask;
        } else {
            self.late[index / 64] &= !mask;
        }
    }
}

impl Default for ReserveReport {
    fn default() -> Self {
        Self::new()
    }
}

/// Fill and insert one E820 resource array (`e820.c:1113-1147`).
///
/// `records` must have exactly `table.len()` elements. Attachment happens
/// before any record is changed, and every element is then reset in place so
/// skipped entries have the same empty model state as zeroed memblock storage.
/// The caller must keep the allocation alive for the tree's lifetime; the
/// `'static` slice expresses that ownership requirement.
pub fn reserve_resources(
    table: &[E820Entry],
    tree: &mut ResourceTree,
    records: &'static mut [ResourceRec],
    root: Rid,
) -> Result<(), ReserveError> {
    reserve_resources_impl(table, tree, records, root, None)
}

/// Variant of [`reserve_resources`] that also returns the actual early link
/// outcomes for a live consumer. Conflicts remain conflicts; they are not
/// converted into a new producer error.
pub fn reserve_resources_report(
    table: &[E820Entry],
    tree: &mut ResourceTree,
    records: &'static mut [ResourceRec],
    root: Rid,
) -> Result<ReserveReport, ReserveError> {
    let mut report = ReserveReport::new();
    reserve_resources_impl(table, tree, records, root, Some(&mut report))?;
    Ok(report)
}

fn reserve_resources_impl(
    table: &[E820Entry],
    tree: &mut ResourceTree,
    records: &'static mut [ResourceRec],
    root: Rid,
    mut report: Option<&mut ReserveReport>,
) -> Result<(), ReserveError> {
    if records.len() != table.len() {
        return Err(ReserveError::LengthMismatch);
    }
    if table.len() > E820_MAX_ENTRIES {
        return Err(ReserveError::Capacity);
    }
    if !tree.slots.attach_external(records) {
        return Err(ReserveError::AlreadyAttached);
    }

    for index in 0..table.len() {
        tree.slots[EXTERNAL_RID_BASE + index as Rid] = ResourceRec::new();
    }

    for (index, entry) in table.iter().enumerate() {
        let rid = EXTERNAL_RID_BASE + index as Rid;
        let end = entry.addr.wrapping_add(entry.size).wrapping_sub(1);
        // x86-64 resource_size_t is u64. Keep the C cast check explicit while
        // retaining the unsigned wrapping arithmetic for the complete input
        // domain, including zero-sized and wrapped entries.
        if resource::ResourceSize::try_from(end).is_err() {
            continue;
        }
        {
            let rec = &mut tree.slots[rid];
            rec.start = entry.addr;
            rec.end = end;
            rec.flags = e820_type_to_iomem_type(entry.r#type);
            rec.desc = e820_type_to_iores_desc(entry.r#type);
        }
        let name = firmware_type_name(entry.r#type);
        let name = CStr::from_bytes_with_nul(name).expect("pinned E820 name is NUL terminated");
        tree.set_name_cstr(rid, name);
        if !e820_device_region(entry.r#type, entry.addr) {
            tree.slots[rid].flags |= resource::IORESOURCE_BUSY;
            // The pinned caller ignores insert_resource's return value. Keep
            // the resulting conflict/tree state and its recorded events rather
            // than converting a conflict into a new error or retry.
            let rc = tree.insert_resource(root, rid);
            if let Some(report) = report.as_mut() {
                report.set_early(index, rc == 0);
            }
        }
    }
    Ok(())
}

/// The deferred half of `e820__reserve_resources_late` (`e820.c:1184-1197`).
///
/// The array records themselves are retained: insertion can re-home any of
/// them, and the next late caller observes those same links. Records which
/// were already linked or have a zero inclusive end are skipped exactly as in
/// the pinned loop. A missing soft-reserve root is rejected before any late
/// insertion, so a setup error cannot leave a partially transitioned array.
pub fn reserve_resources_late(
    table: &[E820Entry],
    tree: &mut ResourceTree,
    iomem_root: Rid,
    soft_root: Rid,
) -> Result<(), ReserveError> {
    reserve_resources_late_impl(table, tree, iomem_root, soft_root, None)
}

/// Variant of [`reserve_resources_late`] that records which deferred records
/// are linked after the expand-to-fit operation.
pub fn reserve_resources_late_report(
    table: &[E820Entry],
    tree: &mut ResourceTree,
    iomem_root: Rid,
    soft_root: Rid,
) -> Result<ReserveReport, ReserveError> {
    let mut report = ReserveReport::new();
    reserve_resources_late_impl(table, tree, iomem_root, soft_root, Some(&mut report))?;
    Ok(report)
}

/// Validate the early/late array pairing and report whether a soft-reserve
/// root is needed. The attachment check precedes every external record read;
/// an empty table remains a no-op even when no array was attached.
pub fn late_soft_root_needed(
    table: &[E820Entry],
    tree: &ResourceTree,
) -> Result<bool, ReserveError> {
    if table.len() > E820_MAX_ENTRIES {
        return Err(ReserveError::Capacity);
    }
    if !table.is_empty() && !tree.has_external_region(EXTERNAL_RID_BASE, table.len()) {
        return Err(ReserveError::NotAttached);
    }
    Ok(table.iter().enumerate().any(|(index, _)| {
        let rec = &tree.slots[EXTERNAL_RID_BASE + index as Rid];
        rec.parent as resource::Rid == resource::NIL
            && rec.end != 0
            && rec.desc == resource::IORES_DESC_SOFT_RESERVED
    }))
}

fn reserve_resources_late_impl(
    table: &[E820Entry],
    tree: &mut ResourceTree,
    iomem_root: Rid,
    soft_root: Rid,
    mut report: Option<&mut ReserveReport>,
) -> Result<(), ReserveError> {
    let needs_soft_root = late_soft_root_needed(table, tree)?;
    if needs_soft_root && soft_root == resource::NIL {
        return Err(ReserveError::MissingSoftRoot);
    }

    for index in 0..table.len() {
        let rid = EXTERNAL_RID_BASE + index as Rid;
        let (parent, end, desc) = {
            let rec = &tree.slots[rid];
            (rec.parent as resource::Rid, rec.end, rec.desc)
        };
        if parent != resource::NIL {
            if let Some(report) = report.as_mut() {
                report.set_late(index, true);
            }
            continue;
        }
        if end == 0 {
            continue;
        }
        if desc == resource::IORES_DESC_SOFT_RESERVED {
            tree.insert_resource_expand_to_fit(soft_root, rid);
        } else {
            tree.insert_resource_expand_to_fit(iomem_root, rid);
        }
        if let Some(report) = report.as_mut() {
            report.set_late(index, tree.parent(rid) != resource::NIL);
        }
    }
    Ok(())
}

/// `ram_alignment` from `e820.c:1160-1175`.
pub fn ram_alignment(pos: u64) -> u64 {
    let mb = pos >> 20;
    if mb == 0 {
        64 * 1024
    } else if mb < 16 {
        1024 * 1024
    } else {
        64 * 1024 * 1024
    }
}

/// Derive one late RAM-buffer range (`e820.c:1212-1227`). Non-RAM entries and
/// empty/reversed ranges return `None`; unsigned wrap is retained throughout.
pub fn ram_buffer_range(entry: &E820Entry) -> Option<(u64, u64)> {
    if entry.r#type != crate::E820_TYPE_RAM {
        return None;
    }
    let start = entry.addr.wrapping_add(entry.size);
    let alignment = ram_alignment(start);
    let rounded = start.wrapping_add(alignment - 1) & !(alignment - 1);
    let mut end = rounded.wrapping_sub(1);
    // MAX_RESOURCE_SIZE is u64 on the pinned target. Keep the cast check
    // explicit for the resource_size_t contract.
    if resource::ResourceSize::try_from(end).is_err() {
        end = u64::MAX;
    }
    (start < end).then_some((start, end))
}
