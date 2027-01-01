// SPDX-License-Identifier: GPL-2.0-only
//! Generic earlycon decoding and the 8250 early-console device.
//!
//! The producers are `drivers/tty/serial/earlycon.c` and
//! `drivers/tty/serial/8250/8250_early.c` at the immutable pin.  The
//! crate owns no hardware mapping or port access: callers provide the
//! mapping and I/O operations, just as the payload must provide the
//! real x86 instructions.  Keeping those operations behind traits also
//! lets the host cells exercise failure and width behavior without
//! touching host devices.

use crate::serial8250_port::{
    UART_DLL, UART_DLM, UART_FCR, UART_IER, UART_IER_UUE, UART_LCR, UART_LCR_DLAB, UART_LCR_WLEN8,
    UART_LSR, UART_MCR, UART_MCR_DTR, UART_MCR_RTS, UART_TX,
};
use crate::serial_core::{UartPort, UPIO_MEM, UPIO_MEM16, UPIO_MEM32, UPIO_MEM32BE, UPIO_PORT};
use printk::console::{Console, CON_BOOT, CON_PRINTBUFFER};

pub const EARLYCON_OPTIONS_SIZE: usize = 32;
pub const EARLYCON_MAP_SIZE: u64 = 64;
pub const BASE_BAUD: u32 = 115_200;
pub const ENODEV: i32 = 19;

/// The width and byte order of one early 8250 register access.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum EarlyAccess {
    U8,
    U16,
    U32,
    U32BE,
}

/// Hardware access required by `8250_early.c`. Addresses are the
/// actual port or mapped-MMIO addresses; the implementation chooses
/// the instruction width and endianness from `EarlyAccess`.
pub trait EarlyconIo {
    /// Emit the parse warning before mapping or touching port registers.
    fn warn_invalid_uartclk(&mut self, options: &[u8]);
    fn read(&mut self, addr: u64, access: EarlyAccess, port: bool) -> u32;
    fn write(&mut self, addr: u64, access: EarlyAccess, value: u32, port: bool);
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum EarlyconError {
    InvalidOption,
    NoDevice,
}

impl EarlyconError {
    pub fn code(self) -> i32 {
        match self {
            EarlyconError::InvalidOption => -22,
            EarlyconError::NoDevice => -ENODEV,
        }
    }
}

/// The result of `uart_parse_earlycon`: the remaining options pointer
/// is None only when no comma follows the address.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct EarlyconParse<'a> {
    pub iotype: u32,
    pub addr: u64,
    pub options: Option<&'a [u8]>,
}

fn digit(byte: u8) -> Option<u32> {
    match byte {
        b'0'..=b'9' => Some(u32::from(byte - b'0')),
        b'a'..=b'f' => Some(u32::from(byte - b'a') + 10),
        b'A'..=b'F' => Some(u32::from(byte - b'A') + 10),
        _ => None,
    }
}

/// `simple_strtoull(..., base = 0)` for the bounded command-line
/// byte string. The returned end offset is the byte after the last
/// consumed digit (not C's overflow flag bit). Overflow saturates to
/// ULLONG_MAX, as `_parse_integer_limit` does.
pub fn simple_strtoull(input: &[u8]) -> (u64, usize) {
    if input.is_empty() {
        return (0, 0);
    }
    let (base, mut at) = if input[0] == b'0' {
        if input.len() > 2
            && matches!(input[1], b'x' | b'X')
            && digit(input[2]).is_some_and(|v| v < 16)
        {
            (16u32, 2usize)
        } else {
            (8u32, 0usize)
        }
    } else {
        (10u32, 0usize)
    };
    let mut value = 0u64;
    while at < input.len() {
        let Some(d) = digit(input[at]) else {
            break;
        };
        if d >= base {
            break;
        }
        if value & 0xf000_0000_0000_0000 != 0 {
            value = value
                .checked_mul(u64::from(base))
                .and_then(|v| v.checked_add(u64::from(d)))
                .unwrap_or(u64::MAX);
        } else {
            value = value * u64::from(base) + u64::from(d);
        }
        at += 1;
    }
    (value, at)
}

/// Strict `kstrtouint(..., base = 0)` for the optional earlycon clock
/// field. Unlike `simple_strtoull`, the whole field must be consumed.
fn parse_u32_strict(input: &[u8]) -> Option<u32> {
    let input = input.strip_prefix(b"+").unwrap_or(input);
    let input = input.strip_suffix(b"\n").unwrap_or(input);
    if input.is_empty() {
        return None;
    }
    let (value, end) = simple_strtoull(input);
    if end != input.len() || value > u64::from(u32::MAX) {
        return None;
    }
    Some(value as u32)
}

/// `uart_parse_earlycon` (serial_core.c:2162-2201).
pub fn uart_parse_earlycon(input: &[u8]) -> Result<EarlyconParse<'_>, EarlyconError> {
    let (iotype, address) = if input.starts_with(b"mmio32native,") {
        // x86-64 is little endian in the pinned configuration.
        (UPIO_MEM32, &input[13..])
    } else if input.starts_with(b"mmio32be,") {
        (UPIO_MEM32BE, &input[9..])
    } else if input.starts_with(b"mmio16,") {
        (UPIO_MEM16, &input[7..])
    } else if input.starts_with(b"mmio32,") {
        (UPIO_MEM32, &input[7..])
    } else if input.starts_with(b"mmio,") {
        (UPIO_MEM, &input[5..])
    } else if input.starts_with(b"io,") {
        (UPIO_PORT, &input[3..])
    } else if input.starts_with(b"0x") {
        (UPIO_MEM, input)
    } else {
        return Err(EarlyconError::InvalidOption);
    };
    let (addr, _) = simple_strtoull(address);
    let options = address
        .iter()
        .position(|&b| b == b',')
        .map(|comma| &address[comma + 1..]);
    Ok(EarlyconParse {
        iotype,
        addr,
        options,
    })
}

/// The state of `struct earlycon_device` needed by the 8250 early
/// console. `membase` is deliberately separate from `mapbase`: a
/// failed ioremap leaves it NULL and makes setup fail even though the
/// physical mapbase was decoded.
pub struct EarlyconDevice {
    pub console: Console,
    pub port: UartPort,
    pub membase: u64,
    pub options: [u8; EARLYCON_OPTIONS_SIZE],
    pub options_len: usize,
    pub baud: u32,
    pub write_ready: bool,
    /// The optional `,uartclk` field failed strict kstrtouint parsing.
    pub invalid_uartclk: bool,
}

impl EarlyconDevice {
    pub const fn new() -> Self {
        let mut console = Console::new(b"uart", 0, CON_PRINTBUFFER | CON_BOOT);
        console.has_device = false;
        console.has_setup = false;
        console.has_match = false;
        EarlyconDevice {
            console,
            port: UartPort::blank(),
            membase: 0,
            options: [0; EARLYCON_OPTIONS_SIZE],
            options_len: 0,
            baud: 0,
            write_ready: false,
            invalid_uartclk: false,
        }
    }

    /// `earlycon_init`: the match ID, not the raw input token, supplies
    /// the console name and trailing-decimal index. Thus `uart8250`
    /// becomes name `uart`, index 8250, while `uart` becomes index 0.
    fn init_match_name(&mut self, match_name: &'static [u8]) {
        let mut split = match_name.len();
        while split > 0 && match_name[split - 1].is_ascii_digit() {
            split -= 1;
        }
        if split < match_name.len() {
            let (index, _) = simple_strtoull(&match_name[split..]);
            self.console.index = index as i32;
        } else {
            self.console.index = 0;
        }
        self.console.name = &match_name[..split];
    }

    /// `parse_options` in earlycon.c:86-129. A successful parse
    /// supplies the port's iotype/address and the optional baud/clock
    /// fields; a failed parse leaves the original setup buffer for the
    /// caller, whose 8250 setup then rejects the absent device.
    fn parse_options(
        &mut self,
        input: Option<&[u8]>,
        io: &mut dyn EarlyconIo,
    ) -> Result<(), EarlyconError> {
        self.invalid_uartclk = false;
        let Some(input) = input else {
            return Ok(());
        };
        let parsed = uart_parse_earlycon(input)?;
        match parsed.iotype {
            UPIO_MEM => self.port.mapbase = parsed.addr,
            UPIO_MEM16 => {
                self.port.regshift = 1;
                self.port.mapbase = parsed.addr;
            }
            UPIO_MEM32 | UPIO_MEM32BE => {
                self.port.regshift = 2;
                self.port.mapbase = parsed.addr;
            }
            UPIO_PORT => self.port.iobase = parsed.addr,
            _ => return Err(EarlyconError::InvalidOption),
        }
        self.port.iotype = parsed.iotype;
        if let Some(options) = parsed.options {
            let (baud, _) = simple_strtoull(options);
            self.baud = baud as u32;
            if let Some(comma) = options.iter().position(|&b| b == b',') {
                match parse_u32_strict(&options[comma + 1..]) {
                    Some(clock) => self.port.uartclk = clock,
                    None => {
                        self.invalid_uartclk = true;
                        io.warn_invalid_uartclk(options);
                    }
                }
            }
            let content_len = options
                .iter()
                .position(|&b| b == b' ')
                .unwrap_or(options.len());
            let len = content_len.min(EARLYCON_OPTIONS_SIZE - 1);
            self.options[..len].copy_from_slice(&options[..len]);
            self.options[len] = 0;
            self.options_len = len;
        }
        Ok(())
    }

    fn access(&self) -> EarlyAccess {
        match self.port.iotype {
            UPIO_MEM16 => EarlyAccess::U16,
            UPIO_MEM32 => EarlyAccess::U32,
            UPIO_MEM32BE => EarlyAccess::U32BE,
            _ => EarlyAccess::U8,
        }
    }

    fn address(&self, offset: u8) -> u64 {
        let offset = u64::from(offset) << self.port.regshift;
        if self.port.iotype == UPIO_PORT {
            self.port.iobase + offset
        } else {
            self.membase + offset
        }
    }

    fn early_in(&self, io: &mut dyn EarlyconIo, offset: u8) -> u32 {
        io.read(
            self.address(offset),
            self.access(),
            self.port.iotype == UPIO_PORT,
        )
    }

    fn early_out(&self, io: &mut dyn EarlyconIo, offset: u8, value: u32) {
        io.write(
            self.address(offset),
            self.access(),
            value,
            self.port.iotype == UPIO_PORT,
        );
    }

    /// `early_serial8250_setup` (8250_early.c:154-173).
    pub fn setup(&mut self, io: &mut dyn EarlyconIo) -> Result<(), EarlyconError> {
        if self.membase == 0 && self.port.iobase == 0 {
            return Err(EarlyconError::NoDevice);
        }
        if self.baud == 0 {
            let ier = self.early_in(io, UART_IER) as u8;
            self.early_out(io, UART_IER, u32::from(ier & UART_IER_UUE));
        } else {
            self.init_port(io)?;
        }
        self.write_ready = true;
        Ok(())
    }

    fn init_port(&mut self, io: &mut dyn EarlyconIo) -> Result<(), EarlyconError> {
        self.early_out(io, UART_LCR, u32::from(UART_LCR_WLEN8));
        let ier = self.early_in(io, UART_IER) as u8;
        self.early_out(io, UART_IER, u32::from(ier & UART_IER_UUE));
        self.early_out(io, UART_FCR, 0);
        self.early_out(io, UART_MCR, u32::from(UART_MCR_DTR | UART_MCR_RTS));
        if self.port.uartclk != 0 {
            // DIV_ROUND_CLOSEST operates on unsigned int on both sides.
            // Do not program a fabricated divisor for an undefined C divide.
            let denominator = self.baud.wrapping_mul(16);
            let divisor = self
                .port
                .uartclk
                .wrapping_add(denominator / 2)
                .checked_div(denominator)
                .ok_or(EarlyconError::InvalidOption)?;
            let lcr = self.early_in(io, UART_LCR) as u8;
            self.early_out(io, UART_LCR, u32::from(lcr | UART_LCR_DLAB));
            self.early_out(io, UART_DLL, divisor & 0xff);
            self.early_out(io, UART_DLM, (divisor >> 8) & 0xff);
            self.early_out(io, UART_LCR, u32::from(lcr & !UART_LCR_DLAB));
        }
        Ok(())
    }

    /// `early_serial8250_write` via `uart_console_write`: CR is emitted
    /// before every LF, then each byte waits for the early transmitter.
    pub fn write(&self, io: &mut dyn EarlyconIo, bytes: &[u8]) -> Result<(), EarlyconError> {
        if !self.write_ready {
            return Err(EarlyconError::NoDevice);
        }
        for &byte in bytes {
            if byte == b'\n' {
                self.putc(io, b'\r');
            }
            self.putc(io, byte);
        }
        Ok(())
    }

    fn putc(&self, io: &mut dyn EarlyconIo, byte: u8) {
        self.early_out(io, UART_TX, u32::from(byte));
        loop {
            let status = self.early_in(io, UART_LSR);
            if status & 0x60 == 0x60 {
                break;
            }
        }
    }

    /// `earlycon_print_info`'s source state. The payload renders this
    /// at the real `pr_info` site after setup, including on failure.
    pub fn info(&self) -> EarlyconInfo<'_> {
        EarlyconInfo {
            name: self.console.name,
            index: self.console.index,
            iotype: self.port.iotype,
            address: if self.port.iotype == UPIO_PORT {
                self.port.iobase
            } else {
                self.port.mapbase
            },
            options: &self.options[..self.options_len],
        }
    }
}

impl Default for EarlyconDevice {
    fn default() -> Self {
        Self::new()
    }
}

#[derive(Clone, Copy)]
pub struct EarlyconInfo<'a> {
    pub name: &'static [u8],
    pub index: i32,
    pub iotype: u32,
    pub address: u64,
    pub options: &'a [u8],
}

/// `register_earlycon`'s parse/map/setup sequence through the point
/// before `register_console`. The caller emits `device.info()` regardless
/// of the returned error, then registers only on success and a write
/// callback. Mapping is supplied by the caller and is attempted only
/// for a decoded MMIO mapbase, with the pinned 64-byte size.
pub fn setup_earlycon_device(
    device: &mut EarlyconDevice,
    input: Option<&[u8]>,
    match_name: &'static [u8],
    map: impl FnOnce(u64, u64) -> u64,
    io: &mut dyn EarlyconIo,
) -> Result<(), EarlyconError> {
    // A parse error is not returned directly: C passes the original
    // buffer to setup and lets the absent-device check decide. Keep
    // that error precedence rather than turning it into a new error.
    let _ = device.parse_options(input, io);
    device.port.lock_inited = true;
    if device.port.uartclk == 0 {
        device.port.uartclk = BASE_BAUD * 16;
    }
    if device.port.mapbase != 0 {
        device.membase = map(device.port.mapbase, EARLYCON_MAP_SIZE);
    }
    device.init_match_name(match_name);
    device.setup(io)?;
    if !device.write_ready {
        return Err(EarlyconError::NoDevice);
    }
    Ok(())
}
