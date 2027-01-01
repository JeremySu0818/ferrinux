// SPDX-License-Identifier: GPL-2.0-only
//! HPET firmware resource producer from `arch/x86/kernel/acpi/boot.c`.
//!
//! `acpi_parse_hpet` allocates one `struct resource` followed by a nine-byte
//! name buffer.  The record is initialized immediately but is not linked into
//! `iomem_resource` until `hpet_insert_resource` runs as a late initcall.  The
//! payload owns the memblock extent; this module operates on that stable
//! storage and on the resource tree's external-record handles.

use resource::{ResourceRec, ResourceTree, Rid, IORESOURCE_MEM};

/// `HPET_RESOURCE_NAME_SIZE` (boot.c:941).  Every `u8` sequence fits in the
/// complete `"HPET %u"` string plus its terminating NUL.
pub const HPET_RESOURCE_NAME_SIZE: usize = 9;
/// The firmware window is exactly 1 KiB (`boot.c:951`).
pub const HPET_RESOURCE_RANGE_SIZE: u64 = 1024;
/// `sizeof(struct resource) + HPET_RESOURCE_NAME_SIZE` on the pinned x86-64
/// target: 64 + 9 = 73 (0x49) bytes.
pub const HPET_RESOURCE_BYTES: u64 =
    core::mem::size_of::<ResourceRec>() as u64 + HPET_RESOURCE_NAME_SIZE as u64;

const _: () = {
    assert!(core::mem::size_of::<ResourceRec>() == 64);
    assert!(HPET_RESOURCE_BYTES == 0x49);
};

/// Format the inline name with the same decimal representation and NUL
/// termination as `snprintf(name, 9, "HPET %u", sequence)`.
///
/// The return value is the number of characters excluding the NUL, as
/// `snprintf` returns.  The complete nine-byte buffer is cleared first because
/// the source allocation is zeroed by `memblock_alloc_or_panic`; bytes after
/// the terminator therefore remain zero as they do in Linux.
pub fn format_name(sequence: u8, out: &mut [u8; HPET_RESOURCE_NAME_SIZE]) -> usize {
    out.fill(0);
    let mut digits = [0u8; 3];
    let mut ndigits = 0usize;
    let mut value = sequence;
    loop {
        digits[ndigits] = b'0' + (value % 10);
        ndigits += 1;
        value /= 10;
        if value == 0 {
            break;
        }
    }

    let prefix = b"HPET ";
    out[..prefix.len()].copy_from_slice(prefix);
    let mut at = prefix.len();
    for digit in digits[..ndigits].iter().rev() {
        out[at] = *digit;
        at += 1;
    }
    // `at` is the snprintf character count; the NUL is already present from
    // the clear above.
    at
}

/// Initialize a fresh memblock-backed HPET resource and its inline name.
///
/// # Safety
/// `record` must denote a fresh, writable, aligned `ResourceRec` storage and
/// `name` must denote the nine writable bytes immediately following that
/// record in the same reservation.  Both extents must remain at stable
/// addresses until the record is no longer observable by the resource tree.
/// The record must be unlinked; this function deliberately initializes the
/// complete C-layout value, including the model's NIL link values.
pub unsafe fn initialize_live(
    record: &mut ResourceRec,
    name: &mut [u8; HPET_RESOURCE_NAME_SIZE],
    address: u64,
    sequence: u8,
) {
    *record = ResourceRec::new();
    // boot.c:945-951: name pointer, flags, snprintf, start, end.  Keep that
    // order even though none of these operations has a separate error return.
    unsafe { record.set_name_ptr(name.as_ptr() as *const core::ffi::c_char) };
    record.flags = IORESOURCE_MEM;
    format_name(sequence, name);
    record.start = address;
    record.end = address.wrapping_add(HPET_RESOURCE_RANGE_SIZE - 1);
}

/// `hpet_insert_resource` (`boot.c:960-965`).  `None` is the null `hpet_res`
/// leg and returns 1.  Otherwise return the real `insert_resource` result;
/// in particular, `-EBUSY` is a valid conflict result, not a new panic path.
pub fn insert_resource(tree: &mut ResourceTree, root: Rid, resource: Option<Rid>) -> i32 {
    match resource {
        None => 1,
        Some(rid) => tree.insert_resource(root, rid),
    }
}
