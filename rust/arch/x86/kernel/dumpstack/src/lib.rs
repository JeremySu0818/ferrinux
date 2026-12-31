#![no_std]
// SPDX-License-Identifier: GPL-2.0-only
//! x86-64 register-record formatting for the bounded user exception dump.
//!
//! The entry code owns the hardware frame and the user copy.  This crate
//! owns only the pinned `process_64.c`/`dumpstack.c` record text.  Record
//! terminators belong to the printk caller, so every function writes exactly
//! one record's text without a trailing newline.

use core::fmt::{self, Write};

/// Number of 64-bit slots in the x86-64 `pt_regs` frame used by the payload.
pub type PtRegs = [u64; 21];

pub const PROLOGUE_SIZE: usize = 42;
pub const EPILOGUE_SIZE: usize = 21;
pub const OPCODE_BUFSIZE: usize = PROLOGUE_SIZE + 1 + EPILOGUE_SIZE;

/// `show_opcodes` starts 42 bytes before RIP, with unsigned wraparound.
pub fn opcode_prologue(ip: u64) -> u64 {
    ip.wrapping_sub(PROLOGUE_SIZE as u64)
}

/// The result of the current-task, no-pagefault opcode copy.  The error is
/// the wrapped prologue address used by the upstream diagnostic.
pub type OpcodeCopy = Result<[u8; OPCODE_BUFSIZE], u64>;

/// One of the records emitted by `__show_regs(..., SHOW_REGS_SHORT, ...)`.
#[derive(Clone, Copy)]
pub enum RegisterLine {
    Rsp,
    Rax,
    Rdx,
    Rbp,
    R10,
    R13,
}

pub const SHORT_REGISTER_LINES: [RegisterLine; 6] = [
    RegisterLine::Rsp,
    RegisterLine::Rax,
    RegisterLine::Rdx,
    RegisterLine::Rbp,
    RegisterLine::R10,
    RegisterLine::R13,
];

/// `show_ip` for a user instruction pointer (`%pS` has no kernel symbol).
pub fn write_rip<W: Write>(out: &mut W, regs: &PtRegs) -> fmt::Result {
    write!(out, "RIP: {:04x}:0x{:x}", regs[17], regs[16])
}

fn write_hex_bytes<W: Write>(out: &mut W, bytes: &[u8]) -> fmt::Result {
    for (index, byte) in bytes.iter().enumerate() {
        if index != 0 {
            write!(out, " ")?;
        }
        write!(out, "{:02x}", byte)?;
    }
    Ok(())
}

/// `show_opcodes`: 42 prologue bytes, the fault byte, then 21 epilogue bytes.
/// A failed current-task copy prints the pinned address diagnostic and no
/// fabricated opcode bytes.
pub fn write_opcodes<W: Write>(out: &mut W, copy: OpcodeCopy) -> fmt::Result {
    match copy {
        Ok(bytes) => {
            write!(out, "Code: ")?;
            write_hex_bytes(out, &bytes[..PROLOGUE_SIZE])?;
            write!(out, " <{:02x}> ", bytes[PROLOGUE_SIZE])?;
            write_hex_bytes(out, &bytes[PROLOGUE_SIZE + 1..])
        }
        Err(prologue) => write!(
            out,
            "Code: Unable to access opcode bytes at 0x{:x}.",
            prologue
        ),
    }
}

/// `__show_regs` general-register records in their pinned order.  The frame
/// layout is r15, r14, r13, r12, rbp, rbx, r11, r10, r9, r8, rax, rcx, rdx,
/// rsi, rdi, orig_ax, ip, cs, flags, sp, ss.
pub fn write_register_line<W: Write>(
    out: &mut W,
    regs: &PtRegs,
    line: RegisterLine,
) -> fmt::Result {
    match line {
        RegisterLine::Rsp => {
            write!(
                out,
                "RSP: {:04x}:{:016x} EFLAGS: {:08x}",
                regs[20], regs[19], regs[18]
            )?;
            if regs[15] != u64::MAX {
                write!(out, " ORIG_RAX: {:016x}", regs[15])?;
            }
            Ok(())
        }
        RegisterLine::Rax => write!(
            out,
            "RAX: {:016x} RBX: {:016x} RCX: {:016x}",
            regs[10], regs[5], regs[11]
        ),
        RegisterLine::Rdx => write!(
            out,
            "RDX: {:016x} RSI: {:016x} RDI: {:016x}",
            regs[12], regs[13], regs[14]
        ),
        RegisterLine::Rbp => write!(
            out,
            "RBP: {:016x} R08: {:016x} R09: {:016x}",
            regs[4], regs[9], regs[8]
        ),
        RegisterLine::R10 => write!(
            out,
            "R10: {:016x} R11: {:016x} R12: {:016x}",
            regs[7], regs[6], regs[3]
        ),
        RegisterLine::R13 => write!(
            out,
            "R13: {:016x} R14: {:016x} R15: {:016x}",
            regs[2], regs[1], regs[0]
        ),
    }
}
