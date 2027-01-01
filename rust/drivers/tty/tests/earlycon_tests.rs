// SPDX-License-Identifier: GPL-2.0-only
//! Host cells for the pinned earlycon decoder and 8250 early device.

use drivers_tty::earlycon::*;
use drivers_tty::serial_core::{UPIO_MEM, UPIO_MEM16, UPIO_MEM32, UPIO_MEM32BE, UPIO_PORT};

type EarlyconCase<'a> = (&'a [u8], u32, u64, Option<&'a [u8]>);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Write {
    addr: u64,
    access: EarlyAccess,
    value: u32,
}

struct TestIo {
    base: u64,
    regs: [u8; 8],
    writes: Vec<Write>,
    warnings: Vec<(usize, Vec<u8>)>,
}

impl TestIo {
    fn new(base: u64) -> Self {
        let mut regs = [0u8; 8];
        regs[UART_LSR_INDEX] = 0x60;
        regs[3] = 0x03;
        TestIo {
            base,
            regs,
            writes: Vec::new(),
            warnings: Vec::new(),
        }
    }

    fn index(&self, addr: u64, access: EarlyAccess) -> usize {
        let width = match access {
            EarlyAccess::U8 => 1,
            EarlyAccess::U16 => 2,
            EarlyAccess::U32 | EarlyAccess::U32BE => 4,
        };
        ((addr - self.base) / width) as usize
    }
}

const UART_LSR_INDEX: usize = 5;

impl EarlyconIo for TestIo {
    fn warn_invalid_uartclk(&mut self, options: &[u8]) {
        self.warnings.push((self.writes.len(), options.to_vec()));
    }

    fn read(&mut self, addr: u64, access: EarlyAccess, _port: bool) -> u32 {
        let index = self.index(addr, access);
        u32::from(self.regs[index])
    }

    fn write(&mut self, addr: u64, access: EarlyAccess, value: u32, _port: bool) {
        let index = self.index(addr, access);
        self.regs[index] = value as u8;
        self.writes.push(Write {
            addr,
            access,
            value,
        });
    }
}

#[test]
fn earlycon_parser_covers_types_addresses_and_option_presence() {
    let cases: &[EarlyconCase<'_>] = &[
        (b"io,0x3f8,115200", UPIO_PORT, 0x3f8, Some(b"115200")),
        (b"io,0x2f8", UPIO_PORT, 0x2f8, None),
        (b"io,0x3f8,", UPIO_PORT, 0x3f8, Some(b"")),
        (b"mmio,0x10000,9600", UPIO_MEM, 0x10000, Some(b"9600")),
        (b"mmio16,0x10000", UPIO_MEM16, 0x10000, None),
        (b"mmio32,0x10000,1", UPIO_MEM32, 0x10000, Some(b"1")),
        (b"mmio32be,0x10000", UPIO_MEM32BE, 0x10000, None),
        (b"mmio32native,0x10000", UPIO_MEM32, 0x10000, None),
        (b"0x10000,115200", UPIO_MEM, 0x10000, Some(b"115200")),
    ];
    for &(input, iotype, addr, options) in cases {
        let parsed = uart_parse_earlycon(input).unwrap();
        assert_eq!(parsed.iotype, iotype, "{input:?}");
        assert_eq!(parsed.addr, addr, "{input:?}");
        assert_eq!(parsed.options, options, "{input:?}");
    }
    assert!(uart_parse_earlycon(b"bogus").is_err());
    assert!(uart_parse_earlycon(b"0X3f8").is_err());
    assert!(uart_parse_earlycon(b"io,0x3f8").is_ok());
}

#[test]
fn simple_strtoull_preserves_radix_end_and_overflow() {
    assert_eq!(simple_strtoull(b"0x3f8"), (0x3f8, 5));
    assert_eq!(simple_strtoull(b"077"), (63, 3));
    assert_eq!(simple_strtoull(b"09"), (0, 1));
    assert_eq!(simple_strtoull(b"xyz"), (0, 0));
    assert_eq!(simple_strtoull(b"0xfffffffffffffffff"), (u64::MAX, 19));
}

#[test]
fn io_earlycon_setup_and_alias_have_real_register_effects() {
    let mut device = EarlyconDevice::new();
    let mut io = TestIo::new(0x3f8);
    setup_earlycon_device(
        &mut device,
        Some(b"io,0x3f8,115200"),
        b"uart8250",
        |_, _| panic!("port I/O must not be mapped"),
        &mut io,
    )
    .unwrap();
    assert_eq!(device.console.name, b"uart");
    assert_eq!(device.console.index, 8250);
    assert_eq!(device.port.iotype, UPIO_PORT);
    assert_eq!(device.port.iobase, 0x3f8);
    assert_eq!(device.port.uartclk, 1_843_200);
    assert_eq!(device.baud, 115_200);
    assert!(device.write_ready);
    assert_eq!(device.info().options, b"115200");
    assert_eq!(
        io.writes,
        vec![
            Write {
                addr: 0x3fb,
                access: EarlyAccess::U8,
                value: 0x03
            },
            Write {
                addr: 0x3f9,
                access: EarlyAccess::U8,
                value: 0x00
            },
            Write {
                addr: 0x3fa,
                access: EarlyAccess::U8,
                value: 0x00
            },
            Write {
                addr: 0x3fc,
                access: EarlyAccess::U8,
                value: 0x03
            },
            Write {
                addr: 0x3fb,
                access: EarlyAccess::U8,
                value: 0x83
            },
            Write {
                addr: 0x3f8,
                access: EarlyAccess::U8,
                value: 0x01
            },
            Write {
                addr: 0x3f9,
                access: EarlyAccess::U8,
                value: 0x00
            },
            Write {
                addr: 0x3fb,
                access: EarlyAccess::U8,
                value: 0x03
            },
        ]
    );

    device.write(&mut io, b"A\n").unwrap();
    let tail = &io.writes[io.writes.len() - 3..];
    assert_eq!(
        tail,
        &[
            Write {
                addr: 0x3f8,
                access: EarlyAccess::U8,
                value: u32::from(b'A')
            },
            Write {
                addr: 0x3f8,
                access: EarlyAccess::U8,
                value: u32::from(b'\r')
            },
            Write {
                addr: 0x3f8,
                access: EarlyAccess::U8,
                value: u32::from(b'\n')
            },
        ]
    );

    let mut alias = EarlyconDevice::new();
    let mut alias_io = TestIo::new(0x3f8);
    setup_earlycon_device(
        &mut alias,
        Some(b"io,0x3f8"),
        b"uart",
        |_, _| panic!("port I/O must not be mapped"),
        &mut alias_io,
    )
    .unwrap();
    assert_eq!(alias.console.name, b"uart");
    assert_eq!(alias.console.index, 0);
    assert_eq!(alias.baud, 0);
    assert_eq!(alias.info().options, b"");
    assert_eq!(alias_io.writes.len(), 1); // IER mask only; no divisor program
}

#[test]
fn malformed_and_unmapped_devices_fail_without_registration_effects() {
    let mut bad = EarlyconDevice::new();
    let mut bad_io = TestIo::new(0x3f8);
    let result = setup_earlycon_device(
        &mut bad,
        Some(b"bogus"),
        b"uart8250",
        |_, _| panic!("bad type has no mapbase"),
        &mut bad_io,
    );
    assert_eq!(result, Err(EarlyconError::NoDevice));
    assert!(!bad.write_ready);
    assert!(bad_io.writes.is_empty());

    let mut unmapped = EarlyconDevice::new();
    let mut unmapped_io = TestIo::new(0x20000);
    let result = setup_earlycon_device(
        &mut unmapped,
        Some(b"mmio,0x10000,115200"),
        b"uart8250",
        |addr, size| {
            assert_eq!((addr, size), (0x10000, 64));
            0
        },
        &mut unmapped_io,
    );
    assert_eq!(result, Err(EarlyconError::NoDevice));
    assert_eq!(unmapped.membase, 0);
    assert_eq!(unmapped.port.mapbase, 0x10000);
    assert!(!unmapped.write_ready);
    assert!(unmapped_io.writes.is_empty());
}

#[test]
fn mmio_widths_and_register_shifts_reach_the_mapped_device() {
    let cases = [
        (
            b"mmio,0x10000,115200" as &[u8],
            UPIO_MEM,
            EarlyAccess::U8,
            0,
        ),
        (b"mmio16,0x10000,115200", UPIO_MEM16, EarlyAccess::U16, 1),
        (b"mmio32,0x10000,115200", UPIO_MEM32, EarlyAccess::U32, 2),
        (
            b"mmio32be,0x10000,115200",
            UPIO_MEM32BE,
            EarlyAccess::U32BE,
            2,
        ),
    ];
    for (input, iotype, access, regshift) in cases {
        let mut device = EarlyconDevice::new();
        let mut io = TestIo::new(0x20000);
        setup_earlycon_device(
            &mut device,
            Some(input),
            b"uart8250",
            |addr, size| {
                assert_eq!((addr, size), (0x10000, 64));
                0x20000
            },
            &mut io,
        )
        .unwrap();
        assert_eq!(device.port.iotype, iotype);
        assert_eq!(device.port.regshift, regshift);
        assert_eq!(device.membase, 0x20000);
        assert!(!io.writes.is_empty());
        assert!(io.writes.iter().all(|w| w.access == access));
        assert!(io.writes.iter().all(|w| w.addr >= 0x20000));
    }
}

#[test]
fn invalid_uartclk_is_remembered_for_the_pinned_warning() {
    let mut device = EarlyconDevice::new();
    let mut io = TestIo::new(0x3f8);
    setup_earlycon_device(
        &mut device,
        Some(b"io,0x3f8,115200,not-a-clock"),
        b"uart8250",
        |_, _| panic!("port I/O must not be mapped"),
        &mut io,
    )
    .unwrap();
    assert!(device.invalid_uartclk);
    assert_eq!(device.port.uartclk, 1_843_200);
    assert_eq!(device.info().options, b"115200,not-a-clock");
}

#[test]
fn early_clock_uses_kstrtouint_and_unsigned_divisor_arithmetic() {
    for (field, clock, dll) in [
        ("+3686400", 3_686_400, 2),
        ("0x384000\n", 3_686_400, 2),
        ("4294967295", u32::MAX, 0),
        ("4294967296", 1_843_200, 1),
        ("+\n", 1_843_200, 1),
    ] {
        let mut device = EarlyconDevice::new();
        let mut io = TestIo::new(0x3f8);
        let input = format!("io,0x3f8,115200,{field}");
        setup_earlycon_device(
            &mut device,
            Some(input.as_bytes()),
            b"uart",
            |_, _| panic!("port I/O must not be mapped"),
            &mut io,
        )
        .unwrap();
        assert_eq!(device.port.uartclk, clock, "{field}");
        assert_eq!(device.invalid_uartclk, clock == 1_843_200);
        assert_eq!(io.writes[5].value, dll, "{field}");
        assert_eq!(io.writes[6].value, 0, "{field}");
    }
}

#[test]
fn clock_warning_precedes_io_and_keeps_full_input() {
    let mut device = EarlyconDevice::new();
    let mut io = TestIo::new(0x3f8);
    let options = "115200,clock-field-that-does-not-fit-the-device-buffer";
    let input = format!("io,0x3f8,{options}");
    setup_earlycon_device(
        &mut device,
        Some(input.as_bytes()),
        b"uart",
        |_, _| unreachable!(),
        &mut io,
    )
    .unwrap();
    assert_eq!(io.warnings, [(0, options.as_bytes().to_vec())]);
    assert_eq!(device.info().options, &options.as_bytes()[..31]);
    assert!(!io.writes.is_empty());
}

#[test]
fn zero_wrapped_denominator_stops_before_dlab() {
    let mut device = EarlyconDevice::new();
    let mut io = TestIo::new(0x3f8);
    let result = setup_earlycon_device(
        &mut device,
        Some(b"io,0x3f8,268435456"),
        b"uart",
        |_, _| unreachable!(),
        &mut io,
    );
    assert_eq!(result, Err(EarlyconError::InvalidOption));
    assert_eq!(io.writes.len(), 4);
    assert!(!device.write_ready);
}
