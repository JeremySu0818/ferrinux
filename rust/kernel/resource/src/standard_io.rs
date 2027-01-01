// SPDX-License-Identifier: GPL-2.0-only
//! Standard PC I/O resource producers (`arch/x86/kernel/setup.c:633-664`).
//!
//! The C array is statically initialized before `reserve_standard_io_resources`
//! calls `request_resource` for each entry.  This module keeps that ownership:
//! the caller supplies a stable external record array, every record is
//! initialized before the first request, and each request result is returned
//! for the live caller to observe without changing the C caller's ignored
//! conflict behavior.

use core::ffi::CStr;

use crate::{
    ResourceRec, ResourceTree, Rid, EXTERNAL_RID_BASE, IORESOURCE_BUSY, IORESOURCE_IO,
    IORES_DESC_NONE, NIL,
};

pub const STANDARD_IO_COUNT: usize = 10;

/// One statically initialized `standard_io_resources` element.
pub struct StandardIoResource {
    pub name: &'static CStr,
    pub start: u64,
    pub end: u64,
}

/// The exact pinned array, in request order.
pub const STANDARD_IO_RESOURCES: [StandardIoResource; STANDARD_IO_COUNT] = [
    StandardIoResource {
        name: c"dma1",
        start: 0x00,
        end: 0x1f,
    },
    StandardIoResource {
        name: c"pic1",
        start: 0x20,
        end: 0x21,
    },
    StandardIoResource {
        name: c"timer0",
        start: 0x40,
        end: 0x43,
    },
    StandardIoResource {
        name: c"timer1",
        start: 0x50,
        end: 0x53,
    },
    StandardIoResource {
        name: c"keyboard",
        start: 0x60,
        end: 0x60,
    },
    StandardIoResource {
        name: c"keyboard",
        start: 0x64,
        end: 0x64,
    },
    StandardIoResource {
        name: c"dma page reg",
        start: 0x80,
        end: 0x8f,
    },
    StandardIoResource {
        name: c"pic2",
        start: 0xa0,
        end: 0xa1,
    },
    StandardIoResource {
        name: c"dma2",
        start: 0xc0,
        end: 0xdf,
    },
    StandardIoResource {
        name: c"fpu",
        start: 0xf0,
        end: 0xff,
    },
];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StandardIoError {
    LengthMismatch,
    Capacity,
    InvalidRoot,
    AttachmentFailed,
}

fn validate_range(base: Rid, nr: usize) -> Result<(), StandardIoError> {
    if nr == 0 || base < EXTERNAL_RID_BASE || base == NIL {
        return Err(StandardIoError::Capacity);
    }
    let count = Rid::try_from(nr).map_err(|_| StandardIoError::Capacity)?;
    let last = base
        .checked_add(count - 1)
        .ok_or(StandardIoError::Capacity)?;
    if last == NIL {
        return Err(StandardIoError::Capacity);
    }
    Ok(())
}

/// Compute the external RID immediately after the E820 and IOAPIC arrays.
/// The caller validates the actual attachments before using the result.
pub fn external_base(e820_nr: usize, ioapic_nr: usize) -> Result<Rid, StandardIoError> {
    let e820 = Rid::try_from(e820_nr).map_err(|_| StandardIoError::Capacity)?;
    let ioapic = Rid::try_from(ioapic_nr).map_err(|_| StandardIoError::Capacity)?;
    let base = EXTERNAL_RID_BASE
        .checked_add(e820)
        .and_then(|base| base.checked_add(ioapic))
        .ok_or(StandardIoError::Capacity)?;
    validate_range(base, STANDARD_IO_COUNT)?;
    Ok(base)
}

/// Initialize and request the pinned standard I/O records.
///
/// The records remain caller-owned and stable for the tree lifetime.  All
/// records are initialized before the first request, as in the C static
/// initializer.  Request conflicts are returned in the result array; the C
/// caller ignores them, so this function deliberately does not convert them
/// into a producer error or undo earlier requests.
pub fn reserve_standard_io_resources(
    tree: &mut ResourceTree,
    records: &'static mut [ResourceRec],
    root: Rid,
    base: Rid,
) -> Result<[i32; STANDARD_IO_COUNT], StandardIoError> {
    if records.len() != STANDARD_IO_COUNT {
        return Err(StandardIoError::LengthMismatch);
    }
    if tree.slot(root).is_none() {
        return Err(StandardIoError::InvalidRoot);
    }
    validate_range(base, STANDARD_IO_COUNT)?;
    if !tree.slots.attach_external_at(records, base) {
        return Err(StandardIoError::AttachmentFailed);
    }

    for (index, spec) in STANDARD_IO_RESOURCES.iter().enumerate() {
        let rid = base + index as Rid;
        tree.slots[rid] = ResourceRec::new();
        {
            let rec = &mut tree.slots[rid];
            rec.start = spec.start;
            rec.end = spec.end;
            rec.flags = IORESOURCE_BUSY | IORESOURCE_IO;
            rec.desc = IORES_DESC_NONE;
        }
        tree.set_name_cstr(rid, spec.name);
    }

    let mut results = [0; STANDARD_IO_COUNT];
    for (index, spec) in STANDARD_IO_RESOURCES.iter().enumerate() {
        let rid = base + index as Rid;
        results[index] = tree.request_resource(root, rid);
        // Keep the specification live in this loop's ownership review: the
        // record, rather than a temporary copy, is the object being requested.
        debug_assert_eq!(tree.slots[rid].start, spec.start);
        debug_assert_eq!(tree.slots[rid].end, spec.end);
    }
    Ok(results)
}
