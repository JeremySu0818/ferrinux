//! Anonymous block-device IDA and superblock lifetime cells.

use fs_core::superblock::{mkdev, new_encode_dev, FileSystemRegistry};
use fs_core::{ENOMEM, MAX_SUPERBLOCKS};

#[test]
fn dev_t_encoding_uses_the_native_stat_layout() {
    assert_eq!(new_encode_dev(mkdev(0, 3)), 3);
    assert_eq!(new_encode_dev(mkdev(0, 0x123)), 0x0010_0023);
    assert_eq!(new_encode_dev(mkdev(0x12, 0x345)), 0x0030_1245);
}

#[test]
fn anonymous_superblocks_return_devices_and_roll_back_allocation() {
    let mut reg = FileSystemRegistry::default();
    let first = reg.sget_anon(b"tmpfs", |_| {}).unwrap();
    let second = reg.sget_anon(b"nullfs", |_| {}).unwrap();
    assert_eq!(reg.get(first).unwrap().s_dev, 1);
    assert_eq!(reg.get(second).unwrap().s_dev, 2);
    assert!(reg.get(first).unwrap().anon_dev);

    assert!(reg.sput(first));
    let reused = reg.sget_anon(b"rootfs", |_| {}).unwrap();
    assert_eq!(reg.get(reused).unwrap().s_dev, 1);
    assert!(reg.sput(second));
    assert!(reg.sput(reused));

    // Fill the explicit superblock table, then verify that a failed anonymous
    // allocation returns its just-acquired ID to the IDA.
    for index in 0..MAX_SUPERBLOCKS {
        let fs_type = [b'a' + index as u8];
        reg.sget(&fs_type, 100 + index as u64, |_| {}).unwrap();
    }
    let expected = reg.get_anon_bdev().unwrap();
    assert_eq!(expected, 1);
    assert!(reg.free_anon_bdev(expected));
    assert_eq!(reg.sget_anon(b"overflow", |_| {}), Err(-ENOMEM));
    assert!(reg.sput(0));
    let recovered = reg.sget_anon(b"recovered", |_| {}).unwrap();
    assert_eq!(reg.get(recovered).unwrap().s_dev, expected);
    assert!(reg.sput(recovered));
}
