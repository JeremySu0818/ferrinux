// SPDX-License-Identifier: GPL-2.0-only
//! Compressed-boot early serial support.
//!
//! This module mirrors `arch/x86/boot/cmdline.c`, `string.c`,
//! `early_serial_console.c`, and the serial leg of `tty.c`/`compressed/misc.c`.
//! It is used only by the single-threaded, interrupts-disabled decompressor.
//! The command-line reader is unsafe because the loader supplies a physical
//! address; every caller must provide the same mapped, readable command-line
//! extent required by the pinned C reader. No allocation or concurrent actor is
//! involved.

use core::arch::asm;

/// A physical command-line byte reader. The implementation must preserve the
/// pinned C access width and ordering; invalid addresses are a caller contract
/// violation, not an error to synthesize.
///
/// # Safety
///
/// Every address passed to `read` must denote a mapped, readable byte in the
/// decompressor's physical address space for the full command-line extent
/// required by the pinned C reader. Implementations must not substitute a
/// different width, ordering, or synthetic byte for an invalid access.
pub(crate) unsafe trait CmdlineReader {
    unsafe fn read(&self, address: u64) -> u8;
}

/// Identity-mapped physical command-line storage in the decompressor.
pub(crate) struct PhysicalCmdline {
    base: u64,
}

impl PhysicalCmdline {
    pub(crate) const fn new(base: u64) -> Self {
        Self { base }
    }

    pub(crate) const fn base(&self) -> u64 {
        self.base
    }
}

unsafe impl CmdlineReader for PhysicalCmdline {
    unsafe fn read(&self, address: u64) -> u8 {
        // SAFETY: `stub_rust_main` constructs this reader from the live
        // zeropage command-line pointer. The decompressor identity map and the
        // boot protocol make that extent readable, just as for compressed
        // cmdline.c's `fs + addr` access. The address is not dereferenced by a
        // safe public API; all uses are confined to this boot module.
        unsafe { core::ptr::read_volatile(address as *const u8) }
    }
}

/// Combine the two boot-params command-line words exactly as compressed
/// `get_cmd_line_ptr()` does.
pub(crate) const fn command_line_pointer(low: u32, high: u32) -> u64 {
    (low as u64) | ((high as u64) << 32)
}

#[inline(always)]
fn byte(buffer: &[u8], index: usize) -> u8 {
    // All production buffers are NUL-terminated by `find_option`. The C
    // prefix probes short-circuit before reading beyond that terminator;
    // returning zero here also keeps the safe helper total for malformed
    // test buffers without inventing a nonzero byte.
    buffer.get(index).copied().unwrap_or(0)
}

#[inline(always)]
fn lowercase(byte: u8) -> u8 {
    byte | 0x20
}

#[inline(always)]
fn is_digit(byte: u8) -> bool {
    byte.is_ascii_digit()
}

#[inline(always)]
fn is_hex_digit(byte: u8) -> bool {
    is_digit(byte) || (b'a'..=b'f').contains(&lowercase(byte))
}

#[inline(always)]
fn is_space(byte: u8) -> bool {
    byte <= b' '
}

/// `simple_strtoull` from arch/x86/boot/string.c:110-132. The return value is
/// the wrapping u64 result and the end index. Callers assign its low 32 bits to
/// the pinned C `int` destinations.
pub(crate) fn simple_strtoull(buffer: &[u8], start: usize, mut base: u32) -> (u64, usize) {
    let mut cp = start;
    if base == 0 {
        base = if byte(buffer, cp) == b'0' {
            if lowercase(byte(buffer, cp + 1)) == b'x' && is_hex_digit(byte(buffer, cp + 2)) {
                16
            } else {
                8
            }
        } else {
            10
        };
    }
    if base == 16 && byte(buffer, cp) == b'0' && lowercase(byte(buffer, cp + 1)) == b'x' {
        cp += 2;
    }

    let mut result = 0u64;
    while is_hex_digit(byte(buffer, cp)) {
        let current = byte(buffer, cp);
        let value = if is_digit(current) {
            current - b'0'
        } else {
            lowercase(current) - b'a' + 10
        } as u32;
        if value >= base {
            break;
        }
        result = result.wrapping_mul(base as u64).wrapping_add(value as u64);
        cp += 1;
    }
    (result, cp)
}

/// The valued-option state machine from arch/x86/boot/cmdline.c:28-92.
/// `buffer` is both the output storage and its capacity; an empty slice models
/// the C `bufsize == 0` case. The return value is the argument length or -1.
///
/// # Safety
/// `reader` must satisfy the [`CmdlineReader`] contract for every address in
/// the segment-relative command-line window. The mutable buffer is borrowed
/// for exactly its capacity and is not accessed after this call returns.
pub(crate) unsafe fn find_option<R: CmdlineReader>(
    reader: &R,
    cmdline_ptr: u64,
    option: &[u8],
    buffer: &mut [u8],
) -> i32 {
    if cmdline_ptr == 0 {
        return -1;
    }

    const WORD_START: u8 = 0;
    const WORD_CMP: u8 = 1;
    const WORD_SKIP: u8 = 2;
    const BUF_CPY: u8 = 3;

    let mut state = WORD_START;
    let mut len = -1i32;
    let mut opptr = 0usize;
    let mut bufptr = 0usize;
    let capacity = buffer.len() as i32;
    // compressed cmdline.c uses cptr = cmdline_ptr & 0xf and
    // fs = (cmdline_ptr >> 4) << 4. The 0x10000 bound is therefore on the
    // segment-relative cptr, not on an offset from cmdline_ptr itself.
    let mut cptr = cmdline_ptr & 0xf;
    let fs = (cmdline_ptr >> 4) << 4;

    while cptr < 0x1_0000 {
        let c = unsafe { reader.read(fs.wrapping_add(cptr)) };
        cptr = cptr.wrapping_add(1);
        if c == 0 {
            break;
        }

        match state {
            WORD_START => {
                if is_space(c) {
                    continue;
                }
                state = WORD_CMP;
                opptr = 0;
                // Fall through to WORD_CMP with the same byte.
                let option_byte = option.get(opptr).copied().unwrap_or(0);
                if c == b'=' && option_byte == 0 {
                    len = 0;
                    bufptr = 0;
                    state = BUF_CPY;
                } else if is_space(c) {
                    state = WORD_START;
                } else {
                    opptr = opptr.wrapping_add(1);
                    if c != option_byte {
                        state = WORD_SKIP;
                    }
                }
            }
            WORD_CMP => {
                let option_byte = option.get(opptr).copied().unwrap_or(0);
                if c == b'=' && option_byte == 0 {
                    len = 0;
                    bufptr = 0;
                    state = BUF_CPY;
                } else if is_space(c) {
                    state = WORD_START;
                } else {
                    opptr = opptr.wrapping_add(1);
                    if c != option_byte {
                        state = WORD_SKIP;
                    }
                }
            }
            WORD_SKIP => {
                if is_space(c) {
                    state = WORD_START;
                }
            }
            BUF_CPY => {
                if is_space(c) {
                    state = WORD_START;
                } else {
                    if len < capacity - 1 && bufptr < buffer.len() {
                        buffer[bufptr] = c;
                        bufptr += 1;
                    }
                    len = len.wrapping_add(1);
                }
            }
            _ => unreachable!(),
        }
    }

    if !buffer.is_empty() {
        buffer[bufptr.min(buffer.len() - 1)] = 0;
    }
    len
}

/// Default port-I/O operations. The function-pointer shape mirrors compressed
/// `pio_ops`; `init_default_io_ops` is called at the pinned extract_kernel site.
/// TDX/SEV overrides remain a separate open hardware gate.
#[derive(Clone, Copy)]
struct PortIoOps {
    inb: fn(u16) -> u8,
    outb: fn(u8, u16),
}

static mut PIO_OPS: PortIoOps = PortIoOps {
    inb: default_inb,
    outb: default_outb,
};

fn default_inb(port: u16) -> u8 {
    let value: u8;
    // SAFETY: port I/O is the pinned compressed boot interface. The asm is
    // volatile, has no memory operand, and does not assume a host userspace
    // process may execute it; it is reachable only in the decompressor.
    unsafe {
        asm!(
            "in al, dx",
            in("dx") port,
            out("al") value,
            options(nomem, nostack)
        );
    }
    value
}

fn default_outb(value: u8, port: u16) {
    // SAFETY: see `default_inb`; this is the default __outb operation.
    unsafe {
        asm!(
            "out dx, al",
            in("dx") port,
            in("al") value,
            options(nomem, nostack)
        );
    }
}

pub(crate) fn init_default_io_ops() {
    // SAFETY: the decompressor is single-threaded and interrupts are disabled;
    // no reader can observe a partially written function-pointer pair. Raw
    // volatile access avoids creating a mutable reference to the static.
    unsafe {
        core::ptr::write_volatile(
            core::ptr::addr_of_mut!(PIO_OPS),
            PortIoOps {
                inb: default_inb,
                outb: default_outb,
            },
        );
    }
}

#[inline(always)]
fn inb(port: u16) -> u8 {
    // SAFETY: PIO_OPS is initialized before the first console operation and
    // remains valid for the single-threaded boot lifetime.
    let ops = unsafe { core::ptr::read_volatile(core::ptr::addr_of!(PIO_OPS)) };
    (ops.inb)(port)
}

#[inline(always)]
fn outb(value: u8, port: u16) {
    // SAFETY: see `inb`.
    let ops = unsafe { core::ptr::read_volatile(core::ptr::addr_of!(PIO_OPS)) };
    (ops.outb)(value, port);
}

#[inline(always)]
fn cpu_relax() {
    // SAFETY: PAUSE is the pinned cpu_relax operation and has no memory operand.
    unsafe { asm!("pause", options(nomem, nostack)) };
}

/// Signed 32-bit `115200 / baud`, including the CPU's divide-error behavior for
/// a zero divisor. Inline division avoids Rust's panic-on-zero distinction.
fn signed_div_115200(baud: i32) -> i32 {
    let quotient: i32;
    // SAFETY: this executes only in the decompressor. `cdq; idiv ecx` has the
    // same 32-bit signed semantics as the pinned C expression on x86_64.
    unsafe {
        asm!(
            "cdq",
            "idiv ecx",
            in("ecx") baud,
            inout("eax") 115200i32 => quotient,
            out("edx") _,
            options(nostack)
        );
    }
    quotient
}

/// Unsigned 32-bit `115200 / quot`, including divide-error behavior for zero.
fn unsigned_div_115200(quot: u32) -> u32 {
    let quotient: u32;
    // SAFETY: see `signed_div_115200`; this is the pinned unsigned division.
    unsafe {
        asm!(
            "xor edx, edx",
            "mov eax, 115200",
            "div ecx",
            in("ecx") quot,
            out("eax") quotient,
            out("edx") _,
            options(nostack)
        );
    }
    quotient
}

/// Compressed early-console state. The serial and video legs share the pinned
/// `__putstr` ordering; later diagnostic producers remain separate work.
pub(crate) struct EarlySerial {
    base: i32,
    zp: usize,
    lines: usize,
    cols: usize,
    vidmem: usize,
    vidport: u16,
}

impl EarlySerial {
    pub(crate) const fn new(zp: usize) -> Self {
        Self {
            base: 0,
            zp,
            lines: 0,
            cols: 0,
            vidmem: 0,
            vidport: 0,
        }
    }

    /// Initialize the compressed video globals from the live setup-produced
    /// screen_info (compressed/misc.c:419-427). The cursor is read afresh on
    /// every `__putstr`, as in the pinned C implementation.
    ///
    /// # Safety
    /// `zp` must denote the live 4096-byte boot_params object with readable
    /// screen_info fields.
    pub(crate) unsafe fn init_video(&mut self) {
        // SAFETY: `zp` is the live 4096-byte boot_params object constructed by
        // setup.S. These are the packed screen_info offsets from screen_info.h;
        // all reads are within its first 16 bytes.
        let mode = unsafe { core::ptr::read_volatile((self.zp + 0x06) as *const u8) };
        let cols = unsafe { core::ptr::read_volatile((self.zp + 0x07) as *const u8) } as usize;
        let lines = unsafe { core::ptr::read_volatile((self.zp + 0x0e) as *const u8) } as usize;
        self.lines = lines;
        self.cols = cols;
        if mode == 0x07 {
            self.vidmem = 0xb0000;
            self.vidport = 0x3b4;
        } else {
            self.vidmem = 0xb8000;
            self.vidport = 0x3d4;
        }
    }

    fn serial_putchar(&self, ch: u8) {
        let base = self.base;
        if base == 0 {
            return;
        }
        let mut timeout = 0xffffu32;
        loop {
            let status = inb(base.wrapping_add(5) as u16);
            if status & 0x20 != 0 {
                break;
            }
            timeout = timeout.wrapping_sub(1);
            if timeout == 0 {
                break;
            }
            cpu_relax();
        }
        outb(ch, base as u16);
    }

    /// Compressed `__putstr`: serial output first, then the video cell writer
    /// and cursor update. The byte slice excludes the C NUL.
    ///
    /// # Safety
    /// `zp` and `vidmem` must denote the live boot_params and VGA extents
    /// described by `init_video`; port I/O must be in the decompressor context.
    pub(crate) unsafe fn put_str(&mut self, bytes: &[u8]) {
        if self.base != 0 {
            for &ch in bytes {
                if ch == b'\n' {
                    self.serial_putchar(b'\r');
                }
                self.serial_putchar(ch);
            }
        }
        if self.lines == 0 || self.cols == 0 {
            return;
        }
        unsafe { self.put_bytes(bytes) };
        self.update_cursor();
    }

    /// Write text cells and update `screen_info.orig_x/orig_y`, without the
    /// cursor-port side effect. This is separated so the memory operation can
    /// be tested with host-owned buffers.
    ///
    /// # Safety
    /// `zp` and `vidmem` must be valid for the screen_info and `lines * cols *
    /// 2` byte VGA extents, respectively. The forward scroll copy is valid
    /// because its destination starts before its source.
    pub(crate) unsafe fn put_bytes(&mut self, bytes: &[u8]) {
        if self.lines == 0 || self.cols == 0 {
            return;
        }
        let mut x = unsafe { core::ptr::read_volatile(self.zp as *const u8) } as usize;
        let mut y = unsafe { core::ptr::read_volatile((self.zp + 0x01) as *const u8) } as usize;
        for &ch in bytes {
            if ch == b'\n' {
                x = 0;
                y += 1;
                if y >= self.lines {
                    self.scroll();
                    y -= 1;
                }
            } else {
                let offset = (x + self.cols * y) * 2;
                unsafe { core::ptr::write_volatile((self.vidmem + offset) as *mut u8, ch) };
                x += 1;
                if x >= self.cols {
                    x = 0;
                    y += 1;
                    if y >= self.lines {
                        self.scroll();
                        y -= 1;
                    }
                }
            }
        }
        unsafe {
            core::ptr::write_volatile(self.zp as *mut u8, x as u8);
            core::ptr::write_volatile((self.zp + 0x01) as *mut u8, y as u8);
        }
    }

    /// `scroll()` from compressed/misc.c:95-102. The source is above the
    /// destination, so a forward volatile copy has memmove's required result
    /// without an external C memory routine.
    fn scroll(&mut self) {
        let row_bytes = self.cols * 2;
        let move_bytes = (self.lines - 1) * row_bytes;
        for i in 0..move_bytes {
            // SAFETY: the VGA extent was validated by `put_bytes`' caller;
            // source and destination are both inside that extent.
            let value =
                unsafe { core::ptr::read_volatile((self.vidmem + row_bytes + i) as *const u8) };
            unsafe { core::ptr::write_volatile((self.vidmem + i) as *mut u8, value) };
        }
        for i in (move_bytes..self.lines * row_bytes).step_by(2) {
            // SAFETY: character cells are two bytes; attributes are preserved.
            unsafe { core::ptr::write_volatile((self.vidmem + i) as *mut u8, b' ') };
        }
    }

    /// Update the hardware cursor from the just-written screen_info position.
    fn update_cursor(&self) {
        // SAFETY: these are the live screen_info cursor bytes written by
        // `put_bytes`; the decompressor owns the VGA CRTC port pair.
        let x = unsafe { core::ptr::read_volatile(self.zp as *const u8) } as usize;
        let y = unsafe { core::ptr::read_volatile((self.zp + 0x01) as *const u8) } as usize;
        let pos = (x + self.cols * y) * 2;
        outb(14, self.vidport);
        outb(((pos >> 9) & 0xff) as u8, self.vidport + 1);
        outb(15, self.vidport);
        outb(((pos >> 1) & 0xff) as u8, self.vidport + 1);
    }

    #[cfg(test)]
    pub(crate) fn set_video_memory_for_test(&mut self, address: usize) {
        self.vidmem = address;
    }

    fn early_serial_init(&mut self, port: i32, baud: i32) {
        outb(3, port.wrapping_add(3) as u16); // 8n1
        outb(0, port.wrapping_add(1) as u16); // no interrupt
        outb(0, port.wrapping_add(2) as u16); // no FIFO
        outb(3, port.wrapping_add(4) as u16); // DTR + RTS

        let divisor = signed_div_115200(baud) as u32;
        let lcr_port = port.wrapping_add(3) as u16;
        let c = inb(lcr_port);
        outb(c | 0x80, lcr_port);
        outb((divisor & 0xff) as u8, port as u16);
        outb(((divisor >> 8) & 0xff) as u8, port.wrapping_add(1) as u16);
        outb(c & !0x80, lcr_port);
        self.base = port;
    }

    fn probe_baud(&self, port: i32) -> u32 {
        let lcr_port = port.wrapping_add(3) as u16;
        let lcr = inb(lcr_port);
        outb(lcr | 0x80, lcr_port);
        let dll = inb(port as u16);
        let dlh = inb(port.wrapping_add(1) as u16);
        outb(lcr, lcr_port);
        let quot = ((dlh as u32) << 8) | dll as u32;
        unsigned_div_115200(quot)
    }

    /// `console_init()` from early_serial_console.c:151-157, using the
    /// compressed wrapper's combined 64-bit command-line pointer.
    ///
    /// # Safety
    /// `reader` must satisfy the [`CmdlineReader`] contract for both option
    /// scans. The caller must also be in the decompressor's port-I/O context
    /// with default I/O operations initialized; UART accesses and divide
    /// exceptions then have the same environment as the pinned C routine.
    pub(crate) unsafe fn console_init<R: CmdlineReader>(&mut self, reader: &R, cmdline_ptr: u64) {
        let mut arg = [0u8; 32];
        if unsafe { find_option(reader, cmdline_ptr, b"earlyprintk", &mut arg) } > 0 {
            let (port, baud) = parse_earlyprintk_value(&arg);
            if port != 0 {
                self.early_serial_init(port, baud);
            }
        }

        if self.base == 0 {
            let mut optstr = [0u8; 64];
            if unsafe { find_option(reader, cmdline_ptr, b"console", &mut optstr) } > 0 {
                if let Some((port, selection)) = parse_console_uart8250_value(&optstr) {
                    let baud = match selection {
                        BaudSelection::Explicit(value) => value as u32,
                        BaudSelection::Probe => self.probe_baud(port),
                    };
                    if port != 0 {
                        self.early_serial_init(port, baud as i32);
                    }
                }
            }
        }
    }
}

/// Parsed `earlyprintk` port and baud after the valued-option buffer is filled.
pub(crate) fn parse_earlyprintk_value(arg: &[u8]) -> (i32, i32) {
    let mut pos = 0usize;
    let mut port = 0i32;

    if arg.starts_with(b"serial") {
        port = 0x3f8;
        pos += 6;
    }
    if byte(arg, pos) == b',' {
        pos += 1;
    }

    if pos == 7 && byte(arg, pos) == b'0' && byte(arg, pos + 1) == b'x' {
        let (value, end) = simple_strtoull(arg, pos, 16);
        port = value as i32;
        if port == 0 || end == pos {
            port = 0x3f8;
        } else {
            pos = end;
        }
    } else if byte(arg, pos) == b't'
        && byte(arg, pos + 1) == b't'
        && byte(arg, pos + 2) == b'y'
        && byte(arg, pos + 3) == b'S'
    {
        pos += 4;
        let index = if byte(arg, pos) == b'1' { 1 } else { 0 };
        pos += 1;
        port = if index == 1 { 0x2f8 } else { 0x3f8 };
    }

    if byte(arg, pos) == b',' {
        pos += 1;
    }
    let (value, end) = simple_strtoull(arg, pos, 0);
    let mut baud = value as i32;
    if baud == 0 || end == pos {
        baud = 9600;
    }
    (port, baud)
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum BaudSelection {
    Explicit(i32),
    Probe,
}

/// Parse the `console=uart8250,io,...` and `console=uart,io,...` forms. `Probe`
/// preserves the pinned ordering: probing occurs even when the parsed port is
/// zero, and the caller checks the port only after selecting the baud.
pub(crate) fn parse_console_uart8250_value(arg: &[u8]) -> Option<(i32, BaudSelection)> {
    let start = if arg.starts_with(b"uart8250,io,") {
        12
    } else if arg.starts_with(b"uart,io,") {
        8
    } else {
        return None;
    };
    let (value, end) = simple_strtoull(arg, start, 0);
    let port = value as i32;
    let selection = if byte(arg, end) == b',' {
        let (baud, _) = simple_strtoull(arg, end + 1, 0);
        // parse_console_uart8250 assigns to int before testing !baud.
        let baud = baud as i32;
        let baud = if baud == 0 { 9600 } else { baud };
        BaudSelection::Explicit(baud)
    } else {
        BaudSelection::Probe
    };
    Some((port, selection))
}
