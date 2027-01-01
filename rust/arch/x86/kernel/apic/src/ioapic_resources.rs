//! IOAPIC resource setup + insertion
//! (arch/x86/kernel/apic/io_apic.c:2498-2602):
//! `ioapic_setup_resources`, the `io_apic_init_mappings`
//! start/end fill, and `ioapic_insert_resources`.
//!
//! Recorded absences: `memblock_alloc_or_panic` (the
//! caller supplies capacity — fixed at 8 IOAPICs),
//! `ioapic_phys` discovery (the caller supplies the
//! `mpc_ioapic_addr` list), and `io_apic_set_fixmap`.

use resource::{
    ResourceRec, ResourceTree, Rid, EXTERNAL_RID_BASE, IORESOURCE_BUSY, IORESOURCE_MEM,
    IORES_DESC_NONE, NIL,
};

pub const IOAPIC_RESOURCE_NAME_SIZE: usize = 11;
pub const MAX_IOAPICS_RES: usize = 8;

fn validate_rid_range(base: Rid, nr: usize) -> Result<(), IoapicResourceError> {
    if nr > MAX_IOAPICS_RES || base == NIL {
        return Err(IoapicResourceError::Capacity);
    }
    if nr == 0 {
        return Ok(());
    }
    let nr_rid = Rid::try_from(nr).map_err(|_| IoapicResourceError::Capacity)?;
    let last = base
        .checked_add(nr_rid - 1)
        .ok_or(IoapicResourceError::Capacity)?;
    if last == NIL {
        return Err(IoapicResourceError::Capacity);
    }
    Ok(())
}

/// Compute the first external RID after an E820 array, validating the complete
/// IOAPIC RID range before any allocation or attachment.
pub fn external_base(e820_nr: usize, nr: usize) -> Result<Rid, IoapicResourceError> {
    if nr == 0 || nr > MAX_IOAPICS_RES {
        return Err(IoapicResourceError::Capacity);
    }
    let e820_nr = Rid::try_from(e820_nr).map_err(|_| IoapicResourceError::Capacity)?;
    let base = EXTERNAL_RID_BASE
        .checked_add(e820_nr)
        .ok_or(IoapicResourceError::Capacity)?;
    validate_rid_range(base, nr)?;
    Ok(base)
}

/// One `ioapic_resources[i]` entry (io_apic.c:2498).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct IoApicRes {
    pub name: [u8; IOAPIC_RESOURCE_NAME_SIZE],
    pub start: u64,
    pub end: u64,
    pub flags: u64,
}

/// `ioapic_setup_resources()` (io_apic.c:2500-2530):
/// allocate `nr_ioapics` entries named `IOAPIC %u`,
/// flags MEM|BUSY. `None` when there are no IOAPICs; exceeding the fixed
/// resource-array capacity is a loud error rather than a truncated array.
pub fn ioapic_setup_resources(nr_ioapics: usize) -> Option<[Option<IoApicRes>; MAX_IOAPICS_RES]> {
    if nr_ioapics == 0 {
        return None;
    }
    assert!(nr_ioapics <= MAX_IOAPICS_RES, "IOAPIC resource capacity");
    let mut res: [Option<IoApicRes>; MAX_IOAPICS_RES] = [None; MAX_IOAPICS_RES];
    for (i, entry) in res.iter_mut().take(nr_ioapics).enumerate() {
        let mut name = [0u8; IOAPIC_RESOURCE_NAME_SIZE];
        format_name(i, &mut name).expect("IOAPIC name capacity");
        *entry = Some(IoApicRes {
            name,
            start: 0,
            end: 0,
            flags: IORESOURCE_MEM | IORESOURCE_BUSY,
        });
    }
    Some(res)
}

pub fn format_name(i: usize, out: &mut [u8]) -> Result<usize, IoapicResourceError> {
    let mut digits = [0u8; 20];
    let mut dn = 0;
    let mut v = i;
    loop {
        if dn == digits.len() {
            return Err(IoapicResourceError::Capacity);
        }
        digits[dn] = b'0' + (v % 10) as u8;
        dn += 1;
        v /= 10;
        if v == 0 {
            break;
        }
    }
    let required = 7 + dn + 1;
    if out.len() < required {
        return Err(IoapicResourceError::Capacity);
    }
    let mut n = 0;
    for &b in b"IOAPIC " {
        out[n] = b;
        n += 1;
    }
    for d in digits[..dn].iter().rev() {
        out[n] = *d;
        n += 1;
    }
    out[n] = 0;
    Ok(n + 1)
}

/// The `io_apic_init_mappings` start/end fill: each
/// IOAPIC window is 4 KiB at `mpc_ioapic_addr(i)`.
pub fn ioapic_fill_windows(res: &mut [Option<IoApicRes>; MAX_IOAPICS_RES], addrs: &[u64]) {
    for (i, addr) in addrs.iter().enumerate() {
        if let Some(r) = &mut res[i] {
            r.start = *addr;
            r.end = addr.wrapping_add(crate::apicdef::IO_APIC_SLOT_SIZE - 1);
        }
    }
}

/// `ioapic_insert_resources()` (io_apic.c:2587-2602):
/// insert each entry into `iomem_resource`. Returns the
/// number of failed inserts (the C ignores `insert_resource`
/// returns; the count is observable state here).
pub fn ioapic_insert_resources(
    tree: &mut ResourceTree,
    iomem_root: Rid,
    res: &[Option<IoApicRes>; MAX_IOAPICS_RES],
) -> usize {
    let mut failed = 0;
    for entry in res.iter().flatten() {
        // The C name is a NUL-terminated "IOAPIC %u" string.
        let n = entry
            .name
            .iter()
            .rposition(|&b| b != 0)
            .map_or(0, |i| i + 1);
        let rid = tree.new_resource(
            entry.start,
            entry.end,
            &entry.name[..n],
            entry.flags,
            IORES_DESC_NONE,
        );
        if rid == NIL || tree.insert_resource(iomem_root, rid) != 0 {
            if rid != NIL {
                tree.free_resource(rid);
            }
            failed += 1;
        }
    }
    failed
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum IoapicResourceError {
    /// The record, name, and address extents do not describe the same IOAPIC
    /// count. No attachment or initialization has happened.
    LengthMismatch,
    /// The request exceeds the fixed IOAPIC resource-array capacity. No
    /// attachment or initialization has happened.
    Capacity,
    /// The requested external RID region overlaps an existing region or the
    /// slot table has no free region.
    AttachmentFailed,
}

/// Initialize the pinned IOAPIC resource array and its inline name storage.
///
/// The caller supplies one memblock extent split into `nr` `ResourceRec`
/// values followed by `nr` 11-byte name slots. The records remain the live
/// tree objects; ` MpIoapic::iomem_res` is published by the architecture
/// caller after this function succeeds.
pub fn setup_resources_live(
    tree: &mut ResourceTree,
    records: &'static mut [ResourceRec],
    names: &'static mut [u8],
    base: Rid,
    addresses: &[u64],
) -> Result<(), IoapicResourceError> {
    let nr = addresses.len();
    if nr > MAX_IOAPICS_RES {
        return Err(IoapicResourceError::Capacity);
    }
    let Some(names_len) = nr.checked_mul(IOAPIC_RESOURCE_NAME_SIZE) else {
        return Err(IoapicResourceError::LengthMismatch);
    };
    if records.len() != nr || names.len() != names_len {
        return Err(IoapicResourceError::LengthMismatch);
    }
    if nr == 0 {
        return Ok(());
    }
    validate_rid_range(base, nr)?;
    if !tree.slots.attach_external_at(records, base) {
        return Err(IoapicResourceError::AttachmentFailed);
    }

    for (index, address) in addresses.iter().enumerate() {
        let rid = base + index as Rid;
        tree.slots[rid] = ResourceRec::new();
        {
            let rec = &mut tree.slots[rid];
            rec.start = *address;
            rec.end = address.wrapping_add(crate::apicdef::IO_APIC_SLOT_SIZE - 1);
            rec.flags = IORESOURCE_MEM | IORESOURCE_BUSY;
        }
        let name_slot =
            &mut names[index * IOAPIC_RESOURCE_NAME_SIZE..(index + 1) * IOAPIC_RESOURCE_NAME_SIZE];
        name_slot.fill(0);
        format_name(index, name_slot).expect("IOAPIC name capacity");
        // SAFETY: `names` is a `'static` caller-owned extent and each slot is
        // NUL-terminated after `format_name`; the pointer remains live for the
        // record's lifetime.
        unsafe { tree.slots[rid].set_name_ptr(name_slot.as_ptr() as *const core::ffi::c_char) };
    }
    Ok(())
}

/// Insert existing IOAPIC array records (`ioapic_insert_resources`,
/// io_apic.c:2587-2602). Conflicts are counted for the model observer but the
/// records are retained, exactly as the C caller ignores `insert_resource`'s
/// return value and does not free them.
pub fn insert_resources_live(tree: &mut ResourceTree, root: Rid, base: Rid, nr: usize) -> usize {
    let mut failed = 0;
    for index in 0..nr {
        if tree.insert_resource(root, base + index as Rid) != 0 {
            failed += 1;
        }
    }
    failed
}

/// Per-record insertion outcomes for the live IOAPIC caller.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub struct IoapicInsertReport {
    pub failed: usize,
    pub linked: [bool; MAX_IOAPICS_RES],
}

/// Checked variant of [`insert_resources_live`] that preserves each actual
/// insertion result. The original wrapper retains its count-only behavior.
pub fn insert_resources_live_with_report(
    tree: &mut ResourceTree,
    root: Rid,
    base: Rid,
    nr: usize,
) -> Result<IoapicInsertReport, IoapicResourceError> {
    if nr > MAX_IOAPICS_RES {
        return Err(IoapicResourceError::Capacity);
    }
    if nr == 0 {
        return Ok(IoapicInsertReport::default());
    }
    validate_rid_range(base, nr)?;
    if tree.slot(root).is_none() {
        return Err(IoapicResourceError::AttachmentFailed);
    }
    for index in 0..nr {
        let rid = base + index as Rid;
        if tree.slot(rid).is_none() {
            return Err(IoapicResourceError::AttachmentFailed);
        }
    }
    let mut report = IoapicInsertReport::default();
    for index in 0..nr {
        let rc = tree.insert_resource(root, base + index as Rid);
        report.linked[index] = rc == 0;
        if rc != 0 {
            report.failed += 1;
        }
    }
    Ok(report)
}
