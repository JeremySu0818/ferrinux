//! Mutable initramfs extent cells.

use kernel_firmware::data::{FwDataIo, FwDataTable};
use kernel_firmware::{FwFile, FwTable, ENOSPC};

fn table(entries: &[(u64, usize, usize)]) -> FwTable {
    let mut table = FwTable::new();
    for (index, (inode_id, offset, len)) in entries.iter().enumerate() {
        let mut file = FwFile::empty();
        file.inode_id = *inode_id;
        file.offset = *offset;
        file.len = *len;
        file.allocated_len = *len;
        file.name[0] = b'a' + index as u8;
        file.name_len = 1;
        table.files[index] = Some(file);
    }
    table.n_files = entries.len();
    table
}

#[test]
fn writes_share_inode_and_move_later_extents() {
    let mut bytes = [0u8; 64];
    bytes[..5].copy_from_slice(b"first");
    bytes[5..11].copy_from_slice(b"second");
    let mut used = 11;
    let mut table = table(&[(1, 0, 5), (1, 0, 5), (2, 5, 6)]);
    let mut data = FwDataTable::new();
    let mut io = FwDataIo::new(&mut table, &mut bytes, &mut used);

    data.write(&mut io, 1, 0, b"XY", (10, 20)).unwrap();
    assert_eq!(&io.bytes[11..16], b"XYrst");
    assert_eq!(io.table.files[0].unwrap().offset, 11);
    assert_eq!(io.table.files[1].unwrap().offset, 11);
    assert_eq!(io.table.files[0].unwrap().mtime, 10);
    assert_eq!(io.table.files[1].unwrap().ctime_nsec, 20);

    data.write(&mut io, 2, 0, b"Z", (11, 21)).unwrap();
    assert_eq!(&io.bytes[16..22], b"Zecond");
    data.write(&mut io, 1, 5, b"Q", (12, 22)).unwrap();
    assert_eq!(&io.bytes[11..17], b"XYrstQ");
    assert_eq!(&io.bytes[17..23], b"Zecond");
    assert_eq!(io.table.files[2].unwrap().offset, 17);
    assert_eq!(io.table.files[2].unwrap().len, 6);
    assert_eq!(io.table.files[0].unwrap().len, 6);
    assert_eq!(io.table.files[0].unwrap().allocated_len, 6);
    assert_eq!(io.table.files[0].unwrap().mtime, 12);
    assert_eq!(io.table.files[2].unwrap().mtime, 11);
}

#[test]
fn growth_beyond_eof_zero_fills_the_gap() {
    let mut bytes = [0u8; 32];
    bytes[..2].copy_from_slice(b"ab");
    let mut used = 2;
    let mut table = table(&[(1, 0, 2)]);
    let mut data = FwDataTable::new();
    let mut io = FwDataIo::new(&mut table, &mut bytes, &mut used);
    data.write(&mut io, 1, 4, b"Z", (1, 2)).unwrap();
    assert_eq!(&io.bytes[2..7], b"ab\0\0Z");
    assert_eq!(io.table.files[0].unwrap().len, 5);
    assert_eq!(io.table.files[0].unwrap().allocated_len, 5);
    assert_eq!(io.table.files[0].unwrap().offset, 2);
}

#[test]
fn truncate_shrinks_then_regrows_and_zero_truncate_is_reusable() {
    let mut bytes = [0u8; 32];
    bytes[..5].copy_from_slice(b"first");
    let mut used = 5;
    let mut table = table(&[(1, 0, 5)]);
    let mut data = FwDataTable::new();
    let mut io = FwDataIo::new(&mut table, &mut bytes, &mut used);
    data.truncate(&mut io, 1, 2, (3, 4)).unwrap();
    assert_eq!(&io.bytes[5..7], b"fi");
    assert_eq!(io.table.files[0].unwrap().len, 2);
    assert_eq!(io.table.files[0].unwrap().allocated_len, 2);
    data.truncate(&mut io, 1, 4, (5, 6)).unwrap();
    assert_eq!(&io.bytes[5..9], b"fi\0\0");
    assert_eq!(io.table.files[0].unwrap().len, 4);
    assert_eq!(io.table.files[0].unwrap().allocated_len, 2);
    data.truncate(&mut io, 1, 0, (7, 8)).unwrap();
    assert_eq!(io.table.files[0].unwrap().len, 0);
    assert_eq!(io.table.files[0].unwrap().allocated_len, 0);
    data.write(&mut io, 1, 0, b"Q", (9, 10)).unwrap();
    assert_eq!(io.bytes[io.table.files[0].unwrap().offset], b'Q');
    assert_eq!(io.table.files[0].unwrap().len, 1);
    assert_eq!(io.table.files[0].unwrap().allocated_len, 1);
}

#[test]
fn capacity_failure_preserves_bytes_and_metadata() {
    let mut bytes = [0u8; 8];
    bytes[..5].copy_from_slice(b"first");
    let original = bytes;
    let mut used = 5;
    let mut table = table(&[(1, 0, 5)]);
    let original_file = table.files[0].unwrap();
    let mut data = FwDataTable::new();
    let mut io = FwDataIo::new(&mut table, &mut bytes, &mut used);
    assert_eq!(data.write(&mut io, 1, 4, b"ZZ", (9, 9)), Err(ENOSPC));
    assert_eq!(*io.used, 5);
    assert_eq!(&io.bytes[..], &original[..]);
    assert_eq!(io.table.files[0].unwrap(), original_file);
}
