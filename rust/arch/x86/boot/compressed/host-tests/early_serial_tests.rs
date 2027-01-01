#[allow(dead_code)]
#[path = "../src/early_serial.rs"]
mod early_serial;

use early_serial::{
    command_line_pointer, find_option, parse_console_uart8250_value, parse_earlyprintk_value,
    simple_strtoull, BaudSelection, CmdlineReader, EarlySerial,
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
    for (input, baud) in [(4294967296u64, 9600), (4294967297, 1)] {
        let token = format!("uart,io,0x3f8,{input}");
        assert_eq!(
            parse_console_uart8250_value(token.as_bytes()),
            Some((0x3f8, BaudSelection::Explicit(baud)))
        );
    }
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

fn video_fixture(cols: u8, lines: u8) -> (EarlySerial, Vec<u8>, Vec<u8>) {
    let mut zp = vec![0u8; 64];
    zp[0x06] = 3;
    zp[0x07] = cols;
    zp[0x0e] = lines;
    let mut serial = EarlySerial::new(zp.as_mut_ptr() as usize);
    unsafe { serial.init_video() };
    let mut vga = vec![0u8; (cols as usize * lines as usize) * 2];
    for cell in vga.chunks_exact_mut(2) {
        cell[0] = b' ';
        cell[1] = 0x07;
    }
    serial.set_video_memory_for_test(vga.as_mut_ptr() as usize);
    (serial, zp, vga)
}

fn row(vga: &[u8], row: usize, cols: usize) -> String {
    (0..cols)
        .map(|column| vga[(row * cols + column) * 2] as char)
        .collect()
}

#[test]
fn video_cells_wrap_scroll_and_update_live_cursor() {
    let (mut serial, mut zp, vga) = video_fixture(3, 2);
    unsafe { serial.put_bytes(b"ab\ncd") };
    assert_eq!(row(&vga, 0, 3), "ab ");
    assert_eq!(row(&vga, 1, 3), "cd ");
    assert_eq!((zp[0], zp[1]), (2, 1));

    unsafe { serial.put_bytes(b"e") };
    assert_eq!(row(&vga, 0, 3), "cde");
    assert_eq!(row(&vga, 1, 3), "   ");
    assert_eq!((zp[0], zp[1]), (0, 1));

    // The next call must reread the live cursor rather than reuse a stale
    // register or a cached position from the preceding call.
    zp[0] = 1;
    zp[1] = 0;
    unsafe { serial.put_bytes(b"Z") };
    assert_eq!(row(&vga, 0, 3), "cZe");
    assert_eq!((zp[0], zp[1]), (2, 0));
}

#[test]
fn video_preserves_attributes_and_zero_geometry_is_silent() {
    let (mut serial, zp, mut vga) = video_fixture(2, 2);
    for attribute in vga.iter_mut().skip(1).step_by(2) {
        *attribute = 0x07;
    }
    unsafe { serial.put_bytes(b"ab") };
    assert_eq!(row(&vga, 0, 2), "ab");
    assert_eq!(row(&vga, 1, 2), "  ");
    assert!(vga.iter_mut().skip(1).step_by(2).all(|byte| *byte == 0x07));
    assert_eq!((zp[0], zp[1]), (0, 1));

    let (mut silent, silent_zp, silent_vga) = video_fixture(0, 0);
    let before = silent_vga.clone();
    unsafe { silent.put_str(b"ignored") };
    unsafe { silent.put_bytes(b"ignored") };
    assert_eq!(silent_vga, before);
    assert_eq!(silent_zp[0], 0);
    assert_eq!(silent_zp[1], 0);
}
