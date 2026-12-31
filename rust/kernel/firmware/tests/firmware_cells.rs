//! Host cells for the firmware search over the initramfs
//! cpio (newc parse + fw_path candidate walk).

use kernel_firmware::{
    find_cpio_data, fw_get_filesystem_firmware, parse_cpio_newc, request_firmware,
    unpack_initramfs, FwTable, ENOENT,
};

fn hex8(v: u32) -> [u8; 8] {
    let digits = b"0123456789abcdef";
    let mut out = [0u8; 8];
    for i in 0..8 {
        out[i] = digits[((v >> (28 - 4 * i)) & 0xf) as usize];
    }
    out
}

/// Build a newc archive from (name, mode, data) entries.
fn build_archive(entries: &[(&[u8], u32, &[u8])]) -> Vec<u8> {
    build_archive_with_magic(entries, b"070701")
}

fn build_archive_with_magic(entries: &[(&[u8], u32, &[u8])], magic: &[u8; 6]) -> Vec<u8> {
    let mut out = Vec::new();
    for (name, mode, data) in entries {
        out.extend_from_slice(magic);
        let check = if magic == b"070702" {
            data.iter()
                .fold(0u32, |sum, &byte| sum.wrapping_add(byte as u32))
        } else {
            0
        };
        let fields: [u32; 13] = [
            1,     // ino
            *mode, // mode
            0,     // uid
            0,     // gid
            1,     // nlink
            0,     // mtime
            data.len() as u32,
            0, // devmajor
            0, // devminor
            0, // rdevmajor
            0, // rdevminor
            (name.len() + 1) as u32,
            check,
        ];
        for f in fields {
            out.extend_from_slice(&hex8(f));
        }
        out.extend_from_slice(name);
        out.push(0);
        while out.len() % 4 != 0 {
            out.push(0);
        }
        out.extend_from_slice(data);
        while out.len() % 4 != 0 {
            out.push(0);
        }
    }
    // TRAILER!!!
    out.extend_from_slice(magic);
    for f in [1u32, 0, 0, 0, 1, 0, 0, 0, 0, 0, 0, 11, 0] {
        out.extend_from_slice(&hex8(f));
    }
    out.extend_from_slice(b"TRAILER!!!");
    out.push(0);
    while out.len() % 4 != 0 {
        out.push(0);
    }
    out
}

const REGULAR: u32 = 0o100644;
const DIR: u32 = 0o40755;

#[test]
fn fixture_shaped_archive_searches_miss() {
    // The fixture initramfs: only ./init. regulatory.db is
    // absent from every fw_path candidate -> -ENOENT (-2).
    let archive = build_archive(&[(&b"./init"[..], REGULAR, b"#!/bin/sh\n")]);
    let mut table = FwTable::new();
    assert_eq!(parse_cpio_newc(&archive, &mut table), Ok(1));
    assert_eq!(table.n_files, 1);
    assert_eq!(
        fw_get_filesystem_firmware(&table, &archive, b"regulatory.db"),
        Err(ENOENT)
    );
}

#[test]
fn fw_path_candidates_in_upstream_order() {
    let archive = build_archive(&[
        (&b"./lib/firmware/regulatory.db"[..], REGULAR, b"plain"),
        (
            &b"./lib/firmware/7.3.9/regulatory.db"[..],
            REGULAR,
            b"release",
        ),
        (
            &b"./lib/firmware/updates/regulatory.db"[..],
            REGULAR,
            b"updates",
        ),
    ]);
    let mut table = FwTable::new();
    parse_cpio_newc(&archive, &mut table).unwrap();
    // updates/<release> is first, then updates, then
    // <release>, then plain: the updates file wins here
    // only if the release file is absent; add one and
    // check precedence.
    assert_eq!(
        fw_get_filesystem_firmware(&table, &archive, b"regulatory.db"),
        Ok(&b"updates"[..])
    );
    let archive2 = build_archive(&[
        (
            &b"./lib/firmware/updates/7.3.9/regulatory.db"[..],
            REGULAR,
            b"u-rel",
        ),
        (
            &b"./lib/firmware/updates/regulatory.db"[..],
            REGULAR,
            b"updates",
        ),
    ]);
    let mut table2 = FwTable::new();
    parse_cpio_newc(&archive2, &mut table2).unwrap();
    assert_eq!(
        fw_get_filesystem_firmware(&table2, &archive2, b"regulatory.db"),
        Ok(&b"u-rel"[..])
    );
}

#[test]
fn directories_are_not_candidates_and_dotdot_is_refused() {
    let archive = build_archive(&[(&b"./lib/firmware"[..], DIR, b"")]);
    let mut table = FwTable::new();
    parse_cpio_newc(&archive, &mut table).unwrap();
    assert_eq!(table.n_files, 0);
    assert_eq!(
        request_firmware(&table, &archive, b"../etc/shadow"),
        Err(-22)
    );
}

#[test]
fn early_cpio_walk_uses_the_exact_directory_and_next_offset() {
    let archive = build_archive(&[
        (&b"kernel/firmware/acpi/FACP"[..], REGULAR, b"table"),
        (&b"./init"[..], REGULAR, b"#!/bin/sh\n"),
    ]);
    let mut next = 0;
    let file = find_cpio_data(b"kernel/firmware/acpi/", &archive, &mut next).unwrap();
    assert_eq!(file.name, b"FACP");
    assert_eq!(file.data, b"table");
    assert!(next > 0 && next <= archive.len());

    let remaining = &archive[next..];
    let mut next_again = 0;
    assert!(find_cpio_data(b"kernel/firmware/acpi/", remaining, &mut next_again).is_none());
    // The early ACPI directory does not silently accept a leading ./ prefix.
    let dotted = build_archive(&[(&b"./kernel/firmware/acpi/FACP"[..], REGULAR, b"table")]);
    let mut dotted_next = 0;
    assert!(find_cpio_data(b"kernel/firmware/acpi/", &dotted, &mut dotted_next).is_none());
}

#[test]
fn uncompressed_initramfs_is_accepted() {
    let archive = build_archive(&[(&b"./init"[..], REGULAR, b"#!/bin/sh\n")]);
    let mut table = FwTable::new();
    let mut output = vec![0u8; archive.len()];
    assert_eq!(
        unpack_initramfs(&archive, &mut output, &mut table),
        Ok(archive.len())
    );
    assert_eq!(output, archive);
    assert_eq!(table.n_files, 1);
    assert_eq!(table.find(b"init").map(|f| f.len), Some(10));
}

#[test]
fn malformed_archive_is_einval() {
    let mut table = FwTable::new();
    assert_eq!(parse_cpio_newc(b"not a cpio", &mut table), Err(-22));
    let mut bad = build_archive(&[(&b"./x"[..], REGULAR, b"data")]);
    bad[0] = b'X';
    let mut table2 = FwTable::new();
    assert_eq!(parse_cpio_newc(&bad, &mut table2), Err(-22));
}

#[test]
fn crc_newc_archive_is_accepted_and_checksum_is_verified() {
    let archive = build_archive_with_magic(&[(&b"./x"[..], REGULAR, b"data")], b"070702");
    let mut table = FwTable::new();
    assert_eq!(parse_cpio_newc(&archive, &mut table), Ok(1));
    assert_eq!(table.find(b"x").map(|file| file.len), Some(4));
    assert!(!table.checksum_error);
    assert_eq!(table.archive_len, archive.len());

    let mut bad = archive;
    bad[102..110].copy_from_slice(&hex8(0));
    let mut bad_table = FwTable::new();
    assert_eq!(parse_cpio_newc(&bad, &mut bad_table), Err(-22));
    assert!(bad_table.checksum_error);
    assert_eq!(bad_table.archive_len, bad.len());
    assert!(bad_table.find(b"x").is_some());
}
