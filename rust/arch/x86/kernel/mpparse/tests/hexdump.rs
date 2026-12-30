// SPDX-License-Identifier: GPL-2.0-only
//! Host regressions for the pinned `print_hex_dump` row format.

use mpparse::HexDumpLine;

#[test]
fn hex_dump_rows_match_pinned_format() {
    let full: Vec<u8> = (0..16).collect();
    let line = HexDumpLine::new(&full).unwrap();
    assert_eq!(line.as_bytes().len(), 65);
    assert_eq!(
        line.as_bytes(),
        b"00 01 02 03 04 05 06 07 08 09 0a 0b 0c 0d 0e 0f  ................"
    );

    let line = HexDumpLine::new(b"PCMP\x00\x01ABC\x7f").unwrap();
    assert_eq!(line.as_bytes().len(), 59);
    assert_eq!(
        line.as_bytes(),
        b"50 43 4d 50 00 01 41 42 43 7f                    PCMP..ABC."
    );

    let line = HexDumpLine::new(&[0x41, 0x00, 0x7e, 0x7f]).unwrap();
    assert_eq!(line.as_bytes().len(), 53);
    assert_eq!(
        line.as_bytes(),
        b"41 00 7e 7f                                      A.~."
    );
}

#[test]
fn hex_dump_handles_empty_and_oversize_rows_explicitly() {
    assert!(HexDumpLine::new(&[]).unwrap().as_bytes().is_empty());
    assert!(HexDumpLine::new(&[0u8; 17]).is_none());
}
