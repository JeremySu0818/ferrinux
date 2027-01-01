#[allow(dead_code)]
#[path = "../src/early_serial.rs"]
mod early_serial;

use early_serial::{
    command_line_pointer, find_option, parse_console_uart8250_value, parse_earlyprintk_value,
    simple_strtoull, BaudSelection, CmdlineReader,
};

struct SliceReader<'a> {
    base: u64,
    bytes: &'a [u8],
}

unsafe impl CmdlineReader for SliceReader<'_> {
    unsafe fn read(&self, address: u64) -> u8 {
        let offset = address.wrapping_sub(self.base) as usize;
        self.bytes[offset]
    }
}

fn find(command_line: &[u8], option: &[u8], capacity: usize) -> (i32, Vec<u8>) {
    let reader = SliceReader {
        base: 0x1000,
        bytes: command_line,
    };
    let mut buffer = vec![0xa5; capacity];
    let result = unsafe { find_option(&reader, 0x1000, option, &mut buffer) };
    (result, buffer)
}

#[test]
fn valued_scanner_finds_first_and_last_and_truncates() {
    let (length, buffer) = find(
        b"earlyprintk=serial,ttyS0,115200 earlyprintk=serial,ttyS1,115200\0",
        b"earlyprintk",
        32,
    );
    assert_eq!(length, 19);
    assert_eq!(&buffer[..19], b"serial,ttyS1,115200");
    assert_eq!(buffer[19], 0);

    let (length, buffer) = find(b"console=uart8250,io,0x3f8,115200\0", b"console", 64);
    assert_eq!(length, 24);
    assert_eq!(&buffer[..24], b"uart8250,io,0x3f8,115200");
    assert_eq!(buffer[24], 0);

    let (length, buffer) = find(b"earlyprintk=abcdefgh\0", b"earlyprintk", 8);
    assert_eq!(length, 8);
    assert_eq!(&buffer, b"abcdefg\0");

    let (length, buffer) = find(b"earlyprintk=abc\0", b"earlyprintk", 0);
    assert_eq!(length, 3);
    assert!(buffer.is_empty());
}

#[test]
fn valued_scanner_preserves_delimiter_and_zero_pointer_rules() {
    let (length, buffer) = find(b"x earlyprintk=serial,ttyS1,115200\0", b"earlyprintk", 32);
    assert_eq!(length, 19);
    assert_eq!(&buffer[..19], b"serial,ttyS1,115200");

    let (length, buffer) = find(b"earlyprintk =bad\0", b"earlyprintk", 32);
    assert_eq!(length, -1);
    assert_eq!(buffer[0], 0);

    let reader = SliceReader {
        base: 0x1000,
        bytes: b"earlyprintk=abc\0",
    };
    let mut buffer = [0xa5u8; 4];
    assert_eq!(
        unsafe { find_option(&reader, 0, b"earlyprintk", &mut buffer) },
        -1
    );
    assert_eq!(buffer, [0xa5; 4]);
}

#[test]
fn simple_strtoull_wraps_u64_and_reports_end() {
    let text = b"18446744073709551617\0";
    let (value, end) = simple_strtoull(text, 0, 0);
    assert_eq!(value, 1);
    assert_eq!(end, text.len() - 1);

    let text = b"0x100000000\0";
    let (value, end) = simple_strtoull(text, 0, 0);
    assert_eq!(value, 0x1_0000_0000);
    assert_eq!(end, text.len() - 1);
    assert_eq!(value as u32, 0);

    let text = b"0x\0";
    let (value, end) = simple_strtoull(text, 0, 16);
    assert_eq!(value, 0);
    assert_eq!(end, 2);
}

#[test]
fn earlyprintk_parser_covers_ports_defaults_and_overflow() {
    let cases: &[(&[u8], (i32, i32))] = &[
        (b"serial,ttyS0,115200", (0x3f8, 115200)),
        (b"serial,ttyS1,115200", (0x2f8, 115200)),
        (b"ttyS0,115200", (0x3f8, 115200)),
        (b"ttyS1,115200", (0x2f8, 115200)),
        (b"serial,0x2f8,115200", (0x2f8, 115200)),
        (b"serial,0x0,115200", (0x3f8, 9600)),
        (b"serial,0x,115200", (0x3f8, 9600)),
        (b"serial,ttyS0,abc", (0x3f8, 9600)),
        (b"serial,ttyS0,", (0x3f8, 9600)),
        (b"serial,ttyS0,0x10000", (0x3f8, 0x10000)),
        (b"serial,ttyS0,4294967296", (0x3f8, 9600)),
        (b"serial,ttyS0,4294967297", (0x3f8, 1)),
        (b"serial,ttyS0,18446744073709551615", (0x3f8, -1)),
        (b"serial,ttyS0,18446744073709551616", (0x3f8, 9600)),
        (b"serial,ttyS0,18446744073709551617", (0x3f8, 1)),
        (b"serial,ttyS0,115200 junk", (0x3f8, 115200)),
        (b"serial,0x100000000,115200", (0x3f8, 9600)),
    ];
    for (arg, expected) in cases {
        assert_eq!(parse_earlyprintk_value(arg), *expected, "arg={arg:?}");
    }
}

#[test]
fn console_parser_preserves_probe_and_explicit_baud_selection() {
    assert_eq!(
        parse_console_uart8250_value(b"uart8250,io,0x3f8,115200"),
        Some((0x3f8, BaudSelection::Explicit(115200)))
    );
    assert_eq!(
        parse_console_uart8250_value(b"uart,io,0x2f8,115200"),
        Some((0x2f8, BaudSelection::Explicit(115200)))
    );
    assert_eq!(
        parse_console_uart8250_value(b"uart8250,io,0x3f8"),
        Some((0x3f8, BaudSelection::Probe))
    );
    assert_eq!(
        parse_console_uart8250_value(b"uart8250,io,0x3f8,0"),
        Some((0x3f8, BaudSelection::Explicit(9600)))
    );
    assert_eq!(
        parse_console_uart8250_value(b"uart8250,io,0x3f8,abc"),
        Some((0x3f8, BaudSelection::Explicit(9600)))
    );
    assert_eq!(
        parse_console_uart8250_value(b"uart8250,io,0x0"),
        Some((0, BaudSelection::Probe))
    );
    assert_eq!(
        parse_console_uart8250_value(b"uart8250,io,0X2f8,115200"),
        Some((0x2f8, BaudSelection::Explicit(115200)))
    );
    assert_eq!(parse_console_uart8250_value(b"ttyS0"), None);
}

#[test]
fn valued_scanner_uses_segment_relative_64k_bound() {
    let base = 0x1003u64;
    let mut bytes = vec![b'A'; 0x10001];
    bytes[..12].copy_from_slice(b"earlyprintk=");
    bytes[0x10000] = 0;
    let reader = SliceReader {
        base,
        bytes: &bytes,
    };
    let mut buffer = [0xa5u8; 8];
    let result = unsafe { find_option(&reader, base, b"earlyprintk", &mut buffer) };
    // cptr starts at 3, so the pinned window ends at fs+0xffff (0x10fff),
    // not at base+0xffff (0x11002). The value contains 65533-12 bytes.
    assert_eq!(result, 65521);
    assert_eq!(&buffer, b"AAAAAAA\0");
}

#[test]
fn command_line_pointer_combines_both_words() {
    assert_eq!(
        command_line_pointer(0x89ab_cdef, 0x1234_5678),
        0x1234_5678_89ab_cdef
    );
    assert_eq!(command_line_pointer(0, 0), 0);
}
