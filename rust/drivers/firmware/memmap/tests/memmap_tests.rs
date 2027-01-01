// SPDX-License-Identifier: GPL-2.0-only

use firmware_memmap::{FirmwareMap, FirmwareMapEntry, FirmwareMapError};

fn entry() -> &'static mut FirmwareMapEntry {
    Box::leak(Box::new(FirmwareMapEntry::new()))
}

#[test]
fn layout_matches_pinned_x86_64_entries() {
    assert_eq!(core::mem::size_of::<firmware_memmap::KobjectRaw>(), 64);
    assert_eq!(core::mem::size_of::<FirmwareMapEntry>(), 104);
    assert_eq!(core::mem::offset_of!(FirmwareMapEntry, list), 24);
    assert_eq!(core::mem::offset_of!(FirmwareMapEntry, kobj), 40);
}

#[test]
fn add_entry_initializes_fields_kobject_and_list_order() {
    let mut map = FirmwareMap::new();
    let first = entry();
    let second = entry();
    let first_type = c"System RAM";
    let second_type = c"Reserved";
    unsafe {
        map.add_entry(first, 0x1000, 0x2000, first_type.as_ptr().cast::<u8>())
            .unwrap();
        map.add_entry(second, 0x3000, 0x4000, second_type.as_ptr().cast::<u8>())
            .unwrap();
        assert_eq!(map.len(), 2);
        assert_eq!(first.start, 0x1000);
        assert_eq!(first.end, 0x1fff);
        assert_eq!(first.type_, first_type.as_ptr().cast::<u8>());
        assert_eq!(first.kobj.kref, 1);
        assert_eq!(first.kobj.state & 1, 1);
        assert!(!first.kobj.ktype.is_null());
        assert_eq!(first.list.next, &second.list as *const _ as u64);
        assert_eq!(second.list.next, map.head() as *const _ as u64);
        assert_eq!(second.list.prev, &first.list as *const _ as u64);
        let first_at = map.entry_at(0).unwrap();
        let second_at = map.entry_at(1).unwrap();
        assert_eq!(first_at, first as *mut FirmwareMapEntry);
        assert_eq!(second_at, second as *mut FirmwareMapEntry);
        assert!(map.entry_at(2).is_none());
    }
}

#[test]
fn invalid_input_does_not_publish_and_zero_end_wraps_like_c() {
    let mut map = FirmwareMap::new();
    let invalid = entry();
    unsafe {
        assert_eq!(
            map.add_entry(invalid, 2, 1, c"Reserved".as_ptr().cast::<u8>()),
            Err(FirmwareMapError::InvalidRange)
        );
        assert_eq!(map.len(), 0);
        assert_eq!(
            map.add_entry(
                core::ptr::null_mut(),
                0,
                1,
                c"Reserved".as_ptr().cast::<u8>()
            ),
            Err(FirmwareMapError::NullEntry)
        );
        assert_eq!(map.len(), 0);

        let zero = entry();
        map.add_entry(zero, 0, 0, c"Reserved".as_ptr().cast::<u8>())
            .unwrap();
        assert_eq!(zero.end, u64::MAX);
        assert_eq!(map.len(), 1);
    }
}
