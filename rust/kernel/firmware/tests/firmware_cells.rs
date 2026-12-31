//! Host cells for the firmware search over the initramfs
//! cpio (newc parse + fw_path candidate walk).

use kernel_firmware::{
    find_cpio_data, fw_get_filesystem_firmware, parse_cpio_newc, request_firmware,
    unpack_initramfs, FwTable, InitramfsError, ENOENT, ENOSPC,
};

fn hex8(v: u32) -> [u8; 8] {
    let digits = b"0123456789abcdef";
    let mut out = [0u8; 8];
    for i in 0..8 {
        out[i] = digits[((v >> (28 - 4 * i)) & 0xf) as usize];
    }
    out
}

fn test_ctime() -> (i64, i64) {
    (123, 456)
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

#[derive(Clone, Copy)]
struct LinkEntry<'a> {
    name: &'a [u8],
    mode: u32,
    ino: u32,
    major: u32,
    minor: u32,
    nlink: u32,
    data: &'a [u8],
}

fn build_link_archive(entries: &[LinkEntry<'_>]) -> Vec<u8> {
    build_link_archive_with_magic(entries, b"070701", None)
}

fn build_link_archive_with_magic(
    entries: &[LinkEntry<'_>],
    magic: &[u8; 6],
    bad_checksum: Option<usize>,
) -> Vec<u8> {
    build_link_archive_with_meta(entries, magic, bad_checksum, None)
}

fn build_link_archive_with_meta(
    entries: &[LinkEntry<'_>],
    magic: &[u8; 6],
    bad_checksum: Option<usize>,
    metadata: Option<&[(u32, u32, u32)]>,
) -> Vec<u8> {
    let mut out = Vec::new();
    for (index, entry) in entries.iter().enumerate() {
        out.extend_from_slice(magic);
        let mut check = if magic == b"070702" {
            entry
                .data
                .iter()
                .fold(0u32, |sum, &byte| sum.wrapping_add(byte as u32))
        } else {
            0
        };
        if bad_checksum == Some(index) {
            check = check.wrapping_add(1);
        }
        let (uid, gid, mtime) = metadata
            .and_then(|values| values.get(index))
            .copied()
            .unwrap_or((0, 0, 0));
        let fields: [u32; 13] = [
            entry.ino,
            entry.mode,
            uid,
            gid,
            entry.nlink,
            mtime,
            entry.data.len() as u32,
            entry.major,
            entry.minor,
            0,
            0,
            (entry.name.len() + 1) as u32,
            check,
        ];
        for field in fields {
            out.extend_from_slice(&hex8(field));
        }
        out.extend_from_slice(entry.name);
        out.push(0);
        while out.len() % 4 != 0 {
            out.push(0);
        }
        out.extend_from_slice(entry.data);
        while out.len() % 4 != 0 {
            out.push(0);
        }
    }
    out.extend_from_slice(magic);
    for field in [1u32, 0, 0, 0, 1, 0, 0, 0, 0, 0, 0, 11, 0] {
        out.extend_from_slice(&hex8(field));
    }
    out.extend_from_slice(b"TRAILER!!!");
    out.push(0);
    while out.len() % 4 != 0 {
        out.push(0);
    }
    out
}

fn trailer_header_offset(archive: &[u8]) -> usize {
    let name = archive
        .windows(b"TRAILER!!!".len())
        .position(|window| window == b"TRAILER!!!")
        .unwrap();
    name - 110
}

fn truncation_archive() -> Vec<u8> {
    build_archive(&[
        (&b"./init"[..], REGULAR, b"init"),
        (&b"./a"[..], REGULAR, b"first"),
    ])
}

/// Return the last named entry's header, name, and body offsets.  Fixture
/// payloads do not contain their entry names, so the name field is unique.
fn named_entry_layout(archive: &[u8], name: &[u8]) -> (usize, usize, usize) {
    let name_offset = archive
        .windows(name.len())
        .rposition(|window| window == name)
        .unwrap();
    let header = name_offset - 110;
    let name_start = header + 110;
    let namesize = name.len() + 1;
    let data_start = (name_start + namesize + 3) & !3;
    (header, name_start, data_start)
}

fn second_entry_layout(archive: &[u8]) -> (usize, usize, usize) {
    named_entry_layout(archive, b"./a")
}

/// A one-block gzip stream for the small parser fixtures.  The decompressor
/// intentionally does not enforce the trailer, so zero CRC/ISIZE bytes are
/// sufficient and keep this test helper independent of a compression crate.
fn gzip_stored(data: &[u8]) -> Vec<u8> {
    assert!(data.len() <= u16::MAX as usize);
    let len = data.len() as u16;
    let nlen = !len;
    let mut out = vec![0x1f, 0x8b, 0x08, 0, 0, 0, 0, 0, 0, 0x03];
    out.extend_from_slice(&[
        1,
        len as u8,
        (len >> 8) as u8,
        nlen as u8,
        (nlen >> 8) as u8,
    ]);
    out.extend_from_slice(data);
    out.extend_from_slice(&[0; 8]);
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
    assert_eq!(
        bad_table.failure.map(|failure| failure.kind),
        Some(InitramfsError::BadDataChecksum)
    );
    assert_eq!(
        bad_table.failure.unwrap().kind.message(),
        b"bad data checksum"
    );
}

#[test]
fn clean_eof_after_complete_entry_is_accepted() {
    let archive = build_archive(&[(&b"./init"[..], REGULAR, b"#!/bin/sh\n")]);
    let end = trailer_header_offset(&archive);
    let mut table = FwTable::new();
    assert_eq!(parse_cpio_newc(&archive[..end], &mut table), Ok(1));
    assert!(table.find(b"init").is_some());
    assert!(table.failure.is_none());

    for padding in [1, 2, 3, 8] {
        let mut padded = archive[..end].to_vec();
        padded.resize(end + padding, 0);
        let mut padded_table = FwTable::new();
        assert_eq!(parse_cpio_newc(&padded, &mut padded_table), Ok(1));
        assert!(padded_table.find(b"init").is_some());
    }

    let gz = gzip_stored(&archive[..end]);
    let mut output = vec![0; end];
    let mut gzip_table = FwTable::new();
    assert_eq!(unpack_initramfs(&gz, &mut output, &mut gzip_table), Ok(end));
    assert!(gzip_table.find(b"init").is_some());
}

#[test]
fn clean_eof_partial_header_and_name_do_not_create_file() {
    let archive = truncation_archive();
    let (header, name_start, _) = second_entry_layout(&archive);
    for (label, end) in [
        ("header", header + 20),
        ("name", name_start + 2),
        // The name NUL is present, but its aligned name field is not complete.
        ("name-padding", name_start + 4),
    ] {
        let input = &archive[..end];
        let mut output = vec![0; input.len()];
        let mut table = FwTable::new();
        assert_eq!(
            unpack_initramfs(input, &mut output, &mut table),
            Ok(input.len()),
            "{label}"
        );
        assert!(table.find(b"init").is_some(), "{label}");
        assert!(table.find(b"a").is_none(), "{label}");
        assert!(table.failure.is_none(), "{label}");
    }
}

#[test]
fn clean_eof_partial_body_retains_declared_size_and_zero_fill() {
    let archive = truncation_archive();
    let (_, _, data_start) = second_entry_layout(&archive);
    let declared_end = data_start + 5;
    for available in [0usize, 2, 4] {
        let input = &archive[..data_start + available];
        let mut output = vec![0; declared_end];
        let mut table = FwTable::new();
        assert_eq!(
            unpack_initramfs(input, &mut output, &mut table),
            Ok(declared_end),
            "available={available}"
        );
        assert_eq!(&output[..input.len()], input);
        let file = table.find(b"a").unwrap();
        assert_eq!(file.len, 5);
        assert_eq!(file.allocated_len, available);
        assert_eq!(table.archive_len, declared_end);
        let mut expected = [0u8; 5];
        expected[..available].copy_from_slice(&b"first"[..available]);
        assert_eq!(&output[data_start..declared_end], &expected[..]);
        assert!(table.failure.is_none());
    }
}

#[test]
fn clean_eof_partial_body_in_gzip_uses_the_same_zero_fill() {
    let archive = truncation_archive();
    let (_, _, data_start) = second_entry_layout(&archive);
    let input = &archive[..data_start + 2];
    let gz = gzip_stored(input);
    let declared_end = data_start + 5;
    let mut output = vec![0; declared_end];
    let mut table = FwTable::new();
    assert_eq!(
        unpack_initramfs(&gz, &mut output, &mut table),
        Ok(declared_end)
    );
    assert_eq!(table.find(b"a").map(|file| file.len), Some(5));
    assert_eq!(table.find(b"a").unwrap().allocated_len, 2);
    assert_eq!(&output[data_start..declared_end], b"fi\0\0\0");
    assert!(table.failure.is_none());
}

#[test]
fn partial_hardlink_body_shares_zero_filled_extent() {
    let archive = build_link_archive(&[
        LinkEntry {
            name: b"./a",
            mode: REGULAR,
            ino: 7,
            major: 0,
            minor: 0,
            nlink: 2,
            data: b"first",
        },
        LinkEntry {
            name: b"./b",
            mode: REGULAR,
            ino: 7,
            major: 0,
            minor: 0,
            nlink: 2,
            data: b"second",
        },
    ]);
    let (_, _, data_start) = named_entry_layout(&archive, b"./b");
    let input = &archive[..data_start + 2];
    let declared_end = data_start + 6;
    let mut output = vec![0; declared_end];
    let mut table = FwTable::new();
    assert_eq!(
        unpack_initramfs(input, &mut output, &mut table),
        Ok(declared_end)
    );
    let a = table.find(b"a").unwrap();
    let b = table.find(b"b").unwrap();
    assert_eq!(a.inode_id, b.inode_id);
    assert_eq!((a.len, b.len), (6, 6));
    for file in [a, b] {
        assert_eq!(file.allocated_len, 2);
        assert_eq!(&output[file.offset..file.offset + file.len], b"se\0\0\0\0");
    }
    assert!(table.failure.is_none());
}

#[test]
fn failed_partial_hardlink_does_not_require_body_capacity() {
    let archive = build_link_archive(&[
        LinkEntry {
            name: b"./a",
            mode: REGULAR,
            ino: 7,
            major: 0,
            minor: 0,
            nlink: 2,
            data: b"first",
        },
        LinkEntry {
            name: b"./a",
            mode: REGULAR,
            ino: 7,
            major: 0,
            minor: 0,
            nlink: 2,
            data: b"second",
        },
    ]);
    let (_, _, data_start) = named_entry_layout(&archive, b"./a");
    let input = &archive[..data_start + 2];
    let mut output = vec![0; input.len()];
    let mut table = FwTable::new();
    assert_eq!(
        unpack_initramfs(input, &mut output, &mut table),
        Ok(input.len())
    );
    assert!(table.find(b"a").is_none());
    assert_eq!(table.archive_len, input.len());
    assert!(table.failure.is_none());
}

#[test]
fn partial_large_body_allocates_only_the_copied_prefix() {
    let body = vec![b'x'; 5000];
    let archive = build_archive(&[(&b"./a"[..], REGULAR, &body)]);
    let (_, _, data_start) = named_entry_layout(&archive, b"./a");
    let input = &archive[..data_start + 2];
    let declared_end = data_start + body.len();
    let mut output = vec![0; declared_end];
    let mut table = FwTable::new();
    assert_eq!(
        unpack_initramfs(input, &mut output, &mut table),
        Ok(declared_end)
    );
    let file = table.find(b"a").unwrap();
    assert_eq!(file.len, 5000);
    assert_eq!(file.allocated_len, 2);
    assert_eq!(&output[data_start..data_start + 2], b"xx");
    assert!(output[data_start + 2..declared_end]
        .iter()
        .all(|byte| *byte == 0));
}

#[test]
fn partial_body_destination_capacity_is_checked_before_publication() {
    let archive = truncation_archive();
    let (_, _, data_start) = second_entry_layout(&archive);
    let input = &archive[..data_start + 2];
    let mut output = vec![0; input.len()];
    let mut table = FwTable::new();
    assert_eq!(
        unpack_initramfs(input, &mut output, &mut table),
        Err(ENOSPC)
    );
    assert!(table.find(b"init").is_some());
    assert!(table.find(b"a").is_none());
}

#[test]
fn unaligned_nonzero_header_reports_broken_padding() {
    let archive = build_archive(&[(&b"./init"[..], REGULAR, b"#!/bin/sh\n")]);
    let trailer = trailer_header_offset(&archive);
    for padding in [1, 2, 3] {
        let mut bad = archive[..trailer].to_vec();
        bad.resize(trailer + padding, 0);
        bad.extend_from_slice(&archive[trailer..]);
        let mut table = FwTable::new();
        assert_eq!(parse_cpio_newc(&bad, &mut table), Err(-22));
        let failure = table.failure.unwrap();
        assert_eq!(failure.kind, InitramfsError::BrokenPadding);
        assert_eq!(failure.kind.message(), b"broken padding");
        assert!(table.find(b"init").is_some());

        let gz = gzip_stored(&bad);
        let mut output = vec![0; bad.len()];
        let mut gzip_table = FwTable::new();
        assert_eq!(
            unpack_initramfs(&gz, &mut output, &mut gzip_table),
            Err(-22)
        );
        assert_eq!(
            gzip_table.failure.map(|failure| failure.kind),
            Some(InitramfsError::BrokenPadding)
        );
        assert!(gzip_table.find(b"init").is_some());
    }
}

#[test]
fn malformed_header_states_are_preserved() {
    let archive = build_archive(&[(&b"./init"[..], REGULAR, b"#!/bin/sh\n")]);
    let trailer = trailer_header_offset(&archive);
    let cases = [
        (
            b"070707",
            InitramfsError::IncorrectCpioMethod,
            &b"incorrect cpio method used: use -H newc option"[..],
        ),
        (
            b"070700",
            InitramfsError::NoCpioMagic,
            &b"no cpio magic"[..],
        ),
        (
            b"XXXXXX",
            InitramfsError::InvalidMagicAtStart,
            &b"invalid magic at start of compressed archive"[..],
        ),
    ];
    for (magic, kind, message) in cases {
        let mut bad = archive.clone();
        bad[trailer..trailer + 6].copy_from_slice(magic);
        let mut table = FwTable::new();
        assert_eq!(parse_cpio_newc(&bad, &mut table), Err(-22));
        let failure = table.failure.unwrap();
        assert_eq!(failure.kind, kind);
        assert_eq!(failure.kind.message(), message);
        assert!(table.find(b"init").is_some());
    }

    // Every header field goes through hex2bin in the pinned parser, including
    // fields which the firmware file table does not consume.
    for offset in [6, 14, 102] {
        let mut bad = archive.clone();
        bad[trailer + offset] = b'X';
        let mut table = FwTable::new();
        assert_eq!(parse_cpio_newc(&bad, &mut table), Err(-22));
        assert_eq!(
            table.failure.map(|failure| failure.kind),
            Some(InitramfsError::DamagedHeader)
        );
        assert!(table.find(b"init").is_some());
    }
}

#[test]
fn unterminated_name_retains_its_diagnostic_location() {
    let archive = build_archive(&[(&b"./init"[..], REGULAR, b"#!/bin/sh\n")]);
    let trailer = trailer_header_offset(&archive);
    let name_start = trailer + 110;
    let mut bad = archive;
    bad[name_start + 10] = b'X';
    let mut table = FwTable::new();
    assert_eq!(parse_cpio_newc(&bad, &mut table), Err(-22));
    let failure = table.failure.unwrap();
    assert_eq!(failure.kind, InitramfsError::MalformedArchive);
    let name = failure.name.unwrap();
    assert_eq!(name.offset, name_start);
    assert_eq!(name.len, 11);
    assert!(!name.symlink);
    assert_eq!(&bad[name.offset..name.offset + name.len], b"TRAILER!!!X");
    assert!(table.find(b"init").is_some());
}

#[test]
fn symlink_name_diagnostic_is_distinguished() {
    let archive = build_archive(&[(&b"./link"[..], 0o120777, b"target")]);
    let mut bad = archive;
    bad[110 + 6] = b'X';
    let mut table = FwTable::new();
    assert_eq!(parse_cpio_newc(&bad, &mut table), Err(-22));
    let failure = table.failure.unwrap();
    assert_eq!(failure.kind, InitramfsError::MalformedArchive);
    assert!(failure.name.unwrap().symlink);
}

#[test]
fn compressed_boundary_uses_flush_buffer_diagnostic() {
    let archive = build_archive(&[(&b"./init"[..], REGULAR, b"#!/bin/sh\n")]);
    let trailer = trailer_header_offset(&archive);
    let mut bad = archive;
    bad[trailer..trailer + 6].copy_from_slice(b"XXXXXX");
    let gz = gzip_stored(&bad);
    let mut output = vec![0; bad.len()];
    let mut table = FwTable::new();
    assert_eq!(unpack_initramfs(&gz, &mut output, &mut table), Err(-22));
    assert_eq!(
        table.failure.map(|failure| failure.kind),
        Some(InitramfsError::JunkWithinCompressedArchive)
    );
    assert!(table.find(b"init").is_some());
}

#[test]
fn trailing_data_is_parsed_after_trailer() {
    let archive = build_archive(&[(&b"./init"[..], REGULAR, b"#!/bin/sh\n")]);
    let mut bad = archive.clone();
    bad.push(b'X');
    let mut table = FwTable::new();
    assert_eq!(parse_cpio_newc(&bad, &mut table), Err(-22));
    assert_eq!(
        table.failure.map(|failure| failure.kind),
        Some(InitramfsError::InvalidMagicAtStart)
    );
    assert!(table.find(b"init").is_some());

    let gz = gzip_stored(&bad);
    let mut output = vec![0; bad.len()];
    let mut gzip_table = FwTable::new();
    assert_eq!(
        unpack_initramfs(&gz, &mut output, &mut gzip_table),
        Err(-22)
    );
    assert_eq!(
        gzip_table.failure.map(|failure| failure.kind),
        Some(InitramfsError::JunkWithinCompressedArchive)
    );

    for (magic, kind) in [
        (b"070707", InitramfsError::IncorrectCpioMethod),
        (b"070700", InitramfsError::NoCpioMagic),
    ] {
        let mut bad = archive.clone();
        bad.extend_from_slice(magic);
        bad.resize(bad.len() + 104, 0);
        let mut table = FwTable::new();
        assert_eq!(parse_cpio_newc(&bad, &mut table), Err(-22));
        assert_eq!(table.failure.map(|failure| failure.kind), Some(kind));
        assert!(table.find(b"init").is_some());

        let gz = gzip_stored(&bad);
        let mut output = vec![0; bad.len()];
        let mut gzip_table = FwTable::new();
        assert_eq!(
            unpack_initramfs(&gz, &mut output, &mut gzip_table),
            Err(-22)
        );
        assert_eq!(gzip_table.failure.map(|failure| failure.kind), Some(kind));
    }
}

#[test]
fn concatenated_archives_and_prefixed_trailer_name_are_distinguished() {
    let first = build_archive(&[(&b"./init"[..], REGULAR, b"first")]);
    let second = build_archive(&[(&b"./second"[..], REGULAR, b"second")]);
    let mut combined = first;
    combined.extend_from_slice(&second);
    let mut table = FwTable::new();
    assert_eq!(parse_cpio_newc(&combined, &mut table), Ok(2));
    assert!(table.find(b"init").is_some());
    assert!(table.find(b"second").is_some());

    let prefixed = build_archive(&[(&b"./TRAILER!!!"[..], REGULAR, b"x")]);
    let mut prefixed_table = FwTable::new();
    assert_eq!(parse_cpio_newc(&prefixed, &mut prefixed_table), Ok(1));
    assert!(prefixed_table.find(b"TRAILER!!!").is_some());
}

#[test]
fn duplicate_regular_entries_replace_and_type_changes_remove() {
    let duplicate = build_archive(&[
        (&b"./x"[..], REGULAR, b"first"),
        (&b"./x"[..], REGULAR, b"second"),
    ]);
    let mut table = FwTable::new();
    assert_eq!(parse_cpio_newc(&duplicate, &mut table), Ok(2));
    assert_eq!(table.n_files, 1);
    let file = table.find(b"x").unwrap();
    assert_eq!(file.len, 6);
    assert_eq!(&duplicate[file.offset..file.offset + file.len], b"second");

    let removed = build_archive(&[(&b"./x"[..], REGULAR, b"first"), (&b"./x"[..], DIR, b"")]);
    let mut removed_table = FwTable::new();
    assert_eq!(parse_cpio_newc(&removed, &mut removed_table), Ok(1));
    assert_eq!(removed_table.n_files, 0);
    assert!(removed_table.find(b"x").is_none());

    let recreated = build_archive(&[
        (&b"./x"[..], REGULAR, b"first"),
        (&b"./x"[..], DIR, b""),
        (&b"./x"[..], REGULAR, b"last"),
    ]);
    let mut recreated_table = FwTable::new();
    assert_eq!(parse_cpio_newc(&recreated, &mut recreated_table), Ok(2));
    assert_eq!(recreated_table.n_files, 1);
    let file = recreated_table.find(b"x").unwrap();
    assert_eq!(&recreated[file.offset..file.offset + file.len], b"last");
}

#[test]
fn hardlinks_share_content_and_empty_body_preserves_it() {
    let archive = build_link_archive(&[
        LinkEntry {
            name: b"./a",
            mode: REGULAR,
            ino: 7,
            major: 2,
            minor: 3,
            nlink: 2,
            data: b"first",
        },
        LinkEntry {
            name: b"./b",
            mode: REGULAR,
            ino: 7,
            major: 2,
            minor: 3,
            nlink: 2,
            data: b"second",
        },
        LinkEntry {
            name: b"./empty",
            mode: REGULAR,
            ino: 7,
            major: 2,
            minor: 3,
            nlink: 2,
            data: b"",
        },
    ]);
    let mut table = FwTable::new();
    assert_eq!(parse_cpio_newc(&archive, &mut table), Ok(3));
    assert_eq!(table.n_files, 3);
    for name in [b"a".as_slice(), b"b".as_slice(), b"empty".as_slice()] {
        let file = table.find(name).unwrap();
        assert_eq!(&archive[file.offset..file.offset + file.len], b"second");
    }
    let a = table.find(b"a").unwrap();
    let b = table.find(b"b").unwrap();
    let empty = table.find(b"empty").unwrap();
    assert_eq!(a.inode_id, b.inode_id);
    assert_eq!(a.inode_id, empty.inode_id);
    for file in [a, b, empty] {
        assert_eq!(file.nlink, 3);
        assert!(file.linked);
    }
}

#[test]
fn superblock_device_is_distinct_from_archive_identity() {
    let archive = build_link_archive(&[
        LinkEntry {
            name: b"./a",
            mode: REGULAR,
            ino: 7,
            major: 2,
            minor: 3,
            nlink: 2,
            data: b"first",
        },
        LinkEntry {
            name: b"./b",
            mode: REGULAR,
            ino: 7,
            major: 2,
            minor: 3,
            nlink: 2,
            data: b"second",
        },
    ]);
    let mut table = FwTable::new();
    table.superblock_dev = 0x123;
    assert_eq!(parse_cpio_newc(&archive, &mut table), Ok(2));
    for name in [b"a".as_slice(), b"b".as_slice()] {
        let file = table.find(name).unwrap();
        assert_eq!(file.dev, 0x123);
        assert_eq!((file.major, file.minor), (2, 3));
    }
}

#[test]
fn hardlink_firmware_consumer_and_gzip_share_content() {
    let archive = build_link_archive(&[
        LinkEntry {
            name: b"./lib/firmware/a",
            mode: REGULAR,
            ino: 7,
            major: 0,
            minor: 0,
            nlink: 2,
            data: b"first",
        },
        LinkEntry {
            name: b"./lib/firmware/b",
            mode: REGULAR,
            ino: 7,
            major: 0,
            minor: 0,
            nlink: 2,
            data: b"second",
        },
    ]);
    let mut table = FwTable::new();
    assert_eq!(parse_cpio_newc(&archive, &mut table), Ok(2));
    for name in [b"a".as_slice(), b"b".as_slice()] {
        assert_eq!(
            fw_get_filesystem_firmware(&table, &archive, name),
            Ok(&b"second"[..])
        );
    }

    let gz = gzip_stored(&archive);
    let mut output = vec![0; archive.len()];
    let mut gzip_table = FwTable::new();
    unpack_initramfs(&gz, &mut output, &mut gzip_table).unwrap();
    for name in [b"a".as_slice(), b"b".as_slice()] {
        assert_eq!(
            fw_get_filesystem_firmware(&gzip_table, &output, name),
            Ok(&b"second"[..])
        );
    }
}

#[test]
fn hardlink_replaces_existing_destination() {
    let archive = build_link_archive(&[
        LinkEntry {
            name: b"./old",
            mode: REGULAR,
            ino: 7,
            major: 0,
            minor: 0,
            nlink: 2,
            data: b"old",
        },
        LinkEntry {
            name: b"./x",
            mode: REGULAR,
            ino: 8,
            major: 0,
            minor: 0,
            nlink: 1,
            data: b"dest",
        },
        LinkEntry {
            name: b"./x",
            mode: REGULAR,
            ino: 7,
            major: 0,
            minor: 0,
            nlink: 2,
            data: b"new",
        },
    ]);
    let mut table = FwTable::new();
    assert_eq!(parse_cpio_newc(&archive, &mut table), Ok(3));
    assert_eq!(table.n_files, 2);
    for name in [b"old".as_slice(), b"x".as_slice()] {
        let file = table.find(name).unwrap();
        assert_eq!(&archive[file.offset..file.offset + file.len], b"new");
    }
}

#[test]
fn nlink_one_replacement_updates_existing_hardlink_group() {
    let archive = build_link_archive(&[
        LinkEntry {
            name: b"./a",
            mode: REGULAR,
            ino: 7,
            major: 0,
            minor: 0,
            nlink: 2,
            data: b"first",
        },
        LinkEntry {
            name: b"./b",
            mode: REGULAR,
            ino: 7,
            major: 0,
            minor: 0,
            nlink: 2,
            data: b"second",
        },
        LinkEntry {
            name: b"./a",
            mode: REGULAR,
            ino: 7,
            major: 0,
            minor: 0,
            nlink: 1,
            data: b"third",
        },
    ]);
    let mut table = FwTable::new();
    assert_eq!(parse_cpio_newc(&archive, &mut table), Ok(3));
    assert_eq!(table.n_files, 2);
    for name in [b"a".as_slice(), b"b".as_slice()] {
        let file = table.find(name).unwrap();
        assert_eq!(&archive[file.offset..file.offset + file.len], b"third");
    }
}

#[test]
fn hardlink_identity_requires_device_and_trailer_epoch() {
    let different_device = build_link_archive(&[
        LinkEntry {
            name: b"./a",
            mode: REGULAR,
            ino: 7,
            major: 1,
            minor: 0,
            nlink: 2,
            data: b"first",
        },
        LinkEntry {
            name: b"./b",
            mode: REGULAR,
            ino: 7,
            major: 2,
            minor: 0,
            nlink: 2,
            data: b"second",
        },
    ]);
    let mut table = FwTable::new();
    assert_eq!(parse_cpio_newc(&different_device, &mut table), Ok(2));
    let a = table.find(b"a").unwrap();
    let b = table.find(b"b").unwrap();
    assert_eq!(&different_device[a.offset..a.offset + a.len], b"first");
    assert_eq!(&different_device[b.offset..b.offset + b.len], b"second");

    let first = build_link_archive(&[LinkEntry {
        name: b"./a",
        mode: REGULAR,
        ino: 7,
        major: 0,
        minor: 0,
        nlink: 2,
        data: b"old",
    }]);
    let second = build_link_archive(&[LinkEntry {
        name: b"./b",
        mode: REGULAR,
        ino: 7,
        major: 0,
        minor: 0,
        nlink: 2,
        data: b"new",
    }]);
    let mut combined = first;
    combined.extend_from_slice(&second);
    let mut epoch_table = FwTable::new();
    assert_eq!(parse_cpio_newc(&combined, &mut epoch_table), Ok(2));
    let a = epoch_table.find(b"a").unwrap();
    let b = epoch_table.find(b"b").unwrap();
    assert_eq!(&combined[a.offset..a.offset + a.len], b"old");
    assert_eq!(&combined[b.offset..b.offset + b.len], b"new");
}

#[test]
fn zero_nlink_does_not_create_a_hardlink() {
    let archive = build_link_archive(&[
        LinkEntry {
            name: b"./a",
            mode: REGULAR,
            ino: 7,
            major: 0,
            minor: 0,
            nlink: 2,
            data: b"old",
        },
        LinkEntry {
            name: b"./b",
            mode: REGULAR,
            ino: 7,
            major: 0,
            minor: 0,
            nlink: 0,
            data: b"new",
        },
    ]);
    let mut table = FwTable::new();
    assert_eq!(parse_cpio_newc(&archive, &mut table), Ok(2));
    let a = table.find(b"a").unwrap();
    let b = table.find(b"b").unwrap();
    assert_eq!(&archive[a.offset..a.offset + a.len], b"old");
    assert_eq!(&archive[b.offset..b.offset + b.len], b"new");
}

#[test]
fn hardlink_uses_source_path_current_inode_after_replacement() {
    let archive = build_link_archive(&[
        LinkEntry {
            name: b"./old",
            mode: REGULAR,
            ino: 7,
            major: 0,
            minor: 0,
            nlink: 2,
            data: b"old",
        },
        LinkEntry {
            name: b"./x",
            mode: REGULAR,
            ino: 8,
            major: 0,
            minor: 0,
            nlink: 1,
            data: b"dest",
        },
        LinkEntry {
            name: b"./old",
            mode: REGULAR,
            ino: 9,
            major: 0,
            minor: 0,
            nlink: 1,
            data: b"replacement",
        },
        LinkEntry {
            name: b"./new",
            mode: REGULAR,
            ino: 7,
            major: 0,
            minor: 0,
            nlink: 2,
            data: b"last",
        },
    ]);
    let mut table = FwTable::new();
    assert_eq!(parse_cpio_newc(&archive, &mut table), Ok(4));
    assert_eq!(table.n_files, 3);
    for name in [b"old".as_slice(), b"new".as_slice()] {
        let file = table.find(name).unwrap();
        assert_eq!(&archive[file.offset..file.offset + file.len], b"last");
    }
    let destination = table.find(b"x").unwrap();
    assert_eq!(
        &archive[destination.offset..destination.offset + destination.len],
        b"dest"
    );
}

#[test]
fn ordinary_reused_header_identity_does_not_join_hardlink_group() {
    let archive = build_link_archive(&[
        LinkEntry {
            name: b"./a",
            mode: REGULAR,
            ino: 7,
            major: 0,
            minor: 0,
            nlink: 2,
            data: b"a",
        },
        LinkEntry {
            name: b"./b",
            mode: REGULAR,
            ino: 7,
            major: 0,
            minor: 0,
            nlink: 1,
            data: b"b",
        },
        LinkEntry {
            name: b"./c",
            mode: REGULAR,
            ino: 7,
            major: 0,
            minor: 0,
            nlink: 2,
            data: b"c",
        },
    ]);
    let mut table = FwTable::new();
    assert_eq!(parse_cpio_newc(&archive, &mut table), Ok(3));
    let a = table.find(b"a").unwrap();
    let b = table.find(b"b").unwrap();
    let c = table.find(b"c").unwrap();
    assert_eq!(&archive[a.offset..a.offset + a.len], b"c");
    assert_eq!(&archive[b.offset..b.offset + b.len], b"b");
    assert_eq!(&archive[c.offset..c.offset + c.len], b"c");
    assert_eq!(a.inode_id, c.inode_id);
    assert_ne!(a.inode_id, b.inode_id);
    assert_eq!(a.nlink, 2);
    assert_eq!(b.nlink, 1);
    assert_eq!(c.nlink, 2);
}

#[test]
fn trailer_epochs_do_not_share_later_writes() {
    let mut archive = build_link_archive(&[LinkEntry {
        name: b"./a",
        mode: REGULAR,
        ino: 7,
        major: 0,
        minor: 0,
        nlink: 2,
        data: b"old",
    }]);
    archive.extend_from_slice(&build_link_archive(&[LinkEntry {
        name: b"./b",
        mode: REGULAR,
        ino: 7,
        major: 0,
        minor: 0,
        nlink: 2,
        data: b"new",
    }]));
    archive.extend_from_slice(&build_link_archive(&[LinkEntry {
        name: b"./c",
        mode: REGULAR,
        ino: 7,
        major: 0,
        minor: 0,
        nlink: 2,
        data: b"c",
    }]));
    archive.extend_from_slice(&build_link_archive(&[LinkEntry {
        name: b"./b",
        mode: REGULAR,
        ino: 7,
        major: 0,
        minor: 0,
        nlink: 1,
        data: b"replacement",
    }]));
    let mut table = FwTable::new();
    assert_eq!(parse_cpio_newc(&archive, &mut table), Ok(4));
    assert_eq!(table.n_files, 3);
    let a = table.find(b"a").unwrap();
    let b = table.find(b"b").unwrap();
    let c = table.find(b"c").unwrap();
    assert_eq!(&archive[a.offset..a.offset + a.len], b"old");
    assert_eq!(&archive[b.offset..b.offset + b.len], b"replacement");
    assert_eq!(&archive[c.offset..c.offset + c.len], b"c");
    assert_ne!(a.inode_id, b.inode_id);
    assert_ne!(a.inode_id, c.inode_id);
    assert_ne!(b.inode_id, c.inode_id);
    for file in [a, b, c] {
        assert_eq!(file.nlink, 1);
        assert!(!file.linked);
    }
}

#[test]
fn failed_hardlink_removes_destination_and_skips_crc() {
    let archive = build_link_archive_with_magic(
        &[
            LinkEntry {
                name: b"./a",
                mode: REGULAR,
                ino: 7,
                major: 0,
                minor: 0,
                nlink: 2,
                data: b"old",
            },
            LinkEntry {
                name: b"./dest",
                mode: REGULAR,
                ino: 8,
                major: 0,
                minor: 0,
                nlink: 1,
                data: b"dest",
            },
            LinkEntry {
                name: b"./a",
                mode: 0o040000,
                ino: 9,
                major: 0,
                minor: 0,
                nlink: 1,
                data: b"",
            },
            LinkEntry {
                name: b"./dest",
                mode: REGULAR,
                ino: 7,
                major: 0,
                minor: 0,
                nlink: 2,
                data: b"new",
            },
        ],
        b"070702",
        Some(3),
    );
    let mut table = FwTable::new();
    assert_eq!(parse_cpio_newc(&archive, &mut table), Ok(3));
    assert_eq!(table.n_files, 0);
    assert!(table.find(b"a").is_none());
    assert!(table.find(b"dest").is_none());
    assert!(table.failure.is_none());
}

#[test]
fn hardlink_metadata_updates_the_shared_inode() {
    let archive = build_link_archive_with_meta(
        &[
            LinkEntry {
                name: b"./a",
                mode: REGULAR,
                ino: 7,
                major: 0,
                minor: 0,
                nlink: 2,
                data: b"first",
            },
            LinkEntry {
                name: b"./b",
                mode: REGULAR,
                ino: 7,
                major: 0,
                minor: 0,
                nlink: 2,
                data: b"second",
            },
        ],
        b"070701",
        None,
        Some(&[(123, 456, 789), (321, 654, 987)]),
    );
    let mut table = FwTable::new();
    table.ctime_clock = Some(test_ctime);
    assert_eq!(parse_cpio_newc(&archive, &mut table), Ok(2));
    for name in [b"a".as_slice(), b"b".as_slice()] {
        let file = table.find(name).unwrap();
        assert_eq!((file.uid, file.gid, file.mtime), (321, 654, 987));
        assert_eq!((file.ctime_sec, file.ctime_nsec), (123, 456));
        assert_eq!(&archive[file.offset..file.offset + file.len], b"second");
    }
}

#[test]
fn gzip_errors_keep_partial_output_and_pinned_messages() {
    let archive = build_archive(&[(&b"./init"[..], REGULAR, b"#!/bin/sh\n")]);
    let gz = gzip_stored(&archive);
    let truncated = &gz[..gz.len() - 20];
    let mut output = vec![0; archive.len()];
    let mut table = FwTable::new();
    assert_eq!(
        unpack_initramfs(truncated, &mut output, &mut table),
        Err(-22)
    );
    assert_eq!(
        table.failure.map(|failure| failure.kind),
        Some(InitramfsError::ReadError)
    );
    assert!(table.find(b"init").is_some());

    let mut corrupt = gz.clone();
    corrupt[13] ^= 0xff; // stored-block NLEN no longer matches LEN
    let mut corrupt_table = FwTable::new();
    assert_eq!(
        unpack_initramfs(&corrupt, &mut output, &mut corrupt_table),
        Err(-22)
    );
    assert_eq!(
        corrupt_table.failure.map(|failure| failure.kind),
        Some(InitramfsError::UncompressionError)
    );

    let mut short_table = FwTable::new();
    assert_eq!(
        unpack_initramfs(&[0x1f, 0x8b, 0x08], &mut [0u8; 16], &mut short_table),
        Err(-22)
    );
    assert_eq!(
        short_table.failure.map(|failure| failure.kind),
        Some(InitramfsError::NotAGzipFile)
    );

    let mut bad_cm = gz.clone();
    bad_cm[2] = 7;
    let mut bad_cm_table = FwTable::new();
    assert_eq!(
        unpack_initramfs(&bad_cm, &mut output, &mut bad_cm_table),
        Err(-22)
    );
    assert_eq!(
        bad_cm_table.failure.map(|failure| failure.kind),
        Some(InitramfsError::NotAGzipFile)
    );
}
